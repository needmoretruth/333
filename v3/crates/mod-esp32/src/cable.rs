//! The computer's end of the USB cable: n333-zero's lines over the serial port.

use n333_zero::cable::{CHUNK, Line};
use serial2::SerialPort;
use sha2::{Digest as _, Sha256};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long the board has to answer one request. Its Hello comes at once, but a
/// request is the node's work and waits its turn: at a round's end the node
/// verifies for some thirty seconds, and a command given up before that failed
/// for a board that was well. A board taken out ends the wait at once.
const ANSWER: Duration = Duration::from_secs(60);
/// How long a command waits for the board's Hello before it starts the board
/// again, and after. A node of 0.333.0 or before answers only between its work.
pub(crate) const PATIENT: Duration = Duration::from_secs(12);
/// The same for a board just found: 333 firmware says Hello within a second or
/// two of its start, and a person who plugged in a new board waits to be told
/// that it has none.
pub(crate) const FOUND: Duration = Duration::from_secs(4);

/// Whether what the cable is used for is to stop now (the module's, when a
/// command wants the board).
pub(crate) type Stop = Box<dyn Fn() -> bool + Send>;

/// Why a board could not be spoken to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Trouble {
    /// This user may not open the port.
    Denied,
    /// Another program has the port open.
    Taken,
    /// It does not answer, also after a restart: no 333 firmware on it.
    Silent,
    /// It went away, or the work is to stop.
    Gone,
}

impl Trouble {
    /// What an error at the port means.
    pub(crate) fn of(e: &io::Error) -> Self {
        match e.kind() {
            // Windows says "access denied" of a port another program has open.
            io::ErrorKind::PermissionDenied if cfg!(windows) => Self::Taken,
            io::ErrorKind::PermissionDenied => Self::Denied,
            io::ErrorKind::ResourceBusy => Self::Taken,
            io::ErrorKind::TimedOut => Self::Silent,
            _ => Self::Gone,
        }
    }

    /// For the terminal and the window (`nano.board...` in its catalogue).
    pub(crate) fn say(self, port: &Path) -> String {
        let port = port.display();
        match self {
            Self::Denied => format!("This user may not use {port}. Add yourself to the group that owns it (dialout or uucp), then log in again."),
            Self::Taken => format!("Another program is using {port}. Close it, then try again."),
            Self::Silent => "The board does not answer. Write its firmware first.".into(),
            Self::Gone => "The board was unplugged.".into(),
        }
    }
}

/// The open cable.
pub(crate) struct Cable {
    /// The port's path, to open it again after the board restarts (its USB
    /// device comes back, under another name when the path is not by-id).
    path: PathBuf,
    port: Arc<SerialPort>,
    /// Lines are written whole, from any thread.
    write: Arc<Mutex<()>>,
    read: Vec<u8>,
    /// When to stop waiting for anything.
    stop: Option<Stop>,
}

impl Cable {
    /// Opens the board's port without restarting the board.
    ///
    /// # Errors
    /// When the port cannot be opened.
    pub(crate) fn open(path: &Path) -> io::Result<Self> {
        Self::on(path, crate::rom::open(path)?)
    }

    /// [`Cable::open`], without waiting for a port that cannot be opened yet.
    fn open_now(path: &Path) -> io::Result<Self> {
        Self::on(path, crate::rom::open_now(path)?)
    }

    fn on(path: &Path, port: SerialPort) -> io::Result<Self> {
        // RTS first: DTR low with RTS high is the bridge's reset.
        port.set_rts(false)?;
        port.set_dtr(false)?;
        Ok(Self { path: path.to_path_buf(), port: Arc::new(port), write: Arc::new(Mutex::new(())), read: Vec::new(), stop: None })
    }

    /// The board at `path`, answering: its cable, firmware build and identity.
    /// A board can come back on the bus while this waits, so a port that fails
    /// is opened again. One that says nothing is started again once when
    /// `restart_once` says so, and asked anew: a node that hangs answers after that,
    /// and a board without 333 firmware never does.
    ///
    /// # Errors
    /// Why it could not be reached.
    pub(crate) fn find(path: &Path, wait: Duration, restart_once: bool, stop: &dyn Fn() -> Stop) -> Result<(Self, String, Option<String>), Trouble> {
        let (mut until, mut restart) = (Instant::now() + wait, restart_once);
        loop {
            if stop()() {
                return Err(Trouble::Gone);
            }
            let left = until.saturating_duration_since(Instant::now());
            let asked = Self::open_now(path).and_then(|mut c| {
                c.stop = Some(stop());
                c.hello_within(left).map(|h| (c, h))
            });
            let last = match asked {
                Ok((c, (build, id))) => return Ok((c, build, id)),
                // A chip with no firmware that starts, a new one among them,
                // starts over and over and takes its USB device along: as long
                // as it comes back, it is a silent board, not one taken out.
                Err(e) => match Trouble::of(&e) {
                    Trouble::Gone if Instant::now() >= until && n333_modkit::ports::found().is_some() => Trouble::Silent,
                    t => t,
                },
            };
            if matches!(last, Trouble::Denied) {
                return Err(last);
            }
            if Instant::now() >= until {
                if last != Trouble::Silent || !std::mem::take(&mut restart) || Self::open_now(path).and_then(|c| c.restart()).is_err() {
                    return Err(last);
                }
                until = Instant::now() + wait;
            } else {
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }

    /// The board at `path` and its build, if its firmware answers at once, as it runs.
    pub(crate) fn quick(path: &Path) -> Option<(Self, String)> {
        let mut cable = Self::open_now(path).ok()?;
        cable.hello_within(Duration::from_secs(4)).ok().map(|(build, _)| (cable, build))
    }

    /// Starts the chip again by the USB lines: RTS high with DTR low resets it
    /// into its firmware.
    fn restart(&self) -> io::Result<()> {
        self.port.set_dtr(false)?;
        self.port.set_rts(true)?;
        std::thread::sleep(Duration::from_millis(100));
        self.port.set_rts(false)
    }

    /// A handle that writes lines, for other threads.
    #[must_use]
    pub(crate) fn writer(&self) -> Writer {
        Writer { port: self.port.clone(), lock: self.write.clone() }
    }

    /// Sends one line.
    ///
    /// # Errors
    /// When the port fails.
    pub(crate) fn send(&self, line: &Line) -> io::Result<()> {
        self.writer().send(line)
    }

    /// The next line from the board, or `None` if none came by `until`.
    ///
    /// # Errors
    /// When the port fails.
    pub(crate) fn line(&mut self, until: Instant) -> io::Result<Option<String>> {
        let mut buf = [0u8; 4096];
        loop {
            if let Some(end) = self.read.iter().position(|b| *b == b'\n') {
                let raw: Vec<u8> = self.read.drain(..=end).collect();
                let text = String::from_utf8_lossy(&raw).trim_end().to_string();
                if text.is_empty() {
                    continue;
                }
                return Ok(Some(text));
            }
            if self.stop.as_ref().is_some_and(|stop| stop()) {
                return Err(io::Error::new(io::ErrorKind::ConnectionAborted, "a command wants the board"));
            }
            if Instant::now() >= until {
                return Ok(None);
            }
            match self.port.read(&mut buf) {
                // The end of a serial port is the device leaving the bus. Taken
                // as "nothing came", an unplugged board stayed on the screen.
                Ok(0) => return Err(io::Error::new(io::ErrorKind::NotConnected, "The board was unplugged.")),
                Ok(n) => self.read.extend_from_slice(buf.get(..n).unwrap_or_default()),
                // A busy port can say "try again" (EAGAIN) too.
                Err(e) if matches!(e.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted) => {}
                Err(e) => return Err(e),
            }
        }
    }

    /// Waits for a line `pick` takes.
    fn wait<T>(&mut self, mut pick: impl FnMut(&Line) -> Option<T>) -> io::Result<T> {
        let until = Instant::now() + ANSWER;
        while let Some(text) = self.line(until)? {
            // Other lines are the board's own log (its boot text): `bridge` shows it.
            if let Some(t) = parse(&text).as_ref().and_then(&mut pick) {
                return Ok(t);
            }
        }
        Err(io::Error::new(io::ErrorKind::TimedOut, "The board stopped answering. Unplug it and plug it in again."))
    }

    /// The board's Hello, waiting at most `wait`.
    ///
    /// # Errors
    /// When the board does not answer in time.
    pub(crate) fn hello_within(&mut self, wait: Duration) -> io::Result<(String, Option<String>)> {
        self.hello(wait).inspect_err(|_| self.drop_unread())
    }

    /// Drops what the board has not read. Without this, closing the port of a
    /// board that reads nothing (no firmware, or one that hangs) waited thirty
    /// seconds for it, and as long a command waited for the module to let go.
    pub(crate) fn drop_unread(&self) {
        let _ = self.port.discard_output_buffer();
    }

    fn hello(&mut self, wait: Duration) -> io::Result<(String, Option<String>)> {
        // Ends a line the one before was cut off in ([`Self::drop_unread`]).
        self.port.write_all(b"\n")?;
        // A board that is still starting misses what is sent: ask again.
        let until = Instant::now() + wait;
        while Instant::now() < until {
            self.send(&Line::Do("hello".into()))?;
            let asked = (Instant::now() + Duration::from_secs(2)).min(until);
            while let Some(text) = self.line(asked)? {
                if let Some(Line::Hello { build, identity }) = parse(&text) {
                    return Ok((build, identity));
                }
            }
        }
        Err(io::Error::new(io::ErrorKind::TimedOut, "the board did not answer"))
    }

    /// Empties the board (settings and journal) and waits until it is back.
    ///
    /// # Errors
    /// When the board fails to or does not answer.
    pub(crate) fn forget(&mut self) -> io::Result<()> {
        self.send(&Line::Do("forget".into()))?;
        let said = self.wait(|l| match l {
            Line::Reply { key, value } if key == "forgot" => Some(value.clone()),
            _ => None,
        })?;
        if said != "all" {
            return Err(io::Error::other("the board could not empty its flash"));
        }
        // The board restarts and its USB device leaves the bus and comes back:
        // the old handle reads nothing more.
        std::thread::sleep(Duration::from_millis(1500));
        // It can leave the bus once more while it starts: opened again until it says Hello.
        let (path, stop) = (self.path.clone(), self.stop.take());
        let (cable, ..) = Self::find(&path, PATIENT, true, &|| Box::new(|| false)).map_err(|t| io::Error::other(t.say(&path)))?;
        *self = cable;
        self.stop = stop;
        Ok(())
    }

    /// Asks the board `what`; returns the answer's lines.
    ///
    /// # Errors
    /// When the board does not answer.
    pub(crate) fn ask(&mut self, what: &str) -> io::Result<Vec<(String, String)>> {
        self.send(&Line::Do(what.into()))?;
        let mut out = Vec::new();
        self.wait(|l| match l {
            Line::Reply { key, .. } if key == "end" => Some(()),
            Line::Reply { key, value } => {
                out.push((key.clone(), value.clone()));
                None
            }
            _ => None,
        })?;
        Ok(out)
    }

    /// Puts item `name` into the board; returns what the board said it kept.
    /// Refused, it is put in once more: the answer can be to an item an earlier
    /// command left half sent.
    ///
    /// # Errors
    /// When the board refuses it or does not answer.
    pub(crate) fn put(&mut self, name: &str, bytes: &[u8]) -> io::Result<String> {
        match self.put_once(name, bytes)? {
            Ok(kept) => Ok(kept),
            Err(_) => self.put_once(name, bytes)?.map_err(|said| io::Error::other(format!("The board did not take it ({said}). Try again."))),
        }
    }

    /// Puts `name` in: what the board said it kept, or refused.
    fn put_once(&mut self, name: &str, bytes: &[u8]) -> io::Result<Result<String, String>> {
        if name.len() > n333_zero::cable::MAX_NAME {
            return Err(io::Error::other(format!("the name {name} is too long for the cable")));
        }
        for (k, part) in bytes.chunks(CHUNK).enumerate() {
            let at = u32::try_from(k * CHUNK).map_err(|_| io::Error::other("item too big"))?;
            self.send(&Line::Part { name: name.into(), at, bytes: part.to_vec() })?;
        }
        // An empty item (one taken out) still names itself to the board.
        if bytes.is_empty() {
            self.send(&Line::Part { name: name.into(), at: 0, bytes: Vec::new() })?;
        }
        let len = u32::try_from(bytes.len()).map_err(|_| io::Error::other("item too big"))?;
        self.send(&Line::Whole { name: name.into(), len, digest: Sha256::digest(bytes).into() })?;
        let said = self.wait(|l| match l {
            Line::Reply { key, value } if key == "kept" || key == "refused" => Some((key.clone(), value.clone())),
            _ => None,
        })?;
        let (key, value) = said;
        Ok(if key == "kept" { Ok(value) } else { Err(value) })
    }
}

/// A line of the board, also when it follows the end of a log line that had no
/// line break (the boot loader's last line before the firmware's Hello).
pub(crate) fn parse(text: &str) -> Option<Line> {
    Line::parse(text).or_else(|| text.rfind('#').and_then(|i| text.get(i..)).and_then(Line::parse))
}

/// Writes whole lines to the cable from any thread.
#[derive(Clone)]
pub(crate) struct Writer {
    port: Arc<SerialPort>,
    lock: Arc<Mutex<()>>,
}

impl Writer {
    /// Sends one line.
    ///
    /// # Errors
    /// When the port fails.
    pub(crate) fn send(&self, line: &Line) -> io::Result<()> {
        let mut text = line.text().into_bytes();
        text.push(b'\n');
        let _held = self.lock.lock().map_err(|_| io::Error::other("cable lock"))?;
        self.port.write_all(&text)
    }
}

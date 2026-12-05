//! The computer's end of the USB cable: n333-zero's lines over the serial port.

use n333_zero::cable::{CHUNK, Line};
use serial2::SerialPort;
use sha2::{Digest as _, Sha256};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long the board has to answer one request.
const ANSWER: Duration = Duration::from_secs(15);
/// How long a board has to say Hello: a node busy checking a full watch of
/// records can hold its loop for seconds at a time (a lab run's setup missed the
/// 15 s once, on a board watching 280 identities).
const HELLO: Duration = Duration::from_secs(60);

/// The open cable.
pub(crate) struct Cable {
    /// The port's path, to open it again after the board restarts (its USB
    /// device comes back, under another name when the path is not by-id).
    path: PathBuf,
    port: Arc<SerialPort>,
    /// Lines are written whole, from any thread.
    write: Arc<Mutex<()>>,
    read: Vec<u8>,
}

impl Cable {
    /// Opens the board's port without restarting the board.
    ///
    /// # Errors
    /// When the port cannot be opened.
    pub(crate) fn open(path: &Path) -> io::Result<Self> {
        let port = crate::rom::open(path)?;
        // RTS first: DTR low with RTS high is the bridge's reset.
        port.set_rts(false)?;
        port.set_dtr(false)?;
        Ok(Self { path: path.to_path_buf(), port: Arc::new(port), write: Arc::new(Mutex::new(())), read: Vec::new() })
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
            if Instant::now() >= until {
                return Ok(None);
            }
            match self.port.read(&mut buf) {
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
        Err(io::Error::new(io::ErrorKind::TimedOut, "the board did not answer"))
    }

    /// The board's Hello: its firmware build and identity.
    ///
    /// # Errors
    /// When the board does not answer.
    pub(crate) fn hello(&mut self) -> io::Result<(String, Option<String>)> {
        self.hello_within(HELLO)
    }

    /// The board's Hello, waiting at most `wait`.
    ///
    /// # Errors
    /// When the board does not answer in time.
    pub(crate) fn hello_within(&mut self, wait: Duration) -> io::Result<(String, Option<String>)> {
        // A board that is still starting misses what is sent: ask again.
        let until = Instant::now() + wait;
        while Instant::now() < until {
            self.send(&Line::Do("hello".into()))?;
            let asked = Instant::now() + Duration::from_secs(2);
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
        *self = Self::open(&self.path)?;
        self.hello().map(drop)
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
    ///
    /// # Errors
    /// When the board refuses it or does not answer.
    pub(crate) fn put(&mut self, name: &str, bytes: &[u8]) -> io::Result<String> {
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
        match said {
            (k, v) if k == "kept" => Ok(v),
            (_, v) => Err(io::Error::other(format!("the board refused {v}"))),
        }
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

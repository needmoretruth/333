//! Writing an image into the board's flash through the chip's ROM loader.
//!
//! The ESP32-S3 answers a small serial protocol from its mask ROM whenever it
//! starts in download mode (Espressif's "serial protocol", the one `esptool`
//! and `espflash` speak). The board's USB port is the chip's own USB-serial
//! bridge, which can put the chip into download mode by its DTR and RTS lines,
//! so no button is pressed. We speak the protocol ourselves: the `espflash`
//! crate would bring `serialport`, whose licence (MPL-2.0) is not one this
//! repository takes, and the part needed here is a few commands: sync, attach
//! the flash, write it in 1 KB blocks, check its MD5, restart.

use md5::{Digest as _, Md5};
use serial2::SerialPort;
use std::io;
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

const SYNC: u8 = 0x08;
const FLASH_BEGIN: u8 = 0x02;
const FLASH_DATA: u8 = 0x03;
const WRITE_REG: u8 = 0x09;
const SPI_SET_PARAMS: u8 = 0x0b;
const SPI_ATTACH: u8 = 0x0d;
const SPI_FLASH_MD5: u8 = 0x13;

/// Bytes per FLASH_DATA block the ROM takes.
const BLOCK: usize = 0x400;
/// Bytes erased and written at a time: the ROM says nothing while it erases,
/// so an image erased at once stood still for many seconds, and a part the
/// flash already holds is left as it is.
const PART: usize = 64 * 1024;
/// The board's flash (16 MB).
const FLASH_SIZE: u32 = 16 * 1024 * 1024;

/// The ESP32-S3's RTC watchdog registers: over the chip's own USB the ROM
/// leaves the watchdog running, so it is turned off before a write.
const WDT_PROTECT: u32 = 0x6000_80b0;
const WDT_CONFIG0: u32 = 0x6000_8098;
const WDT_KEY: u32 = 0x50d8_3aa1;

fn other(what: &str) -> io::Error {
    io::Error::other(what.to_string())
}

/// SLIP framing: `0xc0`, the bytes with `0xc0` and `0xdb` escaped, `0xc0`.
fn slip(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() + 8);
    out.push(0xc0);
    for &b in bytes {
        match b {
            0xc0 => out.extend_from_slice(&[0xdb, 0xdc]),
            0xdb => out.extend_from_slice(&[0xdb, 0xdd]),
            _ => out.push(b),
        }
    }
    out.push(0xc0);
    out
}

/// A connection to the ROM loader.
pub(crate) struct Rom {
    port: SerialPort,
    /// Bytes read and not yet framed.
    pending: Vec<u8>,
}

/// Opens `path`, retrying while the chip's USB comes back after a reset.
pub(crate) fn open(path: &Path) -> io::Result<SerialPort> {
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        match open_now(path) {
            Ok(p) => return Ok(p),
            Err(e) if Instant::now() > until || e.kind() == io::ErrorKind::PermissionDenied && cfg!(unix) => return Err(e),
            Err(_) => sleep(Duration::from_millis(100)),
        }
    }
}

/// Opens `path`, once.
pub(crate) fn open_now(path: &Path) -> io::Result<SerialPort> {
    let mut p = SerialPort::open(path, 115_200)?;
    p.set_read_timeout(Duration::from_millis(100))?;
    // A chip that stopped reading must not hang the computer.
    p.set_write_timeout(Duration::from_secs(3))?;
    Ok(p)
}

impl Rom {
    /// Restarts the chip in download mode through its USB-serial bridge's DTR
    /// and RTS lines (esptool's `USBJTAGSerialReset`), and syncs.
    ///
    /// # Errors
    /// When the port cannot be opened or the ROM does not answer.
    pub(crate) fn enter(path: &Path) -> io::Result<Self> {
        let port = open(path)?;
        let pause = || sleep(Duration::from_millis(100));
        port.set_rts(false)?;
        port.set_dtr(false)?;
        pause();
        port.set_dtr(true)?;
        port.set_rts(false)?;
        pause();
        // Into reset through (1, 1) rather than (0, 0).
        port.set_rts(true)?;
        port.set_dtr(false)?;
        port.set_rts(true)?;
        pause();
        port.set_dtr(false)?;
        port.set_rts(false)?;
        // The chip's USB stays on the bus through the reset: the same port speaks
        // to the ROM loader once it is up.
        sleep(Duration::from_millis(300));
        let mut rom = Self { port, pending: Vec::new() };
        rom.sync()?;
        Ok(rom)
    }

    fn sync(&mut self) -> io::Result<()> {
        let mut data = vec![0x07, 0x07, 0x12, 0x20];
        data.extend_from_slice(&[0x55; 32]);
        for _ in 0..20 {
            if self.command(SYNC, &data, 0, Duration::from_millis(200)).is_ok() {
                // The ROM answers a sync several times; drop the rest.
                sleep(Duration::from_millis(50));
                let _ = self.port.discard_input_buffer();
                self.pending.clear();
                return Ok(());
            }
        }
        // Or the port waits thirty seconds for the chip to read it before it closes.
        let _ = self.port.discard_output_buffer();
        Err(other("the board's ROM loader did not answer"))
    }

    /// Sends a command and waits for its answer; returns the answer's value
    /// word and data.
    fn command(&mut self, op: u8, data: &[u8], check: u32, wait: Duration) -> io::Result<(u32, Vec<u8>)> {
        let len = u16::try_from(data.len()).map_err(|_| other("command too long"))?;
        let mut packet = vec![0x00, op];
        packet.extend_from_slice(&len.to_le_bytes());
        packet.extend_from_slice(&check.to_le_bytes());
        packet.extend_from_slice(data);
        if std::env::var_os("N333_ESP32_DEBUG").is_some() {
            n333_modkit::errln!("rom: command {op:#x}, {} bytes", data.len());
        }
        self.port.write_all(&slip(&packet))?;
        let until = Instant::now() + wait;
        while Instant::now() < until {
            let Some(frame) = self.frame(until)? else { continue };
            let (Some(&1), Some(&got)) = (frame.first(), frame.get(1)) else { continue };
            if got != op {
                continue;
            }
            let value = frame.get(4..8).and_then(|v| v.try_into().ok()).map_or(0, u32::from_le_bytes);
            let body = frame.get(8..).unwrap_or_default().to_vec();
            // The ROM ends its data with status bytes: zero is success.
            let status = body.len().checked_sub(4).or_else(|| body.len().checked_sub(2)).and_then(|s| body.get(s..)).unwrap_or_default();
            if status.first().is_some_and(|s| *s != 0) {
                return Err(other(&format!("the ROM refused command {op:#x}: {status:02x?}")));
            }
            return Ok((value, body));
        }
        Err(io::Error::new(io::ErrorKind::TimedOut, format!("no answer to command {op:#x}")))
    }

    /// The next whole SLIP frame, or `None` if none came before `until`.
    fn frame(&mut self, until: Instant) -> io::Result<Option<Vec<u8>>> {
        let mut buf = [0u8; 512];
        loop {
            if let Some(end) = self.pending.iter().skip(1).position(|b| *b == 0xc0).map(|p| p + 1) {
                let raw: Vec<u8> = self.pending.drain(..=end).collect();
                let mut out = Vec::with_capacity(raw.len());
                let mut it = raw.iter().copied().filter(|b| *b != 0xc0);
                while let Some(b) = it.next() {
                    out.push(match (b, b == 0xdb) {
                        (_, true) => it.next().map_or(0xdb, |e| if e == 0xdc { 0xc0 } else { 0xdb }),
                        (b, false) => b,
                    });
                }
                if out.is_empty() {
                    continue;
                }
                return Ok(Some(out));
            }
            if Instant::now() >= until {
                return Ok(None);
            }
            match self.port.read(&mut buf) {
                Ok(0) => return Err(io::Error::new(io::ErrorKind::NotConnected, "The board was unplugged.")),
                Ok(n) => self.pending.extend_from_slice(buf.get(..n).unwrap_or_default()),
                Err(e) if e.kind() == io::ErrorKind::TimedOut => {}
                Err(e) => return Err(e),
            }
            // A frame starts at 0xc0: drop noise before it (the boot text).
            if let Some(start) = self.pending.iter().position(|b| *b == 0xc0) {
                self.pending.drain(..start);
            } else {
                self.pending.clear();
            }
        }
    }

    fn words(words: &[u32]) -> Vec<u8> {
        words.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    /// Writes `image` at `offset`, checks it by MD5, and restarts the chip.
    /// What the flash holds already is not written again, so a write that broke
    /// off goes on where it stopped. `progress` is told the bytes done so far.
    ///
    /// # Errors
    /// When the ROM refuses or the flash reads back otherwise.
    pub(crate) fn write(mut self, offset: u32, image: &[u8], mut progress: impl FnMut(usize)) -> io::Result<()> {
        let second = Duration::from_secs(1);
        self.command(SPI_ATTACH, &Self::words(&[0, 0]), 0, 3 * second)?;
        // Over the chip's own USB the ROM leaves its RTC watchdog running, and it
        // restarts the chip a few seconds into the write (espflash does the same).
        self.set_reg(WDT_PROTECT, WDT_KEY)?;
        self.set_reg(WDT_CONFIG0, 0)?;
        self.set_reg(WDT_PROTECT, 0)?;
        self.command(SPI_SET_PARAMS, &Self::words(&[0, FLASH_SIZE, 64 * 1024, 4096, 256, 0xffff]), 0, 3 * second)?;
        for (k, part) in image.chunks(PART).enumerate() {
            let at = u32::try_from(k * PART).ok().and_then(|a| offset.checked_add(a)).ok_or_else(|| other("image too big"))?;
            if !self.holds(at, part)? {
                self.put(at, part)?;
                if !self.holds(at, part)? {
                    return Err(other(&format!("the flash reads back otherwise at {at:#x}")));
                }
            }
            progress((k * PART + part.len()).min(image.len()));
        }
        self.restart()
    }

    /// Whether the flash at `at` holds `part`, by the ROM's own MD5 of it.
    fn holds(&mut self, at: u32, part: &[u8]) -> io::Result<bool> {
        let size = u32::try_from(part.len()).map_err(|_| other("image too big"))?;
        let (_, got) = self.command(SPI_FLASH_MD5, &Self::words(&[at, size, 0, 0]), 0, Duration::from_secs(10))?;
        let want: String = Md5::digest(part).iter().map(|b| format!("{b:02x}")).collect();
        Ok(got.get(..32).is_some_and(|g| g.eq_ignore_ascii_case(want.as_bytes())))
    }

    /// Erases the flash at `at` and writes `part` there.
    fn put(&mut self, at: u32, part: &[u8]) -> io::Result<()> {
        let word = |n: usize| u32::try_from(n).map_err(|_| other("image too big"));
        let (erase, count) = (word(part.len().next_multiple_of(4096))?, word(part.len().div_ceil(BLOCK))?);
        self.command(FLASH_BEGIN, &Self::words(&[erase, count, BLOCK as u32, at, 0]), 0, Duration::from_secs(20))?;
        for (seq, chunk) in (0u32..).zip(part.chunks(BLOCK)) {
            let mut data = chunk.to_vec();
            data.resize(BLOCK, 0xff);
            let check = data.iter().fold(0xefu8, |a, b| a ^ b);
            let mut body = Self::words(&[BLOCK as u32, seq, 0, 0]);
            body.extend_from_slice(&data);
            self.command(FLASH_DATA, &body, u32::from(check), Duration::from_secs(10))?;
        }
        Ok(())
    }

    /// Restarts the chip into the new firmware by the USB lines, as espflash
    /// does on this chip: RTS high with DTR low resets it, and with DTR low it
    /// starts the firmware rather than the loader. (The RTC watchdog esptool
    /// uses did not fire after a ROM write here.)
    fn restart(self) -> io::Result<()> {
        sleep(Duration::from_millis(100));
        self.port.set_dtr(false)?;
        sleep(Duration::from_millis(100));
        self.port.set_rts(true)?;
        self.port.set_dtr(false)?;
        self.port.set_rts(true)?;
        sleep(Duration::from_millis(100));
        self.port.set_rts(false)
    }

    /// Writes a register of the chip.
    fn set_reg(&mut self, addr: u32, value: u32) -> io::Result<()> {
        self.command(WRITE_REG, &Self::words(&[addr, value, u32::MAX, 0]), 0, Duration::from_secs(1)).map(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slip_escapes_its_two_bytes() {
        assert_eq!(slip(&[1, 0xc0, 2, 0xdb]), vec![0xc0, 1, 0xdb, 0xdc, 2, 0xdb, 0xdd, 0xc0]);
    }
}

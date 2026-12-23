//! Which serial port a plugged-in ESP32 board is on: for its module, and for a
//! window that says a board is there while the module is off.

use std::path::PathBuf;

/// The port of a board that is plugged in. On Linux its name by USB identity,
/// which stays the same when the board comes back from a restart as another
/// `ttyACM` number; on macOS the chip's own USB port, `cu.usbmodem...`; on
/// Windows the `COM` port the registry lists for the chip's USB identity.
#[cfg(not(windows))]
#[must_use]
pub fn found() -> Option<PathBuf> {
    let first = |dir: &str, has: &str| std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| p.to_string_lossy().contains(has));
    first("/dev/serial/by-id", "Espressif").or_else(|| first("/dev", "cu.usbmodem"))
}

/// As above: Windows keeps the port name of every USB device it ever saw under
/// `Enum\USB\VID_303A...`, and the ports there are now under `SERIALCOMM`.
#[cfg(windows)]
#[must_use]
pub fn found() -> Option<PathBuf> {
    use windows_registry::LOCAL_MACHINE;
    let now: Vec<String> = LOCAL_MACHINE.open(r"HARDWARE\DEVICEMAP\SERIALCOMM").ok()?.values().ok()?.filter_map(|(_, v)| String::try_from(v).ok()).collect();
    let usb = LOCAL_MACHINE.open(r"SYSTEM\CurrentControlSet\Enum\USB").ok()?;
    for device in usb.keys().ok()?.filter(|d| d.to_ascii_uppercase().starts_with("VID_303A&")) {
        let Ok(device) = usb.open(&device) else { continue };
        let Ok(stays) = device.keys() else { continue };
        for stay in stays {
            let name = device.open(format!(r"{stay}\Device Parameters")).and_then(|k| k.get_string("PortName"));
            if let Ok(name) = name
                && now.contains(&name)
            {
                return Some(PathBuf::from(name));
            }
        }
    }
    None
}

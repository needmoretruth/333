//! Downloads through the machine's own `curl` or `wget`.
//!
//! `333-nano` carries no HTTPS of its own: TLS, certificates and proxies are the
//! machine's business, and the node stays small. Nothing downloaded is trusted for
//! coming over HTTPS; every byte is checked against a signed manifest afterwards
//! (`n333_modkit::manifest`). Through a Tor transport or the VPN lock's proxy,
//! only `curl` is used, with `socks5h` so that the proxy resolves the name and
//! the machine's resolver never sees it; `wget` cannot do that, so it is refused
//! there.

use std::net::SocketAddr;
use std::path::Path;
use std::process::{Command, Stdio};

/// How a download leaves the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Route {
    /// Straight out.
    Direct,
    /// Through a SOCKS5 proxy: the Tor transport's, or the node's VPN proxy
    /// under the VPN lock.
    Socks(SocketAddr),
}

/// The first of `names` found on `PATH`.
fn on_path(names: &[&'static str]) -> Option<&'static str> {
    let path = std::env::var_os("PATH")?;
    names.iter().copied().find(|n| std::env::split_paths(&path).any(|d| d.join(n).is_file()))
}

/// The command that downloads `url` into `to`, at most `max` bytes.
fn command(url: &str, to: &Path, max: u64, route: Route) -> Result<Command, String> {
    let tool = match route {
        Route::Direct => on_path(&["curl", "wget"]),
        Route::Socks(_) => on_path(&["curl"]),
    };
    let mut c = match (tool, route) {
        (Some("curl"), _) => {
            let mut c = Command::new("curl");
            c.args(["-fsSL", "--proto", "=https,http", "--max-filesize", &max.to_string(), "--retry", "2", "-o"]).arg(to);
            if let Route::Socks(p) = route {
                // A SOCKS user name of its own: downloads never share a circuit with the
                // node's peers (Tor isolates by user name). No host is let around the
                // proxy, whatever NO_PROXY says.
                c.arg("--proxy").arg(format!("socks5h://dl:x@{p}")).args(["--noproxy", ""]);
            }
            c
        }
        (Some(_), Route::Direct) => {
            let mut c = Command::new("wget");
            c.args(["-q", "-O"]).arg(to);
            c
        }
        (_, Route::Socks(_)) => return Err("downloads through Tor or the VPN need curl (wget cannot send the name to the proxy)".into()),
        (None, Route::Direct) => return Err("neither curl nor wget is installed".into()),
    };
    c.arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    Ok(c)
}

/// Downloads `url` into `to` (replacing it), at most `max` bytes.
///
/// # Errors
/// When no download program is there, it fails, or the file is larger than `max`.
pub(crate) fn download(url: &str, to: &Path, max: u64, route: Route) -> Result<(), String> {
    let _ = std::fs::remove_file(to);
    let out = command(url, to, max, route)?.output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("").trim().to_string();
        return Err(format!("{url}: {}", if why.is_empty() { out.status.to_string() } else { why }));
    }
    match std::fs::metadata(to) {
        Ok(m) if m.len() <= max => Ok(()),
        Ok(_) => Err(format!("{url}: larger than the {max} bytes expected")),
        Err(e) => Err(format!("{url}: {e}")),
    }
}

/// Reads `url` whole, at most `max` bytes, through a file in `dir`.
///
/// # Errors
/// As [`download`].
pub(crate) fn read(url: &str, dir: &Path, max: u64, route: Route) -> Result<Vec<u8>, String> {
    let tmp = dir.join("fetch.part");
    download(url, &tmp, max, route)?;
    let bytes = std::fs::read(&tmp).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&tmp);
    bytes
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn tor_downloads_name_the_host_to_tor_and_never_use_wget() {
        let p: SocketAddr = "127.0.0.1:9050".parse().unwrap();
        if on_path(&["curl"]).is_some() {
            let c = command("https://example.invalid/x", Path::new("/dev/null"), 9, Route::Socks(p)).unwrap();
            let args: Vec<String> = c.get_args().map(|a| a.to_string_lossy().to_string()).collect();
            assert!(args.contains(&"socks5h://dl:x@127.0.0.1:9050".to_string()), "{args:?}");
            assert!(args.contains(&"--max-filesize".to_string()));
        }
    }
}

//! The VPN lock holds only if every socket the node runtime opens toward
//! another machine, and every name it looks up, goes through
//! `n333_run_std::egress`, which binds it to the user's VPN or refuses it. A
//! socket made anywhere else in `run-std` would leave outside the VPN, so the
//! ways to make one are named here and refused outside that file (its tests,
//! which talk to their own loopback listeners, may use them).

use std::fs;
use std::io;
use std::path::Path;

/// The ways to open a socket or look up a name without `egress`.
const RAW: [&str; 8] =
    ["TcpStream::connect", "TcpSocket::new", "UdpSocket::bind", "TcpListener::bind", "lookup_host", "to_socket_addrs", "Socket::new", "connect_timeout"];

/// The files of `run-std` allowed to make sockets themselves.
const ALLOWED: [&str; 1] = ["egress.rs"];

/// What comes before the tests: `#[cfg(test)]` and what follows may use
/// sockets of their own on loopback.
fn before_tests(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.lines().enumerate().take_while(|(_, l)| l.trim() != "#[cfg(test)]")
}

/// Every raw socket outside `egress` in `run-std`'s sources.
pub(crate) fn check(root: &Path) -> io::Result<Vec<String>> {
    let dir = root.join("crates/run-std/src");
    let mut problems = Vec::new();
    let mut names: Vec<_> = fs::read_dir(&dir)?.filter_map(Result::ok).map(|e| e.path()).collect();
    names.sort();
    for path in names {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
        if !name.ends_with(".rs") || ALLOWED.contains(&name) || name.ends_with("_tests.rs") {
            continue;
        }
        let text = fs::read_to_string(&path)?;
        for (i, line) in before_tests(&text) {
            if let Some(raw) = RAW.iter().find(|r| line.contains(*r)) {
                problems.push(format!("{}:{}: {raw} outside egress: under the VPN lock this socket would leave outside the VPN", path.display(), i + 1));
            }
        }
    }
    Ok(problems)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_code_before_the_tests_counts() {
        let text = "let a = 1;\nTcpStream::connect(x)\n#[cfg(test)]\nTcpListener::bind(y)\n";
        let seen: Vec<_> = before_tests(text).filter(|(_, l)| RAW.iter().any(|r| l.contains(r))).map(|(i, _)| i).collect();
        assert_eq!(seen, vec![1]);
    }
}

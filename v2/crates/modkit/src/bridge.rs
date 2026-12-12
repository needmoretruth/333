//! Bridge lines and the pluggable transport programs that carry them, the same
//! for both Tor modules (`333-mod-tor` with the machine's tor, `333-mod-arti`
//! with arti inside): the user pastes a line from bridges.torproject.org with
//! `333-nano module set <tor|arti> bridge "LINE"`, and the transport runs as the
//! user's own program (`lyrebird` for obfs4, meek and webtunnel;
//! `snowflake-client` for snowflake). No transport is built into a module.

use std::net::SocketAddr;
use std::path::PathBuf;

/// The transports `lyrebird` carries (`meek` is read as its newer name
/// `meek_lite`).
pub const LYREBIRD: [&str; 3] = ["obfs4", "meek_lite", "webtunnel"];
/// The transport `snowflake-client` carries.
pub const SNOWFLAKE: &str = "snowflake";

/// A bridge line as the user gave it, with its transport (`None`: a plain bridge).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bridge {
    /// The transport name, as the transport program knows it.
    pub transport: Option<String>,
    /// The line without the leading `Bridge`: `TRANSPORT ADDR FINGERPRINT k=v ...`.
    pub line: String,
}

/// Reads a bridge line (`Bridge` may be left out of what the user pastes:
/// `obfs4 192.0.2.3:443 FP cert=... iat-mode=0`).
///
/// # Errors
/// An empty line, an unknown transport, a line with no address, or quotes and
/// backslashes (no transport takes them, and they would change a config file).
pub fn parse(raw: &str) -> Result<Bridge, String> {
    let words: Vec<&str> = raw.split_whitespace().collect();
    let words = match words.split_first() {
        Some((first, rest)) if first.eq_ignore_ascii_case("bridge") => rest.to_vec(),
        _ => words,
    };
    let Some((first, rest)) = words.split_first() else {
        return Err("an empty bridge line".into());
    };
    if words.iter().any(|w| w.contains('"') || w.contains('\\')) {
        return Err("a bridge line has no quotes or backslashes".into());
    }
    if first.starts_with('[') || first.parse::<SocketAddr>().is_ok() {
        return Ok(Bridge { transport: None, line: words.join(" ") });
    }
    let t = if *first == "meek" { "meek_lite" } else { first };
    if !LYREBIRD.contains(&t) && t != SNOWFLAKE {
        return Err(format!("unknown bridge type {first}: obfs4, meek, webtunnel and snowflake are known"));
    }
    if rest.is_empty() {
        return Err(format!("the {t} bridge line has no address"));
    }
    Ok(Bridge { transport: Some(t.to_string()), line: format!("{t} {}", rest.join(" ")) })
}

/// Whether any bridge uses one of `transports`.
#[must_use]
pub fn uses(bridges: &[Bridge], transports: &[&str]) -> bool {
    bridges.iter().any(|b| b.transport.as_deref().is_some_and(|x| transports.contains(&x)))
}

/// Whether `bridges` can go through the node's VPN proxy under the VPN lock
/// (`crate::VPN_PROXY`). lyrebird takes the proxy tor or arti hands it
/// (`TOR_PT_PROXY`); snowflake talks WebRTC over UDP, which the proxy does not
/// carry, so a snowflake bridge would reach outside the VPN or not at all.
///
/// # Errors
/// A snowflake bridge; the message says so.
pub fn through_vpn(bridges: &[Bridge]) -> Result<(), String> {
    if uses(bridges, &[SNOWFLAKE]) {
        return Err("snowflake bridges cannot go through the VPN lock; use obfs4, meek or webtunnel bridges, or turn the VPN lock off".into());
    }
    Ok(())
}

/// A program: the path the user set, else the first of `names` on `PATH`.
#[must_use]
pub fn program(set: Option<&str>, names: &[&str]) -> Option<PathBuf> {
    if let Some(p) = set {
        return Some(PathBuf::from(p)).filter(|p| p.is_file());
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| p.is_file())
}

/// The pluggable transport programs, found or not.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Programs {
    /// `lyrebird` (or the older `obfs4proxy`).
    pub lyrebird: Option<PathBuf>,
    /// `snowflake-client`.
    pub snowflake: Option<PathBuf>,
}

impl Programs {
    /// The programs from a module's settings `lyrebird PATH` and `snowflake PATH`,
    /// else from `PATH`.
    #[must_use]
    pub fn find(lyrebird: Option<&str>, snowflake: Option<&str>) -> Self {
        Self { lyrebird: program(lyrebird, &["lyrebird", "obfs4proxy"]), snowflake: program(snowflake, &["snowflake-client"]) }
    }

    /// The programs `bridges` need, each with the transports it carries.
    ///
    /// # Errors
    /// A needed program is missing; the message says how to give it to `module`.
    pub fn needed(&self, bridges: &[Bridge], module: &str) -> Result<Vec<(Vec<&'static str>, PathBuf)>, String> {
        let mut out = Vec::new();
        if uses(bridges, &LYREBIRD) {
            let p = self.lyrebird.clone().ok_or(format!("the bridges need lyrebird; install it, or: 333-nano module set {module} lyrebird PATH"))?;
            out.push((LYREBIRD.to_vec(), p));
        }
        if uses(bridges, &[SNOWFLAKE]) {
            let p = self
                .snowflake
                .clone()
                .ok_or(format!("the snowflake bridge needs snowflake-client; install it, or: 333-nano module set {module} snowflake PATH"))?;
            out.push((vec![SNOWFLAKE], p));
        }
        Ok(out)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn lines_read_as_pasted_and_bad_ones_are_said_plainly() {
        assert_eq!(parse("Bridge meek 192.0.2.18:80 FP url=x").unwrap().line, "meek_lite 192.0.2.18:80 FP url=x");
        assert_eq!(parse("webtunnel [2001:db8::1]:443 FP url=y").unwrap().transport.as_deref(), Some("webtunnel"));
        assert_eq!(parse("192.0.2.9:9001 FP").unwrap().transport, None);
        assert!(parse("scramble 1.2.3.4:5 FP").unwrap_err().contains("unknown bridge type"));
        assert!(parse("obfs4").is_err());
        assert!(parse("").is_err());
        assert!(parse("obfs4 1.2.3.4:5 FP cert=\"x\"").is_err());
    }

    #[test]
    fn only_the_programs_the_bridges_use_are_needed() {
        let b = [parse("snowflake 192.0.2.4:80 FP url=x").unwrap()];
        assert!(Programs::default().needed(&b, "arti").unwrap_err().contains("module set arti snowflake"));
        let p = Programs { lyrebird: None, snowflake: Some("/s".into()) };
        assert_eq!(p.needed(&b, "arti").unwrap(), vec![(vec!["snowflake"], PathBuf::from("/s"))]);
        assert!(p.needed(&[], "arti").unwrap().is_empty());
    }
}

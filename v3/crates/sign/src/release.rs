//! `n333-sign release TAG SEED DIR PLUGINS`: the one step of a release that needs the source
//! key, run on the machine that holds it.
//!
//! The release workflow (`.github/workflows/release.yml`) builds every program for
//! every system and attaches them to a draft release. This takes them, checks that
//! each one is a file that workflow built from that tag (GitHub's build provenance,
//! through `gh attestation verify`) and that none is missing or extra, signs the
//! manifest that lists them, checks it as a node would, attaches it with the
//! plugins 333 made (the folder PLUGINS, by `333-plugin release`), and starts the packages
//! workflow, which puts the signed modules and plugins into 333 Standard; the release
//! stays a draft until it is published by hand. The key never leaves this machine.

use n333_crypto::Seed;
use n333_modkit::key::SourceKey;
use n333_modkit::manifest::{SIG_NAME, SIG_NAME_2, TEXT_NAME, TEXT_NAME_2};
use std::path::Path;
use std::process::Command;

/// The repository whose releases are the official module source.
const REPO: &str = "needmoretruth/333";
/// The workflow that must have built every file.
const BUILDER: &str = "needmoretruth/333/.github/workflows/release.yml";
/// The workflow that packages 333 Standard once the manifest is signed.
const PACKAGES: &str = "packages.yml";

/// The list of the plugins 333 made, beside them.
const PLUGINS: &str = "333-plugins.txt";

/// The systems a release is built for, as manifests name them.
pub(crate) const TARGETS: [&str; 5] = ["x86_64-linux", "aarch64-linux", "x86_64-macos", "aarch64-macos", "x86_64-windows"];
/// The programs built for every system.
const EVERYWHERE: [&str; 9] =
    ["333-nano", "333-mod-meet", "333-mod-esp32", "333-mod-archive", "333-mod-arti", "333-mod-mail", "333-mod-offline", "333-mod-share", "333-mod-update"];
/// The programs built only where there is a Unix: `333-mod-tor` runs the system's
/// own tor and keeps its folders private with Unix permissions.
const UNIX_ONLY: [&str; 1] = ["333-mod-tor"];

/// Every file name a release of `version` carries in its module source.
pub(crate) fn expected(version: &str) -> Vec<String> {
    let mut out = Vec::new();
    for target in TARGETS {
        let unix = !target.ends_with("-windows");
        for program in EVERYWHERE.iter().chain(UNIX_ONLY.iter().filter(|_| unix)) {
            out.push(format!("{program}-{version}-{target}"));
        }
    }
    out.sort();
    out
}

/// What is wrong with the downloaded `names` for `version`: a missing file, one
/// nobody meant to ship, or a manifest that is already there.
pub(crate) fn wrong(names: &[String], version: &str) -> Vec<String> {
    let want = expected(version);
    let mut out: Vec<String> = want.iter().filter(|w| !names.contains(w)).map(|w| format!("missing: {w}")).collect();
    for n in names {
        if [TEXT_NAME, SIG_NAME, TEXT_NAME_2, SIG_NAME_2].contains(&n.as_str()) {
            out.push(format!("already signed: {n} is on the release"));
        } else if !want.contains(n) {
            out.push(format!("not a file of this release: {n}"));
        }
    }
    out
}

/// The files of the plugins 333 made in the folder `dir`: their list, each plugin it names
/// and their pictures. The packages carry them, so they are signed before those are made.
pub(crate) fn plugins(dir: &Path) -> Result<Vec<String>, String> {
    let list = dir.join(PLUGINS);
    let text = std::fs::read_to_string(&list).map_err(|e| format!("{}: {e}; packaging/release.sh makes it", list.display()))?;
    let named: Vec<String> = text.lines().filter_map(|l| l.split_once(' ')).map(|(id, _)| format!("{id}.333plugin")).collect();
    if named.is_empty() {
        return Err(format!("{} names no plugin", list.display()));
    }
    if let Some(gone) = named.iter().find(|n| !dir.join(n).is_file()) {
        return Err(format!("missing: {gone}"));
    }
    let mut out = vec![list.display().to_string()];
    for e in std::fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if named.contains(&name) || name.ends_with(".png") {
            out.push(e.path().display().to_string());
        }
    }
    out.sort();
    Ok(out)
}

/// Runs `gh` with `args`; its output on success.
fn gh(args: &[&str]) -> Result<String, String> {
    let out = Command::new("gh").args(args).output().map_err(|e| format!("gh: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!("gh {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()))
    }
}

/// The whole step; what it did, line by line.
pub(crate) fn release(tag: &str, seed: &str, dir: &str, plugins_dir: &str) -> Result<String, String> {
    let version = tag.strip_prefix('v').filter(|v| !v.is_empty()).ok_or("a tag looks like v0.11.0")?;
    let bytes = std::fs::read(seed).map_err(|e| format!("{seed}: {e}"))?;
    let seed_bytes: [u8; 32] = bytes.try_into().map_err(|_| format!("{seed}: a seed file is 32 bytes"))?;
    let key = SourceKey::of_seed(&Seed::from_bytes(seed_bytes));
    let official = n333_modkit::OFFICIAL_KEY.and_then(SourceKey::parse).ok_or("this build has no official key")?;
    if key != official {
        return Err(format!("{seed} is the seed of {}, not of the official key {}", key.short(), official.short()));
    }
    let plugins = plugins(Path::new(plugins_dir))?;
    let folder = Path::new(dir);
    if folder.exists() && std::fs::read_dir(folder).map_err(|e| format!("{dir}: {e}"))?.next().is_some() {
        return Err(format!("{dir} is not empty; give a new folder"));
    }
    let mut said = Vec::new();
    gh(&["release", "download", tag, "--repo", REPO, "--pattern", "333-*", "--dir", dir])?;
    let mut names: Vec<String> =
        std::fs::read_dir(folder).map_err(|e| format!("{dir}: {e}"))?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    let problems = wrong(&names, version);
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    said.push(format!("{} files downloaded, none missing", names.len()));
    let source_ref = format!("refs/tags/{tag}");
    for n in &names {
        let path = folder.join(n).display().to_string();
        gh(&["attestation", "verify", &path, "--repo", REPO, "--signer-workflow", BUILDER, "--source-ref", &source_ref])?;
    }
    said.push(format!("each was built by {BUILDER} from {tag}"));
    said.push(crate::manifest(seed, dir)?);
    said.push(crate::verify(dir, &official.text())?);
    // The key set this build carries checks the version 2 manifest; a build
    // without one still publishes it, for the builds that have one.
    if let Some(set) = n333_modkit::keyset::OFFICIAL_KEYS {
        said.push(crate::verify(dir, set)?);
    }
    let files: Vec<String> = [TEXT_NAME, SIG_NAME, TEXT_NAME_2, SIG_NAME_2].iter().map(|n| folder.join(n).display().to_string()).collect();
    let mut upload = vec!["release", "upload", tag];
    upload.extend(files.iter().chain(&plugins).map(String::as_str));
    upload.extend(["--repo", REPO]);
    gh(&upload)?;
    said.push(format!("{TEXT_NAME}, {SIG_NAME}, {TEXT_NAME_2} and {SIG_NAME_2} are on the release, with {} files of the plugins", plugins.len()));
    // The workflow is taken from main and the code from the tag it is given: a fix to the
    // workflow made after the tag then still applies to this release (v0.11.0's first run
    // could not see its own draft).
    gh(&["workflow", "run", PACKAGES, "--repo", REPO, "--ref", "main", "-f", &format!("tag={tag}")])?;
    said.push(format!("{PACKAGES} started on {tag}: it builds 333 Standard; the release stays a draft until gh release edit {tag} --draft=false --latest"));
    Ok(said.join("\n"))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn every_system_gets_the_node_and_its_modules() {
        let e = expected("0.11.0");
        assert_eq!(e.len(), 4 * 10 + 9);
        assert!(e.contains(&"333-nano-0.11.0-aarch64-linux".to_string()));
        assert!(e.contains(&"333-mod-tor-0.11.0-x86_64-macos".to_string()));
        assert!(!e.contains(&"333-mod-tor-0.11.0-x86_64-windows".to_string()));
    }

    #[test]
    fn the_plugins_go_with_the_modules_and_none_is_left_out() {
        let dir = std::env::temp_dir().join(format!("n333-sign-plugins-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(plugins(&dir).is_err(), "no list");
        std::fs::write(dir.join(PLUGINS), "anon {}\nlight {}\n").unwrap();
        std::fs::write(dir.join("anon.333plugin"), "a").unwrap();
        assert_eq!(plugins(&dir), Err("missing: light.333plugin".into()));
        for f in ["light.333plugin", "anon.ko.png", "notes"] {
            std::fs::write(dir.join(f), "x").unwrap();
        }
        let names: Vec<String> = plugins(&dir).unwrap().iter().map(|p| p.rsplit(['/', '\\']).next().unwrap().to_string()).collect();
        assert_eq!(names, [PLUGINS, "anon.333plugin", "anon.ko.png", "light.333plugin"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_an_extra_and_a_signed_file_are_each_named() {
        let mut names = expected("0.11.0");
        assert!(wrong(&names, "0.11.0").is_empty());
        names.retain(|n| n != "333-mod-arti-0.11.0-x86_64-windows");
        names.push("333-mod-arti-0.10.0-x86_64-windows".into());
        names.push(TEXT_NAME.into());
        let w = wrong(&names, "0.11.0");
        assert_eq!(w.len(), 3, "{w:?}");
        assert!(w.iter().any(|l| l == "missing: 333-mod-arti-0.11.0-x86_64-windows"));
        assert!(w.iter().any(|l| l.starts_with("not a file of this release: 333-mod-arti-0.10.0")));
        assert!(w.iter().any(|l| l.starts_with("already signed")));
    }
}

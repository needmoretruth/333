//! A name's signature on any file, made and checked (spec/offline.md 3).

use crate::files;
use crate::own::{Own, ask, network};
use crate::say::{Said, Trouble};
use n333_offline::Fault;
use n333_offline::signature::{self, Checked, Claim, Print, Printer};
use n333_run_std::beside::{self, Now};
use n333_run_std::{Home, OsPlatform, unix_now};
use n333_wire::Identity;
use std::io::Read as _;
use std::path::{Path, PathBuf};

/// What a signature's file ends in.
pub(crate) const END: &str = "333sig";

/// The print of the file at `path`, whatever its size.
fn print_of(path: &Path) -> Result<Print, Trouble> {
    let fault = |e: std::io::Error| Trouble::files(path, &e);
    let mut f = std::fs::File::open(path).map_err(fault)?;
    let (mut p, mut piece) = (Printer::default(), vec![0; 1 << 20]);
    loop {
        match f.read(&mut piece).map_err(fault)? {
            0 => return Ok(p.finish()),
            n => p.update(piece.get(..n).unwrap_or_default()),
        }
    }
}

/// Signs `file` as this home's name; the signature goes to `out`, or beside the file.
pub(crate) async fn sign(home: &Path, file: &Path, out: Option<&Path>) -> Result<Said, Trouble> {
    if !file.is_file() {
        return Err(Trouble::new("no-file", file.display()));
    }
    let own = Own::of(home).await?;
    if own.ended() {
        return Err(Trouble::new("ended", own.name().text()));
    }
    let local = own.local().ok_or_else(|| Trouble::new("elsewhere", own.name().text()))?;
    let called = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let claim = Claim { name: own.name(), print: print_of(file)?, called: called.clone(), made: unix_now() };
    let bytes =
        signature::make(local, &own.genesis, own.turn(), &claim, &mut OsPlatform::default()).ok_or_else(|| Trouble::new("elsewhere", own.name().text()))?;
    let out = files::place(Some(out.unwrap_or(&file.with_file_name(""))), &format!("{called}.{END}"));
    files::put(&out, &bytes)?;
    Ok(Said::one("signed", out.display()).with("name", own.name().text()).with("called", called))
}

/// What reading a file of a kind failed with, about `path`.
pub(crate) fn fault(f: Fault, path: &Path) -> Trouble {
    Trouble::new(
        match f {
            Fault::Other => "other",
            Fault::Newer => "newer",
            Fault::Broken => "broken",
            Fault::Forged => "forged",
        },
        path.display(),
    )
}

/// Checks the signature at `sig`, on `file` when there is one.
pub(crate) async fn check(home: &Path, sig: &Path, file: Option<&Path>) -> Result<Said, Trouble> {
    let c = signature::read(&files::read(sig, signature::MOST)?).map_err(|f| fault(f, sig))?;
    // Beside the signature lies, as a rule, what it signs.
    let beside = || safe(&c.claim.called).map(|n| sig.with_file_name(n)).filter(|p| p.is_file());
    let file = file.map(Path::to_path_buf).or_else(beside);
    let mut said = Said::one("kind", "signature").with("name", c.claim.name.text()).with("called", &c.claim.called).with("made", c.claim.made);
    match &file {
        None => said.push("file", "none"),
        Some(p) => {
            said.push("file", if print_of(p)? == c.claim.print { "same" } else { "changed" });
            said.push("path", p.display());
        }
    }
    known(home, &c, &mut said).await?;
    Ok(said)
}

/// `name` as the name of a file in one folder; `None` when it would lead out of it.
fn safe(name: &str) -> Option<PathBuf> {
    let p = PathBuf::from(name);
    (p.file_name() == Some(p.as_os_str()) && !name.contains(['/', '\\', ':'])).then_some(p)
}

/// What this computer knows of the name by now: `known` a word, `now` its key.
async fn known(home: &Path, c: &Checked, said: &mut Said) -> Result<(), Trouble> {
    let genesis = network(home)?.1;
    let Some(status) = ask(home, "status").await else {
        let other = genesis.is_some_and(|g| g != c.genesis);
        said.push(
            "known",
            if other {
                "other-network"
            } else if Home::new(home.to_path_buf()).offline() {
                "offline"
            } else {
                "off"
            },
        );
        return Ok(());
    };
    let genesis = status.lines().find_map(|l| l.strip_prefix("genesis ")).and_then(Identity::parse).or(genesis);
    if genesis.is_some_and(|g| g != c.genesis) {
        said.push("known", "other-network");
        return Ok(());
    }
    let now = beside::moved(home, &c.claim.name).await;
    let id = now.unwrap_or(c.claim.name);
    let line = status.lines().find(|l| l.strip_prefix("identity ").is_some_and(|r| r.starts_with(&id.text())));
    // The node's own word, as in its count of believers.
    let stands = line.map(|l| l.split(' ').any(|w| w == "standing=1"));
    said.push(
        "known",
        match stands {
            Some(true) => "believer",
            Some(false) => "seen",
            None => "unknown",
        },
    );
    if let Some(n) = now {
        said.push("moved", n.text());
        return Ok(());
    }
    match beside::key_now(home, &c.claim.name).await {
        Now::Retired => said.push("key", "ended"),
        Now::Key(scheme, key) => said.push("key", if (scheme, key) == c.key { "now" } else { "changed" }),
        Now::Unknown => {}
    }
    Ok(())
}

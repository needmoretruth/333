//! macOS: the app in the disk image takes the place of the one installed.
//!
//! The image is checked, written to a folder of this program's own and opened
//! there. The new app is copied beside the old one and has to say its version
//! before the two change places in one step, so at no moment, a power cut
//! included, is there no app. Where the folder the app lies in belongs to an
//! administrator, the window starts this through macOS's own password window.

use crate::{Trouble, VERSION, at, keys, says};
use n333_modkit::app::MAC_FOLDER;
use n333_modkit::manifest::newer;
use n333_modkit::update::{Kind, Refused, Release};
use rustix::fs::{CWD, RenameFlags, renameat_with};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Runs the command `args`; `None` when it is none.
pub(crate) fn run(args: &[&str]) -> Option<Result<String, Trouble>> {
    match args {
        ["put", new, "--app", app] => Some(put(Path::new(new), Path::new(app), true)),
        ["back", old, "--app", app] => Some(put(Path::new(old), Path::new(app), false)),
        _ => None,
    }
}

/// A program of the system, with nothing of who asked for this in its way.
fn system(program: &str, args: &[&Path]) -> Result<(), Trouble> {
    let mut c = Command::new(program);
    c.args(args).env_clear().env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin").current_dir("/").stdin(Stdio::null());
    let out = c.output().map_err(|e| Trouble::Manager(format!("{program}: {e}")))?;
    if out.status.success() { Ok(()) } else { Err(Trouble::Manager(format!("{program}: {}", String::from_utf8_lossy(&out.stderr).trim()))) }
}

/// A folder nobody else can look into, taken away when this ends.
struct Work(PathBuf);

impl Work {
    fn new() -> Result<Self, Trouble> {
        // Root's own temporary folder when root runs this, the user's otherwise.
        let dir = std::env::temp_dir().join(format!("333-install-{}-{}", std::process::id(), std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.subsec_nanos())));
        std::fs::DirBuilder::new().mode(0o700).create(&dir).map_err(at(&dir))?;
        Ok(Self(dir))
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = system("/usr/bin/hdiutil", &[Path::new("detach"), Path::new("-force"), &self.0.join("image")]);
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Puts the app of the installer in `from` in the place of `app`. `forward`: only
/// a newer one; otherwise only an older one. Its version.
fn put(from: &Path, app: &Path, forward: bool) -> Result<String, Trouble> {
    let r = Release::read(from, Kind::Mac, &n333_modkit::target_here(), &keys()?)?;
    let version = r.list.version.clone();
    if forward {
        r.forward(VERSION, 0)?;
    } else if !newer(VERSION, &version) {
        return Err(Trouble::NoPrevious);
    }
    let old = std::fs::symlink_metadata(app).map_err(at(app))?;
    let beside = app.parent().filter(|_| old.is_dir() && app.join("Contents/MacOS").is_dir()).ok_or(Trouble::Refused(Refused::NoInstaller))?;
    let work = Work::new()?;
    let (image, mount) = (work.0.join("333.dmg"), work.0.join("image"));
    let bytes = r.installer(from)?;
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&image).map_err(at(&image))?;
    std::io::Write::write_all(&mut f, &bytes).map_err(at(&image))?;
    drop((f, bytes));
    let p = Path::new;
    system("/usr/bin/hdiutil", &[p("attach"), p("-readonly"), p("-nobrowse"), p("-noautoopen"), p("-mountpoint"), &mount, &image])?;
    let next = beside.join(format!(".333 Standard {version}.app"));
    let _ = std::fs::remove_dir_all(&next);
    let copied = system("/usr/bin/ditto", &[&mount.join(MAC_FOLDER), &next]).and_then(|()| {
        let programs = next.join("Contents/MacOS");
        if says(&programs.join("333-nano"), "version", &version) && says(&programs.join("333-standard"), "--version", &version) {
            // As the one it replaces: a user who could move it before can again. Only
            // now, so that what ran above was nobody else's to change.
            system("/usr/sbin/chown", &[p("-R"), p(&format!("{}:{}", old.uid(), old.gid())), &next])?;
            renameat_with(CWD, &next, CWD, app, RenameFlags::EXCHANGE).map_err(|e| at(app)(e.into()))
        } else {
            Err(Trouble::Unfit(version.clone()))
        }
    });
    // The old app after the change, the new one when it did not come to it.
    let _ = std::fs::remove_dir_all(&next);
    copied.map(|()| version)
}

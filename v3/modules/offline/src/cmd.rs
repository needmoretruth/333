//! `333-nano offline`: the module as a command. A person is told in sentences; with
//! `--lines`, a window is told one `key value` a line (spec/offline.md 8).

use crate::answer::{DAYS_MOST, Hand};
use crate::say::{Said, Trouble};
use crate::{answer, beside, files, pack, sign};
use n333_offline::ask::Wish;
use n333_wire::Identity;
use std::io::{IsTerminal as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage: 333-nano offline sign FILE [OUT]        sign any file as your name (default OUT: FILE.333sig)
       333-nano offline check SIGNATURE [FILE] who signed a file, and whether it is still the same
       333-nano offline open FILE             take in a file from the other computer: prayers, a request, an answer
       333-nano offline list                  the names this node prays for from a file, and until when
       333-nano offline drop NAME             stop praying for a name from its file here

On a computer without the internet (333-nano --offline enter makes a name there):
       333-nano offline prayers [DAYS] [OUT]  a file of prayers for another computer's node (default: a year)

Where the node runs, for what only the backup on the other computer can sign:
       333-nano offline ask bring [OUT]       keep the keys of this node's name on the other computer from now on
       333-nano offline ask prayers|key|move|end [--of NAME] [--threes N] [OUT]";

/// How the command is run.
struct Run<'a> {
    home: &'a Path,
    lines: bool,
    /// Does what a file asks for without asking first.
    yes: bool,
    days: Option<u32>,
    of: Option<Identity>,
    threes: u8,
}

pub(crate) async fn run(home: &Path, words: &[&str]) -> ExitCode {
    let mut r = Run { home, lines: false, yes: false, days: None, of: None, threes: 0 };
    let done = match r.options(words) {
        Some(rest) => r.command(&rest).await,
        None => Err(Trouble::new("usage", "")),
    };
    match done {
        Ok(said) if r.lines => n333_modkit::out!("{}", said.lines()),
        Ok(said) => n333_modkit::out!("{}", said.sentences()),
        Err(t) if t.is("usage") => {
            n333_modkit::errln!("{USAGE}");
            return ExitCode::FAILURE;
        }
        Err(t) if r.lines => {
            n333_modkit::outln!("{}", t.line());
            return ExitCode::FAILURE;
        }
        Err(t) => {
            n333_modkit::errln!("{}", t.sentence());
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

impl Run<'_> {
    /// Takes the options out of `words`; `None` when one is wrong.
    fn options<'w>(&mut self, words: &[&'w str]) -> Option<Vec<&'w str>> {
        let mut rest = Vec::new();
        let mut it = words.iter();
        while let Some(w) = it.next() {
            match *w {
                "--lines" => self.lines = true,
                "--yes" => self.yes = true,
                "--days" => self.days = Some(days(it.next()?)?),
                "--of" => self.of = Some(Identity::typed(it.next()?).ok()?),
                "--threes" => self.threes = it.next()?.parse().ok().filter(|n| (3..=64).contains(n))?,
                // A path may start with one: `-- FILE`.
                "--" => {
                    rest.extend(it.by_ref().copied());
                }
                w if w.starts_with("--") => return None,
                w => rest.push(w),
            }
        }
        Some(rest)
    }

    async fn command(&self, words: &[&str]) -> Result<Said, Trouble> {
        let home = self.home;
        let path = |p: &str| PathBuf::from(p);
        match words {
            ["sign", file] => sign::sign(home, &path(file), None).await,
            ["sign", file, out] => sign::sign(home, &path(file), Some(&path(out))).await,
            ["check", sig] => sign::check(home, &path(sig), None).await,
            ["check", sig, file] => self.pair(&path(sig), &path(file)).await,
            ["look", file] => self.look(&path(file)).await,
            ["look", one, other] => self.pair(&path(one), &path(other)).await,
            ["open", file] => self.open(&path(file), None).await,
            ["open", file, out] => self.open(&path(file), Some(&path(out))).await,
            ["list"] => beside::list(home).await,
            ["drop", name] => beside::leave(home, &Identity::typed(name).map_err(|_| Trouble::new("not-here", name))?).await,
            ["prayers"] => answer::prayers(home, self.days, None, &self.tell()),
            ["prayers", d] if days(d).is_some() => answer::prayers(home, days(d), None, &self.tell()),
            ["prayers", d, out] if days(d).is_some() => answer::prayers(home, days(d), Some(&path(out)), &self.tell()),
            ["prayers", out] => answer::prayers(home, self.days, Some(&path(out)), &self.tell()),
            ["ask", wish] => self.ask(wish, None).await,
            ["ask", wish, out] => self.ask(wish, Some(&path(out))).await,
            _ => Err(Trouble::new("usage", "")),
        }
    }

    /// Says how far the signing is: a line for a window, a counter for a person.
    fn tell(&self) -> impl Fn(u64, u64) + use<> {
        let lines = self.lines;
        move |done, all| {
            if lines {
                n333_modkit::out!("step {done} {all}\n");
            } else if std::io::stderr().is_terminal() {
                n333_modkit::err!("\rSigning {done} of {all}{}", if done == all { "\n" } else { "" });
                let _ = std::io::stderr().flush();
            }
        }
    }

    async fn ask(&self, wish: &str, out: Option<&Path>) -> Result<Said, Trouble> {
        let wish = match wish {
            "bring" => Wish::Bring,
            "prayers" => Wish::Prayers,
            "key" => Wish::Key,
            "move" => Wish::Move(self.threes),
            "end" => Wish::End,
            _ => return Err(Trouble::new("usage", "")),
        };
        beside::request(self.home, wish, self.of, out).await
    }

    /// Two files given together, in either order: a signature and what it signs.
    async fn pair(&self, one: &Path, other: &Path) -> Result<Said, Trouble> {
        match sign::check(self.home, one, Some(other)).await {
            Err(t) if t.is("other") => sign::check(self.home, other, Some(one)).await,
            done => done,
        }
    }

    /// What `file` is and what can be done with it; changes nothing.
    async fn look(&self, file: &Path) -> Result<Said, Trouble> {
        Ok(match of(file)? {
            Kind::Signature => sign::check(self.home, file, None).await?,
            Kind::Request => answer::look(self.home, &answer::read(file)?),
            Kind::Prayers(p) => beside::look(self.home, &p),
            Kind::Other => Said::one("kind", "file").with("path", file.display()),
        })
    }

    /// Does what `file` is for, once whoever runs this agreed.
    async fn open(&self, file: &Path, out: Option<&Path>) -> Result<Said, Trouble> {
        let said = self.look(file).await?;
        if let Some(t) = said.fault() {
            return Err(t);
        }
        match of(file)? {
            Kind::Signature | Kind::Other => Ok(said),
            Kind::Request => {
                self.agreed(&said)?;
                let hand = if self.lines { Hand::Line(line()) } else { Hand::Terminal };
                // Beside the request: it goes back the way it came.
                let out = out.or_else(|| file.parent().filter(|f| !f.as_os_str().is_empty()));
                answer::answer(self.home, &answer::read(file)?, self.days, out, &hand, &self.tell())
            }
            Kind::Prayers(p) => {
                self.agreed(&said)?;
                beside::take(self.home, &p).await
            }
        }
    }

    /// Whether to go on: a window asked already, a person is asked here.
    fn agreed(&self, said: &Said) -> Result<(), Trouble> {
        if self.yes || self.lines {
            return Ok(());
        }
        n333_modkit::err!("{}\nGo on? [y/N] ", said.sentences().trim_end());
        if matches!(line().trim(), "y" | "Y" | "yes") { Ok(()) } else { Err(Trouble::new("not-agreed", "")) }
    }
}

/// Days, written as a number.
fn days(word: &str) -> Option<u32> {
    word.parse().ok().filter(|d| (1..=DAYS_MOST).contains(d))
}

/// One line of standard input, without its end.
fn line() -> String {
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
    line.trim().to_string()
}

/// What a file is, by what is in it.
enum Kind {
    Signature,
    Request,
    Prayers(Box<pack::Pack>),
    Other,
}

fn of(path: &Path) -> Result<Kind, Trouble> {
    if path.is_dir() {
        return pack::Pack::read(path)?.map(|p| Kind::Prayers(Box::new(p))).ok_or_else(|| Trouble::new("folder", path.display()));
    }
    let head = files::head(path)?;
    Ok(if head.starts_with(n333_offline::signature::MAGIC) {
        Kind::Signature
    } else if head.starts_with(n333_offline::ask::MAGIC) {
        Kind::Request
    } else if head.starts_with(pack::MAGIC) {
        // Any zip is a file like others, and may be too large to read.
        pack::Pack::read(path).ok().flatten().map_or(Kind::Other, |p| Kind::Prayers(Box::new(p)))
    } else {
        Kind::Other
    })
}

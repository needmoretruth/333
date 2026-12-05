//! Real `333-nano` processes of one lab run: making, starting, asking and
//! stopping them, and measuring what each costs.

use crate::netns;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::time::{Duration, Instant};

/// One node of a run.
pub(crate) struct Nano {
    pub name: &'static str,
    pub home: PathBuf,
    pub pid: Option<u32>,
    pub id: String,
    /// The backup the node's identity was made with (never printed).
    pub backup: String,
}

/// A run's paths and processes.
pub(crate) struct Run {
    pub bin: String,
    pub dir: PathBuf,
    pub nodes: Vec<Nano>,
    pub helpers: Vec<Child>,
}

pub(crate) fn pause(seconds: u64) {
    std::thread::sleep(Duration::from_secs(seconds));
}

/// `333-nano`'s answer with the backup it shows when it makes an identity
/// replaced by its length: a lab's log holds no secret.
fn hidden(answer: &str) -> String {
    let line = |l: &str| match l.strip_prefix("Your backup: ") {
        Some(b) => format!("Your backup: (hidden, {} characters)", b.len()),
        None => l.to_string(),
    };
    answer.lines().map(line).collect::<Vec<_>>().join("\n")
}

/// The backup in `333-nano`'s answer to making an identity.
fn backup_in(answer: &str) -> String {
    answer.lines().find_map(|l| l.strip_prefix("Your backup: ")).unwrap_or_default().to_string()
}

/// The process number in the answer of `333-nano start`.
pub(crate) fn started_pid(answer: &str) -> Option<u32> {
    answer.split("process ").nth(1).and_then(|r| r.split(')').next()).and_then(|p| p.parse().ok())
}

impl Run {
    /// A run in `dir` (emptied first) with the binary `bin`.
    pub(crate) fn new(bin: &str, dir: &Path) -> io::Result<Self> {
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir)?;
        Ok(Self { bin: bin.to_string(), dir: dir.to_path_buf(), nodes: Vec::new(), helpers: Vec::new() })
    }

    /// `333-nano` in namespace `ns` (or the outer one for the local API).
    pub(crate) fn nano(&self, ns: Option<&str>, home: &Path, args: &[&str]) -> io::Result<String> {
        let home = home.to_string_lossy();
        let mut all = vec![self.bin.as_str(), "--home", &home];
        all.extend_from_slice(args);
        let out = match ns {
            Some(n) => netns::ns(n, &all),
            None => netns::sh(&all),
        };
        let shown = out.as_deref().map_or_else(|e| format!("(failed: {e})"), hidden);
        println!("$ {} {}\n{}", ns.unwrap_or("-"), args.join(" "), shown.trim_end());
        out
    }

    /// `333-nano` in namespace `ns` with `input` on its standard input (a
    /// backup typed back: shown by its length only).
    pub(crate) fn nano_input(&self, ns: &str, home: &Path, args: &[&str], input: &str) -> io::Result<String> {
        let home = home.to_string_lossy();
        let mut all = vec![self.bin.as_str(), "--home", &home];
        all.extend_from_slice(args);
        let out = netns::ns_input(ns, &all, input);
        let shown = out.as_ref().map_or_else(|e| format!("(failed: {e})"), |o| o.trim_end().to_string());
        println!("$ {ns} {} < ({} characters)\n{shown}", args.join(" "), input.trim().len());
        out
    }

    /// The row node `at`'s status table shows for identity `id`, if any.
    pub(crate) fn row(&self, at: usize, id: &str) -> Option<String> {
        let n = self.nodes.get(at)?;
        let table = netns::sh(&[&self.bin, "--home", &n.home.to_string_lossy(), "status"]).ok()?;
        table.lines().find(|l| l.starts_with(id)).map(str::to_string)
    }

    /// Makes node `name` with `args` (ending in its command), starts it, and
    /// returns its index.
    pub(crate) fn node(&mut self, name: &'static str, args: &[&str]) -> io::Result<usize> {
        let home = self.dir.join(name);
        let made = self.nano(Some(name), &home, args)?;
        let id = made.split_whitespace().find(|w| w.starts_with("333")).unwrap_or_default().to_string();
        let started = self.nano(Some(name), &home, &["start"])?;
        self.nodes.push(Nano { name, home, pid: started_pid(&started), id, backup: backup_in(&made) });
        Ok(self.nodes.len() - 1)
    }

    /// Adds node `name` whose home is already made (a copy of another's) and
    /// starts it.
    pub(crate) fn adopt(&mut self, name: &'static str, id: &str) -> io::Result<usize> {
        let home = self.dir.join(name);
        let started = self.nano(Some(name), &home, &["start"])?;
        self.nodes.push(Nano { name, home, pid: started_pid(&started), id: id.to_string(), backup: String::new() });
        Ok(self.nodes.len() - 1)
    }

    /// Stops node `i` and waits until its process is gone.
    pub(crate) fn halt(&mut self, i: usize) -> io::Result<()> {
        let home = self.home(i);
        self.nano(None, &home, &["stop"])?;
        let pid = self.nodes.get(i).and_then(|n| n.pid);
        let t = Instant::now();
        while pid.is_some_and(|p| Path::new(&format!("/proc/{p}")).exists()) && t.elapsed() < Duration::from_secs(30) {
            std::thread::sleep(Duration::from_millis(200));
        }
        Ok(())
    }

    /// Starts node `i` again in its namespace, with `flags` before `start`.
    pub(crate) fn resume(&mut self, i: usize, flags: &[&str]) -> io::Result<()> {
        let Some(n) = self.nodes.get(i) else { return Ok(()) };
        let (name, home) = (n.name, n.home.clone());
        let started = self.nano(Some(name), &home, &[flags, &["start"]].concat())?;
        if let Some(n) = self.nodes.get_mut(i) {
            n.pid = started_pid(&started);
        }
        Ok(())
    }

    pub(crate) fn home(&self, i: usize) -> PathBuf {
        self.nodes.get(i).map(|n| n.home.clone()).unwrap_or_default()
    }

    pub(crate) fn id(&self, i: usize) -> String {
        self.nodes.get(i).map(|n| n.id.clone()).unwrap_or_default()
    }

    pub(crate) fn name(&self, i: usize) -> &str {
        self.nodes.get(i).map_or("-", |n| n.name)
    }

    /// The PRESENT count node `at` shows for identity `id`.
    pub(crate) fn present(&self, at: usize, id: &str) -> Option<u32> {
        let n = self.nodes.get(at)?;
        let table = netns::sh(&[&self.bin, "--home", &n.home.to_string_lossy(), "status"]).ok()?;
        let row = table.lines().find(|l| l.starts_with(id))?;
        row.split_whitespace().nth(2)?.parse().ok()
    }

    /// Seconds until every node in `watchers` counts `id` present, if within
    /// `limit` seconds.
    pub(crate) fn seen_by_all(&self, watchers: &[usize], id: &str, limit: u64) -> Option<f64> {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(limit) {
            if watchers.iter().all(|&w| self.present(w, id).is_some_and(|p| p >= 1)) {
                return Some(t.elapsed().as_secs_f64());
            }
            pause(1);
        }
        None
    }

    pub(crate) fn stop(&mut self) {
        for n in &self.nodes {
            let _ = netns::sh(&[&self.bin, "--home", &n.home.to_string_lossy(), "stop"]);
        }
        pause(1);
        for n in &self.nodes {
            if let Some(pid) = n.pid.filter(|p| Path::new(&format!("/proc/{p}")).exists()) {
                let _ = netns::sh(&["kill", &pid.to_string()]);
            }
        }
        for h in &mut self.helpers {
            let _ = h.kill();
            let _ = h.wait();
        }
    }

    /// The pages each node touches over `seconds` (its working set): RSS counts
    /// every cached program page the kernel maps around a touched one, so it
    /// overstates what a node needs.
    pub(crate) fn working_set(&self, round: u32, seconds: u64) -> io::Result<()> {
        for pid in self.nodes.iter().filter_map(|n| n.pid) {
            netns::clear_refs(pid)?;
        }
        pause(seconds);
        for n in &self.nodes {
            let Some(pid) = n.pid else { continue };
            let [code, heap, stack, other] = netns::smaps(pid, &self.bin, "Referenced").unwrap_or_default();
            let pss: u64 = netns::smaps(pid, &self.bin, "Pss").unwrap_or_default().iter().sum();
            let dirty: u64 = netns::smaps(pid, &self.bin, "Private_Dirty").unwrap_or_default().iter().sum();
            let total = code + heap + stack + other;
            println!("WSET{round} {} total={total} program={code} heap_anon={heap} stack={stack} other={other} pss={pss} private_dirty={dirty}", n.name);
        }
        Ok(())
    }

    /// Resident memory, threads and private dirty pages of every node now.
    pub(crate) fn memory(&self) {
        for n in &self.nodes {
            let (rss, hwm, threads) = n.pid.and_then(netns::memory).unwrap_or_default();
            let [code, heap, stack, other] = n.pid.and_then(|p| netns::smaps(p, &self.bin, "Rss")).unwrap_or_default();
            let dirty: u64 = n.pid.and_then(|p| netns::smaps(p, &self.bin, "Private_Dirty")).unwrap_or_default().iter().sum();
            println!(
                "MEMORY {} rss_kib={rss} peak_kib={hwm} threads={threads} program={code} heap_anon={heap} stack={stack} other={other} private_dirty={dirty}",
                n.name
            );
        }
    }
}

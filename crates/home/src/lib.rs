//! Where astraOS has its home on the web. It is written in one place,
//! assets/site.txt; a system can carry another one in its own files, and
//! whoever tries things out says it with ASTRA_SITE. No app can change it.
const SITE: &str = include_str!("../../../assets/site.txt");
fn clean(s: &str) -> Option<String> { let s = s.trim().trim_end_matches('/'); (!s.is_empty()).then(|| s.to_string()) }
/// "https://astraos.it"
pub fn site() -> String { std::env::var("ASTRA_SITE").ok().and_then(|s| clean(&s)).or_else(|| std::fs::read_to_string("/System/Library/Astra/site").ok().and_then(|s| clean(&s))).unwrap_or_else(|| SITE.trim().into()) }
/// One of its parts: sub("bank") is "https://bank.astraos.it".
pub fn sub(n: &str) -> String { site().replacen("://", &format!("://{n}."), 1) }
/// "astraos.it"
pub fn domain() -> &'static str { SITE.trim().split("://").nth(1).unwrap_or("") }
/// Where its source is, and the versions that computers take.
pub fn source() -> &'static str { include_str!("../../../assets/source.txt").trim() }
/// What has copies of the files of the versions, and is faster (tools/cdn.py).
pub fn mirror() -> &'static str { include_str!("../../../assets/mirror.txt").trim() }
/// Whose it is: "© 2026 …", from assets/rights.txt
pub fn rights() -> &'static str { include_str!("../../../assets/rights.txt").trim() }
/// The version of astraOS that this was made for: "27.0"
pub fn version() -> &'static str { let v = env!("CARGO_PKG_VERSION"); if let Some(s) = v.strip_suffix(".0") { s } else { v } }
#[test] fn one_place() { assert_eq!(domain(), "astraos.it"); assert!(SITE.starts_with("https://")); assert!(version().starts_with("27.") && !version().ends_with(".0.0")); }

/// Files that must never be found half written. The new one is on the disk
/// before it takes the place of the old one: a power cut leaves either of them.
pub mod files {
    use std::{collections::BTreeMap, io::Write, path::{Path, PathBuf}, sync::{Condvar, Mutex}};
    pub fn keep(p: &Path, b: &[u8]) -> std::io::Result<()> { keep_as(p, b, 0o644) }
    /// `mode`: who may read it; 0o600 is the owner alone.
    pub fn keep_as(p: &Path, b: &[u8], mode: u32) -> std::io::Result<()> {
        if let Some(d) = p.parent() { std::fs::create_dir_all(d)?; } let n = p.file_name().ok_or(std::io::ErrorKind::InvalidInput)?.to_string_lossy(); static NTH: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); let t = p.with_file_name(format!(".{}.{}-{}.new", n.trim_start_matches('.'), std::process::id(), NTH.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let _ = std::fs::remove_file(&t); let mut o = std::fs::OpenOptions::new(); o.write(true).create_new(true); #[cfg(unix)] std::os::unix::fs::OpenOptionsExt::mode(&mut o, mode); #[cfg(not(unix))] let _ = mode;
        let r = o.open(&t).and_then(|mut f| { f.write_all(b)?; f.sync_all() }).and_then(|_| swap(&t, p)); if r.is_err() { let _ = std::fs::remove_file(&t); } r
    }
    /// `t` takes the place of `p`, and the disk knows it.
    pub fn swap(t: &Path, p: &Path) -> std::io::Result<()> { std::fs::rename(t, p)?; #[cfg(unix)] if let Some(d) = p.parent().and_then(|d| std::fs::File::open(d).ok()) { let _ = d.sync_all(); } Ok(()) }
    #[derive(Default)] struct Queue { due: BTreeMap<PathBuf, Vec<u8>>, busy: bool, there: bool }
    static Q: Mutex<Option<Queue>> = Mutex::new(None); static MORE: Condvar = Condvar::new(); static DONE: Condvar = Condvar::new();
    /// The same without waiting for the disk; of several for one file the last counts.
    pub fn soon(p: PathBuf, b: Vec<u8>) {
        let mut g = Q.lock().unwrap_or_else(|e| e.into_inner()); let q = g.get_or_insert_with(Queue::default); q.due.insert(p, b); MORE.notify_one(); if q.there { return; }
        q.there = std::thread::Builder::new().name("keep".into()).spawn(|| { let mut g = Q.lock().unwrap_or_else(|e| e.into_inner()); loop { let q = g.get_or_insert_with(Queue::default); if let Some((p, b)) = q.due.pop_first() { q.busy = true; drop(g); let _ = keep(&p, &b); g = Q.lock().unwrap_or_else(|e| e.into_inner()); if let Some(q) = g.as_mut() { q.busy = false; } } else { DONE.notify_all(); g = MORE.wait(g).unwrap_or_else(|e| e.into_inner()); } } }).is_ok();
        if !q.there { while let Some((p, b)) = q.due.pop_first() { let _ = keep(&p, &b); } }
    }
    /// Before the program ends: whatever `soon` took is on the disk.
    pub fn wait() { let mut g = Q.lock().unwrap_or_else(|e| e.into_inner()); while g.as_ref().is_some_and(|q| q.busy || !q.due.is_empty()) { g = DONE.wait(g).unwrap_or_else(|e| e.into_inner()); } }
    #[test] fn the_last_one_counts() {
        let d = std::env::temp_dir().join(format!("astra-keep-{}", std::process::id())); let p = d.join("a/b.json"); for i in 0..200 { soon(p.clone(), i.to_string().into_bytes()); } wait(); assert_eq!(std::fs::read(&p).unwrap(), b"199"); assert_eq!(std::fs::read_dir(d.join("a")).unwrap().count(), 1);
        keep_as(&p, b"x", 0o600).unwrap(); #[cfg(unix)] assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&p).unwrap().permissions()) & 0o777, 0o600); std::fs::remove_dir_all(d).unwrap();
    }
}

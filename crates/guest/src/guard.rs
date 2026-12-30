//! Large programs that others wrote sometimes fall over at the start: a driver of
//! the graphics card, files of an older version. They are started again in a
//! way that asks less of the computer, one step after the other; the step that
//! holds is kept for this version of the system. What they said last is kept
//! too (~/.local/state/astra/NAME.log), so that somebody can find out why.
#[cfg(target_os = "linux")]
use std::os::unix::process::CommandExt;
use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Instant;

fn state() -> PathBuf { crate::home().join(".local/state/astra") }
fn version() -> String { std::fs::read_to_string("/etc/os-release").unwrap_or_default().lines().find_map(|l| l.strip_prefix("VERSION_ID=")).unwrap_or("").trim_matches('"').to_string() }
fn kept(t: &str, v: &str, n: usize) -> usize { let mut w = t.split_whitespace(); if w.next() != Some(v) { return 0; } w.next().and_then(|s| s.parse().ok()).filter(|s| *s < n).unwrap_or(0) }
/// Did it fall over? To be asked to end is not that.
fn fell(signal: Option<i32>, code: Option<i32>, secs: u64) -> bool { match (signal, code) { (Some(s), _) => matches!(s, libc::SIGSEGV | libc::SIGABRT | libc::SIGBUS | libc::SIGILL | libc::SIGFPE | libc::SIGTRAP | libc::SIGSYS) && secs < 120, (_, Some(c)) => secs < 30 && (c == 1 || (129..160).contains(&c) && !matches!(c - 128, libc::SIGTERM | libc::SIGKILL | libc::SIGINT | libc::SIGHUP | libc::SIGPIPE)), _ => false } }

/// `make` gives the program for a step (0: as it is meant to be).
pub fn run(name: &str, steps: usize, make: impl Fn(usize) -> Command) -> Result<i32, String> {
    let (mark, log, v) = (state().join(format!("{name}.step")), state().join(format!("{name}.log")), version()); let _ = std::fs::create_dir_all(state()); let first = kept(&std::fs::read_to_string(&mark).unwrap_or_default(), &v, steps); let mut at = first;
    loop {
        let mut c = make(at); if let Ok(f) = std::fs::File::create(&log) { c.stderr(Stdio::from(f)); } #[cfg(target_os = "linux")] let me = unsafe { libc::getpid() };
        // (whoever ends us means the program)
        #[cfg(target_os = "linux")] unsafe { c.pre_exec(move || { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM); if libc::getppid() != me { libc::_exit(0); } Ok(()) }); }
        let t = Instant::now(); let s = c.spawn().map_err(|e| e.to_string())?.wait().map_err(|e| e.to_string())?; let secs = t.elapsed().as_secs();
        if !fell(s.signal(), s.code(), secs) || at + 1 >= steps { return Ok(s.code().unwrap_or(0)); }
        let _ = std::fs::copy(&log, state().join(format!("{name}.{at}.log"))); at += 1; let _ = std::fs::write(&mark, format!("{v} {at}\n")); eprintln!("astra-guest: {name} fell over ({s}, {secs} s), step {at}");
    }
}
#[test] fn what_a_fall_is() {
    assert!(fell(Some(libc::SIGSEGV), None, 3) && fell(None, Some(139), 3) && fell(None, Some(1), 3)); assert!(!fell(Some(libc::SIGTERM), None, 3) && !fell(None, Some(143), 3) && !fell(None, Some(0), 1) && !fell(None, Some(1), 900) && !fell(Some(libc::SIGSEGV), None, 4000));
    assert_eq!((kept("27.1.3 2\n", "27.1.3", 4), kept("27.1.2 2\n", "27.1.3", 4), kept("27.1.3 9", "27.1.3", 4), kept("", "27.1.3", 4)), (2, 0, 0, 0));
}

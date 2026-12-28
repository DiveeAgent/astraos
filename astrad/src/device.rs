//! The activation of this computer. Our server decides;
//! here its answer is kept, asked for again every day, and followed: the
//! developer options are open only as long as it says whose they are.
use crate::{log, now, people};
use hardware::{Home, State};
use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;
use std::sync::{atomic::Ordering::SeqCst, Mutex};
use std::time::Duration;

static ONE: Mutex<()> = Mutex::new(());
fn time() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
/// The version that is installed.
fn version() -> String { std::fs::read_to_string("/etc/os-release").unwrap_or_default().lines().find_map(|l| l.strip_prefix("VERSION_ID=")).map(|v| v.trim_matches('"').to_string()).filter(|v| !v.is_empty()).unwrap_or_else(|| home::version().into()) }
/// The system from the USB stick is not a computer of its own.
pub fn live() -> bool { Path::new("/run/astra-live").exists() || std::fs::read_to_string("/proc/cmdline").unwrap_or_default().split_whitespace().any(|w| w == "astra.live") }

/// What the desktop hears of it. (The pass is read by those who need it.)
pub fn look() -> Value { let s = Home::system().state(); let state = if s.state == "active" && s.until < time() { "old" } else { &s.state }; json!({ "state": state, "why": s.why, "until": s.until, "ban": s.ban, "id": s.id, "checked": s.checked, "may": !s.dev.is_empty(), "developer": people::load().developer }) }
/// Somebody has come in with an astraID here: from then on the computer is to be activated, also when the server could not be asked at once.
fn wanted() -> std::path::PathBuf { Home::system().0.join("wanted") }
/// Ask the server now. (The desktop does so when somebody has come in with their astraID.)
pub fn check() -> Result<State, String> {
    if live() { return Err("This is not an installed system".into()); } let first = Home::system().state().state != "active"; let _one = ONE.lock().unwrap_or_else(|e| e.into_inner()); let old = Home::system().state(); if first && old.state == "active" { return Ok(old); /* (asked twice at once) */ }
    let w = wanted(); if !w.exists() { let _ = w.parent().map(std::fs::create_dir_all); let _ = std::fs::write(&w, ""); }
    let s = Home::system().activate(&home::site(), Path::new("/"), &version())?; if s.state != old.state { log(&format!("device: {} {}", s.state, s.why)); } if s.dev.is_empty() && people::load().developer { log("device: the developer options are closed: the astraID is not one for developers"); let _ = open(None); } Ok(s)
}

/// The rights of the administrator, by the group that sudo asks for: for everybody who wants them, with the password (work.rs).
pub fn admin(who: &str, on: bool) -> Result<(), String> {
    let quiet = std::process::Stdio::null; let ok = if on { Command::new("usermod").args(["-aG", "wheel", who]).stdout(quiet()).stderr(quiet()).status().is_ok_and(|s| s.success()) } else { !people::wheel(who) || Command::new("gpasswd").args(["-d", who, "wheel"]).stdout(quiet()).stderr(quiet()).status().is_ok_and(|s| s.success()) };
    if !ok { return Err("The rights could not be given".into()); } let mut a = people::load(); for p in &mut a.all { if p.user == who { p.root = on; } } people::save(&a); Ok(())
}
/// The developer options, for this person (nobody: they close). With them come
/// the rights of the administrator; whoever has taken those without the options keeps them.
pub fn open(who: Option<&str>) -> Result<(), String> {
    let mut a = people::load(); for p in a.all.iter().filter(|p| !p.root) { let _ = Command::new("gpasswd").args(["-d", &p.user, "wheel"]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status(); }
    if let Some(u) = who { let ok = Command::new("usermod").args(["-aG", "wheel", u]).status().is_ok_and(|s| s.success()); if !ok { return Err("The rights could not be given".into()); } } a.developer = who.is_some(); people::save(&a); Ok(())
}
/// Once a day; soon again while there is no answer. A computer on which nobody
/// has come in with an astraID yet is left alone: it is not activated.
pub fn watch() {
    if live() { return; } std::thread::spawn(|| {
        // (the little work that is asked for keeps a processor busy for seconds, a minute after the start: it stands back for what people do)
        unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, 10); } let mut wait = 60; loop {
        std::thread::sleep(Duration::from_secs(wait)); wait = 60; if now().setup.load(SeqCst) || people::load().all.is_empty() { continue; } let s = Home::system().state(); if s.state.is_empty() && !wanted().exists() { continue; } let t = time(); let due = match s.state.as_str() { "active" => 86400, "refused" => 6 * 3600, _ => 0 }; if t >= s.checked && t - s.checked < due { continue; } if check().is_err() { wait = 900; }
    } });
}

//! The Recovery Tool of an installed system: it comes instead of the desktop
//! when Esc is held down while the computer starts, when it was asked for, or
//! when the desktop does not start. Nobody has signed in then: only what takes
//! nothing away from anybody is done without a password.
use crate::people;
use crate::session::Next;
use crate::{log, now};
use serde_json::{json, Value};
use std::os::fd::AsRawFd;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

const ASKED: &str = "/var/lib/astra/recovery";
const ESC: usize = 1;
/// Is this key down now, on any keyboard?
fn down(key: usize) -> bool {
    std::fs::read_dir("/dev/input").into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("event")).any(|e| {
        let Ok(f) = std::os::unix::fs::OpenOptionsExt::custom_flags(std::fs::OpenOptions::new().read(true), libc::O_NONBLOCK).open(e.path()) else { return false }; let mut b = [0u8; 96];
        // EVIOCGKEY
        (unsafe { libc::ioctl(f.as_raw_fd(), 0x8060_4518u32 as _, b.as_mut_ptr()) }) >= 0 && b[key / 8] >> (key % 8) & 1 == 1
    })
}
fn held(for_: Duration) -> bool { let t = Instant::now(); while down(ESC) { if t.elapsed() >= for_ { return true; } std::thread::sleep(Duration::from_millis(25)); } false }
/// At the start: does it come at once? While the desktop is on its way the key
/// is still looked at, and then takes its place.
pub fn wanted() -> bool {
    if std::fs::remove_file(ASKED).is_ok() { log("recovery: asked for"); return true; } if held(Duration::from_millis(300)) { log("recovery: Esc"); return true; }
    std::thread::spawn(|| { let t = Instant::now(); while t.elapsed().as_secs_f32() < 2.5 { if held(Duration::from_millis(600)) { log("recovery: Esc, while the desktop was starting"); now().rescue.store(true, SeqCst); end(None); return; } std::thread::sleep(Duration::from_millis(60)); } }); false
}
/// It comes after the next restart.
pub fn ask() -> Result<(), String> { let _ = std::fs::create_dir_all("/var/lib/astra"); std::fs::write(ASKED, "").map_err(|e| e.to_string()) }
/// What is on the screen ends; the session goes on with somebody else.
fn end(n: Option<Next>) { *now().next.lock().unwrap() = n; let p = now().board.load(SeqCst); if p > 0 { unsafe { libc::kill(p, libc::SIGTERM); } } }
/// Whoever used the computer last: the tool speaks their language, and their keyboard is the one here.
pub fn last() -> Value { let a = people::load(); let u = a.all.iter().find(|p| p.user == a.last).or(a.all.first()).map(|p| p.user.clone()).unwrap_or_default(); people::pw(&u).and_then(|p| std::fs::read(format!("{}/.config/astra/settings.json", p.home)).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null) }

/// The version before the last update, as astra-update has kept it (crates/init/src/early.rs).
fn before(old: &Path) -> Option<String> { let v = std::fs::read_to_string(old.join("info")).ok()?.lines().find_map(|l| l.strip_prefix("version=")).unwrap_or("").trim().to_string(); (!v.is_empty() && old.join("usr").is_dir()).then_some(v) }
/// It is kept for two weeks: then its room is worth more than the way back.
pub fn forget() { let old = Path::new("/.astra-old"); if old.join("back").exists() || !std::fs::metadata(old.join("info")).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|d| d.as_secs() > 14 * 86400)) { return; } log("the version of before is not kept any more"); let away = Path::new("/.astra-gone"); let _ = std::fs::rename(old, away); let _ = Command::new("nice").args(["-n", "19", "ionice", "-c", "3", "rm", "-rf", "--one-file-system", "/.astra-gone"]).stdin(Stdio::null()).status(); }
pub fn work(what: &str, w: &Value, say: &mut dyn FnMut(Value)) -> Result<Value, String> {
    match what {
        "rescue.state" => Ok(json!({ "before": before(Path::new("/.astra-old")), "version": std::fs::read_to_string("/etc/os-release").unwrap_or_default().lines().find_map(|l| l.strip_prefix("VERSION_ID=")).map(|v| v.trim_matches('"').to_string()), "people": people::load().all.iter().map(|p| p.name.clone()).collect::<Vec<_>>() })),
        "rescue.leave" => { log("recovery: left"); now().rescue.store(false, SeqCst); let a = people::load(); end(a.all.iter().find(|p| p.user == a.last).or(a.all.first()).map(|p| Next { user: p.user.clone(), open: false })); Ok(Value::Null) }
        "rescue.reset" => reset(w["word"].as_str().unwrap_or(""), say),
        _ => Err(format!("{what}: unknown")),
    }
}
/// As a new computer: nobody, and nothing of anybody. Somebody who has an
/// account here says so with their password. What this computer is for our
/// server (its activation) stays.
fn reset(word: &str, say: &mut dyn FnMut(Value)) -> Result<Value, String> {
    let a = people::load(); if !a.all.iter().any(|p| people::check(&p.user, word)) { return Err("Incorrect password".into()); } log("recovery: everything is erased"); let n = a.all.len().max(1) as f64;
    for (i, p) in a.all.iter().enumerate() { say(json!({ "text": "Erasing people and their files", "part": i as f64 / n * 0.9 })); let home = people::pw(&p.user).map(|p| p.home); let ok = Command::new("userdel").args(["-r", &p.user]).stdin(Stdio::null()).status().is_ok_and(|s| s.success()); if let Some(h) = home.filter(|h| Path::new(h).starts_with("/home/") && h.len() > 6 && Path::new(h).exists()) { std::fs::remove_dir_all(&h).map_err(|e| format!("{h}: {e}"))?; } if !ok && people::pw(&p.user).is_some() { return Err("An account could not be removed".into()); } }
    say(json!({ "text": "Erasing what the computer remembers", "part": 0.92 })); for f in ["/etc/astra/people.json", "/etc/astra/people.json.last", "/var/lib/astra/light", "/etc/locale.conf", "/etc/default/locale"] { let _ = std::fs::remove_file(f); }
    for d in ["/var/lib/astra/faces", "/var/lib/fprint", "/var/lib/bluetooth", "/var/log/astra", "/etc/NetworkManager/system-connections"] { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); let _ = if p.is_dir() && !p.is_symlink() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) }; } }
    let _ = std::fs::write("/etc/hostname", "astra\n"); unsafe { libc::sync(); } say(json!({ "text": "Done", "part": 1.0 })); Ok(Value::Null)
}
#[cfg(test)]
#[test] fn the_version_before() {
    let d = std::env::temp_dir().join(format!("astrad-old-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); assert_eq!(before(&d), None); std::fs::write(d.join("info"), "version=27.1\n").unwrap(); assert_eq!(before(&d), None); std::fs::create_dir_all(d.join("usr")).unwrap(); assert_eq!(before(&d).as_deref(), Some("27.1")); std::fs::remove_dir_all(&d).unwrap();
}

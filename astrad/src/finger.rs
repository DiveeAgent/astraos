//! Fingerprints. fprintd drives the reader and keeps what it needs to know a
//! finger again (for most readers that never leaves the reader itself); here
//! its tools are asked, one at a time, and what they say is passed on.
use serde_json::{json, Value};
use std::io::BufRead;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicI64, Ordering::SeqCst};
use std::sync::{mpsc, Mutex};
use std::time::{Duration, Instant};

const RULES: &str = "/usr/lib/udev/rules.d/60-fprint-autosuspend.rules";
const KEPT: &str = "/var/lib/fprint";
/// As fprintd calls them; the place in the list, from 1, is their number on the disk.
const NAMES: [&str; 10] = ["left-thumb", "left-index-finger", "left-middle-finger", "left-ring-finger", "left-little-finger", "right-thumb", "right-index-finger", "right-middle-finger", "right-ring-finger", "right-little-finger"];
/// Whatever began before this is over.
static STOP: AtomicI64 = AtomicI64::new(0);
static ONE: Mutex<()> = Mutex::new(());
static SERVER: Mutex<Option<Child>> = Mutex::new(None);

/// Is there a driver for it? (None: nobody has ever heard of it.)
fn known(rules: &str, v: &str, p: &str) -> Option<bool> {
    let (a, b) = (format!("idVendor}}==\"{v}\""), format!("idProduct}}==\"{p}\"")); let mut ok = true;
    for l in rules.lines() { if l.starts_with("# Known unsupported") { ok = false; } if l.contains(&a) && l.contains(&b) { return Some(ok); } } None
}
/// One that no list has: by who made it, or by what it calls itself.
fn like(v: &str, name: &str, hid: bool) -> bool { let n = name.to_lowercase(); n.contains("finger") || n.contains("fprint") || n.contains("arm-m4") || n.contains("biometric") || !hid && matches!(v, "27c6" | "138a" | "1c7a" | "10a5" | "2808") }
/// The reader of this computer.
fn reader() -> Option<Value> {
    let rules = std::fs::read_to_string(RULES).unwrap_or_default(); let mut best: Option<(bool, Value)> = None;
    for e in std::fs::read_dir("/sys/bus/usb/devices").into_iter().flatten().flatten() {
        let d = e.path(); let g = |k: &str| std::fs::read_to_string(d.join(k)).unwrap_or_default().trim().to_string(); let (v, p) = (g("idVendor"), g("idProduct")); if v.len() != 4 || p.len() != 4 { continue; }
        let name = format!("{} {}", g("manufacturer"), g("product")).trim().to_string(); let at = e.file_name().to_string_lossy().to_string();
        let hid = std::fs::read_dir(&d).into_iter().flatten().flatten().any(|i| i.file_name().to_string_lossy().starts_with(&format!("{at}:")) && std::fs::read_to_string(i.path().join("bInterfaceClass")).is_ok_and(|c| c.trim() == "03"));
        let works = match known(&rules, &v, &p) { Some(k) => k, None if like(&v, &name, hid) => false, None => continue };
        if best.as_ref().is_none_or(|b| works && !b.0) { best = Some((works, json!({ "name": name, "id": format!("{v}:{p}"), "works": works }))); }
    } best.map(|b| b.1)
}
/// The fingers of a person that are known.
fn fingers(kept: &str, user: &str) -> Vec<&'static str> {
    let dirs = |p: std::path::PathBuf| std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect::<Vec<_>>();
    let mut v: Vec<usize> = dirs(std::path::Path::new(kept).join(user)).into_iter().flat_map(dirs).flat_map(dirs).filter_map(|f| { let n = f.file_name()?.to_str()?.to_string(); (n.len() == 1).then(|| usize::from_str_radix(&n, 16).ok())? }).filter(|n| (1..=10).contains(n)).collect();
    v.sort(); v.dedup(); v.into_iter().map(|n| NAMES[n - 1]).collect()
}
fn asks(a: &[&str]) -> Option<String> { let o = Command::new("dbus-send").args(["--system", "--print-reply", "--reply-timeout=2000"]).args(a).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?; o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into()) }
/// fprintd ends by itself when nobody needed it for a while.
fn serve() -> Result<(), String> {
    let is = || asks(&["--dest=org.freedesktop.DBus", "/", "org.freedesktop.DBus.NameHasOwner", "string:net.reactivated.Fprint"]).is_some_and(|t| t.contains("boolean true"));
    let mut s = SERVER.lock().unwrap(); if s.as_mut().is_some_and(|c| c.try_wait().is_ok_and(|x| x.is_some())) { *s = None; } if is() { return Ok(()); }
    if s.is_none() { let _ = std::fs::create_dir_all(KEPT); { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(KEPT, std::fs::Permissions::from_mode(0o700)); } *s = Some(Command::new("/usr/libexec/fprintd").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| format!("fprintd: {e}"))?); }
    let t = Instant::now(); while t.elapsed() < Duration::from_secs(5) { if is() { return Ok(()); } std::thread::sleep(Duration::from_millis(60)); } Err("fprintd does not answer".into())
}
/// One of the tools; `hear` gets every line and says when it has heard enough.
fn run(tool: &str, args: &[&str], n: i64, hear: &mut dyn FnMut(&str) -> bool) -> Result<(), String> {
    let mut c = Command::new(tool).args(args).env("LC_ALL", "C").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("{tool}: {e}"))?; let (tx, rx) = mpsc::channel::<String>();
    let read = |r: Box<dyn std::io::Read + Send>| { let tx = tx.clone(); std::thread::spawn(move || for l in std::io::BufReader::new(r).lines().map_while(Result::ok) { if tx.send(l).is_err() { break; } }); }; read(Box::new(c.stdout.take().unwrap())); read(Box::new(c.stderr.take().unwrap())); drop(tx);
    let r = loop { if STOP.load(SeqCst) >= n { break Err("stopped".to_string()); } match rx.recv_timeout(Duration::from_millis(50)) { Ok(l) => if hear(l.trim()) { break Ok(()); }, Err(mpsc::RecvTimeoutError::Timeout) => {} Err(_) => break Ok(()) } };
    // (asked to end, it lets go of the reader; what does not end is ended)
    unsafe { libc::kill(c.id() as i32, libc::SIGTERM); } let t = Instant::now(); while c.try_wait().is_ok_and(|x| x.is_none()) { if t.elapsed() > Duration::from_secs(2) { let _ = c.kill(); let _ = c.wait(); break; } std::thread::sleep(Duration::from_millis(15)); } r
}
#[derive(Debug, PartialEq)]
enum Said { Dev(String), Ready, Step, Again(&'static str), Yes, No, Bad(&'static str), Else }
/// What one line of a tool means.
fn said(l: &str) -> Said {
    if let Some(d) = l.strip_prefix("Using device ") { return Said::Dev(d.trim().into()); } let l = l.to_lowercase();
    if l.starts_with("enrolling") || l.starts_with("verifying") || l.starts_with("verify started") { return Said::Ready; }
    let Some((_, r)) = l.split_once("result: ") else { return if l.contains("no devices available") { Said::Bad("There is no reader") } else if l.contains("already in use") || l.contains("alreadyinuse") || l.contains("already claimed") { Said::Bad("busy") } else if l.contains("impossible to") || l.contains("failed") { Said::Bad("The reader is not responding") } else if l.contains("no fingers enrolled") || l.contains("not enrolled") { Said::Bad("none") } else { Said::Else } };
    let r = r.split_whitespace().next().unwrap_or(""); let r = r.strip_prefix("enroll-").or(r.strip_prefix("verify-")).unwrap_or(r);
    match r { "completed" | "match" => Said::Yes, "no-match" => Said::No, "stage-passed" => Said::Step, "swipe-too-short" | "too-fast" => Said::Again("Move more slowly and cover the whole reader"), "finger-not-centered" => Said::Again("Place the centre of your finger on the reader"), "remove-and-retry" => Said::Again("Lift the finger and try again"), "retry-scan" => Said::Again("The scan was not clear. Try again."), "data-full" => Said::Bad("The reader cannot store more fingerprints"), "duplicate" => Said::Bad("This fingerprint has already been added"), "disconnected" => Said::Bad("The reader is not responding"), _ => Said::Bad("Something went wrong") }
}
/// How often the finger has to be put down (known only while it is asked for).
fn steps(dev: &str) -> Option<i64> { let t = asks(&["--dest=net.reactivated.Fprint", dev, "org.freedesktop.DBus.Properties.Get", "string:net.reactivated.Fprint.Device", "string:num-enroll-stages"])?; let n: i64 = t.split("int32").nth(1)?.trim().parse().ok()?; (n > 0).then_some(n) }

pub fn work(what: &str, w: &Value, user: &str, say: &mut dyn FnMut(Value)) -> Result<Value, String> {
    let n = w["n"].as_i64().unwrap_or(i64::MAX); let f = w["finger"].as_str().unwrap_or("");
    match what {
        "state" => Ok(json!({ "reader": reader(), "fingers": fingers(KEPT, user) })),
        "stop" => { STOP.fetch_max(n.min(i64::MAX - 1), SeqCst); Ok(Value::Null) }
        "add" => {
            if !NAMES.contains(&f) { return Err("which finger?".into()); } if reader().is_none_or(|r| r["works"] != true) { return Err("There is no reader".into()); }
            let _one = ONE.lock().unwrap(); serve()?; if fingers(KEPT, user).contains(&f) { let _ = run("fprintd-delete", &[user, "-f", f], n, &mut |_| false); }
            let (mut at, mut all, mut dev) = (0, 0, String::new()); let mut end: Result<Value, String> = Err("Something went wrong".into());
            for k in 0..6 { let mut busy = false; run("fprintd-enroll", &["-f", f, user], n, &mut |l| {
                match said(l) {
                    Said::Dev(d) => dev = d, Said::Ready => { if all == 0 { all = steps(&dev).unwrap_or(0); } say(json!({ "finger": f, "at": at, "of": all })); }
                    Said::Step => { at += 1; if all == 0 { all = steps(&dev).unwrap_or(0); } say(json!({ "finger": f, "at": at, "of": all })); } Said::Again(t) => say(json!({ "finger": f, "at": at, "of": all, "again": t })),
                    Said::Yes => { end = Ok(Value::Null); return true; } Said::Bad("busy") => { busy = true; return true; } Said::Bad(t) => { end = Err(t.into()); return true; } _ => {}
                } false })?; if !busy { break; } std::thread::sleep(Duration::from_millis(300 * (k + 1))); }
            end
        }
        "remove" => { if !NAMES.contains(&f) { return Err("which finger?".into()); } let _one = ONE.lock().unwrap(); serve()?; run("fprintd-delete", &[user, "-f", f], n, &mut |_| false)?; if fingers(KEPT, user).contains(&f) { forget(KEPT, user, Some(f)); } Ok(Value::Null) }
        // Waits until one of the person's fingers is on the reader.
        "wait" => {
            if reader().is_none_or(|r| r["works"] != true) || fingers(KEPT, user).is_empty() { return Err("none".into()); } let _one = ONE.lock().unwrap(); let (mut miss, mut bad) = (0, 0); let t = Instant::now();
            loop {
                if STOP.load(SeqCst) >= n { return Err("stopped".into()); } serve()?; let mut ok = false; let mut why = ""; let from = Instant::now();
                run("fprintd-verify", &[user], n, &mut |l| match said(l) { Said::Ready => { say(json!({ "ready": true })); false } Said::Again(t) => { say(json!({ "again": t })); false } Said::Yes => { ok = true; true } Said::No => { why = "no"; true } Said::Bad(b) => { why = b; true } _ => false })?;
                if ok { return Ok(true.into()); } if why == "none" { return Err("none".into()); }
                if why == "no" { miss += 1; bad = 0; say(json!({ "miss": miss })); if miss >= 5 { return Err("too many".into()); } continue; }
                // (a reader that ends the waiting by itself is asked again; one that is broken is left alone)
                if from.elapsed() > Duration::from_secs(5) { bad = 0; } bad += 1; if bad > 5 || t.elapsed() > Duration::from_secs(12 * 3600) { return Err("The reader is not responding".into()); } std::thread::sleep(Duration::from_millis(250 * bad));
            }
        }
        _ => Err("which?".into()),
    }
}
/// Nothing is kept any longer of this person (or of one finger).
pub fn forget(kept: &str, user: &str, f: Option<&str>) {
    let d = std::path::Path::new(kept).join(user); if user.is_empty() || user.contains('/') || user.starts_with('.') { return; } let Some(f) = f else { let _ = std::fs::remove_dir_all(&d); return }; let Some(i) = NAMES.iter().position(|x| *x == f) else { return };
    for a in std::fs::read_dir(&d).into_iter().flatten().flatten() { for b in std::fs::read_dir(a.path()).into_iter().flatten().flatten() { let _ = std::fs::remove_file(b.path().join(format!("{:x}", i + 1))); } }
}
/// The person goes: a reader that keeps prints itself is told as well.
pub fn gone(user: &str) { if fingers(KEPT, user).is_empty() { return; } let _one = ONE.lock().unwrap(); if serve().is_ok() { let _ = run("fprintd-delete", &[user], i64::MAX, &mut |_| false); } forget(KEPT, user, None); }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn readers() {
        let r = "SUBSYSTEM==\"usb\", ATTRS{idVendor}==\"04f3\", ATTRS{idProduct}==\"0c7e\", ENV{LIBFPRINT_DRIVER}=\"Elan MOC Sensors\"\n# Known unsupported devices\nSUBSYSTEM==\"usb\", ATTRS{idVendor}==\"04f3\", ATTRS{idProduct}==\"0c77\", ATTRS{dev}==\"*\"\n";
        assert_eq!(known(r, "04f3", "0c7e"), Some(true)); assert_eq!(known(r, "04f3", "0c77"), Some(false)); assert_eq!(known(r, "04f3", "0c90"), None);
        assert!(like("04f3", "ELAN ELAN:ARM-M4", false) && like("2808", "", false) && !like("04f3", "ELAN Touchscreen", true) && !like("27c6", "Goodix touch", true));
    }
    #[test] fn lines() {
        assert_eq!(said("Using device /net/reactivated/Fprint/Device/0"), Said::Dev("/net/reactivated/Fprint/Device/0".into())); assert_eq!(said("Enrolling right-index-finger finger."), Said::Ready); assert_eq!(said("Enroll result: enroll-stage-passed"), Said::Step); assert_eq!(said("Enroll result: enroll-completed"), Said::Yes);
        assert_eq!(said("Verify result: verify-no-match (done)"), Said::No); assert_eq!(said("Verify result: verify-match (done)"), Said::Yes); assert_eq!(said("Verify result: verify-retry-scan (not done)"), Said::Again("The scan was not clear. Try again.")); assert_eq!(said("Impossible to verify: GDBus.Error:net.reactivated.Fprint.Error.NoSuchDevice: No devices available"), Said::Bad("There is no reader"));
        assert_eq!(said("failed to claim device: GDBus.Error:net.reactivated.Fprint.Error.AlreadyInUse: Device was already claimed"), Said::Bad("busy")); assert_eq!(said(" - #0: right-index-finger"), Said::Else); assert_eq!(said("Listing enrolled fingers:"), Said::Else);
    }
    #[test] fn on_the_disk() {
        let d = std::env::temp_dir().join(format!("astra-finger-{}", std::process::id())); let k = d.display().to_string(); let p = d.join("ada/elanmoc/0"); std::fs::create_dir_all(&p).unwrap(); for f in ["7", "2", "a", "x", "17"] { std::fs::write(p.join(f), "").unwrap(); }
        assert_eq!(fingers(&k, "ada"), ["left-index-finger", "right-index-finger", "right-little-finger"]); assert!(fingers(&k, "bob").is_empty()); forget(&k, "ada", Some("right-index-finger")); assert_eq!(fingers(&k, "ada").len(), 2); forget(&k, "../ada", None); forget(&k, "ada", None); assert!(fingers(&k, "ada").is_empty()); let _ = std::fs::remove_dir_all(&d);
    }
    #[test] fn a_tool_is_heard_and_ended() {
        let mut v = vec![]; run("sh", &["-c", "echo Using device /x; echo 'Enroll result: enroll-stage-passed'; sleep 30"], 7, &mut |l| { v.push(l.to_string()); v.len() == 2 }).unwrap(); assert_eq!(v.len(), 2);
        std::thread::spawn(|| { std::thread::sleep(Duration::from_millis(200)); STOP.fetch_max(8, SeqCst); }); let t = Instant::now(); assert_eq!(run("sh", &["-c", "exec sleep 30"], 8, &mut |_| false), Err("stopped".into())); assert!(t.elapsed().as_secs() < 3);
    }
}

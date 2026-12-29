//! Does this computer wake up again? Some do not: the firmware or a driver stands still, the fans
//! blow, and only a long press on the power button helps. Nothing can be written down once it has
//! happened, so it is noted before: the note lies on the disk while the computer sleeps, and is gone
//! when it has been awake for a while (image/debian/root/usr/libexec/system-sleep/astra): some stand
//! still only half a minute after waking up. Found at the next start, it says that nobody came back.
//! Then the other kind of sleep is taken, and after that none.
use crate::log;
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;

/// What is remembered; the desktop reads it too (sysboard/src/host.rs). `going`: the note; `doubts`: how
/// often it may have been the battery; `mode`: "" as elogind likes it (deep, else s2idle), "s2idle", or
/// "off"; `failed`: when it did not wake up; `careful`: its parts go to sleep one after the other.
pub const STATE: &str = "/var/lib/astra/sleep.json";
/// What elogind is told.
const ORDER: &str = "/etc/elogind/sleep.conf.d/60-astra.conf";
const POWER: &str = "/sys/class/power_supply";
/// Of its battery no sleeping computer needs more in an hour, in percent; with so little left it may have gone out.
const DRAIN: f64 = 5.0;
const EMPTY: f64 = 5.0;
/// So long after waking up everything is well, in seconds.
const WELL: u64 = 120;
/// Do drivers put their devices to sleep all at once? With "0" one after the other, which takes a moment longer;
/// an HP ProBook 450 G4 with Linux 7.3 that stood still on the way to sleep no longer did.
const ASYNC: &str = "/sys/power/pm_async";

fn text(p: impl AsRef<Path>) -> String { std::fs::read_to_string(p).unwrap_or_default().trim().to_string() }
fn load(p: &Path) -> Value { serde_json::from_str(&text(p)).ok().filter(Value::is_object).unwrap_or_else(|| json!({})) }
/// It has to be on the disk itself before this comes back: what follows may be the last thing the computer does.
fn keep(p: &Path, t: &str) -> std::io::Result<()> {
    let d = p.parent().unwrap_or("/".as_ref()); std::fs::create_dir_all(d)?; let n = p.with_extension("new"); let mut f = std::fs::File::create(&n)?; f.write_all(t.as_bytes())?; f.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o644))?; f.sync_all()?; std::fs::rename(&n, p)?; std::fs::File::open(d)?.sync_all()
}
fn boot() -> String { text("/proc/sys/kernel/random/boot_id") }
fn clock() -> f64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64()) }
/// The kind that is chosen: "s2idle [deep]" is deep.
fn chosen(t: &str) -> String { t.split_whitespace().find_map(|w| w.strip_prefix('[')?.strip_suffix(']')).unwrap_or("").to_string() }
/// How full the battery is, if there is one, and whether the computer is in the mains.
fn battery(d: &Path) -> (Option<f64>, bool) {
    let (mut full, mut mains) = (None, false); for e in std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()) { let g = |k: &str| text(e.join(k)); match g("type").as_str() { "Battery" if g("scope") != "Device" => if let Ok(c) = g("capacity").parse::<f64>() { full = Some(full.map_or(c, |f: f64| f.max(c))); mains |= matches!(g("status").as_str(), "Charging" | "Full" | "Not charging"); }, "Mains" | "USB" => mains |= g("online") == "1", _ => {} } } (full, mains)
}

/// It goes to sleep now.
pub fn pre() { if load(STATE.as_ref())["careful"] == true { let _ = std::fs::write(ASYNC, "0\n"); } if let Err(e) = going(STATE.as_ref(), &boot(), clock(), &chosen(&text("/sys/power/mem_sleep")), battery(POWER.as_ref()).0) { log(&format!("sleep: {e}")); } }
/// The computer is turned off in the ordinary way: whatever was noted, it is awake.
pub fn end() { if load(STATE.as_ref())["going"].is_object() { if let Err(e) = back(STATE.as_ref()) { log(&format!("sleep: {e}")); } } }
/// And here it is again.
pub fn post() {
    let p = Path::new(STATE); let at = match woke(p, clock()) { Ok(Some(at)) => at, Ok(None) => return, Err(e) => return log(&format!("sleep: {e}")) };
    // (elogind waits for its hook, so somebody else looks after it)
    use std::os::unix::process::CommandExt; let n = std::process::Stdio::null; if let Err(e) = std::process::Command::new("/proc/self/exe").args(["sleep", "well", &at.to_string()]).stdin(n()).stdout(n()).stderr(n()).process_group(0).spawn() { log(&format!("sleep: {e}")); end(); }
}
/// It has been awake for a while, and has not gone to sleep again.
pub fn well(at: &str) { std::thread::sleep(std::time::Duration::from_secs(WELL)); if same(&load(STATE.as_ref()), at) { end(); } }
fn same(v: &Value, at: &str) -> bool { v["going"]["at"].as_f64().is_some_and(|a| at.parse() == Ok(a)) }
/// It is noted that it woke up. Gives back which sleep that was.
fn woke(p: &Path, now: f64) -> std::io::Result<Option<f64>> { let mut v = load(p); let Some(at) = v["going"]["at"].as_f64() else { return Ok(None) }; v["going"]["woke"] = now.into(); keep(p, &v.to_string())?; Ok(Some(at)) }
fn going(p: &Path, boot: &str, at: f64, mode: &str, full: Option<f64>) -> std::io::Result<()> { let mut v = load(p); v["going"] = json!({ "boot": boot, "at": at, "mode": mode, "battery": full }); keep(p, &v.to_string()) }
fn back(p: &Path) -> std::io::Result<()> { let mut v = load(p); let o = v.as_object_mut().unwrap(); o.remove("going"); o.remove("doubts"); keep(p, &v.to_string()) }

/// Was it surely not the battery that ended it, or the mains of a computer without one?
fn sure(then: Option<f64>, hours: f64, now: (Option<f64>, bool)) -> bool {
    let (Some(then), Some(left)) = (then, now.0) else { return false }; if left <= EMPTY { return false; } !now.1 || hours >= 0.0 && hours * DRAIN < then - EMPTY
}
/// What a start finds of the sleep before it. true: from now on it is done in another way.
fn found(v: &mut Value, boot: &str, at: f64, now: (Option<f64>, bool)) -> bool {
    let g = v["going"].clone(); if !g.is_object() || g["boot"] == boot { return false; } v.as_object_mut().unwrap().remove("going"); if v["mode"] == "off" { return false; }
    if !sure(g["battery"].as_f64(), (at - g["at"].as_f64().unwrap_or(at)) / 3600.0, now) { let n = v["doubts"].as_u64().unwrap_or(0) + 1; if n < 2 { v["doubts"] = n.into(); return false; } }
    v.as_object_mut().unwrap().remove("doubts"); v["mode"] = if g["mode"] == "deep" { "s2idle" } else { "off" }.into(); v["failed"] = at.into(); v["careful"] = true.into(); true
}
fn order(mode: &str) -> Option<&'static str> { match mode { "off" => Some("# written by astrad: this computer does not wake up again (Settings, Energy & Sleep)\n[Sleep]\nAllowSuspend=no\nAllowHybridSleep=no\nAllowSuspendThenHibernate=no\n"), "s2idle" => Some("# written by astrad: this computer does not wake up from the deep sleep\n[Sleep]\nSuspendMode=s2idle\n"), _ => None } }
/// elogind is told, if it does not know yet.
fn tell(p: &Path, mode: &str) -> std::io::Result<()> {
    let o = order(mode); if std::fs::read_to_string(p).ok().as_deref() == o { return Ok(()); } match o { Some(t) => keep(p, t)?, None => std::fs::remove_file(p)? } let _ = std::process::Command::new("loginctl").arg("reload").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status(); Ok(())
}
/// Once, when the computer has started.
pub fn begin() {
    let p = Path::new(STATE); let mut v = load(p); let g = v["going"].clone();
    if g.is_object() && g["boot"] != boot().as_str() {
        let new = found(&mut v, &boot(), clock(), battery(POWER.as_ref())); if let Err(e) = keep(p, &v.to_string()) { log(&format!("sleep: {e}")); } let d = |k: &str| text(format!("/sys/class/dmi/id/{k}"));
        log(&format!("sleep: the computer did not come back from {g}; {}. {} {}, firmware {} of {}, kernel {}", if new { format!("from now on: {}", v["mode"].as_str().unwrap_or("")) } else { "it may have been without power".into() }, d("sys_vendor"), d("product_name"), d("bios_version"), d("bios_date"), text("/proc/sys/kernel/osrelease")));
    }
    if let Err(e) = tell(ORDER.as_ref(), v["mode"].as_str().unwrap_or("")) { log(&format!("sleep: {e}")); }
}
pub fn off() -> bool { load(STATE.as_ref())["mode"] == "off" }
/// Somebody says whether it may sleep. What was remembered is forgotten: it is tried from the beginning, but carefully, for whoever turned it off had a reason.
pub fn want(on: bool) -> Result<Value, String> { let v = if on { json!({ "careful": true }) } else { json!({ "mode": "off" }) }; keep(STATE.as_ref(), &v.to_string()).and_then(|_| tell(ORDER.as_ref(), if on { "" } else { "off" })).map_err(|e| e.to_string())?; log(&format!("sleep: {}", if on { "wanted" } else { "not wanted" })); Ok(Value::Null) }

#[cfg(test)]
mod tests {
    use super::*;
    const HOUR: f64 = 3600.0;
    fn dir(n: &str) -> std::path::PathBuf { let d = std::env::temp_dir().join(format!("astra-sleep-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    #[test] fn who_wakes_up_leaves_nothing() {
        let d = dir("well"); let p = d.join("a/sleep.json"); going(&p, "one", 0.0, "deep", Some(80.0)).unwrap(); assert_eq!(load(&p)["going"]["mode"], "deep"); back(&p).unwrap(); let mut v = load(&p); assert!(!found(&mut v, "two", HOUR, (Some(80.0), false))); assert_eq!(v, json!({}));
        // only our own program was started again
        going(&p, "one", 0.0, "deep", Some(80.0)).unwrap(); let mut v = load(&p); assert!(!found(&mut v, "one", HOUR, (Some(80.0), false)) && v["going"].is_object());
        // a note that is damaged is none
        std::fs::write(&p, "{\"going\":").unwrap(); assert_eq!(load(&p), json!({})); std::fs::write(&p, "[]").unwrap(); back(&p).unwrap(); let _ = std::fs::remove_dir_all(&d);
    }
    #[test] fn some_stand_still_after_they_woke_up() {
        let d = dir("late"); let p = d.join("sleep.json"); assert_eq!(woke(&p, 5.0).unwrap(), None); going(&p, "one", 0.125, "deep", Some(80.0)).unwrap(); let at = woke(&p, 60.0).unwrap().unwrap().to_string(); let v = load(&p); assert!(same(&v, &at) && v["going"]["woke"] == 60.0);
        // the next start comes before all was well
        let mut w = v.clone(); assert!(found(&mut w, "two", 200.0, (Some(80.0), false))); assert_eq!((&w["mode"], &w["careful"]), (&json!("s2idle"), &json!(true)));
        // asleep again meanwhile: that note is another one
        going(&p, "one", 90.5, "deep", Some(80.0)).unwrap(); assert!(!same(&load(&p), &at) && load(&p)["going"]["woke"].is_null()); let _ = std::fs::remove_dir_all(&d);
    }
    #[test] fn first_the_other_kind_then_none() {
        let d = dir("ill"); let p = d.join("sleep.json"); let now = (Some(70.0), false); going(&p, "one", 0.0, "deep", Some(80.0)).unwrap(); let mut v = load(&p); assert!(found(&mut v, "two", HOUR, now)); assert_eq!((&v["mode"], &v["failed"], &v["going"]), (&json!("s2idle"), &json!(HOUR), &Value::Null)); keep(&p, &v.to_string()).unwrap();
        going(&p, "two", 2.0 * HOUR, "s2idle", Some(80.0)).unwrap(); let mut v = load(&p); assert!(found(&mut v, "three", 3.0 * HOUR, now)); assert_eq!(v["mode"], "off");
        // the ProBook 430 G8 knows only s2idle; others say nothing of kinds
        for m in ["s2idle", ""] { let mut v = json!({ "going": { "boot": "one", "at": 0.0, "mode": m, "battery": 80.0 } }); assert!(found(&mut v, "two", HOUR, now)); assert_eq!(v["mode"], "off"); }
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test] fn an_empty_battery_is_no_fault() {
        assert!(sure(Some(80.0), 60.0, (Some(40.0), false)), "there is still something in it"); assert!(!sure(Some(80.0), 1.0, (Some(3.0), false))); assert!(sure(Some(80.0), 8.0, (Some(9.0), true))); assert!(!sure(Some(80.0), 30.0, (Some(90.0), true)), "charged meanwhile"); assert!(!sure(Some(80.0), -4.0, (Some(90.0), true)), "the clock was wrong"); assert!(!sure(None, 1.0, (None, true)), "somebody pulled the plug?");
        // once is nothing, twice in a row is not chance
        let g = json!({ "boot": "one", "at": 0.0, "mode": "s2idle", "battery": null }); let mut v = json!({ "going": g }); assert!(!found(&mut v, "two", HOUR, (None, true))); assert_eq!(v, json!({ "doubts": 1 })); v["going"] = g.clone(); assert!(found(&mut v, "two", HOUR, (None, true))); assert_eq!((&v["mode"], &v["doubts"]), (&json!("off"), &Value::Null));
        let d = dir("doubt"); let p = d.join("sleep.json"); keep(&p, "{\"doubts\":1}").unwrap(); going(&p, "one", 0.0, "s2idle", None).unwrap(); back(&p).unwrap(); assert_eq!(load(&p), json!({}), "it woke up in between"); let _ = std::fs::remove_dir_all(&d);
    }
    #[test] fn what_the_computer_says() {
        assert_eq!((chosen("s2idle [deep]").as_str(), chosen("[s2idle]").as_str(), chosen("").as_str()), ("deep", "s2idle", ""));
        let d = dir("power"); let put = |n: &str, l: &[(&str, &str)]| { std::fs::create_dir_all(d.join(n)).unwrap(); for (k, v) in l { std::fs::write(d.join(n).join(k), format!("{v}\n")).unwrap(); } }; assert_eq!(battery(&d), (None, false)); put("AC", &[("type", "Mains"), ("online", "1")]); assert_eq!(battery(&d), (None, true));
        // (the one of a mouse is not the one of the computer)
        put("hid", &[("type", "Battery"), ("scope", "Device"), ("capacity", "99")]); put("BAT0", &[("type", "Battery"), ("capacity", "41"), ("status", "Discharging")]); put("AC", &[("online", "0")]); assert_eq!(battery(&d), (Some(41.0), false)); let _ = std::fs::remove_dir_all(&d);
    }
}

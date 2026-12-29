//! The computer sleeps. Not every one wakes up again from every kind of sleep: that it went to
//! sleep is written down until somebody was seen at it again. One that had to be switched off by
//! force instead sleeps in another way from then on, or only turns its screen off.
use crate::{device, log};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::{fs, path::Path, time::Duration};

const STATE: &str = "/var/lib/astra/sleep.json";
const WAYS: &str = "/sys/power/mem_sleep";
fn text(p: impl AsRef<Path>) -> String { fs::read_to_string(p).unwrap_or_default().trim().to_string() }
fn load() -> Value { serde_json::from_str(&text(STATE)).ok().filter(Value::is_object).unwrap_or_else(|| json!({})) }
fn save(v: &Value) { let t = format!("{STATE}.new"); let _ = fs::create_dir_all("/var/lib/astra"); if fs::write(&t, format!("{v}\n")).is_ok() && fs::rename(&t, STATE).is_ok() { unsafe { libc::sync(); } } }
fn boot() -> String { text("/proc/sys/kernel/random/boot_id") }
/// How full the battery of the computer itself is.
fn battery() -> Option<f64> { fs::read_dir("/sys/class/power_supply").ok()?.flatten().map(|e| e.path()).filter(|p| text(p.join("type")) == "Battery" && text(p.join("scope")) != "Device").find_map(|p| text(p.join("capacity")).parse::<f64>().ok()).map(|n| n / 100.0) }
/// "s2idle [deep]": the ways there are, and the one that is used.
fn ways(t: &str) -> (Vec<String>, String) { let l: Vec<String> = t.split_whitespace().map(|w| w.trim_matches(['[', ']']).to_string()).collect(); let on = t.split_whitespace().find(|w| w.starts_with('[')).map(|w| w.trim_matches(['[', ']']).to_string()).or(l.first().cloned()).unwrap_or_else(|| "s2idle".into()); (if l.is_empty() { vec![on.clone()] } else { l }, on) }
fn bad(s: &Value) -> Vec<String> { s["bad"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(Into::into)).collect() }
/// The one that is used now, unless it never came back from it.
fn choose(l: &[String], on: &str, bad: &[String]) -> Option<String> { let ok = |w: &&String| !bad.contains(*w); l.iter().find(|w| *w == on).filter(ok).or(l.iter().rev().find(ok)).cloned() }
/// At the start: did it wake up the last time? A battery that ran out meanwhile says nothing about that, and where there is
/// none it may have been the mains: only the second time counts there.
fn judge(s: &mut Value, boot: &str, now: Option<f64>) -> bool {
    if !s["asleep"].is_object() || s["asleep"]["boot"] == boot { return false; } let a = s["asleep"].take(); let way = a["way"].as_str().unwrap_or("").to_string(); if way.is_empty() { return true; }
    let need = match (a["battery"].as_f64(), now) { (Some(t), Some(n)) if n < t - 0.3 || n < 0.08 => return true, (Some(_), None) => return true, (Some(_), _) => 1, _ => 2 }; let n = s["times"][&way].as_u64().unwrap_or(0) + 1; if !s["times"].is_object() { s["times"] = json!({}); } s["times"][&way] = n.into();
    if n >= need { let mut b = bad(s); if !b.contains(&way) { b.push(way); s["bad"] = b.into(); s["word"] = true.into(); } } true
}
pub fn begin() {
    let mut s = load(); if judge(&mut s, &boot(), battery()) { log(&format!("sleep: it did not wake up the last time: {s}")); save(&s); }
    let (l, on) = ways(&text(WAYS)); if let Some(w) = choose(&l, &on, &bad(&s)).filter(|w| *w != on) { log(&format!("sleep: {w} instead of {on}")); let _ = fs::write(WAYS, w); }
}
/// What is to be said about it, once: the way it sleeps from now on, or "none".
pub fn word() -> Value { let mut s = load(); if s["word"] != true { return Value::Null; } s["word"] = Value::Null; save(&s); let (l, on) = ways(&text(WAYS)); choose(&l, &on, &bad(&s)).unwrap_or_else(|| "none".into()).into() }
/// Somebody works at it, or has it switched off as it should be: it did wake up.
pub fn seen() { let mut s = load(); if s["asleep"].is_object() { if let Some(w) = s["asleep"]["way"].as_str().map(String::from) { if s["times"].is_object() { s["times"][&w] = 0.into(); } } s["asleep"] = Value::Null; save(&s); } }
/// How often it slept, and how often it tried to in vain.
fn count() -> (u64, u64) { let g = |k: &str| text(format!("/sys/power/suspend_stats/{k}")).parse().unwrap_or(0); (g("success"), g("fail")) }
fn shut() -> bool { fs::read_dir("/proc/acpi/button/lid").into_iter().flatten().flatten().any(|e| text(e.path().join("state")).ends_with("closed")) }
/// The keyboard of a laptop wakes it, as people expect; not while the lid lies on it.
fn keys(on: bool) { for e in fs::read_dir("/sys/bus/serio/devices").into_iter().flatten().flatten() { let p = e.path(); if text(p.join("description")).contains("KBD") { let _ = fs::write(p.join("power/wakeup"), if on { "enabled" } else { "disabled" }); } } }
pub fn go() -> Result<Value, String> { static BUSY: AtomicBool = AtomicBool::new(false); if BUSY.swap(true, SeqCst) { return Ok(Value::Null); } let r = nap(); BUSY.store(false, SeqCst); r }
fn nap() -> Result<Value, String> {
    let (l, on) = ways(&text(WAYS)); let mut s = load(); let Some(way) = choose(&l, &on, &bad(&s)) else { return Err("dark".into()) }; if way != on { let _ = fs::write(WAYS, &way); }
    keys(!shut()); let light: Vec<_> = fs::read_dir("/sys/class/backlight").into_iter().flatten().flatten().map(|e| e.path().join("brightness")).map(|p| (text(&p), p)).collect(); let was = count();
    let keep = !device::live(); if keep { s["asleep"] = json!({ "way": way, "battery": battery(), "boot": boot() }); save(&s); }
    let asked = std::process::Command::new("loginctl").arg("suspend").stdin(std::process::Stdio::null()).output(); if !asked.is_ok_and(|o| o.status.success()) { fs::write("/sys/power/state", "mem\n").map_err(|e| { if keep { seen(); } e.to_string() })?; }
    // (this clock may stand still meanwhile, or go on)
    let t = std::time::Instant::now(); while count() == was && t.elapsed() < Duration::from_secs(25) { std::thread::sleep(Duration::from_millis(100)); } std::thread::sleep(Duration::from_millis(300)); let is = count();
    for (v, p) in light { if v != "0" && text(&p) != v { let _ = fs::write(&p, v); } } let ok = is.0 > was.0; log(&format!("sleep: {way}, {}", if ok { "awake again" } else { "it did not sleep" })); if keep && !ok { seen(); } Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn after(s: &mut Value, way: &str, was: Option<f64>, now: Option<f64>) { s["asleep"] = json!({ "way": way, "battery": was, "boot": "a" }); assert!(judge(s, "b", now)); }
    #[test] fn what_it_never_woke_from_is_not_used_again() {
        let (l, on) = ways("s2idle [deep]"); assert_eq!((l.len(), on.as_str()), (2, "deep")); assert_eq!(ways("[s2idle]"), (vec!["s2idle".into()], "s2idle".into())); assert_eq!(ways("").1, "s2idle");
        let mut s = json!({}); assert!(!judge(&mut s, "b", None)); assert_eq!(choose(&l, &on, &bad(&s)).as_deref(), Some("deep")); after(&mut s, "deep", Some(0.8), Some(0.75)); assert_eq!(s["word"], true); assert_eq!(choose(&l, &on, &bad(&s)).as_deref(), Some("s2idle")); after(&mut s, "s2idle", Some(0.8), Some(0.8)); assert_eq!(choose(&l, &on, &bad(&s)), None);
    }
    #[test] fn an_empty_battery_or_the_mains_are_no_fault_of_it() {
        let mut s = json!({}); after(&mut s, "deep", Some(0.8), Some(0.1)); after(&mut s, "deep", Some(0.1), Some(0.03)); after(&mut s, "deep", Some(0.5), None); assert!(bad(&s).is_empty()); after(&mut s, "deep", None, None); assert!(bad(&s).is_empty()); after(&mut s, "deep", None, None); assert_eq!(bad(&s), ["deep"]);
        // the system itself only started anew: it is still the same sleep
        s["asleep"] = json!({ "way": "s2idle", "boot": "a" }); assert!(!judge(&mut s, "a", None)); assert!(s["asleep"].is_object());
    }
}

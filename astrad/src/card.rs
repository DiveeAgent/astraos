//! The kernel's driver for the graphics card: whether it stays, and whether one
//! that starts on request only is to be tried (FreeTNU: gfx-driver.sh, /etc/gfx.conf).
use crate::log;
use serde_json::{json, Value};
use std::path::Path;

/// What the system remembers of the driver, each with the name of the kernel: `trying` until somebody
/// has worked at the screen, then `good`; `again` when nobody did: one start without it, then one more
/// try; with `bad` or `loading` the next start goes without it.
pub const STATE: &str = "/var/lib/gfx";
const CHOICES: &str = "/etc/gfx.conf";
fn text(p: &Path) -> String { std::fs::read_to_string(p).unwrap_or_default().trim().to_string() }
fn kernel() -> String { text("/proc/sys/kernel/osrelease".as_ref()) }
fn sync() { unsafe { libc::sync(); } }

/// The desktop has seen how pictures appear.
pub fn said(d: &Path, good: bool) -> Result<Value, String> { said_of(d, good, &kernel()) }
fn said_of(d: &Path, good: bool, k: &str) -> Result<Value, String> {
    let is = |f: &str| text(&d.join(f)) == k; if k.is_empty() || !is("trying") && (good || !is("good")) { return Ok(Value::Null); } let (yes, no) = if good { ("good", ["trying", "bad"]) } else { ("bad", ["trying", "good"]) };
    std::fs::write(d.join(yes), format!("{k}\n")).map_err(|e| e.to_string())?; for f in no { let _ = std::fs::remove_file(d.join(f)); } sync(); log(if good { "graphics: the driver of the card is good" } else { "graphics: pictures do not appear; the next start goes without the driver of the card" }); Ok(Value::Null)
}
/// The driver of this card that starts on request, if it is such a one: its name, whether it is asked for, and whether it runs.
fn on_request(gpu: &str, choices: &str) -> Option<(String, bool, bool)> {
    let v = |k: &str| gpu.lines().find_map(|l| l.strip_prefix(k)).map(str::trim); let n = v("on-request:")?.split_whitespace().next()?.to_string(); let on = asked(choices, &n); let runs = v("drivers:").unwrap_or("").split_whitespace().any(|d| d == n); Some((n, on, runs))
}
fn asked(choices: &str, n: &str) -> bool { choices.lines().filter_map(|l| l.split('#').next()?.split_once('=')).filter(|(k, _)| k.trim() == n).next_back().is_some_and(|(_, v)| v.trim() == "on") }
pub fn look() -> Value { let g = text("/proc/driver/gpu".as_ref()); match on_request(&g, &text(CHOICES.as_ref())) { Some((n, on, runs)) => json!({ "name": n, "on": on, "runs": runs, "failed": on && !runs && given_up(STATE.as_ref(), &kernel()) }), None if !works(&g) && given_up(STATE.as_ref(), &kernel()) => json!({ "name": GIVEN_UP, "on": false, "runs": false, "failed": true }), None => Value::Null } }
/// Any other driver that was left off, because nobody was seen at the screen after its first start.
const GIVEN_UP: &str = "driver";
fn works(gpu: &str) -> bool { gpu.lines().find_map(|l| l.strip_prefix("drivers:")).unwrap_or("").split_whitespace().any(|d| d != "simpledrm" && d != "none") }
fn given_up(d: &Path, k: &str) -> bool { !k.is_empty() && ["bad", "trying", "again", "loading"].iter().any(|f| text(&d.join(f)) == k) }
/// Somebody has done something that nobody does without seeing the screen: an account was made, a password was right.
pub fn seen() { let _ = said(STATE.as_ref(), true); }
/// The choices with this one in them.
fn with(choices: &str, n: &str, on: bool) -> String { let mut s: String = choices.lines().filter(|l| l.split('#').next().and_then(|l| l.split_once('=')).is_none_or(|(k, _)| k.trim() != n)).map(|l| format!("{l}\n")).collect(); if on { s += &format!("{n}=on\n"); } s }
/// Try it at the next start, or no more. What was remembered of an earlier try is forgotten.
pub fn want(on: bool) -> Result<Value, String> {
    let c = text(CHOICES.as_ref()); let one = on_request(&text("/proc/driver/gpu".as_ref()), &c); if one.is_none() && look().is_null() { return Err("This graphics card has no such driver".into()); }
    if let Some((n, ..)) = &one { let new = format!("{CHOICES}.new"); std::fs::write(&new, with(&c, n, on)).and_then(|_| std::fs::rename(&new, CHOICES)).map_err(|e| e.to_string())?; }
    if on { for f in ["bad", "trying", "again", "loading"] { let _ = std::fs::remove_file(Path::new(STATE).join(f)); } } sync(); log(&format!("graphics: {} {}", one.map_or(GIVEN_UP.into(), |o| o.0), if on { "is tried at the next start" } else { "stays off" })); Ok(look())
}

#[cfg(test)]
mod tests {
    use super::*;
    const GPU: &str = "display: 1002:15d8\ndrivers: simpledrm\npolicy: auto\non-request: amdgpu off\n";
    #[test] fn a_driver_on_request_is_found_and_chosen() {
        assert_eq!(on_request(GPU, ""), Some(("amdgpu".into(), false, false))); assert_eq!(on_request("drivers: i915\npolicy: auto\n", "amdgpu=on"), None); assert_eq!(on_request(&GPU.replace("simpledrm", "simpledrm amdgpu"), "amdgpu=on # try\n"), Some(("amdgpu".into(), true, true)));
        let c = with("# mine\nradeon=on\namdgpu=off\n", "amdgpu", true); assert_eq!(c, "# mine\nradeon=on\namdgpu=on\n"); assert!(asked(&c, "amdgpu") && asked(&c, "radeon")); assert_eq!(with(&c, "amdgpu", false), "# mine\nradeon=on\n"); assert!(!asked("#amdgpu=on", "amdgpu"));
    }
    #[test] fn a_driver_that_was_left_off_can_be_tried_again() {
        let d = std::env::temp_dir().join(format!("astra-card-off-{}", std::process::id())); let _ = std::fs::create_dir_all(&d); assert!(!given_up(&d, "0.7.0")); std::fs::write(d.join("trying"), "0.7.0\n").unwrap(); assert!(given_up(&d, "0.7.0") && !given_up(&d, "0.7.1") && !given_up(&d, "")); let _ = std::fs::remove_dir_all(&d);
        assert!(!works("display: 8086:591c\ndrivers: simpledrm\n") && works("drivers: simpledrm i915\n") && !works(""));
    }
    #[test] fn what_the_screen_showed_is_remembered_for_this_kernel() {
        let d = std::env::temp_dir().join(format!("astra-card-{}", std::process::id())); let _ = std::fs::create_dir_all(&d); let has = |f: &str| text(&d.join(f)); let put = |f: &str, k: &str| std::fs::write(d.join(f), k).unwrap();
        // nothing on trial: nothing to say
        said_of(&d, true, "0.5.21").unwrap(); said_of(&d, false, "0.5.21").unwrap(); assert!(has("good").is_empty() && has("bad").is_empty());
        put("trying", "0.5.21\n"); said_of(&d, true, "0.5.21").unwrap(); assert_eq!((has("good").as_str(), has("trying").as_str()), ("0.5.21", "")); said_of(&d, false, "0.5.21").unwrap(); assert_eq!((has("bad").as_str(), has("good").as_str()), ("0.5.21", ""));
        // of another kernel
        put("trying", "0.5.20\n"); said_of(&d, true, "0.5.22").unwrap(); assert_eq!(has("trying"), "0.5.20"); let _ = std::fs::remove_dir_all(&d);
    }
}

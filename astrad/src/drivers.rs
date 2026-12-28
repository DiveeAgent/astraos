//! The parts of this computer and what drives them: what works, what does not, and
//! which drivers can be had besides those that every computer has. What somebody
//! chooses is fetched in the background, also after a restart in the middle of it.
use crate::log;
use ground::parts::{self, Net, Pci};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Mutex;

/// What is still to be fetched, and what came of the rest.
const LIST: &str = "/var/lib/astra/drivers.json";
pub const NVIDIA: &str = "nvidia-driver";

fn read(p: &str) -> String { std::fs::read_to_string(p).unwrap_or_default() }
/// Is it installed? (The list says by which file that is seen.)
pub fn have(pack: &str) -> bool { packs().iter().find(|p| p["pack"] == pack).and_then(|p| p["has"].as_str().map(|f| Path::new(f).exists())).unwrap_or(false) }
fn packs() -> Vec<Value> { serde_json::from_str(&read("/System/Library/Astra/linux/packs.json")).unwrap_or_default() }

fn maker(v: u16) -> &'static str { match v { 0x8086 => "Intel", 0x10de => "NVIDIA", 0x1002 | 0x1022 => "AMD", 0x10ec | 0x0bda => "Realtek", 0x14c3 | 0x0e8d => "MediaTek", 0x168c | 0x17cb | 0x1969 | 0x0cf3 => "Qualcomm Atheros", 0x14e4 | 0x0a5c => "Broadcom", 0x1814 | 0x148f => "Ralink", 0x11ab | 0x1b4b => "Marvell", 0x1d6a => "Aquantia", 0x15ad => "VMware", 0x1af4 => "Virtio", 0x1234 | 0x1b36 => "QEMU", 0x80ee => "VirtualBox", 0x1414 => "Microsoft", 0x106b => "Apple", _ => "" } }
/// "GM107M [GeForce GTX 860M]" is known to people by what is in the brackets.
fn card(maker: &str, name: &str) -> String { let n = match name.split_once('[') { Some((_, r)) => r.split(']').next().unwrap_or(r), None => name }.trim(); let n = n.split(" / ").next().unwrap_or(n); if n.is_empty() { format!("{maker} Graphics").trim().into() } else if n.to_lowercase().starts_with(&maker.to_lowercase()) { n.into() } else { format!("{maker} {n}").trim().into() } }

/// The graphics cards. `basic`: the drivers were left out at this start.
fn screens(bus: &[Pci], name: &dyn Fn(&Pci) -> String, choice: &Value, fits: &dyn Fn(u16) -> Option<Value>, have: &dyn Fn(&str) -> bool) -> Vec<Value> {
    let all: Vec<&Pci> = bus.iter().filter(|d| d.graphics()).collect();
    all.iter().map(|d| {
        let main = d.first || all.len() == 1; let state = match d.by.as_str() { "" if !main => "idle", "" | "simple-framebuffer" => "basic", _ => "good" }; let mut o = json!({ "kind": "graphics", "name": card(maker(d.maker), &name(d)), "id": d.number(), "by": d.by, "state": state });
        if let Some(n) = fits(d.id).filter(|_| d.maker == 0x10de) { o["can"] = json!({ "pack": NVIDIA, "on": have(NVIDIA), "best": true, "size": n["size"] }); } else if main && choice["name"].is_string() { o["can"] = json!({ "card": choice["name"], "on": choice["on"], "failed": choice["failed"], "try": true }); } o
    }).collect()
}
/// The network cards: those of the bus, and what else is one.
fn nets(bus: &[Pci], nets: &[Net], usb: &dyn Fn(&Path) -> String) -> Vec<Value> {
    let one = |air: bool, v: u16, id: String, state: &str| json!({ "kind": if air { "wifi" } else { "ethernet" }, "name": format!("{} {}", maker(v), if air { "Wi-Fi" } else { "Ethernet" }).trim(), "id": id, "state": state }); let mut o = vec![]; let mut seen = vec![];
    for d in bus.iter().filter(|d| d.class >> 8 == 2) { let n = nets.iter().find(|n| n.at.to_string_lossy().contains(&format!("/{}", d.at))); if let Some(n) = n { seen.push(n.name.clone()); } o.push(one(d.class == 0x280 || n.is_some_and(|n| n.air), d.maker, d.number(), if n.is_some() { "good" } else if !d.by.is_empty() { "failed" } else { "none" })); }
    // (a phone that shares its network is none of the parts of this computer)
    for n in nets.iter().filter(|n| !seen.contains(&n.name) && (n.air || !n.at.to_string_lossy().contains("/usb"))) { let id = usb(&n.at); if bus.iter().any(|d| d.class >> 8 == 2 && n.at.to_string_lossy().contains(&format!("/{}", d.at))) { continue; } o.push(one(n.air, u16::from_str_radix(id.split(':').next().unwrap_or(""), 16).unwrap_or(0), id, "good")); } o
}
/// The number of the device on USB that this is a part of.
fn number(at: &Path) -> String { at.ancestors().take(3).find_map(|d| { let g = |k: &str| std::fs::read_to_string(d.join(k)).ok().map(|t| t.trim().to_string()); Some(format!("{}:{}", g("idVendor")?, g("idProduct")?)) }).unwrap_or_default() }

pub fn look() -> Value {
    let b = parts::bus(); let ids = parts::names(); let mut v = screens(&b, &|d| parts::called(&ids, d.maker, d.id).unwrap_or_default(), &crate::card::look(), &crate::nvidia::fits, &have); v.extend(nets(&b, &parts::nets(), &number));
    // (a computer may have several: the graphics card's own is for its cable)
    if let Some(d) = b.iter().find(|d| matches!(d.class, 0x401 | 0x403 | 0x480)) { let on = std::fs::read_dir("/dev/snd").into_iter().flatten().flatten().any(|e| { let n = e.file_name(); let n = n.to_string_lossy(); n.starts_with("pcm") && n.ends_with('p') }); v.push(json!({ "kind": "sound", "name": format!("{} Audio", maker(d.maker)).trim(), "id": d.number(), "state": if on { "good" } else { "none" } })); }
    let more: Vec<Value> = packs().iter().filter(|p| p["driver"] == true && (p["only"].is_null() || p["only"] == std::env::consts::ARCH)).filter_map(|p| Some(json!({ "pack": p["pack"], "name": p["name"], "about": p["about"], "size": p["size"], "on": have(p["pack"].as_str()?) }))).collect();
    json!({ "parts": v, "more": more, "work": state() })
}

/// What is under way: {left: [..], failed: {pack: why}, done: [..], restart, now: {pack, part}}.
pub fn state() -> Value { let mut l = list(LIST); if RUNS.load(SeqCst) { l["now"] = NOW.lock().unwrap_or_else(|e| e.into_inner()).clone(); } l }
fn list(f: &str) -> Value { let v: Value = serde_json::from_str(&read(f)).unwrap_or_default(); json!({ "left": v["left"].as_array().cloned().unwrap_or_default(), "failed": v["failed"].as_object().cloned().unwrap_or_default(), "done": v["done"].as_array().cloned().unwrap_or_default(), "restart": v["restart"] == true }) }
fn keep(f: &str, v: &Value) { let n = format!("{f}.new"); let _ = std::fs::create_dir_all(Path::new(f).parent().unwrap()); if std::fs::write(&n, v.to_string()).is_ok() { let _ = std::fs::rename(&n, f); } }
static RUNS: AtomicBool = AtomicBool::new(false);
static NOW: Mutex<Value> = Mutex::new(Value::Null);
static FILE: Mutex<()> = Mutex::new(());
fn change(f: &str, with: impl FnOnce(&mut Value)) -> Value { let _g = FILE.lock().unwrap_or_else(|e| e.into_inner()); let mut l = list(f); with(&mut l); keep(f, &l); l }

/// These are to be fetched, and nothing else any more. `card`: a driver that starts on request, or no more.
pub fn want(w: &Value) -> Result<Value, String> {
    if let Some(on) = w["card"].as_bool() { crate::card::want(on)?; change(LIST, |l| l["restart"] = on.into()); }
    if let Some(p) = w["packs"].as_array() { let all = packs(); let p: Vec<Value> = p.iter().filter(|n| all.iter().any(|x| &x["pack"] == *n) && !have(n.as_str().unwrap_or("/"))).cloned().collect(); log(&format!("drivers: wanted: {p:?}")); change(LIST, |l| { l["left"] = p.into(); l["failed"] = json!({}); }); later(0); }
    Ok(state())
}
/// Somebody has read what came of it.
pub fn seen() -> Result<Value, String> { change(LIST, |l| { l["done"] = json!([]); l["failed"] = json!({}); l["restart"] = false.into(); }); Ok(state()) }
/// The computer has started: what was there before is in use by now.
pub fn begin() { if Path::new(LIST).exists() { change(LIST, |l| { l["done"] = json!([]); l["restart"] = false.into(); }); } if crate::nvidia::old() { change(LIST, |l| if let Some(a) = l["left"].as_array_mut() { if !a.iter().any(|x| x == NVIDIA) { a.push(NVIDIA.into()); } }); } later(45); }
/// What is left is fetched, after so many seconds.
pub fn later(wait: u64) {
    if list(LIST)["left"].as_array().is_none_or(|l| l.is_empty()) || RUNS.swap(true, SeqCst) { return; }
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(wait));
        fetch(LIST, &|n, say| if have(n) && !(n == NVIDIA && crate::nvidia::old()) { Ok(Value::Null) } else { crate::work::fetch(n, say) }, &|k| std::thread::sleep(std::time::Duration::from_secs(20 * k))); RUNS.store(false, SeqCst); *NOW.lock().unwrap_or_else(|e| e.into_inner()) = Value::Null;
        // (one that was chosen just as the last was done)
        later(0);
    });
}
const TRIES: u64 = 6;
fn fetch(f: &str, get: &dyn Fn(&str, &mut dyn FnMut(Value)) -> Result<Value, String>, rest: &dyn Fn(u64)) {
    let mut tries = 0;
    while let Some(n) = list(f)["left"][0].as_str().map(String::from) {
        *NOW.lock().unwrap_or_else(|e| e.into_inner()) = json!({ "pack": n, "part": Value::Null });
        let r = get(&n, &mut |v| { let mut g = NOW.lock().unwrap_or_else(|e| e.into_inner()); if !v["part"].is_null() { g["part"] = v["part"].clone(); } });
        let end = match r { Ok(_) => None, Err(e) => { tries += 1; log(&format!("drivers: {n}, try {tries}: {e}")); if tries < TRIES { rest(tries); continue; } Some(e) } }; tries = 0;
        // (what is wanted may have changed meanwhile)
        change(f, |l| { if let Some(a) = l["left"].as_array_mut() { a.retain(|x| *x != n.as_str()); } match &end { None => { log(&format!("drivers: {n} is installed")); if let Some(a) = l["done"].as_array_mut() { a.push(n.clone().into()); } if n == NVIDIA { l["restart"] = true.into(); } } Some(e) => l["failed"][&n] = e.clone().into() } });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pci(at: &str, class: u32, maker: u16, id: u16, by: &str, first: bool) -> Pci { Pci { at: at.into(), class, maker, id, by: by.into(), first } }
    fn fits(i: u16) -> Option<Value> { (i >= 0x1340).then(|| json!({ "size": 5 })) }
    #[test] fn two_graphics_cards() {
        let b = [pci("0000:00:02.0", 0x300, 0x8086, 0x0416, "i915", true), pci("0000:01:00.0", 0x302, 0x10de, 0x1392, "", false)]; let name = |d: &Pci| if d.maker == 0x10de { "GM107M [GeForce GTX 860M]".to_string() } else { "4th Gen Core Processor Integrated Graphics Controller".into() };
        let v = screens(&b, &name, &Value::Null, &fits, &|_| false); assert_eq!((v[0]["name"].as_str(), v[0]["state"].as_str()), (Some("Intel 4th Gen Core Processor Integrated Graphics Controller"), Some("good"))); assert_eq!((v[1]["name"].as_str(), v[1]["state"].as_str()), (Some("NVIDIA GeForce GTX 860M"), Some("idle"))); assert!(v[0]["can"].is_null()); assert_eq!(v[1]["can"], json!({ "pack": NVIDIA, "on": false, "best": true, "size": 5 }));
        // (one from before 2014 has the driver from Linux, and no other)
        let v = screens(&[pci("0000:01:00.0", 0x300, 0x10de, 0x11a0, "nouveau", true)], &name, &Value::Null, &fits, &|_| false); assert!(v[0]["can"].is_null() && v[0]["state"] == "good");
    }
    #[test] fn one_that_was_left_out() { let v = screens(&[pci("0000:04:00.0", 0x300, 0x1002, 0x15d8, "", false)], &|_| String::new(), &json!({ "name": "driver", "on": false, "failed": true }), &fits, &|_| false); assert_eq!((v[0]["name"].as_str(), v[0]["state"].as_str()), (Some("AMD Graphics"), Some("basic"))); assert_eq!(v[0]["can"], json!({ "card": "driver", "on": false, "failed": true, "try": true })); }
    #[test] fn the_networks() {
        let b = [pci("0000:00:19.0", 0x200, 0x8086, 0x10d3, "e1000e", false), pci("0000:03:00.0", 0x280, 0x10ec, 0xc822, "rtw_8822ce", false), pci("0000:04:00.0", 0x280, 0x14e4, 0x4365, "", false), pci("0000:00:1f.0", 0x601, 0x8086, 1, "lpc", false)]; let net = |n: &str, air: bool, at: &str| Net { name: n.into(), air, at: at.into() };
        let l = [net("enp0s25", false, "/sys/devices/pci0000:00/0000:00:19.0"), net("wlx00", true, "/sys/devices/pci0000:00/0000:00:14.0/usb1/1-3/1-3:1.0"), net("usb0", false, "/sys/devices/pci0000:00/0000:00:14.0/usb1/1-4/1-4:1.0")];
        let v = nets(&b, &l, &|_| "0bda:8179".into()); let s: Vec<(&str, &str)> = v.iter().map(|x| (x["name"].as_str().unwrap(), x["state"].as_str().unwrap())).collect(); assert_eq!(s, [("Intel Ethernet", "good"), ("Realtek Wi-Fi", "failed"), ("Broadcom Wi-Fi", "none"), ("Realtek Wi-Fi", "good")]);
    }
    #[test] fn one_after_the_other_until_it_works() {
        let f = std::env::temp_dir().join(format!("astra-drivers-{}.json", std::process::id())).display().to_string(); let _ = std::fs::remove_file(&f); change(&f, |l| l["left"] = json!(["a", "b", "c"])); let n = std::cell::RefCell::new(vec![]);
        fetch(&f, &|p, say| { say(json!({ "text": "x", "part": 0.5 })); n.borrow_mut().push(p.to_string()); match (p, n.borrow().len()) { ("a", x) if x < 3 => Err("no network".into()), ("b", _) => Err("broken".into()), _ => Ok(Value::Null) } }, &|_| {});
        let l = list(&f); assert_eq!(l, json!({ "left": [], "failed": { "b": "broken" }, "done": ["a", "c"], "restart": false })); assert_eq!(n.borrow().iter().filter(|x| *x == "b").count(), TRIES as usize); let _ = std::fs::remove_file(&f);
    }
}

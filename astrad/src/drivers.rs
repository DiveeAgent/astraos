//! The parts of this computer and what drives them: what works, what does not, and
//! which drivers can be had besides those that every computer has. What somebody
//! chooses is fetched in the background, also after a restart in the middle of it.
use crate::log;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Mutex;

/// What is still to be fetched, and what came of the rest.
const LIST: &str = "/var/lib/astra/drivers.json";
/// NVIDIA's own driver is for the cards since the GTX 16 and RTX 20; the driver from Linux for those before.
const NEW: u16 = 0x1e00;
pub const NVIDIA: &str = "nvidia-driver";
pub const NOUVEAU: &str = "nouveau-firmware";

fn read(p: &str) -> String { std::fs::read_to_string(p).unwrap_or_default() }
pub fn have(pack: &str) -> bool { Path::new("/var/tpkg/installed").join(pack).exists() }

/// One device of the PCI bus.
struct Pci { at: String, class: u32, maker: u16, id: u16 }
fn bus() -> Vec<Pci> {
    let mut v: Vec<Pci> = std::fs::read_dir("/sys/bus/pci/devices").into_iter().flatten().flatten().filter_map(|e| {
        let n = |k: &str| u32::from_str_radix(std::fs::read_to_string(e.path().join(k)).ok()?.trim().trim_start_matches("0x"), 16).ok();
        Some(Pci { at: e.file_name().to_string_lossy().trim_start_matches("0000:").into(), class: n("class")? >> 8, maker: n("vendor")? as u16, id: n("device")? as u16 })
    }).collect(); v.sort_by(|a, b| a.at.cmp(&b.at)); v
}
fn maker(v: u16) -> &'static str { match v { 0x8086 => "Intel", 0x10de => "NVIDIA", 0x1002 | 0x1022 => "AMD", 0x10ec | 0x0bda => "Realtek", 0x14c3 | 0x0e8d => "MediaTek", 0x168c | 0x17cb | 0x1969 | 0x0cf3 => "Qualcomm Atheros", 0x14e4 | 0x0a5c => "Broadcom", 0x1814 | 0x148f => "Ralink", 0x11ab | 0x1b4b => "Marvell", 0x1d6a => "Aquantia", 0x15ad => "VMware", 0x1af4 => "Virtio", 0x1234 | 0x1b36 => "QEMU", 0x80ee => "VirtualBox", 0x1414 => "Microsoft", 0x106b => "Apple", _ => "" } }
/// `key=value` and `key="two words"` of a line.
fn field<'a>(l: &'a str, k: &str) -> &'a str { let Some((_, r)) = l.split_once(&format!(" {k}=")) else { return "" }; match r.strip_prefix('"') { Some(q) => q.split('"').next().unwrap_or(""), None => r.split(' ').next().unwrap_or("") } }
/// "Maxwell GM107 (GeForce GTX 750, 800M/900M series)" is known to people by what is in the brackets.
fn card(maker: &str, family: &str) -> String { let f = match family.split_once('(').map(|x| x.1.trim_end_matches(')')) { Some(x) if maker == "NVIDIA" => x, _ => family }; if f.is_empty() || f == "?" { format!("{maker} Graphics").trim().into() } else if f.to_lowercase().starts_with(&maker.to_lowercase()) { f.into() } else if maker == "Intel" { format!("Intel Graphics ({})", f.split(" (").next().unwrap()) } else { format!("{maker} {f}").trim().into() } }

/// The graphics cards, from what the kernel says of them, and of `names` (invidio) the name of each.
fn screens(gpu: &str, names: &[(String, String)], choice: &Value, have: &dyn Fn(&str) -> bool) -> Vec<Value> {
    let all: Vec<&str> = gpu.lines().filter(|l| l.starts_with("gpu: ")).collect();
    all.iter().map(|l| {
        let at = l.split(' ').nth(1).unwrap_or(""); let id = field(l, "id"); let (v, d) = id.split_once(':').map_or((0, 0), |(a, b)| (u16::from_str_radix(a, 16).unwrap_or(0), u16::from_str_radix(b, 16).unwrap_or(0)));
        let main = field(l, "boot_display") == "1" || all.len() == 1; let by = field(l, "driver"); let m = maker(v); let name = names.iter().find(|n| at.ends_with(&n.0) || n.0.ends_with(at)).map_or(field(l, "family"), |n| n.1.as_str());
        let state = match by { "none" | "" if !main => "idle", "none" | "" | "simpledrm" => "basic", _ => "good" };
        let mut o = json!({ "kind": "graphics", "name": card(m, name), "id": id, "by": by, "state": state });
        // (the kernel starts the one from Linux only for the card that has the screen)
        if v == 0x10de && d >= NEW && cfg!(target_arch = "x86_64") { o["can"] = json!({ "pack": NVIDIA, "on": have(NVIDIA), "best": true }); }
        else if v == 0x10de && main && cfg!(target_arch = "x86_64") { o["can"] = json!({ "pack": NOUVEAU, "on": have(NOUVEAU), "try": true }); }
        else if main && choice["name"].is_string() { o["can"] = json!({ "card": choice["name"], "on": choice["on"], "failed": choice["failed"], "try": true }); }
        o
    }).collect()
}

/// The network cards: `net` is what the kernel says of those that work, `known` the wireless ones it knows.
fn nets(bus: &[Pci], net: &str, known: &str) -> Vec<Value> {
    let one = |air: bool, v: u16, id: String, state: &str| json!({ "kind": if air { "wifi" } else { "ethernet" }, "name": format!("{} {}", maker(v), if air { "Wi-Fi" } else { "Ethernet" }).trim(), "id": id, "state": state });
    let mut o = vec![]; let air = |id: &str| known.lines().any(|l| l.split('\t').nth(1) == Some(id));
    for d in bus.iter().filter(|d| d.class >> 8 == 2) {
        let id = format!("{:04x}:{:04x}", d.maker, d.id); let wifi = d.class == 0x280 || air(&id); let bad = net.lines().any(|l| l.starts_with(&format!("{id} at {}", d.at)) && l.contains("no interface"));
        let native = known.lines().any(|l| { let f: Vec<&str> = l.split('\t').collect(); f.len() > 5 && f[1] == id && f[5] == "native" }); o.push(one(wifi, d.maker, id, if !bad { "good" } else if native { "failed" } else { "none" }));
    }
    // (on USB: only what is wireless is known by its number)
    for l in known.lines().filter(|l| l.starts_with("usb\t")) { let f: Vec<&str> = l.split('\t').collect(); if f.len() < 6 { continue; } let v = u16::from_str_radix(f[1].split(':').next().unwrap_or(""), 16).unwrap_or(0); let on = net.lines().any(|l| l.contains(f[1]) && !l.contains("no interface")); o.push(one(true, v, f[1].into(), if on { "good" } else if f[5] == "native" { "failed" } else { "none" })); }
    o
}
/// The names that invidio has for the graphics cards, each with its place on the bus.
fn names() -> Vec<(String, String)> { std::process::Command::new("invidio").args(["drivers", "--tsv"]).output().map(|o| called(&String::from_utf8_lossy(&o.stdout))).unwrap_or_default() }
fn called(t: &str) -> Vec<(String, String)> { let mut v: Vec<(String, String)> = t.lines().filter_map(|l| { let mut f = l.split('\t'); let a = f.next()?; let n = f.nth(1)?; Some((a.into(), n.into())) }).collect(); v.dedup(); v }

pub fn look() -> Value {
    let b = bus(); let mut v = screens(&read("/proc/driver/gpu"), &names(), &crate::card::look(), &have); v.extend(nets(&b, &read("/proc/driver/net"), &read("/proc/wlandevs")));
    // (a computer may have several: the graphics card's own is for its cable)
    if let Some(d) = b.iter().find(|d| matches!(d.class, 0x401 | 0x403 | 0x480)) { let on = std::fs::read_dir("/dev/snd").into_iter().flatten().flatten().any(|e| { let n = e.file_name(); let n = n.to_string_lossy(); n.starts_with("pcm") && n.ends_with('p') }); v.push(json!({ "kind": "sound", "name": format!("{} Audio", maker(d.maker)).trim(), "id": format!("{:04x}:{:04x}", d.maker, d.id), "state": if on { "good" } else { "none" } })); }
    let more: Vec<Value> = packs().iter().filter(|p| p["driver"] == true && (p["only"].is_null() || p["only"] == std::env::consts::ARCH)).filter_map(|p| Some(json!({ "pack": p["pack"], "name": p["name"], "about": p["about"], "size": p["size"], "on": have(p["pack"].as_str()?) }))).collect();
    let size = |n: &str| packs().iter().find(|p| p["pack"] == n).map_or(Value::Null, |p| p["size"].clone()); for x in &mut v { if let Some(n) = x["can"]["pack"].as_str().map(String::from) { x["can"]["size"] = size(&n); } }
    json!({ "parts": v, "more": more, "work": state() })
}
fn packs() -> Vec<Value> { serde_json::from_str(&read("/System/Library/Astra/linux/packs.json")).unwrap_or_default() }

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
pub fn begin() { if Path::new(LIST).exists() { change(LIST, |l| { l["done"] = json!([]); l["restart"] = false.into(); }); later(45); } }
/// What is left is fetched, after so many seconds.
pub fn later(wait: u64) {
    if list(LIST)["left"].as_array().is_none_or(|l| l.is_empty()) || RUNS.swap(true, SeqCst) { return; }
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(wait));
        fetch(LIST, &|n, say| if have(n) { Ok(Value::Null) } else { crate::work::fetch(n, "", say) }, &|k| std::thread::sleep(std::time::Duration::from_secs(20 * k))); RUNS.store(false, SeqCst); *NOW.lock().unwrap_or_else(|e| e.into_inner()) = Value::Null;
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
        change(f, |l| { if let Some(a) = l["left"].as_array_mut() { a.retain(|x| *x != n.as_str()); } match &end { None => { log(&format!("drivers: {n} is installed")); if let Some(a) = l["done"].as_array_mut() { a.push(n.clone().into()); } if n == NVIDIA || n == NOUVEAU { l["restart"] = true.into(); } } Some(e) => l["failed"][&n] = e.clone().into() } });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const TWO: &str = "drivers: simpledrm i915\npolicy: auto\ngpu: 00:02.0 vendor=intel id=8086:0416 family=\"Haswell (Gen7.5)\" gen=7 boot_display=1 power=D0 driver=i915\ngpu: 01:00.0 vendor=nvidia id=10de:1392 family=\"Maxwell\" gen=0 boot_display=0 power=D0 driver=none\n";
    fn none(_: &str) -> bool { false }
    #[test] fn two_graphics_cards() {
        let n = called("00:02.0\tintel\tHaswell (Gen7.5)\ti915\tx\n01:00.0\tnvidia\tMaxwell GM107 (GeForce GTX 750, 800M/900M series)\tnouveau\ty\n01:00.0\tnvidia\tMaxwell GM107 (GeForce GTX 750, 800M/900M series)\tsoftware\ty\n"); assert_eq!(n.len(), 2);
        let v = screens(TWO, &n, &Value::Null, &none); assert_eq!((v[0]["name"].as_str(), v[0]["state"].as_str()), (Some("Intel Graphics (Haswell)"), Some("good"))); assert_eq!((v[1]["name"].as_str(), v[1]["state"].as_str()), (Some("NVIDIA GeForce GTX 750, 800M/900M series"), Some("idle")));
        // nothing is offered that would do nothing
        assert!(v[0]["can"].is_null() && v[1]["can"].is_null());
        // a newer one in a laptop: its maker's
        let v = screens(&TWO.replace("10de:1392", "10de:25a2"), &[], &Value::Null, &|p| p == NVIDIA); if cfg!(target_arch = "x86_64") { assert_eq!(v[1]["can"], json!({ "pack": NVIDIA, "on": true, "best": true })); }
    }
    #[test] fn the_only_card() {
        let one = "gpu: 01:00.0 vendor=nvidia id=10de:1392 family=\"Maxwell\" gen=0 boot_display=0 power=D0 driver=simpledrm\n"; let v = screens(one, &[], &Value::Null, &none); assert_eq!((v[0]["state"].as_str(), v[0]["name"].as_str()), (Some("basic"), Some("NVIDIA Maxwell"))); if cfg!(target_arch = "x86_64") { assert_eq!(v[0]["can"], json!({ "pack": NOUVEAU, "on": false, "try": true })); }
        let v = screens("gpu: 04:00.0 vendor=amd id=1002:15d8 family=\"Vega\" gen=0 boot_display=1 power=D0 driver=simpledrm\n", &[], &json!({ "name": "amdgpu", "on": false, "runs": false, "failed": false }), &none); assert_eq!(v[0]["can"], json!({ "card": "amdgpu", "on": false, "failed": false, "try": true }));
    }
    #[test] fn the_networks() {
        let b = [Pci { at: "00:02.0".into(), class: 0x200, maker: 0x8086, id: 0x10d3 }, Pci { at: "00:03.0".into(), class: 0x280, maker: 0x10ec, id: 0xc822 }, Pci { at: "00:04.0".into(), class: 0x280, maker: 0x14e4, id: 0x4365 }, Pci { at: "00:1f.0".into(), class: 0x601, maker: 0x8086, id: 1 }];
        let net = "em0: OpenBSD em 8086:10d3 at 00:02.0, 1000baseT full-duplex, link up 1000 Mbit/s\n10ec:c822 at 00:03.0: wireless, no interface\n14e4:4365 at 00:04.0: wireless, no interface\n"; let known = "# bus id location driver systems status firmware description\npci\t10ec:c822\t00:03.0\trtw88\tFreeBSD\tnative\trtw88-firmware\tRealtek\nusb\t0bda:8179\tusb port 3\trtwn\tOpenBSD\tnative\t-\tRealtek\n";
        let v = nets(&b, net, known); let s: Vec<(&str, &str)> = v.iter().map(|x| (x["name"].as_str().unwrap(), x["state"].as_str().unwrap())).collect(); assert_eq!(s, [("Intel Ethernet", "good"), ("Realtek Wi-Fi", "failed"), ("Broadcom Wi-Fi", "none"), ("Realtek Wi-Fi", "failed")]);
        let v = nets(&b, &net.replace("10ec:c822 at 00:03.0: wireless, no interface", "wlan0: Linux rtw88 10ec:c822 at 00:03.0, link up"), known); assert_eq!(v[1]["state"], "good");
    }
    #[test] fn one_after_the_other_until_it_works() {
        let f = std::env::temp_dir().join(format!("astra-drivers-{}.json", std::process::id())).display().to_string(); let _ = std::fs::remove_file(&f); change(&f, |l| l["left"] = json!(["a", "b", "c"])); let n = std::cell::RefCell::new(vec![]);
        fetch(&f, &|p, say| { say(json!({ "text": "x", "part": 0.5 })); n.borrow_mut().push(p.to_string()); match (p, n.borrow().len()) { ("a", x) if x < 3 => Err("no network".into()), ("b", _) => Err("broken".into()), _ => Ok(Value::Null) } }, &|_| {});
        let l = list(&f); assert_eq!(l, json!({ "left": [], "failed": { "b": "broken" }, "done": ["a", "c"], "restart": false })); assert_eq!(n.borrow().iter().filter(|x| *x == "b").count(), TRIES as usize); let _ = std::fs::remove_file(&f);
    }
}

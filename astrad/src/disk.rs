//! Disks: which there are, and what is done to them.
use crate::sock::Peer;
use serde_json::{json, Value};
use std::fs::File;
use std::os::fd::AsRawFd;
use std::process::{Command, Stdio};

type Out = Result<Value, String>;
fn text(p: &str) -> String { std::fs::read_to_string(p).unwrap_or_default().trim().to_string() }
fn undo(s: &str) -> String { s.replace("\\040", " ").replace("\\011", "\t").replace("\\134", "\\") }
/// What is mounted: the device and where.
fn mounts() -> Vec<(String, String)> { text("/proc/self/mounts").lines().filter_map(|l| { let mut f = l.split(' '); Some((undo(f.next()?), undo(f.next()?))) }).filter(|m| m.0.starts_with("/dev/")).map(|m| (std::fs::canonicalize(&m.0).map_or(m.0, |p| p.display().to_string()), m.1)).collect() }
/// The device of part `n` of a disk: sda1, nvme0n1p1.
pub fn node(disk: &str, n: u32) -> String { if disk.ends_with(|c: char| c.is_ascii_digit()) { format!("{disk}p{n}") } else { format!("{disk}{n}") } }
pub fn space(at: &str) -> Option<(u64, u64)> { let c = std::ffi::CString::new(at).ok()?; let mut s: libc::statvfs = unsafe { std::mem::zeroed() }; (unsafe { libc::statvfs(c.as_ptr(), &mut s) } == 0).then(|| (s.f_blocks as u64 * s.f_frsize as u64, s.f_bfree as u64 * s.f_frsize as u64)) }

/// The number that is printed on the disk itself.
fn serial(n: &str) -> String {
    let num = text(&format!("/sys/block/{n}/dev")); let u = text(&format!("/run/udev/data/b{num}")); let g = |k: &str| u.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").trim().to_string();
    [g("E:ID_SERIAL_SHORT="), text(&format!("/sys/block/{n}/device/serial")), text(&format!("/sys/block/{n}/serial"))].into_iter().find(|s| !s.is_empty() && s.chars().any(|c| c != '0')).unwrap_or_default()
}
/// What waits to be written to a slow disk may only fill a little of the
/// memory: with more, every other program that writes has to wait for it too.
fn gentle(n: &str) { for (k, v) in [("strict_limit", "1"), ("max_bytes", "50331648")] { let p = format!("/sys/block/{n}/bdi/{k}"); let now = text(&p); if !now.is_empty() && (k == "strict_limit" && now != v || k == "max_bytes" && now.parse::<u64>().is_ok_and(|b| b > 60 << 20)) { let _ = std::fs::write(&p, v); } } }
pub fn all() -> Vec<Value> {
    let mounts = mounts(); let from = text("/run/astra-live"); let mut v = vec![];
    let mut names: Vec<String> = std::fs::read_dir("/sys/block").into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into()).filter(|n: &String| !["loop", "ram", "zram", "sr", "fd", "dm-", "md"].iter().any(|p| n.starts_with(p))).collect(); names.sort();
    for n in names {
        let s = |k: &str| text(&format!("/sys/block/{n}/{k}")); let size = s("size").parse::<u64>().unwrap_or(0) * 512; if size == 0 { continue; } let ss = s("queue/logical_block_size").parse::<u64>().ok().filter(|v| matches!(v, 512 | 4096)).unwrap_or(512); let dev = format!("/dev/{n}"); let link = std::fs::canonicalize(format!("/sys/block/{n}")).map(|p| p.display().to_string()).unwrap_or_default();
        let way = if link.contains("/usb") { "usb" } else if n.starts_with("nvme") { "nvme" } else if n.starts_with("mmc") { "card" } else if n.starts_with("vd") { "virtual" } else { "ata" }; let model = s("device/model"); let model = model.trim_start_matches("ATA ").trim().to_string();
        if matches!(way, "usb" | "card") { gentle(&n); } let Ok(f) = File::open(&dev) else { continue }; let t = disks::table(&f, ss);
        let one = |dev: String, num: u32, start: u64, size: u64, kind: &str, name: &str, id: &str| { let fs = disks::probe(&f, start); let at: Vec<&String> = mounts.iter().filter(|m| m.0 == dev).map(|m| &m.1).collect(); let sp = at.first().and_then(|a| space(a)); json!({ "dev": dev, "num": num, "id": id, "start": start, "size": size, "role": disks::role(kind), "gpt": name, "name": if fs.label.is_empty() { name } else { &fs.label }, "label": fs.label, "fs": fs.kind, "uuid": fs.uuid, "at": at.first(), "used": sp.map(|s| s.0 - s.1), "free": sp.map(|s| s.1), "system": at.iter().any(|a| a.as_str() == "/" || a.starts_with("/boot") || a.starts_with("/System") || a.starts_with("/run/astra/")) }) };
        let mut parts: Vec<Value> = t.parts.iter().map(|p| one(node(&dev, p.num), p.num, p.start, p.size, &p.kind, &p.name, &p.uuid)).collect(); if t.kind.is_empty() { let p = one(dev.clone(), 0, 0, size, "", "", ""); if p["fs"] != "" { parts.push(p); } }
        let system = parts.iter().any(|p| p["system"] == true) || from == dev || !from.is_empty() && parts.iter().any(|p| p["dev"] == from.as_str()); v.push(json!({ "dev": dev, "serial": serial(&n), "model": if model.is_empty() { "Disk".into() } else { model }, "size": size, "block": ss, "way": way, "rotational": s("queue/rotational") == "1", "removable": s("removable") == "1", "out": s("removable") == "1" || way == "usb" || way == "card", "ro": s("ro") == "1", "stick": disks::iso::is(&f, "ASTRAOS") || parts.iter().any(|p| p["fs"] == "fat" && p["label"].as_str().is_some_and(|l| l.trim() == "ASTRAOS")), "table": t.kind, "system": system, "parts": parts }));
    } v
}
fn find(dev: &str) -> Result<Value, String> { let d = all().into_iter().find(|d| d["dev"] == dev).ok_or("This disk is no longer there")?; if d["ro"] == true { return Err("This disk can only be read".into()); } Ok(d) }
fn sh(p: &str, a: &[&str], good: &[i32]) -> Result<String, String> { let o = Command::new(p).args(a).env("LC_ALL", "C").stdin(Stdio::null()).output().map_err(|_| format!("“{p}” is missing"))?; let t = String::from_utf8_lossy(&o.stdout).trim().to_string(); if o.status.code().is_some_and(|c| c == 0 || good.contains(&c)) { Ok(t) } else { let e = String::from_utf8_lossy(&o.stderr).trim().to_string(); Err((if e.is_empty() { t } else { e }).lines().last().unwrap_or("it did not work").into()) } }
/// Nothing of it is in use any more.
pub fn free(d: &Value) -> Result<(), String> { let mut l: Vec<String> = mounts().into_iter().filter(|m| m.0 == d["dev"] || d["parts"].as_array().is_some_and(|p| p.iter().any(|p| p["dev"] == m.0.as_str()))).map(|m| m.1).collect(); l.sort_by_key(|m| std::cmp::Reverse(m.len())); for m in l { sh("umount", &[&m], &[]).map_err(|_| "This disk is in use. Close any open files on it.".to_string())?; } Ok(()) }
/// The kernel looks at the parts again.
pub fn again(f: &File, dev: &str, n: u32) -> Result<(), String> { for i in 0..50 { let r = unsafe { libc::ioctl(f.as_raw_fd(), 0x125f as _) }; if r == 0 { break; } if i == 49 { return Err("The new partition was not detected. Reconnect the disk.".into()); } std::thread::sleep(std::time::Duration::from_millis(100)); } for _ in 0..60 { if n == 0 || std::path::Path::new(&node(dev, n)).exists() { return Ok(()); } std::thread::sleep(std::time::Duration::from_millis(100)); } Err("The new partition was not detected".into()) }
pub fn format(dev: &str, fs: &str, name: &str, own: (u32, u32)) -> Result<(), String> {
    let cut = |n: usize| name.chars().filter(|c| !c.is_control() && !"/\\:*?\"<>|".contains(*c)).take(n).collect::<String>().trim().to_string();
    match fs { "ext4" => { let l = cut(16).chars().scan(0, |a, c| { *a += c.len_utf8(); (*a <= 16).then_some(c) }).collect::<String>(); sh("mkfs.ext4", &["-q", "-F", "-L", &l, "-E", &format!("root_owner={}:{}", own.0, own.1), dev], &[]) } "exfat" => sh("mkfs.exfat", &["-L", &cut(11), dev], &[]), "ntfs" => sh("mkfs.ntfs", &["-Q", "-F", "-L", &cut(32), dev], &[]), "fat" => { let l: String = cut(11).to_uppercase().chars().filter(|c| c.is_ascii()).collect(); let l = if l.trim().is_empty() { "DISK".to_string() } else { l }; sh("mkfs.vfat", &["-F", "32", "-n", &l, dev], &[]) } _ => return Err("Unsupported format".into()) }.map(|_| ())
}
/// The part `dev`, and the disk it is on.
fn part(dev: &str) -> Result<(Value, Value), String> { all().into_iter().find_map(|d| { let p = d["parts"].as_array()?.iter().find(|p| p["dev"] == dev && p["num"] != 0)?.clone(); Some((d, p)) }).ok_or("This partition is no longer there".into()) }
fn open(d: &Value) -> Result<(File, u64), String> { Ok((File::options().read(true).write(true).open(d["dev"].as_str().unwrap_or("")).map_err(|e| format!("This disk cannot be opened ({e})"))?, d["block"].as_u64().unwrap_or(512))) }
fn num(p: &Value) -> u32 { p["num"].as_u64().unwrap_or(0) as u32 }
const CHECK: &str = "Windows has to check this partition first. Start Windows once, shut it down, then try again.";
const ASLEEP: &str = "Windows is not completely shut down. Start Windows, hold the Shift key while you click Shut down, then try again.";
/// The smallest a part can get with everything on it, in bytes: that much and
/// some air to live. Nothing is changed.
fn least(p: &Value) -> Result<u64, String> {
    let dev = p["dev"].as_str().unwrap_or(""); let size = p["size"].as_u64().unwrap_or(0); let air = |n: u64| (n + (n / 20).max(5 << 30)).div_ceil(disks::MIB) * disks::MIB;
    match p["fs"].as_str().unwrap_or("") {
        "bitlocker" => Err("BitLocker protects this partition. Make room in Windows, with “Shrink Volume” in Disk Management, then try again.".into()),
        "ntfs" => {
            // (the kernel looks more closely than ntfsresize whether Windows sleeps on it)
            let at = "/run/astra-install/look"; std::fs::create_dir_all(at).map_err(|e| e.to_string())?; sh("mount", &[dev, at], &[]).map_err(|_| "This partition cannot be read".to_string())?; let ro = text("/proc/self/mounts").lines().any(|l| l.split(' ').nth(1) == Some(at) && l.split(' ').nth(3).is_some_and(|o| o.split(',').any(|o| o == "ro"))); sh("umount", &[at], &[])?; if ro { return Err(if sh("ntfsinfo", &["-m", "-f", dev], &[]).is_ok_and(|t| t.lines().any(|l| l.contains("Volume Flags:") && l.contains("DIRTY"))) { CHECK } else { ASLEEP }.into()); }
            let t = sh("ntfsresize", &["-i", "-f", "-P", dev], &[]).map_err(|e| { crate::log(&format!("disk: {dev}: {e}")); CHECK.to_string() })?; let n = t.lines().find_map(|l| l.split("resize at ").nth(1)?.split(' ').next()?.parse::<u64>().ok()).unwrap_or(size); Ok(air(n))
        }
        "ext4" | "ext3" | "ext2" => { let t = sh("dumpe2fs", &["-h", dev], &[])?; let g = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)).map(|v| v.trim().to_string()).unwrap_or_default(); if g("Filesystem features:").contains("needs_recovery") { return Err("The system on this partition was not shut down properly. Start it, shut it down, then try again.".into()); } let n = |k: &str| g(k).parse::<u64>().unwrap_or(0); let used = n("Block count:").saturating_sub(n("Free blocks:")) * n("Block size:"); if used == 0 { return Err("This partition cannot be read".into()); } Ok(air(used + used / 10)) }
        _ => Err("The size of this kind of partition cannot be changed".into()),
    }
}
/// A program that says how far it is, in percent.
fn percent(p: &str, a: &[&str], tell: &mut dyn FnMut(f64)) -> Result<(), String> {
    use std::io::Read; let mut c = Command::new(p).args(a).env("LC_ALL", "C").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|_| format!("“{p}” is missing"))?; let mut o = c.stdout.take().unwrap(); let mut er = c.stderr.take().unwrap(); let t = std::thread::spawn(move || { let mut s = vec![]; let _ = er.read_to_end(&mut s); String::from_utf8_lossy(&s).to_string() });
    let (mut line, mut last, mut b) = (vec![], String::new(), [0u8; 512]); while let Ok(n) = o.read(&mut b) { if n == 0 { break; } for x in &b[..n] { if matches!(x, b'\r' | b'\n') { let l = String::from_utf8_lossy(&line).trim().to_string(); line.clear(); if let Some(k) = l.split(" percent").next().filter(|_| l.contains(" percent")).and_then(|k| k.trim().parse::<f64>().ok()) { tell(k / 100.0); } else if !l.is_empty() { last = l; } } else { line.push(*x); } } }
    let ok = c.wait().is_ok_and(|s| s.success()); let er = t.join().unwrap_or_default(); if ok { return Ok(()); } let m = er.lines().rev().find(|l| !l.trim().is_empty()).map_or(last, String::from); crate::log(&format!("disk: {p} {a:?}: {m}")); Err(m)
}
/// A part gets another size, and what is on it stays. The files make room
/// first and the partition follows; the other way round when it grows.
pub fn size(d: &Value, p: &Value, to: u64, tell: &mut dyn FnMut(f64)) -> Result<(), String> {
    let (dev, fs, now) = (p["dev"].as_str().unwrap_or(""), p["fs"].as_str().unwrap_or(""), p["size"].as_u64().unwrap_or(0)); let to = to / disks::MIB * disks::MIB; if to == now { return Ok(()); } let nt = fs == "ntfs"; if !nt && !matches!(fs, "ext4" | "ext3" | "ext2") { return Err("The size of this kind of partition cannot be changed".into()); }
    if to < least(p)?.min(now) { return Err("There is not enough free space on this partition".into()); } let (f, ss) = open(d)?; let bad = |e: String| format!("The size of the partition could not be changed ({e})"); if !nt { sh("fsck.ext4", &["-f", "-p", dev], &[1]).map_err(bad)?; } let kib = format!("{}K", to / 1024); let bytes = to.to_string();
    if to < now { if nt { sh("ntfsresize", &["-n", "-ff", "-P", "-s", &bytes, dev], &[]).map_err(bad)?; percent("ntfsresize", &["-ff", "-s", &bytes, dev], tell).map_err(bad)?; } else { sh("resize2fs", &[dev, &kib], &[]).map_err(bad)?; } unsafe { libc::sync(); } }
    disks::resize(&f, ss, num(p), to).map_err(|e| bad(e.to_string()))?; again(&f, d["dev"].as_str().unwrap_or(""), num(p))?;
    if to > now { if nt { percent("ntfsresize", &["-ff", dev], tell).map_err(bad)?; } else { sh("resize2fs", &[dev], &[]).map_err(bad)?; } unsafe { libc::sync(); } } Ok(())
}
/// What can be done with a disk that has something on it: which systems there
/// are, where nothing is, and which parts could give something away.
fn plan(dev: &str) -> Out {
    let d = find(dev)?; let f = File::open(dev).map_err(|e| format!("This disk cannot be opened ({e})"))?; let ss = d["block"].as_u64().unwrap_or(512); let t = disks::table(&f, ss); let l = d["parts"].as_array().cloned().unwrap_or_default();
    let mut systems = vec![]; let mut give = vec![]; for p in &l { let on = crate::start::on(p); if let Some((k, n, _)) = &on { systems.push(json!({ "part": p["dev"], "icon": k, "name": n })); }
        if p["size"].as_u64().unwrap_or(0) < 25_000_000_000 || p["system"] == true || !matches!(p["fs"].as_str(), Some("ntfs" | "bitlocker" | "ext4" | "ext3" | "ext2")) { continue; } let mut g = json!({ "part": p["dev"], "name": on.map(|o| o.1).unwrap_or(p["name"].as_str().unwrap_or("").into()), "size": p["size"] }); match least(p) { Ok(n) => g["least"] = n.into(), Err(e) => g["why"] = e.into() } give.push(g); }
    let why = if !crate::install::uefi() { "This computer was started without UEFI. Choose the USB drive in UEFI mode in the startup menu of the computer." } else { "" }; let old = t.kind == "mbr"; if old { give.clear(); }
    Ok(json!({ "table": t.kind, "systems": systems, "rooms": disks::rooms(&f, ss).iter().filter(|r| r.1 >= 8 * disks::MIB).map(|r| json!({ "at": r.0, "size": r.1 })).collect::<Vec<_>>(), "give": give, "slots": disks::slots(&f, ss), "why": why }))
}
pub fn work(what: &str, w: &Value, p: &Peer, say: &mut dyn FnMut(Value)) -> Out {
    let s = |k: &str| w[k].as_str().unwrap_or("").to_string(); let step = |say: &mut dyn FnMut(Value), t: &str, k: f64| say(json!({ "text": t, "part": k }));
    match what {
        "disk.all" => Ok(all().into()), "disk.plan" => plan(&s("disk")),
        // single parts of a disk; the others are not touched
        "disk.part.remove" | "disk.part.size" => {
            let (d, x) = part(&s("part"))?; if d["ro"] == true || x["system"] == true || d["system"] == true && x["role"] == "efi" { return Err("The system runs from this disk".into()); } free(&json!({ "dev": x["dev"], "parts": [] }))?;
            if what == "disk.part.size" { step(say, "Changing the size", 0.05); size(&d, &x, w["size"].as_u64().unwrap_or(0), &mut |k| step(say, "Changing the size", 0.05 + k * 0.9))?; return Ok(Value::Null); }
            let (f, ss) = open(&d)?; disks::remove(&f, ss, num(&x)).map_err(|e| e.to_string())?; again(&f, d["dev"].as_str().unwrap_or(""), 0)?; Ok(Value::Null)
        }
        "disk.part.add" => {
            let d = find(&s("disk"))?; let fs = s("fs"); if !matches!(fs.as_str(), "ext4" | "exfat" | "ntfs" | "fat") { return Err("Unsupported format".into()); } let (f, ss) = open(&d)?; step(say, "Dividing the disk", 0.1); let x = disks::add(&f, ss, w["at"].as_u64().unwrap_or(0), w["size"].as_u64().unwrap_or(0) / disks::MIB * disks::MIB, if fs == "ext4" { disks::LINUX } else { disks::DATA }, &s("name")).map_err(|e| e.to_string())?; let dev = node(&s("disk"), x.num); again(&f, &s("disk"), x.num)?; step(say, "Preparing it", 0.4); format(&dev, &fs, &s("name"), (p.uid, p.gid))?; unsafe { libc::sync(); } Ok(dev.into())
        }
        // a part is opened under /media, a disk is let go before it is taken out
        "disk.open" => {
            let part = s("part"); let x = all().into_iter().flat_map(|d| d["parts"].as_array().cloned().unwrap_or_default()).find(|x| x["dev"] == part.as_str()).ok_or("This disk is no longer there")?; if let Some(a) = x["at"].as_str().filter(|a| !a.is_empty()) { return Ok(a.into()); }
            let base: String = x["label"].as_str().unwrap_or("").chars().filter(|c| !c.is_control() && !"/\\".contains(*c)).collect(); let base = base.trim().trim_start_matches('.').to_string(); let base = if base.is_empty() { "Disk".into() } else { base }; let mut at = format!("/media/{base}"); let mut k = 1; while std::path::Path::new(&at).exists() { k += 1; at = format!("/media/{base} {k}"); }
            std::fs::create_dir_all(&at).map_err(|e| e.to_string())?; let o = if matches!(x["fs"].as_str(), Some("fat" | "exfat" | "ntfs")) { format!("nosuid,nodev,uid={},gid={}", p.uid, p.gid) } else { "nosuid,nodev".into() };
            if let Err(e) = sh("mount", &["-o", &o, &part, &at], &[]) { let _ = std::fs::remove_dir(&at); return Err(if e.is_empty() { "This disk cannot be read here".into() } else { e }); } Ok(at.into())
        }
        "disk.shut" => {
            let d = all().into_iter().find(|d| d["dev"] == s("disk").as_str() || d["parts"].as_array().is_some_and(|l| l.iter().any(|x| x["dev"] == s("part").as_str()))).ok_or("This disk is no longer there")?; if d["parts"].as_array().is_some_and(|l| l.iter().any(|x| x["system"] == true)) { return Err("The system runs from this disk".into()); }
            let l: Vec<String> = mounts().into_iter().filter(|m| m.1.starts_with("/media/")).map(|m| m.1).collect(); unsafe { libc::sync(); } free(&d)?; for m in l { if !mounts().iter().any(|k| k.1 == m) { let _ = std::fs::remove_dir(&m); } } Ok(Value::Null)
        }
        "disk.erase" => {
            let d = find(&s("disk"))?; if d["system"] == true { return Err("The system runs from this disk".into()); } let (dev, size, ss) = (s("disk"), d["size"].as_u64().unwrap_or(0), d["block"].as_u64().unwrap_or(512)); step(say, "Closing the disk", 0.05); free(&d)?;
            let fs = s("fs"); if !matches!(fs.as_str(), "ext4" | "exfat" | "ntfs" | "fat") { return Err("Unsupported format".into()); } step(say, "Dividing the disk", 0.2); let f = File::options().read(true).write(true).open(&dev).map_err(|e| e.to_string())?; disks::write(&f, size, ss, &[(0, if fs == "ext4" { disks::LINUX } else { disks::DATA }, &s("name"))]).map_err(|e| e.to_string())?; again(&f, &dev, 1)?; drop(f); step(say, "Preparing it", 0.5); format(&node(&dev, 1), &fs, &s("name"), (p.uid, p.gid))?; unsafe { libc::sync(); } step(say, "Done", 1.0); Ok(node(&dev, 1).into())
        }
        "disk.format" => { let part = s("part"); let d = all().into_iter().find(|d| d["parts"].as_array().is_some_and(|l| l.iter().any(|x| x["dev"] == part.as_str()))).ok_or("This disk is no longer there")?; let x = d["parts"].as_array().unwrap().iter().find(|x| x["dev"] == part.as_str()).unwrap().clone(); if x["system"] == true { return Err("The system runs from this disk".into()); } if d["ro"] == true { return Err("This disk can only be read".into()); } free(&json!({ "dev": part, "parts": [] }))?; step(say, "Preparing it", 0.4); format(&part, &s("fs"), &s("name"), (p.uid, p.gid))?; unsafe { libc::sync(); } Ok(part.into()) }
        "disk.check" => {
            let part = s("part"); let x = all().into_iter().flat_map(|d| d["parts"].as_array().cloned().unwrap_or_default()).find(|x| x["dev"] == part.as_str()).ok_or("This disk is no longer there")?; let look = x["system"] == true; if !look { free(&json!({ "dev": part, "parts": [] }))?; } say(json!({ "text": "Scanning files", "part": null }));
            let (tool, seen, mend): (&str, &[&str], &[&str]) = match x["fs"].as_str().unwrap_or("") { "ext4" | "ext3" | "ext2" => ("fsck.ext4", &["-n"], &["-f", "-y"]), "fat" => ("fsck.vfat", &["-n"], &["-a", "-w"]), "exfat" => ("fsck.exfat", &["-n"], &["-y"]), "ntfs" => ("ntfsfix", &["-n"], &["-d"]), _ => return Err("This kind of disk cannot be checked".into()) };
            let mut a = if look { seen } else { mend }.to_vec(); a.push(&part); Ok(json!({ "text": sh(tool, &a, &[1])?, "looked": look }))
        }
        "disk.write" => {
            use std::io::{Read, Write}; let d = find(&s("disk"))?; if d["system"] == true { return Err("The system runs from this disk".into()); } let from = s("from"); if !from.starts_with('/') { return Err("which file?".into()); } let len = std::fs::metadata(&from).map_err(|e| e.to_string())?.len(); if len == 0 || len > d["size"].as_u64().unwrap_or(0) { return Err("The image is larger than the disk".into()); }
            // it is read as the person who asks, who may not be allowed to
            use std::os::unix::process::CommandExt; let mut c = Command::new("cat"); c.arg("--").arg(&from).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()); if p.uid != 0 { c.uid(p.uid).gid(p.gid); } step(say, "Closing the disk", 0.0); free(&d)?; let mut c = c.spawn().map_err(|e| e.to_string())?; let mut r = c.stdout.take().unwrap(); let mut f = File::options().write(true).open(s("disk")).map_err(|e| e.to_string())?; let mut b = vec![0u8; 4 << 20]; let (mut done, mut told) = (0u64, std::time::Instant::now());
            loop { let mut n = 0; while n < b.len() { let k = r.read(&mut b[n..]).map_err(|e| e.to_string())?; if k == 0 { break; } n += k; } if n == 0 { break; } let whole = n.div_ceil(4096) * 4096; b[n..whole].fill(0); f.write_all(&b[..whole]).map_err(|e| format!("The disk could not be written: {e}"))?; done += n as u64; if told.elapsed().as_millis() > 250 { told = std::time::Instant::now(); let _ = f.sync_data(); say(json!({ "text": "Writing the image", "part": done as f64 / len as f64 * 0.97 })); } }
            if !c.wait().is_ok_and(|s| s.success()) || done != len { return Err("The image could not be read to the end".into()); } step(say, "Finishing", 0.98); f.sync_all().map_err(|e| format!("The disk could not be written: {e}"))?; let _ = again(&f, &s("disk"), 0); Ok(Value::Null)
        }
        _ => Err(format!("{what}: unknown")),
    }
}

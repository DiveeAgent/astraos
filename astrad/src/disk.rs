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
fn mounts() -> Vec<(String, String)> { text("/proc/self/mounts").lines().filter_map(|l| { let mut f = l.split(' '); Some((undo(f.next()?), undo(f.next()?))) }).filter(|m| m.0.starts_with("/dev/")).collect() }
/// How the disk is connected: "usb", "nvme", "ata"... The kernel of FreeTNU says it in a text of its own.
fn ways() -> Vec<(String, String)> { let mut b = vec![0u8; 65536]; let n = unsafe { libc::syscall(507, b.as_mut_ptr(), b.len()) }; if n <= 0 || n as usize > b.len() { return vec![]; } String::from_utf8_lossy(&b[..n as usize]).lines().filter_map(|l| { let f: Vec<&str> = l.split('\t').collect(); Some((f.first()?.trim_start_matches("/dev/").to_string(), f.get(3)?.to_lowercase())) }).collect() }
/// The device of part `n` of a disk: sda1, nvme0n1p1.
pub fn node(disk: &str, n: u32) -> String { if disk.ends_with(|c: char| c.is_ascii_digit()) { format!("{disk}p{n}") } else { format!("{disk}{n}") } }
fn space(at: &str) -> Option<(u64, u64)> { let c = std::ffi::CString::new(at).ok()?; let mut s: libc::statvfs = unsafe { std::mem::zeroed() }; (unsafe { libc::statvfs(c.as_ptr(), &mut s) } == 0).then(|| (s.f_blocks as u64 * s.f_frsize as u64, s.f_bfree as u64 * s.f_frsize as u64)) }

pub fn all() -> Vec<Value> {
    let (mounts, ways) = (mounts(), ways()); let mut v = vec![];
    let mut names: Vec<String> = std::fs::read_dir("/sys/block").into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into()).filter(|n: &String| !["loop", "ram", "zram", "sr", "fd", "dm-", "md"].iter().any(|p| n.starts_with(p))).collect(); names.sort();
    for n in names {
        let s = |k: &str| text(&format!("/sys/block/{n}/{k}")); let size = s("size").parse::<u64>().unwrap_or(0) * 512; if size == 0 { continue; } let ss = s("queue/logical_block_size").parse::<u64>().ok().filter(|v| matches!(v, 512 | 4096)).unwrap_or(512); let dev = format!("/dev/{n}"); let link = std::fs::canonicalize(format!("/sys/block/{n}")).map(|p| p.display().to_string()).unwrap_or_default();
        let way = ways.iter().find(|w| w.0 == n).map(|w| w.1.clone()).unwrap_or_default(); let way = if way.contains("usb") || link.contains("/usb") { "usb" } else if n.starts_with("nvme") { "nvme" } else if n.starts_with("mmc") { "card" } else if n.starts_with("vd") { "virtual" } else { "ata" }; let model = s("device/model"); let model = model.trim_start_matches("ATA ").trim().to_string();
        let Ok(f) = File::open(&dev) else { continue }; let t = disks::table(&f, ss);
        let one = |dev: String, num: u32, start: u64, size: u64, kind: &str, name: &str| { let fs = disks::probe(&f, start); let at: Vec<&String> = mounts.iter().filter(|m| m.0 == dev).map(|m| &m.1).collect(); let sp = at.first().and_then(|a| space(a)); json!({ "dev": dev, "num": num, "start": start, "size": size, "role": disks::role(kind), "gpt": name, "name": if fs.label.is_empty() { name } else { &fs.label }, "label": fs.label, "fs": fs.kind, "uuid": fs.uuid, "at": at.first(), "used": sp.map(|s| s.0 - s.1), "free": sp.map(|s| s.1), "system": at.iter().any(|a| a.as_str() == "/" || a.starts_with("/boot") || a.starts_with("/System") || a.starts_with("/run/live")) }) };
        let mut parts: Vec<Value> = t.parts.iter().map(|p| one(node(&dev, p.num), p.num, p.start, p.size, &p.kind, &p.name)).collect(); if t.kind.is_empty() { let p = one(dev.clone(), 0, 0, size, "", ""); if p["fs"] != "" { parts.push(p); } }
        let system = parts.iter().any(|p| p["system"] == true) || text("/proc/cmdline").split(' ').any(|w| w == format!("astra.live={dev}")); v.push(json!({ "dev": dev, "model": if model.is_empty() { "Disk".into() } else { model }, "size": size, "block": ss, "way": way, "out": s("removable") == "1" || way == "usb" || way == "card", "ro": s("ro") == "1", "stick": disks::iso::folder(&f, "ASTRAOS", "packs").is_some() || parts.iter().any(|p| p["fs"] == "fat" && p["label"].as_str().is_some_and(|l| l.trim() == "ASTRAOS")), "table": t.kind, "system": system, "parts": parts }));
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
pub fn work(what: &str, w: &Value, p: &Peer, say: &mut dyn FnMut(Value)) -> Out {
    let s = |k: &str| w[k].as_str().unwrap_or("").to_string(); let step = |say: &mut dyn FnMut(Value), t: &str, k: f64| say(json!({ "text": t, "part": k }));
    match what {
        "disk.all" => Ok(all().into()),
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

//! What the computer starts, when there is more than astraOS on it. The
//! firmware keeps a list of its own, in which we stand first; and on our
//! startup partition a small program (startup/startup.c) lets the person
//! choose. With astraOS alone neither is there, and nobody is asked anything.
use crate::install::{e, put, Held, Res, EFI, WORK};
use crate::{disk, log};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const VARS: &str = "/sys/firmware/efi/efivars";
const GLOBAL: &str = "8be4df61-93ca-11d2-aa0d-00e098032b8c";
const LIST: &str = "EFI/astraOS/systems";
/// What starts a Linux, the best first.
#[cfg(not(target_arch = "aarch64"))] const LOADERS: [&str; 7] = ["shimx64.efi", "grubx64.efi", "systemd-bootx64.efi", "refind_x64.efi", "limine_x64.efi", "limine.efi", "grub.efi"];
#[cfg(target_arch = "aarch64")] const LOADERS: [&str; 7] = ["shimaa64.efi", "grubaa64.efi", "systemd-bootaa64.efi", "refind_aa64.efi", "limine_aa64.efi", "limine.efi", "grub.efi"];
/// So long it waits before it starts the one of last time, in seconds.
pub const WAIT: u64 = 5;

fn text(p: impl AsRef<Path>) -> String { String::from_utf8_lossy(&fs::read(p).unwrap_or_default()).trim().to_string() }
/// A file or folder whose name may be written in any way: FAT does not care.
fn any(at: &Path, rel: &str) -> Option<PathBuf> { let mut p = at.to_path_buf(); for x in rel.split('/') { p = fs::read_dir(&p).ok()?.flatten().find(|f| f.file_name().to_string_lossy().eq_ignore_ascii_case(x))?.path(); } Some(p) }
fn os(root: &Path) -> Option<(String, String, String)> { let t = ["etc/os-release", "usr/lib/os-release"].iter().map(|f| text(root.join(f))).find(|t| !t.is_empty())?; let g = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").trim_matches('"').to_string(); Some((g("NAME="), g("ID="), g("ID_LIKE="))) }

static LOOK: std::sync::Mutex<()> = std::sync::Mutex::new(());
/// Nobody looks into the partitions any more: what comes now may change them.
pub fn calm() { drop(LOOK.lock().unwrap_or_else(|e| e.into_inner())); }
/// Only to look: not even what a crash left open is written to the disk.
fn quiet(fs: &str) -> &'static str { match fs { "ext4" | "ext3" => "ro,noload", "xfs" => "ro,norecovery", _ => "ro" } }
/// What one needs to know a disk again: the system on each part, the name of
/// the computer, whose files are there, and how much. Nothing is changed.
pub fn inside() -> Value {
    let _one = LOOK.lock().unwrap_or_else(|e| e.into_inner());
    let mut o = serde_json::Map::new();
    for p in disk::all().iter().filter(|d| d["stick"] != true).flat_map(|d| d["parts"].as_array().cloned().unwrap_or_default()) {
        let (Some(dev), Some(fs_)) = (p["dev"].as_str(), p["fs"].as_str()) else { continue }; if p["role"] == "efi" || !matches!(fs_, "ntfs" | "exfat" | "fat" | "ext4" | "ext3" | "ext2" | "btrfs" | "xfs") { continue; }
        let mut v = json!({}); if let Some(s) = on(&p) { v["system"] = s.1.into(); }
        let own; let mut h = Held::new(); let at = match p["at"].as_str().filter(|a| !a.is_empty()) { Some(a) => a, None => { own = format!("{WORK}/look"); if h.mount(dev, &own, &["-o", quiet(fs_)]).is_err() { continue; } &own } }; let root = Path::new(at);
        let roots = [root.to_path_buf(), root.join("@"), root.join("root")]; if let Some(n) = roots.iter().map(|r| text(r.join("etc/hostname"))).find(|n| !n.is_empty()) { v["host"] = n.into(); }
        // (a home of its own has the people at the top)
        let mut who = vec![]; for d in roots.iter().map(|r| r.join("home")).chain([root.join("Users"), root.join("@home")]) { for f in fs::read_dir(d).into_iter().flatten().flatten() { let n = f.file_name().to_string_lossy().to_string(); if f.file_type().is_ok_and(|t| t.is_dir()) && !n.starts_with('.') && !["lost+found", "Public", "Default", "Default User", "All Users"].contains(&n.as_str()) && !who.contains(&n) { who.push(n); } } } who.sort(); who.truncate(6); if !who.is_empty() { v["people"] = who.into(); }
        if who_only(&v) { let mut l: Vec<String> = fs::read_dir(root).into_iter().flatten().flatten().map(|f| f.file_name().to_string_lossy().to_string()).filter(|n| !n.starts_with(['.', '$']) && !["lost+found", "System Volume Information"].contains(&n.as_str())).collect(); l.sort(); l.truncate(4); v["files"] = l.into(); }
        if let Some((all, free)) = disk::space(at) { v["used"] = (all - free).into(); } o.insert(dev.into(), v);
    } Value::Object(o)
}
fn who_only(v: &Value) -> bool { v["system"].is_null() && v["people"].is_null() }

/// What lies on a part that is no startup partition: ("windows" | "linux" | "astra", its name, id and relatives).
pub fn on(p: &Value) -> Option<(&'static str, String, String)> {
    let (dev, fs_) = (p["dev"].as_str()?, p["fs"].as_str()?); if fs_ == "bitlocker" { return Some(("windows", "Windows".into(), String::new())); } if !matches!(fs_, "ntfs" | "ext4" | "ext3" | "btrfs" | "xfs") { return None; }
    let own; let mut h = Held::new(); let at = match p["at"].as_str().filter(|a| !a.is_empty()) { Some(a) => a, None => { own = format!("{WORK}/look"); h.mount(dev, &own, &["-o", quiet(fs_)]).ok()?; &own } }; let at = Path::new(at);
    if fs_ == "ntfs" { return any(at, "Windows/System32/ntoskrnl.exe").map(|_| ("windows", "Windows".into(), String::new())); }
    let (n, id, like) = [at.to_path_buf(), at.join("@"), at.join("root")].iter().find_map(|r| os(r))?; Some((if id == "astraos" { "astra" } else { "linux" }, if n.is_empty() { "Linux".into() } else { n }, format!("{id} {like}")))
}
/// The name of a Linux whose loader is in the folder `dir`.
fn named(dir: &str, there: &[(String, String)]) -> String {
    let d = dir.to_lowercase(); if let Some(x) = there.iter().find(|x| x.1.split_whitespace().any(|w| d == w || d.starts_with(&format!("{w}-")) || d.starts_with(&format!("{w}_")))) { return x.0.clone(); }
    if matches!(d.as_str(), "systemd" | "boot" | "limine" | "refind" | "grub" | "linux") { return if let [x] = there { x.0.clone() } else { "Linux".into() }; }
    let mut c = dir.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}
/// What can be started from a startup partition: (icon, path, name).
fn loaders(at: &Path, there: &[(String, String)]) -> Vec<(&'static str, String, String)> {
    let mut v = vec![]; let rel = |p: &Path| p.strip_prefix(at).map(|p| format!("/{}", p.display())).unwrap_or_default();
    if let Some(p) = any(at, "EFI/Microsoft/Boot/bootmgfw.efi") { v.push(("windows", rel(&p), "Windows".into())); }
    let mut l: Vec<PathBuf> = any(at, "EFI").and_then(|p| fs::read_dir(p).ok()).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.is_dir()).collect(); l.sort();
    for d in l { let n = d.file_name().unwrap_or_default().to_string_lossy().to_string(); if ["boot", "microsoft", "astraos", "tools"].iter().any(|x| n.eq_ignore_ascii_case(x)) { continue; }
        if let Some(p) = LOADERS.iter().find_map(|f| any(&d, f)) { v.push(("linux", rel(&p), named(&n, there))); } }
    // (whoever has no folder of their own has only the one file every firmware looks for)
    if v.is_empty() { if let Some(p) = any(at, &format!("EFI/BOOT/{EFI}")) { if (any(at, "boot/astra").is_some() || any(at, "boot/freetnu").is_some()) && any(at, "boot/limine/start.png").is_some() { v.push(("astra", rel(&p), "astraOS".into())); } else if !there.is_empty() { v.push(("linux", rel(&p), named("boot", there))); } } }
    v
}
/// The other systems of this computer: {icon, part, path, name}. `not`: our own startup partition.
pub fn others(not: &str) -> Vec<Value> {
    let mut v: Vec<Value> = vec![];
    for d in disk::all().iter().filter(|d| d["stick"] != true) {
        let l = d["parts"].as_array().cloned().unwrap_or_default(); let there: Vec<(String, String)> = l.iter().filter_map(on).filter(|x| x.0 == "linux").map(|x| (x.1, x.2)).collect();
        for p in l.iter().filter(|p| p["role"] == "efi" && p["dev"] != not && p["fs"] == "fat") {
            let (Some(dev), Some(id)) = (p["dev"].as_str(), p["id"].as_str().filter(|i| !i.is_empty())) else { continue }; let own; let mut h = Held::new(); let at = match p["at"].as_str().filter(|a| !a.is_empty()) { Some(a) => a, None => { own = format!("{WORK}/look"); if h.mount(dev, &own, &["-t", "vfat", "-o", "ro"]).is_err() { continue; } &own } };
            for (icon, path, name) in loaders(Path::new(at), &there) { v.push(json!({ "icon": icon, "part": id, "path": path, "name": name, "disk": d["model"] })); }
        }
    }
    // two of the same name: where they are says which is which
    let names: Vec<String> = v.iter().map(|x| x["name"].as_str().unwrap_or("").to_string()).collect(); for (i, x) in v.iter_mut().enumerate() { if names.iter().filter(|n| **n == names[i]).count() > 1 || names[i] == "astraOS" { x["name"] = format!("{} ({})", names[i], x["disk"].as_str().unwrap_or("")).into(); } }
    v.truncate(7); v
}

/// The program that asks, and what it asks about, on our startup partition (mounted at `at`).
fn choice(at: &str, l: &[Value], wait: u64) -> Res<()> {
    let clean = |v: &Value| v.as_str().unwrap_or("").replace(['\t', '\n', '\r'], " "); let mut t = format!("wait\t{wait}\nastra\t-\t/EFI/BOOT/{EFI}\tastraOS\n"); for x in l { t += &format!("{}\t{}\t{}\t{}\n", clean(&x["icon"]), clean(&x["part"]), clean(&x["path"]), clean(&x["name"])); }
    for (from, to) in [("startup.efi", "startup.efi"), ("art", "art")] { let b = fs::read(format!("{}/{from}", crate::install::BOOT)).map_err(e("The installation drive is incomplete"))?; put(&format!("{at}/EFI/astraOS/{to}"), &b)?; } put(&format!("{at}/{LIST}"), t.as_bytes())
}

// ------------------------------------------------------------------ the list of the firmware

fn var(n: &str) -> Option<Vec<u8>> { fs::read(format!("{VARS}/{n}-{GLOBAL}")).ok().filter(|b| b.len() > 4).map(|b| b[4..].to_vec()) }
fn set(n: &str, b: &[u8]) -> Res<()> { let mut v = 7u32.to_le_bytes().to_vec(); v.extend(b); fs::write(format!("{VARS}/{n}-{GLOBAL}"), v).map_err(e("The startup list of this computer could not be changed")) }
fn wide(s: &str) -> Vec<u8> { s.encode_utf16().chain([0]).flat_map(|c| c.to_le_bytes()).collect() }
/// The GUID of a part in the order it has on the disk.
fn raw(id: &str) -> Option<[u8; 16]> { if let Some((s, _)) = id.split_once('-').filter(|x| x.0.len() == 8 && x.1.len() == 2) { let mut b = [0u8; 16]; b[..4].copy_from_slice(&u32::from_str_radix(s, 16).ok()?.to_le_bytes()); return Some(b); } let h: Vec<u8> = id.bytes().filter(|c| *c != b'-').collect(); if h.len() != 32 { return None; } let mut b = [0u8; 16]; for i in 0..16 { b[i] = u8::from_str_radix(std::str::from_utf8(&h[i * 2..i * 2 + 2]).ok()?, 16).ok()?; } b[..4].reverse(); b[4..6].reverse(); b[6..8].reverse(); Some(b) }
/// An entry: the partition (number, first block, blocks, GUID) and the file on it.
fn entry(name: &str, num: u32, first: u64, blocks: u64, id: &[u8; 16], file: &str) -> Vec<u8> {
    let mut p = vec![4u8, 1, 42, 0]; p.extend(num.to_le_bytes()); p.extend(first.to_le_bytes()); p.extend(blocks.to_le_bytes()); p.extend(id); p.extend(if id[4..].iter().all(|b| *b == 0) { [1, 1] } else { [2, 2] }); let f = wide(file); p.extend([4, 4]); p.extend((f.len() as u16 + 4).to_le_bytes()); p.extend(f); p.extend([0x7f, 0xff, 4, 0]);
    let mut v = 1u32.to_le_bytes().to_vec(); v.extend((p.len() as u16).to_le_bytes()); v.extend(wide(name)); v.extend(p); v
}
/// The name of an entry, and the partition it is on.
fn what(b: &[u8]) -> (String, Option<[u8; 16]>) {
    let u: Vec<u16> = b.get(6..).unwrap_or(&[]).chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect(); let mut i = 6 + (u.len() + 1) * 2; let mut part = None;
    while let Some(n) = b.get(i..i + 4) { let l = u16::from_le_bytes([n[2], n[3]]) as usize; if l < 4 || n[0] == 0x7f { break; } if n[0] == 4 && n[1] == 1 && l >= 42 { part = b.get(i + 24..i + 40).map(|g| g.try_into().unwrap()); } i += l; } (String::from_utf16_lossy(&u), part)
}
/// Which number an entry of ours gets, of what is there: the one it has, one
/// of ours whose partition is gone, or the first that is free.
fn number(have: &[(u16, String, Option<[u8; 16]>)], me: &[u8; 16], here: &[[u8; 16]]) -> u16 {
    let ours = |x: &&(u16, String, Option<[u8; 16]>)| x.1 == "astraOS"; if let Some(x) = have.iter().filter(ours).find(|x| x.2.as_ref() == Some(me)).or(have.iter().filter(ours).find(|x| x.2.is_some_and(|p| !here.contains(&p)))) { return x.0; }
    (0..).find(|n| !have.iter().any(|x| x.0 == *n)).unwrap()
}
/// astraOS is the first the firmware starts. `d`: the disk, `num`: our startup partition on it.
fn first(d: &Value, num: u32) -> Res<()> {
    let bad = "The startup list of this computer could not be changed"; let p = d["parts"].as_array().into_iter().flatten().find(|p| p["num"] == num).ok_or(bad)?; let me = p["id"].as_str().and_then(raw).ok_or(bad)?; let ss = d["block"].as_u64().unwrap_or(512);
    let have: Vec<(u16, String, Option<[u8; 16]>)> = fs::read_dir(VARS).map_err(e(bad))?.flatten().filter_map(|f| { let n = f.file_name().to_string_lossy().to_string(); let k = n.strip_prefix("Boot")?.strip_suffix(&format!("-{GLOBAL}"))?.to_string(); if k.len() != 4 { return None; } let w = what(&var(&format!("Boot{k}"))?); Some((u16::from_str_radix(&k, 16).ok()?, w.0, w.1)) }).collect();
    let here: Vec<[u8; 16]> = disk::all().iter().flat_map(|d| d["parts"].as_array().cloned().unwrap_or_default()).filter_map(|p| raw(p["id"].as_str()?)).collect(); let n = number(&have, &me, &here);
    let v = entry("astraOS", num, p["start"].as_u64().unwrap_or(0) / ss, p["size"].as_u64().unwrap_or(0) / ss, &me, "\\EFI\\astraOS\\startup.efi"); let name = format!("Boot{n:04X}"); if var(&name).as_ref() != Some(&v) { set(&name, &v)?; }
    let was = var("BootOrder").unwrap_or_default(); let mut o = n.to_le_bytes().to_vec(); for c in was.chunks_exact(2).filter(|c| u16::from_le_bytes([c[0], c[1]]) != n) { o.extend(c); } if o != was { set("BootOrder", &o)?; } log(&format!("start: {name}, the first of {}", o.len() / 2)); Ok(())
}

/// After an installation: with other systems on this computer there is
/// something to choose. Gives back what the person has to know, if anything.
pub fn enter(dev: &str, num: u32, wait: u64) -> Res<Value> {
    let part = disk::node(dev, num); let l = others(&part); if l.is_empty() || !crate::install::uefi() { return Ok(json!({ "systems": [] })); } log(&format!("start: beside {}", l.iter().filter_map(|x| x["name"].as_str()).collect::<Vec<_>>().join(", ")));
    let at = format!("{WORK}/boot"); let mut h = Held::new(); h.mount(&part, &at, &["-t", "vfat"])?; choice(&at, &l, wait)?; h.free()?; unsafe { libc::sync(); }
    // everything is on the disk before the firmware is asked: some are not to be trusted
    let d = disk::all().into_iter().find(|d| d["dev"] == dev).ok_or("This disk is no longer there")?; let r = first(&d, num); if let Err(x) = &r { log(&format!("start: {x}")); } Ok(json!({ "systems": l.iter().map(|x| x["name"].clone()).collect::<Vec<_>>(), "listed": r.is_ok() }))
}
/// Is one of them Windows? It keeps the clock of the computer in local time.
pub fn windows() -> bool { disk::all().iter().filter(|d| d["stick"] != true).flat_map(|d| d["parts"].as_array().cloned().unwrap_or_default()).any(|p| on(&p).is_some_and(|x| x.0 == "windows")) }

#[cfg(test)]
mod tests {
    use super::*;
    const A: &str = "c12a7328-f81f-11d2-ba4b-00a0c93ec93b";
    #[test] fn an_entry() { let id = raw(A).unwrap(); assert_eq!(id[..4], [0x28, 0x73, 0x2a, 0xc1]); let v = entry("astraOS", 5, 2048, 204800, &id, "\\EFI\\astraOS\\startup.efi"); assert_eq!(what(&v), ("astraOS".into(), Some(id))); assert_eq!(u16::from_le_bytes([v[4], v[5]]) as usize + 6 + 16, v.len()); assert_eq!(what(&v[..30]).1, None); assert_eq!(what(&[]).0, ""); }
    #[test] fn a_number() { let (a, b, c) = ([1u8; 16], [2u8; 16], [3u8; 16]); let w = |n: u16, s: &str, p: Option<[u8; 16]>| (n, s.to_string(), p); let l = [w(0, "Windows Boot Manager", Some(a)), w(1, "astraOS", Some(b)), w(3, "UEFI PXE", None)]; assert_eq!(number(&l, &b, &[a, b, c]), 1); assert_eq!(number(&l, &c, &[a, c]), 1); assert_eq!(number(&l, &c, &[a, b, c]), 2); }
    #[test] fn what_can_be_started() {
        let d = std::env::temp_dir().join(format!("astrad-start-{}", std::process::id())); let _ = fs::remove_dir_all(&d); let own = |p: &str| p.replace("x64", if cfg!(target_arch = "aarch64") { "aa64" } else { "x64" }); let mk = |p: &str| { let p = d.join(own(p)); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, "x").unwrap(); }; let l = [("Linux Mint".to_string(), "linuxmint ubuntu debian".to_string())];
        assert!(loaders(&d, &l).is_empty()); mk("EFI/Boot/bootx64.efi"); assert_eq!(loaders(&d, &l), [("linux", own("/EFI/Boot/bootx64.efi"), "Linux Mint".into())]); assert!(loaders(&d, &[]).is_empty());
        mk("EFI/Microsoft/Boot/bootmgfw.efi"); mk("EFI/ubuntu/grubx64.efi"); mk("EFI/ubuntu/shimx64.efi"); mk("EFI/HP/tool.efi"); mk("EFI/fedora/shimx64.efi"); let v = loaders(&d, &l);
        assert_eq!(v, [("windows", "/EFI/Microsoft/Boot/bootmgfw.efi".into(), "Windows".into()), ("linux", own("/EFI/fedora/shimx64.efi"), "Fedora".into()), ("linux", own("/EFI/ubuntu/shimx64.efi"), "Linux Mint".into())]); fs::remove_dir_all(&d).unwrap();
    }
}

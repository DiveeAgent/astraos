//! Puts astraOS on a disk, from the stick it was started from: on an empty
//! one, or anew over the one that is there, whose people and files stay.
use crate::{disk, log};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

type Res<T> = Result<T, String>;
type Say<'a> = &'a mut dyn FnMut(Value);
const WORK: &str = "/run/astra-install";
/// How the system starts from a disk: made with the image.
const BOOT: &str = "/System/Library/Astra/boot";
const LIMINE: &str = "/usr/share/limine";
/// The least a disk must have for the system and a life in it.
pub const LEAST: u64 = 20_000_000_000;
/// The name of the part of the disk, also for the one who looks for it.
pub const NAME: &str = "astraOS";
const NOT_OURS: [&str; 12] = ["proc", "sys", "dev", "run", "tmp", "home", "root", "var", "boot", "mnt", "media", "etc"];
/// What of the settings of the machine belongs to its people.
const STAYS: [&str; 22] = ["passwd", "shadow", "hostname", "hosts", "localtime", "locale.conf", "vconsole.conf", "machine-id", "fstab", "wlan.conf", "network.conf", "resolv.conf", "adjtime", "astra", "ssh", "bluetooth", "invidio", "sudoers.d", "cups", "NetworkManager", "subuid", "subgid"];
/// Programs people had added, to be fetched again once there is a network.
const AGAIN: &str = "var/lib/astra/again";

fn text(p: impl AsRef<Path>) -> String { fs::read_to_string(p).unwrap_or_default().trim().to_string() }
fn e<T: std::fmt::Display>(what: &str) -> impl Fn(T) -> String + '_ { move |x| { log(&format!("install: {what}: {x}")); format!("{what} ({x})") } }
fn sh(p: &str, a: &[&str]) -> Res<String> {
    let o = Command::new(p).args(a).env("LC_ALL", "C").stdin(Stdio::null()).output().map_err(e("A program for the installation is missing"))?;
    if o.status.success() { return Ok(String::from_utf8_lossy(&o.stdout).trim().into()); }
    let t = [o.stderr, o.stdout].iter().map(|b| String::from_utf8_lossy(b).trim().to_string()).find(|t| !t.is_empty()).unwrap_or_default(); log(&format!("install: {p} {a:?}: {t}")); Err(t.lines().last().unwrap_or(p).to_string())
}
fn put(p: &str, b: &[u8]) -> Res<()> { if let Some(d) = Path::new(p).parent() { fs::create_dir_all(d).map_err(e("The disk could not be written"))?; } fs::write(p, b).map_err(e("The disk could not be written")) }
/// Something is done while the other end tells how far it is.
fn wait<T: Send + 'static>(what: impl FnOnce() -> T + Send + 'static, mut tell: impl FnMut()) -> Res<T> {
    let (tx, rx) = mpsc::channel(); std::thread::spawn(move || { let _ = tx.send(what()); });
    loop { match rx.recv_timeout(Duration::from_millis(400)) { Ok(v) => return Ok(v), Err(mpsc::RecvTimeoutError::Timeout) => tell(), Err(_) => return Err("The installation stopped unexpectedly".into()) } }
}
fn size_of(p: &Path) -> u64 { let mut n = 0; for f in fs::read_dir(p).into_iter().flatten().flatten() { let Ok(m) = f.path().symlink_metadata() else { continue }; n += if m.is_dir() { 4096 + size_of(&f.path()) } else if m.is_file() && m.nlink() == 1 { m.len() } else { 512 }; } n }
/// The folders at the top that are the system.
fn tops() -> Vec<String> { let mut v: Vec<String> = fs::read_dir("/").into_iter().flatten().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).filter(|n| !NOT_OURS.contains(&n.as_str()) && !n.starts_with('.')).collect(); v.sort(); v }
fn written(dev: &str) -> u64 { text(format!("/sys/block/{}/stat", dev.trim_start_matches("/dev/"))).split_whitespace().nth(6).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0) * 512 }
fn used(at: &str) -> u64 { let Ok(c) = std::ffi::CString::new(at) else { return 0 }; let mut s: libc::statvfs = unsafe { std::mem::zeroed() }; if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 { return 0; } (s.f_blocks as u64).saturating_sub(s.f_bfree as u64) * s.f_frsize as u64 }

/// What was mounted is let go again, whatever happens.
struct Held(Vec<String>);
impl Held {
    fn mount(&mut self, dev: &str, at: &str, a: &[&str]) -> Res<()> { fs::create_dir_all(at).map_err(e("No room for the work"))?; let mut v = a.to_vec(); v.extend([dev, at]); sh("mount", &v)?; self.0.push(at.into()); Ok(()) }
    fn free(&mut self) -> Res<()> { let mut bad = Ok(()); while let Some(m) = self.0.pop() { if let Err(x) = sh("umount", &[&m]) { bad = Err(x); } } bad }
}
impl Drop for Held { fn drop(&mut self) { let _ = self.free(); } }

/// The systems of ours that are on the disks: where, which one, and whose.
pub fn found() -> Vec<Value> {
    let mut v = vec![];
    for d in disk::all() {
        let Some(l) = d["parts"].as_array() else { continue }; if d["ro"] == true { continue; } let Some(boot) = l.iter().find(|p| p["role"] == "efi") else { continue };
        for p in l.iter().filter(|p| p["fs"] == "ext4" && p["gpt"] == NAME) {
            let Some(dev) = p["dev"].as_str() else { continue }; let at = format!("{WORK}/look"); let mut h = Held(vec![]); if h.mount(dev, &at, &["-t", "ext4", "-o", "ro"]).is_err() { continue; }
            let os = text(format!("{at}/etc/os-release")); let get = |k: &str| os.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").trim_matches('"').to_string(); if get("ID=") != "astraos" { continue; }
            let who: Value = serde_json::from_str(&text(format!("{at}/etc/astra/people.json"))).unwrap_or_default(); let who: Vec<Value> = who["all"].as_array().into_iter().flatten().map(|p| json!({ "name": p["name"], "user": p["user"], "face": p["face"] })).collect();
            v.push(json!({ "disk": d["dev"], "model": d["model"], "size": d["size"], "out": d["out"], "part": dev, "boot": boot["dev"], "version": get("VERSION_ID="), "people": who }));
        }
    } v
}

pub fn run(w: &Value, say: Say) -> Res<Value> {
    if !crate::device::live() { return Err("astraOS is installed already".into()); }
    let keep = w["keep"] == true; let dev = w["disk"].as_str().unwrap_or("").to_string(); log(&format!("install: {dev}{}", if keep { ", its people stay" } else { "" }));
    let r = if keep { over(w["part"].as_str().unwrap_or(""), say) } else { new(&dev, say) }; let _ = fs::remove_dir_all(format!("{WORK}/over"));
    match &r { Ok(_) => log("install: done"), Err(x) => log(&format!("install: {x}")) } r
}
fn step(say: Say, t: &str, k: f64) { say(json!({ "text": t, "part": k })); }

/// A whole disk for the system. Nothing of what was on it stays.
fn new(dev: &str, say: Say) -> Res<Value> {
    let d = disk::all().into_iter().find(|d| d["dev"] == dev).ok_or("This disk is no longer there")?; if d["ro"] == true { return Err("This disk can only be read".into()); } if d["system"] == true || d["stick"] == true { return Err("astraOS runs from this disk now: choose another one".into()); }
    let (size, ss) = (d["size"].as_u64().unwrap_or(0), d["block"].as_u64().unwrap_or(512)); if size < LEAST { return Err("This disk is too small: astraOS needs at least 20 GB".into()); }
    files()?; step(say, "Preparing the disk", 0.01); disk::free(&d)?;
    let f = File::options().read(true).write(true).open(dev).map_err(e("This disk cannot be opened"))?;
    let l = disks::write(&f, size, ss, &[(disks::MIB, disks::BIOS, "BIOS boot"), (1024 * disks::MIB, disks::EFI, "ESP"), (0, disks::LINUX, NAME)]).map_err(e("The disk could not be written"))?; disk::again(&f, dev, 3)?;
    let (boot, root) = (disk::node(dev, 2), disk::node(dev, 3)); let id = l[2].uuid.to_lowercase();
    // what an installed system has otherwise than the one on the stick
    let over = format!("{WORK}/over"); let _ = fs::remove_dir_all(&over); put(&format!("{over}/etc/machine-id"), format!("{}\n", number()?).as_bytes())?; put(&format!("{over}/etc/fstab"), fstab().as_bytes())?; put(&format!("{over}/.whiteout"), b"/etc/machine-id\n/var/log/astra\n/var/lib/astra/device\n/run/astra-live\n")?;
    step(say, "Copying astraOS", 0.03); let all = tops().iter().map(|t| size_of(&Path::new("/").join(t))).sum::<u64>() + size_of(Path::new("/var")); let from = written(dev); let (a, b) = (std::ffi::CString::new(format!("PARTUUID={id}")).unwrap(), std::ffi::CString::new(over).unwrap());
    let r = wait(move || { let r = unsafe { libc::syscall(506, a.as_ptr(), b.as_ptr()) }; if r < 0 { Err(std::io::Error::last_os_error()) } else { Ok(()) } }, || say(json!({ "text": "Copying astraOS", "part": 0.03 + 0.52 * ((written(dev).saturating_sub(from)) as f64 / all.max(1) as f64).min(1.0) })))?;
    r.map_err(e("The system could not be copied to the disk"))?; f.sync_all().map_err(e("The disk could not be written"))?;
    let _ = label(&root, NAME); let mut h = Held(vec![]); let at = format!("{WORK}/root"); h.mount(&root, &at, &["-t", "ext4"]).map_err(e("The new system cannot be opened"))?; packs(&at, &mut h, say, 0.56, 0.86)?;
    step(say, "Making it start", 0.88); disk::format(&boot, "fat", "ESP", (0, 0))?; start(&boot, &id, &mut h)?; bios(dev)?;
    step(say, "Looking at it once more", 0.94); same(&at)?; h.free().map_err(e("The disk could not be closed"))?; unsafe { libc::sync(); } f.sync_all().map_err(e("The disk could not be written"))?; step(say, "Done", 1.0); Ok(json!({ "disk": dev, "part": root }))
}

/// The name of an ext4 file system that is not mounted.
fn label(dev: &str, name: &str) -> std::io::Result<()> {
    use std::os::unix::fs::FileExt; let f = File::options().read(true).write(true).open(dev)?; let mut b = vec![0u8; 4096]; f.read_exact_at(&mut b, 0)?; let s = &mut b[1024..2048]; if s[0x38..0x3a] != [0x53, 0xef] { return Ok(()); }
    s[0x78..0x88].fill(0); let n = name.len().min(16); s[0x78..0x78 + n].copy_from_slice(&name.as_bytes()[..n]);
    if u32::from_le_bytes([s[0x64], s[0x65], s[0x66], s[0x67]]) & 0x400 != 0 { let c = s[..0x3fc].iter().fold(!0u32, |c, x| (0..8).fold(c ^ *x as u32, |c, _| if c & 1 != 0 { c >> 1 ^ 0x82f6_3b78 } else { c >> 1 })); s[0x3fc..].copy_from_slice(&c.to_le_bytes()); }
    f.write_all_at(&b, 0)?; f.sync_all()
}

/// The system anew, the people and what is theirs as before.
fn over(part: &str, say: Say) -> Res<Value> {
    let k = found().into_iter().find(|k| k["part"] == part).ok_or("There is no astraOS on this disk any more")?; let dev = k["disk"].as_str().unwrap_or("").to_string(); files()?; step(say, "Looking at the disk", 0.01);
    let d = disk::all().into_iter().find(|d| d["dev"] == dev.as_str()).ok_or("This disk is no longer there")?; disk::free(&d)?; let _ = sh("fsck.ext4", &["-p", part]);
    let id = d["parts"].as_array().into_iter().flatten().find(|p| p["dev"] == part).and_then(|p| p["num"].as_u64()).and_then(|n| { let f = File::open(&dev).ok()?; disks::table(&f, d["block"].as_u64().unwrap_or(512)).parts.into_iter().find(|p| p.num as u64 == n) }).map(|p| p.uuid.to_lowercase()).filter(|u| !u.is_empty()).ok_or("The partition layout of this disk is not supported")?;
    let mut h = Held(vec![]); let at = format!("{WORK}/root"); h.mount(part, &at, &["-t", "ext4"])?; let (fresh, old) = (format!("{at}/.astra-new"), format!("{at}/.astra-old"));
    // (an earlier try that was cut off: what it had put aside is put back first)
    if let Ok(l) = fs::read_dir(&old) { for f in l.flatten() { let to = Path::new(&at).join(f.file_name()); if to.symlink_metadata().is_err() { let _ = fs::rename(f.path(), to); } } } let _ = fs::remove_dir_all(&fresh); let _ = fs::remove_dir_all(&old);
    let l = tops(); let all: u64 = l.iter().map(|t| size_of(&Path::new("/").join(t))).sum(); let c = std::ffi::CString::new(at.clone()).unwrap(); let mut s: libc::statvfs = unsafe { std::mem::zeroed() }; unsafe { libc::statvfs(c.as_ptr(), &mut s); } let free = s.f_bavail as u64 * s.f_frsize as u64; if free < all / 10 * 12 + (512 << 20) { return Err(format!("Not enough room: {} GB more must be free on this disk", ((all / 10 * 12 + (512 << 20) - free) / 1_000_000_000) + 1)); }
    // what they had added, by name
    let names = |p: &str| -> Vec<String> { fs::read_dir(p).into_iter().flatten().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect() }; let have = names("/var/tpkg/installed"); let mut again: Vec<String> = names(&format!("{at}/var/tpkg/installed")).into_iter().filter(|n| !have.contains(n)).collect(); again.extend(text(format!("{at}/{AGAIN}")).lines().map(String::from)); again.sort(); again.dedup();
    step(say, "Copying astraOS", 0.04); fs::create_dir_all(&fresh).map_err(e("The disk could not be written"))?; let from = used(&at); let (to, w) = (fresh.clone(), at.clone());
    let r = wait(move || { let mut a = vec!["-a".to_string()]; a.extend(l.iter().map(|t| format!("/{t}"))); a.push("/etc".into()); a.push(to); let a: Vec<&str> = a.iter().map(|s| s.as_str()).collect(); sh("cp", &a) }, || say(json!({ "text": "Copying astraOS", "part": 0.04 + 0.5 * ((used(&w).saturating_sub(from)) as f64 / all.max(1) as f64).min(1.0) })))?; r.map_err(e("The system could not be copied to the disk"))?;
    step(say, "Keeping what is yours", 0.55); for n in STAYS { let (a, b) = (format!("{at}/etc/{n}"), format!("{fresh}/etc/{n}")); if Path::new(&a).symlink_metadata().is_err() { continue; } let _ = fs::remove_dir_all(&b); let _ = fs::remove_file(&b); sh("cp", &["-a", &a, &b]).map_err(e("Your settings could not be kept"))?; }
    let g = groups(&text(format!("{at}/etc/group")), &text("/etc/group")); put(&format!("{fresh}/etc/group"), g.as_bytes())?;
    // from here on it goes quickly: names are changed, nothing is copied
    unsafe { libc::sync(); } fs::create_dir_all(&old).map_err(e("The disk could not be written"))?; for n in names(&fresh) { let a = format!("{at}/{n}"); if Path::new(&a).symlink_metadata().is_ok() { fs::rename(&a, format!("{old}/{n}")).map_err(e("The disk could not be written"))?; } fs::rename(format!("{fresh}/{n}"), &a).map_err(e("The disk could not be written"))?; }
    let _ = fs::remove_dir_all(format!("{at}/var/tpkg/installed")); fs::create_dir_all(format!("{at}/var/tpkg")).map_err(e("The disk could not be written"))?; for n in names("/var/tpkg") { if n != "cache" { sh("cp", &["-a", &format!("/var/tpkg/{n}"), &format!("{at}/var/tpkg/")])?; } }
    let _ = fs::remove_dir_all(&fresh); unsafe { libc::sync(); } let _ = wait(move || fs::remove_dir_all(&old), || {});
    packs(&at, &mut h, say, 0.58, 0.86)?; again.extend(text(format!("{at}/{AGAIN}")).lines().map(String::from)); again.sort(); again.dedup(); again.retain(|n| !Path::new(&format!("{at}/var/tpkg/installed/{n}")).exists()); if !again.is_empty() { put(&format!("{at}/{AGAIN}"), (again.join("\n") + "\n").as_bytes())?; }
    step(say, "Making it start", 0.88); let boot = k["boot"].as_str().unwrap_or("").to_string(); if start(&boot, &id, &mut h).is_err() { disk::format(&boot, "fat", "ESP", (0, 0))?; start(&boot, &id, &mut h)?; } bios(&dev)?;
    step(say, "Looking at it once more", 0.94); same(&at)?; h.free().map_err(e("The disk could not be closed"))?; unsafe { libc::sync(); } step(say, "Done", 1.0); Ok(json!({ "disk": dev, "part": part }))
}
/// The groups of the old system, with those the new one has besides.
fn groups(old: &str, new: &str) -> String {
    let mut v: Vec<Vec<String>> = old.lines().filter(|l| l.split(':').count() == 4).map(|l| l.split(':').map(String::from).collect()).collect();
    for l in new.lines() { let f: Vec<String> = l.split(':').map(String::from).collect(); if f.len() == 4 && !v.iter().any(|o| o[0] == f[0]) { v.push(f); } }
    v.iter().map(|f| f.join(":") + "\n").collect()
}
fn number() -> Res<String> { let mut b = [0u8; 16]; File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).map_err(e("No random numbers"))?; Ok(hex(&b)) }
fn hex(b: &[u8]) -> String { b.iter().map(|c| format!("{c:02x}")).collect() }
fn fstab() -> String { format!("PARTLABEL={NAME} / ext4 defaults 0 1\nPARTLABEL=ESP /boot/efi vfat noauto 0 2\n") }
/// Everything that makes it start is there, before anything is written. (The
/// build of the image asks for the same: image/build.py, NEEDED_FILES.)
fn files() -> Res<()> {
    let there = |f: &str| { let mut b = [0u8; 64]; let ok = File::open(f).and_then(|mut x| x.read(&mut b)).is_ok_and(|n| n > 0); if !ok { log(&format!("install: {f} is missing")); } ok };
    let mut gone: Vec<String> = ["/boot/freetnu".to_string(), format!("{BOOT}/limine.conf"), format!("{LIMINE}/BOOTX64.EFI")].into_iter().filter(|f| !there(f)).collect();
    // for computers from before UEFI only
    gone.extend([format!("{LIMINE}/limine-bios.sys"), format!("{LIMINE}/limine")].into_iter().filter(|f| !there(f) && !uefi()));
    // (pictures: it starts without them too)
    for f in ["start.png", "start.splash"] { there(&format!("{BOOT}/{f}")); }
    if gone.is_empty() { Ok(()) } else { Err(format!("This USB drive is incomplete. Create a new one. ({})", gone.iter().map(|f| f.rsplit('/').next().unwrap_or(f)).collect::<Vec<_>>().join(", "))) }
}
/// Was this computer started by UEFI?
fn uefi() -> bool { Path::new("/sys/firmware/efi").exists() }
/// The small part of the disk from which the computer starts.
fn start(boot: &str, id: &str, h: &mut Held) -> Res<()> {
    let at = format!("{WORK}/boot"); h.mount(boot, &at, &["-t", "vfat"])?; let conf = fs::read_to_string(format!("{BOOT}/limine.conf")).map_err(e("The installation drive is incomplete"))?.replace("@ROOT@", id);
    let copy = |from: &str, to: &str| -> Res<()> { let b = fs::read(from).map_err(e("The installation drive is incomplete"))?; let to = format!("{at}/{to}"); put(&to, &b)?; if fs::read(&to).ok().as_ref() != Some(&b) { return Err("The disk could not be written".into()); } Ok(()) };
    copy("/boot/freetnu", "boot/freetnu")?; for (from, to) in [(format!("{BOOT}/start.splash"), "boot/start.splash"), (format!("{BOOT}/start.png"), "boot/limine/start.png"), (format!("{LIMINE}/limine-bios.sys"), "boot/limine/limine-bios.sys")] { if Path::new(&from).exists() { copy(&from, to)?; } } let conf = if Path::new(&format!("{BOOT}/start.splash")).exists() { conf } else { conf.lines().filter(|l| !l.contains("start.splash")).map(|l| l.to_string() + "\n").collect() }; copy(&format!("{LIMINE}/BOOTX64.EFI"), "EFI/BOOT/BOOTX64.EFI")?; if Path::new(&format!("{LIMINE}/BOOTIA32.EFI")).exists() { copy(&format!("{LIMINE}/BOOTIA32.EFI"), "EFI/BOOT/BOOTIA32.EFI")?; }
    let _ = fs::remove_file(format!("{at}/boot/freetnu.old")); put(&format!("{at}/boot/limine/limine.conf"), conf.as_bytes())?; put(&format!("{at}/EFI/BOOT/limine.conf"), conf.as_bytes())?; if let Ok(f) = File::open(format!("{at}/boot/limine/limine.conf")) { let _ = f.sync_all(); } let m = h.0.pop().unwrap_or_default(); sh("umount", &[&m]).map(|_| ())
}
/// For computers from before UEFI.
fn bios(dev: &str) -> Res<()> { let r = sh(&format!("{LIMINE}/limine"), &["bios-install", dev]).map(|_| ()).map_err(e("The start of the disk could not be written")); if r.is_err() && uefi() { return Ok(()); } r }

/// What the stick carries beside the system: it would be too much to hold in
/// memory while it runs from there. ProtonTNU is among it. If something is wrong
/// with it the system is installed all the same, and fetches it from the network.
fn packs(at: &str, h: &mut Held, say: Say, from: f64, to: f64) -> Res<()> {
    let had = h.0.len(); let Err(x) = beside(at, h, say, from, to) else { return Ok(()) }; log(&format!("install: without what lies beside the system: {x}"));
    while h.0.len() > had { let m = h.0.pop().unwrap_or_default(); let _ = sh("umount", &[&m]); } let _ = fs::remove_dir_all(format!("{at}/var/tmp/astra")); put(&format!("{at}/{AGAIN}"), b"protontnu\n")
}
fn beside(at: &str, h: &mut Held, say: Say, from: f64, to: f64) -> Res<()> {
    // the stick is our image as it is, or a FAT one with the files of the image on it
    let mut stick = None; let side = format!("{WORK}/stick"); let mut fat = Held(vec![]); for d in disk::all().into_iter().filter(|d| d["stick"] == true) {
        if let Some(f) = d["dev"].as_str().and_then(|n| File::open(n).ok()) { if let Some(l) = disks::iso::folder(&f, "ASTRAOS", "packs") { stick = Some((Some(f), String::new(), l)); break; } }
        for p in d["parts"].as_array().into_iter().flatten().filter(|p| p["fs"] == "fat") { let dir = match p["at"].as_str().filter(|a| !a.is_empty()) { Some(a) => a.to_string(), None => { if fat.mount(p["dev"].as_str().unwrap_or(""), &side, &["-t", "vfat", "-o", "ro"]).is_err() { continue; } side.clone() } }; let l: Vec<disks::iso::Entry> = fs::read_dir(format!("{dir}/packs")).into_iter().flatten().flatten().filter_map(|x| Some(disks::iso::Entry { name: x.file_name().to_string_lossy().into(), at: 0, size: x.metadata().ok()?.len() })).collect(); if l.iter().any(|x| x.name == "list") { stick = Some((None, format!("{dir}/packs"), l)); break; } let _ = fat.free(); }
        if stick.is_some() { break; }
    }
    let Some((f, dir_, l)) = stick else { log("install: the stick is not found, no packages beside"); return put(&format!("{at}/{AGAIN}"), b"protontnu\n"); }; let Some(list) = l.iter().find(|x| x.name == "list") else { return Ok(()) }; let open = |x: &disks::iso::Entry| -> Res<File> { match &f { Some(f) => f.try_clone(), None => File::open(format!("{dir_}/{}", x.name)) }.map_err(e("The stick cannot be read")) }; let b = disks::at(&open(list)?, list.at, list.size as usize);
    let list: Vec<Vec<String>> = String::from_utf8_lossy(&b).lines().map(|l| l.split_whitespace().map(String::from).collect::<Vec<_>>()).filter(|l: &Vec<String>| l.len() == 3).collect(); let all: u64 = list.iter().filter_map(|x| l.iter().find(|y| y.name == x[1])).map(|x| x.size).sum(); let mut done = 0u64; let dir = format!("{at}/var/tmp/astra"); let _ = fs::remove_dir_all(&dir); fs::create_dir_all(&dir).map_err(e("The disk could not be written"))?;
    let half = from + (to - from) * 0.4; let mut names = vec![];
    for x in &list {
        let Some(y) = l.iter().find(|y| y.name == x[1]) else { return Err("This USB drive is incomplete. Create a new one.".into()) }; let to = format!("{dir}/{}", y.name); let f = open(y)?; let mut o = File::create(&to).map_err(e("The disk could not be written"))?; let mut sum = Sha256::new(); let mut p = 0;
        while p < y.size { let n = (y.size - p).min(4 << 20) as usize; let b = disks::at(&f, y.at + p, n); if b.len() < n { return Err("The USB drive could not be read completely".into()); } sum.update(&b[..n]); o.write_all(&b[..n]).map_err(e("The disk could not be written"))?; p += n as u64; done += n as u64; step(say, "Adding what games need", from + (half - from) * (done as f64 / all.max(1) as f64)); }
        if hex(&sum.finalize()) != x[2] { log(&format!("install: {}: another sum", y.name)); return Err("The USB drive is damaged. Create a new one.".into()); } names.push(format!("/var/tmp/astra/{}", y.name));
    }
    for d in ["proc", "dev", "sys"] { h.mount(&format!("/{d}"), &format!("{at}/{d}"), &["--bind"])?; }
    let (a, was) = (at.to_string(), used(at)); let r = wait(move || { let mut v = vec![a.as_str(), "tpkg", "install", "-y"]; v.extend(names.iter().map(|n| n.as_str())); sh("chroot", &v) }, || step(say, "Adding what games need", half + (to - half) * ((used(at).saturating_sub(was)) as f64 / (all * 3).max(1) as f64).min(1.0)))?;
    for _ in 0..3 { let m = h.0.pop().unwrap_or_default(); sh("umount", &[&m])?; } let _ = fs::remove_dir_all(&dir); r.map(|_| ()).map_err(e("What games need could not be added"))
}
/// Some of what matters most is read back and compared.
fn same(at: &str) -> Res<()> { for f in ["/sbin/bootd", "/System/Core/sysboard", "/System/Core/astrad", "/bin/tsh", "/etc/os-release"] { let a = fs::read(f).map_err(e("The installation drive is incomplete"))?; if fs::read(format!("{at}{f}")).ok().as_ref() != Some(&a) { log(&format!("install: {f} is different")); return Err("The written data could not be verified. The disk may be damaged.".into()); } } Ok(()) }

/// After installing anew: what people had added comes back by itself.
pub fn later() {
    let list = format!("/{AGAIN}"); if crate::device::live() || !Path::new(&list).exists() { return; }
    std::thread::spawn(move || { let mut wait = 20; loop {
        std::thread::sleep(Duration::from_secs(wait)); wait = (wait * 2).min(1800); let _one = crate::work::PACKS.lock().unwrap_or_else(|e| e.into_inner()); if sh("tpkg", &["update"]).is_err() { continue; }
        let (mut left, l) = (vec![], text(&list)); for n in l.lines().filter(|n| !n.is_empty() && !n.starts_with('-')) { if sh("tpkg", &["install", "-y", n]).is_err() { left.push(n.to_string()); } } let _ = if left.is_empty() { fs::remove_file(&list) } else { fs::write(&list, left.join("\n") + "\n") }; if left.is_empty() || wait == 1800 { return; }
    } });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn both_groups() { assert_eq!(groups("root:x:0:\nwheel:x:10:ada\nada:x:1000:", "root:x:0:\nwheel:x:10:\nnetdev:x:28:"), "root:x:0:\nwheel:x:10:ada\nada:x:1000:\nnetdev:x:28:\n"); }
}

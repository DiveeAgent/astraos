//! NVIDIA's own driver, straight from NVIDIA: the version that fits the card
//! and has been tried with our kernel (assets/linux/nvidia.json). DKMS makes it
//! anew by itself for each kernel that comes later.
use crate::{log, work::run};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

type Say<'a> = &'a mut dyn FnMut(Value);
/// The version that is installed.
pub const MARK: &str = "/var/lib/astra/nvidia-driver";
const PLACE: &str = "/var/cache/astra";
const FROM: &str = "https://download.nvidia.com/XFree86/Linux-x86_64";
fn text(p: impl AsRef<Path>) -> String { fs::read_to_string(p).unwrap_or_default().trim().to_string() }
fn list() -> Vec<Value> { serde_json::from_str(&text("/System/Library/Astra/linux/nvidia.json")).unwrap_or_default() }
fn number(v: &Value) -> u32 { v.as_str().and_then(|s| u32::from_str_radix(s.trim_start_matches("0x"), 16).ok()).unwrap_or(0) }
/// The driver for a card with this number; none for those that only the one from Linux knows (before 2014).
fn of(l: &[Value], id: u16) -> Option<Value> { l.iter().find(|x| (number(&x["from"])..=number(&x["to"])).contains(&(id as u32))).cloned() }
pub fn fits(id: u16) -> Option<Value> { if cfg!(target_arch = "x86_64") { of(&list(), id) } else { None } }
/// The driver for this computer: that of the newest of its cards.
pub fn here() -> Option<Value> { let mut v: Vec<u16> = ground::parts::bus().iter().filter(|d| d.graphics() && d.maker == 0x10de).map(|d| d.id).collect(); v.sort(); v.iter().rev().find_map(|i| fits(*i)) }
/// It is there, but another one is meant to be by now.
pub fn old() -> bool { let m = text(MARK); !m.is_empty() && here().is_some_and(|h| h["version"] != m.as_str()) }

/// For which kernels: every one whose headers are here.
fn kernels() -> Vec<String> { let mut v: Vec<String> = fs::read_dir("/usr/lib/modules").into_iter().flatten().flatten().filter(|e| e.path().join("build").exists() && e.path().join("kernel").exists()).map(|e| e.file_name().to_string_lossy().into_owned()).collect(); v.sort(); v }
fn part(v: &Value, a: f64, b: f64) -> Value { json!({ "text": v["text"], "part": v["part"].as_f64().map(|p| a + (b - a) * p) }) }
pub fn get(say: Say) -> Result<Value, String> {
    let d = here().ok_or("There is no driver from NVIDIA for this graphics card")?; let v = d["version"].as_str().unwrap_or("").to_string(); if text(MARK) == v { return Ok(json!({ "restart": true })); }
    let name = format!("NVIDIA-Linux-x86_64-{v}.run"); let file = format!("{PLACE}/{name}"); fs::create_dir_all(PLACE).map_err(|e| e.to_string())?; let all = d["size"].as_u64().unwrap_or(1); let have = fs::metadata(&file).map_or(0, |m| m.len());
    if crate::update::free("/var") < all.saturating_sub(have) + (2500 << 20) { return Err("There is not enough room on the disk".into()); }
    if have != all { bring(&format!("{FROM}/{v}/{name}"), &file, all, &mut |p| say(json!({ "text": "", "part": p * 0.7 })))?; }
    if crate::update::sum(Path::new(&file)).ok().as_deref() != d["sha256"].as_str() { let _ = fs::remove_file(&file); return Err("The transferred data could not be verified".into()); }
    say(json!({ "text": "", "part": 0.72 })); let k = kernels(); let Some(newest) = k.last() else { return Err("The parts of the kernel that drivers are made with are missing".into()) }; let was = text(MARK); if !was.is_empty() { gone(); }
    // (programs of 32 bits, as many games are, find it here)
    let _ = fs::create_dir_all("/usr/lib/i386-linux-gnu"); let tmp = "/var/tmp/astra-nvidia"; let _ = fs::create_dir_all(tmp); log(&format!("nvidia: {v} for {newest}"));
    let r = run("sh", &[&file, "--silent", "--no-questions", "--ui=none", "--dkms", &format!("--kernel-module-type={}", d["modules"].as_str().unwrap_or("open")), &format!("--kernel-name={newest}"), "--no-x-check", "--no-nouveau-check", "--no-systemd", "--no-rebuild-initramfs", "--skip-module-load", "--install-compat32-libs", "--compat32-libdir=/usr/lib/i386-linux-gnu", &format!("--tmpdir={tmp}")], &mut |v| say(part(&v, 0.74, 0.74)));
    let _ = fs::remove_dir_all(tmp); if let Err(e) = r { let l = text("/var/log/nvidia-installer.log"); log(&format!("nvidia: {e}\n{}", l.lines().rev().take(25).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n"))); return Err("The driver from NVIDIA could not be installed".into()); }
    for x in &k { if x != newest { let _ = run("dkms", &["install", &format!("nvidia/{v}"), "-k", x], &mut |_| {}); } }
    settle(); let _ = run("depmod", &["-a", newest], &mut |_| {}); fs::write(MARK, format!("{v}\n")).map_err(|e| e.to_string())?; let _ = fs::remove_file(&file); say(json!({ "text": "", "part": 1.0 })); Ok(json!({ "restart": true }))
}
/// How it is used: with the picture of the console, asleep when nobody needs it, and with its memory kept while the computer sleeps.
fn settle() {
    let _ = fs::write("/etc/modprobe.d/astra-nvidia.conf", "# written with NVIDIA's own driver (astrad/src/nvidia.rs)\nblacklist nouveau\noptions nvidia-drm modeset=1 fbdev=1\noptions nvidia NVreg_DynamicPowerManagement=0x02 NVreg_PreserveVideoMemoryAllocations=1 NVreg_TemporaryFilePath=/var/tmp\n");
    let _ = fs::write("/etc/modules-load.d/astra-nvidia.conf", "nvidia-drm\nnvidia-uvm\n");
    let _ = fs::write("/etc/udev/rules.d/80-astra-nvidia.rules", "# a card that nobody uses goes to sleep\nACTION==\"add|bind\", SUBSYSTEM==\"pci\", ATTR{vendor}==\"0x10de\", ATTR{class}==\"0x03*\", TEST==\"power/control\", ATTR{power/control}=\"auto\"\n");
    let p = "/etc/elogind/system-sleep"; let f = format!("{p}/astra-nvidia"); let _ = fs::create_dir_all(p); let _ = fs::write(&f, "#!/bin/sh\n[ -e /proc/driver/nvidia/suspend ] || exit 0\ncase $1 in pre) echo suspend > /proc/driver/nvidia/suspend;; post) echo resume > /proc/driver/nvidia/suspend;; esac\n"); use std::os::unix::fs::PermissionsExt; let _ = fs::set_permissions(&f, fs::Permissions::from_mode(0o755));
}
fn gone() { let _ = Command::new("nvidia-uninstall").args(["--silent", "--ui=none"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status(); }
pub fn drop() -> Result<Value, String> { gone(); for f in ["/etc/modprobe.d/astra-nvidia.conf", "/etc/modules-load.d/astra-nvidia.conf", "/etc/udev/rules.d/80-astra-nvidia.rules", "/etc/elogind/system-sleep/astra-nvidia", MARK] { let _ = fs::remove_file(f); } if Path::new("/usr/bin/nvidia-smi").exists() { return Err("The driver could not be removed".into()); } Ok(json!({ "restart": true })) }
/// A large file, from where it was; it may take as long as it takes, as long as something comes.
pub fn bring(url: &str, to: &str, all: u64, say: &mut dyn FnMut(f64)) -> Result<(), String> {
    let size = || fs::metadata(to).map_or(0, |m| m.len()); if size() > all { let _ = fs::remove_file(to); } for i in 0..8 {
        let mut c = Command::new("curl").args(["-fsSL", "--proto", "=https", "--connect-timeout", "20", "--speed-time", "45", "--speed-limit", "1000", "-C", "-", "-o", to, url]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| format!("curl: {e}"))?;
        let s = loop { if let Ok(Some(s)) = c.try_wait() { break s; } say(size() as f64 / all as f64); std::thread::sleep(std::time::Duration::from_millis(400)); }; if size() == all { return Ok(()); } if size() > all || matches!(s.code(), Some(33 | 36)) { let _ = fs::remove_file(to); } std::thread::sleep(std::time::Duration::from_secs(2 + 3 * i)); }
    Err("NVIDIA is not responding. Check your connection.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn the_one_for_the_card() {
        let l: Vec<Value> = serde_json::from_str(include_str!("../../assets/linux/nvidia.json")).unwrap(); let v = |id: u16| of(&l, id).map(|x| x["version"].as_str().unwrap().split('.').next().unwrap().to_string());
        // GTX 860M, GTX 750 Ti, GTX 1080, Titan V; RTX 2060, GTX 1650, RTX 3050, RTX 5090; GTX 680M and GT 710 stay with the one from Linux
        for i in [0x1392, 0x1380, 0x1b80, 0x1d81] { assert_eq!(v(i).as_deref(), Some("580")); } for i in [0x1f08, 0x1f82, 0x25a2, 0x2b85] { assert_eq!(v(i).as_deref(), Some("620")); } for i in [0x11a0, 0x128b, 0x0dcd] { assert_eq!(v(i), None); }
        for x in &l { assert!(x["sha256"].as_str().unwrap().len() == 64 && x["size"].as_u64().unwrap() > 300_000_000); }
    }
}

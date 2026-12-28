//! The packages of Debian: what the Market has from the system itself, and what
//! people who develop ask for.
use crate::{log, work};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};

type Say<'a> = &'a mut dyn FnMut(Value);
/// While it is there, packages are being laid out: after a power cut that is brought to its end.
const BUSY: &str = "/var/lib/astra/packages-busy";
fn command(p: &str, a: &[&str]) -> Command { let mut c = Command::new(p); c.args(a).env("LC_ALL", "C.UTF-8").env("DEBIAN_FRONTEND", "noninteractive").env("DEBCONF_NONINTERACTIVE_SEEN", "true").env("PATH", "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin").env("HOME", "/root").env("TERM", "dumb").stdin(Stdio::null()); c }
/// "dlstatus:3:42.5:..." while it is fetched, "pmstatus:mesa:80.0:..." while it is laid out: together from 0 to 1.
fn far(l: &str) -> Option<f64> { let mut f = l.split(':'); let k = f.next()?; let p = f.nth(1)?.parse::<f64>().ok()? / 100.0; match k { "dlstatus" => Some(p * 0.6), "pmstatus" => Some(0.6 + p * 0.4), _ => None } }
/// apt-get with `a`; where it is, and what went wrong.
pub fn get(a: &[&str], say: Say) -> Result<(), String> {
    let _ = std::fs::write(BUSY, ""); let mut v = vec!["-y", "-q", "-o", "Dpkg::Use-Pty=0", "-o", "APT::Status-Fd=1", "-o", "Dpkg::Options::=--force-confdef", "-o", "Dpkg::Options::=--force-confold", "-o", "DPkg::Lock::Timeout=300", "--no-install-recommends"]; v.extend(a); let r = one("apt-get", &v, say); let _ = std::fs::remove_file(BUSY); r
}
fn one(p: &str, a: &[&str], say: Say) -> Result<(), String> {
    let mut c = command(p, a).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("{p}: {e}"))?; let er = c.stderr.take().unwrap(); let t = std::thread::spawn(move || BufReader::new(er).lines().map_while(Result::ok).filter(|l| l.starts_with("E: ") || l.contains("rror")).last().unwrap_or_default());
    for l in BufReader::new(c.stdout.take().unwrap()).lines().map_while(Result::ok) { if let Some(p) = far(&l) { say(json!({ "text": "", "part": p })); } } let ok = c.wait().is_ok_and(|s| s.success()); let e = t.join().unwrap_or_default(); if ok { return Ok(()); } log(&format!("{p} {}: {e}", a.join(" ")));
    Err(if e.contains("Failed to fetch") || e.contains("resolv") || e.contains("Unable to fetch") || e.contains("Unable to locate") && !fresh() { "The server cannot be reached. Check your connection.".into() } else { e.trim_start_matches("E: ").to_string() }).map_err(|e: String| if e.is_empty() { "it did not work".into() } else { e })
}
/// The lists of what there is have been fetched, at some time.
fn fresh() -> bool { std::fs::read_dir("/var/lib/apt/lists").into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().contains("Packages")) }
fn age() -> u64 { std::fs::metadata("/var/lib/apt/lists/partial").ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).map_or(u64::MAX, |d| d.as_secs()) }
pub fn update() -> Result<(), String> { get(&["update"], &mut |_| {}) }
/// These, with what they need; the lists of what there is are no older than an hour.
pub fn install(l: &[&str], say: Say) -> Result<(), String> { if age() > 3600 || !fresh() { let r = update(); if r.is_err() && !fresh() { return r; } } let mut a = vec!["install"]; a.extend(l); match get(&a, say) { Err(_) if age() > 60 => { update()?; get(&a, say) } r => r } }
/// Programs of 32 bits, which Steam and many Windows programs are.
pub fn both() -> Result<(), String> { let o = Command::new("dpkg").arg("--print-foreign-architectures").output().map_err(|e| e.to_string())?; if String::from_utf8_lossy(&o.stdout).lines().any(|l| l == "i386") { return Ok(()); } one("dpkg", &["--add-architecture", "i386"], &mut |_| {})?; update() }
pub fn remove(l: &[&str], say: Say) -> Result<(), String> { let mut a = vec!["remove", "--autoremove"]; a.extend(l); get(&a, say) }
/// Of the packages a system had (its `status`), those that somebody asked for and that ours does not have.
pub fn added(had: &str, auto: &str, ours: &str) -> Vec<String> {
    fn list(t: &str) -> Vec<&str> { t.split("\n\n").filter(|p| p.lines().any(|l| l == "Status: install ok installed")).filter_map(|p| p.lines().find_map(|l| l.strip_prefix("Package: "))).collect() } let by: Vec<&str> = auto.split("\n\n").filter(|p| p.lines().any(|l| l == "Auto-Installed: 1")).filter_map(|p| p.lines().find_map(|l| l.strip_prefix("Package: "))).collect(); let ours = list(ours);
    list(had).into_iter().filter(|n| !ours.contains(n) && !by.contains(n) && !n.starts_with("linux-image-") && !n.starts_with("linux-headers-")).map(String::from).collect()
}
#[test] fn what_somebody_added() { let p = |n: &str| format!("Package: {n}\nStatus: install ok installed\nVersion: 1\n\n"); assert_eq!(added(&[p("bash"), p("htop"), p("libhtop"), "Package: gone\nStatus: deinstall ok config-files\n\n".into(), p("linux-image-7.3.8+deb13-amd64")].concat(), "Package: libhtop\nArchitecture: amd64\nAuto-Installed: 1\n", &p("bash")), ["htop"]); }
/// One of universev2, which Debian does not have (crates/tpkg).
pub fn tpkg(n: &str) -> Result<(), String> { let _one = work::PACKS.lock().unwrap_or_else(|e| e.into_inner()); if !Path::new("/var/tpkg/lists").exists() { let _ = command("tpkg", &["update"]).stdout(Stdio::null()).status(); } let o = command("tpkg", &["install", "-y", n]).output().map_err(|e| format!("tpkg: {e}"))?; if o.status.success() { return Ok(()); } let e = String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("").to_string(); if e.contains("unable to locate") || e.contains("FreeTNU") || e.contains(" is in ") || e.contains(" are in ") || e.contains("part of astraOS") || e.contains("without it") || e.contains("already") { log(&format!("packages: {e}")); return Ok(()); } Err(e) }
/// Is there a package of this name?
pub fn knows(n: &str) -> bool { Command::new("apt-cache").args(["show", "--no-all-versions", n]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) }
/// What a power cut has left half done is brought to its end.
pub fn mend() { if !Path::new(BUSY).exists() { return; } log("packages: the last time was cut off"); let _one = work::PACKS.lock().unwrap_or_else(|e| e.into_inner()); let r = one("dpkg", &["--configure", "-a", "--force-confold"], &mut |_| {}); let q = get(&["install", "-f"], &mut |_| {}); if let (Err(e), _) | (_, Err(e)) = (r, q) { log(&format!("packages: {e}")); } }
#[test] fn how_far_it_is() { assert_eq!(far("dlstatus:1:50.0:Retrieving file 1 of 2"), Some(0.3)); assert_eq!(far("pmstatus:libc6:50.0:Unpacking"), Some(0.8)); assert_eq!(far("Reading package lists..."), None); assert_eq!(far("pmerror:/x:0:y"), None); }

//! Mozilla's own build of the engine of our Browser, fetched when somebody asks
//! for it. It brings what protected music and films need (Apple Music, Spotify,
//! Netflix), which the engine of the system lacks. `astra-guest web` starts it.
//! It stays up to date by itself: once a day we look for a newer one.
use crate::log;
use crate::work::run;
use serde_json::{json, Value};
use std::path::Path;
use std::process::{Command, Stdio};

const HOME: &str = "/var/lib/astra/web"; const RUNTIME: &str = "/usr/lib/glibc-runtime"; const HOUSE: &str = "/usr/lib/firefox";
const FROM: &str = "https://download-installer.cdn.mozilla.net/pub/firefox/releases/";
type Say<'a> = &'a mut dyn FnMut(Value);
fn words(l: &str) -> &'static str { match l { "it" => "it", "es" => "es-ES", "fr" => "fr", "de" => "de", "pt" => "pt-PT", _ => "en-US" } }
fn curl(a: &[&str]) -> Result<String, String> { let o = Command::new("curl").args(["-sSf", "--proto", "=https", "-m", "30"]).args(a).stdin(Stdio::null()).output().map_err(|e| e.to_string())?; if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).into()) } else { Err("Mozilla is not responding. Check your connection.".into()) } }
/// Where the newest is: its version and its address.
fn newest(lang: &str) -> Result<(String, String), String> {
    let u = curl(&["-o", "/dev/null", "-w", "%{redirect_url}", &format!("https://download.mozilla.org/?product=firefox-esr-latest-ssl&os=linux64&lang={lang}")])?; let v = version(&u).ok_or("Mozilla is not responding. Check your connection.")?; Ok((v, u))
}
fn version(u: &str) -> Option<String> { let v = u.trim().strip_prefix(FROM)?.split('/').next()?; let n = v.strip_suffix("esr")?; (n.split('.').count() >= 2 && n.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))).then(|| v.to_string()) }
/// The one that is here: its version, and the language it was fetched in.
fn mine() -> Option<(String, String)> { let t = std::fs::read_to_string(format!("{HOME}/about")).ok()?; let (v, l) = t.trim().split_once(' ')?; Path::new(HOME).join("firefox/firefox").exists().then(|| (v.into(), l.into())) }
fn free() -> u64 { let mut s: libc::statvfs = unsafe { std::mem::zeroed() }; let _ = std::fs::create_dir_all("/var/lib/astra"); if unsafe { libc::statvfs(c"/var/lib/astra".as_ptr(), &mut s) } != 0 { return u64::MAX; } s.f_bavail as u64 * s.f_frsize as u64 }

pub fn get(lang: &str, say: Say) -> Result<Value, String> {
    let new = !Path::new(RUNTIME).exists(); if free() < if new { 1500 << 20 } else { 700 << 20 } { return Err("There is not enough room on the disk".into()); }
    let k = if new { run("tpkg", &["install", "-y", "glibc-runtime"], &mut |v| say(part(&v, 0.0, 0.62)))?; 0.62 } else { 0.0 }; fetch(words(lang), &mut |v| say(part(&v, k, 1.0)))?; Ok(Value::Null)
}
fn part(v: &Value, a: f64, b: f64) -> Value { match v["part"].as_f64() { Some(p) => json!({ "text": v["text"], "part": a + (b - a) * p }), None => v.clone() } }
fn fetch(lang: &str, say: Say) -> Result<(), String> {
    let (v, url) = newest(lang)?; let next = format!("{HOME}.next"); let _ = std::fs::remove_dir_all(&next); let e = |e: std::io::Error| e.to_string(); std::fs::create_dir_all(&next).map_err(e)?; let r = (|| {
        let file = format!("{next}/engine.tar.xz"); run("curl", &["-fL", "--proto", "=https", "--connect-timeout", "20", "--speed-limit", "1000", "--speed-time", "60", "--stderr", "-", "-#", "-o", &file, &url], &mut |v| say(part(&v, 0.0, 0.85)))?;
        let sums = curl(&[&format!("{FROM}{v}/SHA256SUMS")])?; let name = url.strip_prefix(&format!("{FROM}{v}/")).unwrap_or(""); let want = sums.lines().find_map(|l| l.strip_suffix(name)?.split_whitespace().next().filter(|s| s.len() == 64)).ok_or("The transferred data could not be verified")?; let o = Command::new("sha256sum").arg(&file).output().map_err(e)?; if !String::from_utf8_lossy(&o.stdout).starts_with(want) { return Err("The transferred data could not be verified".to_string()); }
        say(json!({ "text": "", "part": 0.88 })); let mut z = Command::new("7z").args(["x", "-so", &file]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(e)?; let t = Command::new("tar").args(["-xf", "-", "--no-same-owner", "-C", &next]).stdin(z.stdout.take().unwrap()).stderr(Stdio::null()).status().map_err(e)?; if !z.wait().map_err(e)?.success() || !t.success() || !Path::new(&next).join("firefox/firefox").exists() { return Err("The transferred data could not be verified".into()); }
        let _ = std::fs::remove_file(&file); std::fs::write(format!("{next}/about"), format!("{v} {lang}\n")).map_err(e)?; dress(&next).map_err(e) })();
    if let Err(e) = r { let _ = std::fs::remove_dir_all(&next); return Err(e); } swap(&next).map_err(e)?; log(&format!("web: {v} {lang}")); Ok(())
}
/// The new one takes the place of the old.
fn swap(next: &str) -> std::io::Result<()> { let old = format!("{HOME}.old"); let _ = std::fs::remove_dir_all(&old); if Path::new(HOME).exists() { std::fs::rename(HOME, &old)?; } std::fs::rename(next, HOME)?; let _ = std::fs::remove_dir_all(&old); Ok(()) }
/// Our looks and settings go onto it, as they are on that of the system.
fn dress(at: &str) -> std::io::Result<()> {
    let to = format!("{at}/firefox"); for f in ["defaults/pref/autoconfig.js", "distribution/policies.json"] { let p = format!("{to}/{f}"); std::fs::create_dir_all(Path::new(&p).parent().unwrap())?; std::fs::copy(format!("{HOUSE}/{f}"), p)?; }
    let t = std::fs::read_to_string(format!("{HOUSE}/planet.cfg"))?; std::fs::write(format!("{to}/planet.cfg"), t.replacen("d(\"media.eme.enabled\", false)", "d(\"media.eme.enabled\", true)", 1))?;
    let v = std::fs::read_to_string(format!("{at}/about"))?; let v = v.split(' ').next().unwrap_or("").trim_end_matches("esr"); std::fs::write(format!("{at}/engine.js"), format!("engine[\"{}\"] = \"{v}\";\n", v.split('.').next().unwrap_or("")))
}
pub fn drop() -> Result<Value, String> { for d in ["", ".next", ".old"] { let _ = std::fs::remove_dir_all(format!("{HOME}{d}")); } if Path::new(HOME).exists() { Err("It is still in use".into()) } else { Ok(Value::Null) } }
/// Somebody is looking at pages: then nothing is changed under their feet.
fn busy() -> bool { std::fs::read_dir("/proc").into_iter().flatten().flatten().any(|e| std::fs::read_link(e.path().join("exe")).is_ok_and(|x| x.starts_with(HOME)) || std::fs::read(e.path().join("cmdline")).is_ok_and(|c| c.starts_with(format!("{HOME}/firefox/firefox").as_bytes()))) }
/// What the system brings may be newer than what lies on the engine; and once a
/// day there may be a newer engine.
pub fn keep() {
    std::thread::spawn(move || { if mine().is_some() { if let Err(e) = dress(HOME) { log(&format!("web: {e}")); } } std::thread::sleep(std::time::Duration::from_secs(600)); loop {
        let mut wait = 24 * 3600; if let Some((v, lang)) = mine() { match newest(&lang) { Ok((n, _)) if n == v => {} Ok(_) if busy() => wait = 1800, Ok(_) => if let Err(e) = fetch(&lang, &mut |_| {}) { log(&format!("web: {e}")); wait = 6 * 3600; }, Err(_) => wait = 3600 } }
        std::thread::sleep(std::time::Duration::from_secs(wait)); } });
}
#[test] fn versions() { assert_eq!(version("https://download-installer.cdn.mozilla.net/pub/firefox/releases/153.9.0esr/linux-x86_64/it/firefox-153.9.0esr.tar.xz").as_deref(), Some("153.9.0esr")); for u in ["", "https://download-installer.cdn.mozilla.net/pub/firefox/releases/../x", "https://example.org/pub/firefox/releases/153.9.0esr/", "https://download-installer.cdn.mozilla.net/pub/firefox/releases/1;2.0esr/x"] { assert_eq!(version(u), None); } assert_eq!(words("pt"), "pt-PT"); }

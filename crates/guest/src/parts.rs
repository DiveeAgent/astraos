//! Libraries that a package asks for and that are not here. They come from the
//! archive of Ubuntu 24.04, the one our runtime is made of: its lists say what
//! each package needs, how large it is and which sum it has.
use crate::{deb, DEB};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(not(target_arch = "aarch64"))] const SITE: &str = "https://archive.ubuntu.com/ubuntu";
#[cfg(target_arch = "aarch64")] const SITE: &str = "https://ports.ubuntu.com/ubuntu-ports";
/// (what comes later is newer)
const LISTS: &[&str] = &["noble/main", "noble/universe", "noble-updates/main", "noble-updates/universe"];
/// Nobody needs more than this for one program.
const MOST: usize = 60;

pub struct Pack { file: String, sum: String, size: u64, needs: Vec<Vec<String>> }

fn cache() -> PathBuf { crate::home().join(".cache/astra/parts") }
/// Fetches a file, whole or not at all.
fn get(url: &str, to: &Path) -> Result<(), String> {
    let _ = std::fs::create_dir_all(to.parent().unwrap_or(Path::new("/"))); let t = to.with_extension("part"); let _ = std::fs::remove_file(&t);
    let ok = Command::new("curl").args(["-fsSL", "--proto", "=https", "--retry", "3", "--connect-timeout", "20", "--speed-limit", "200", "--speed-time", "40", "-A", "astraOS", "-o"]).arg(&t).arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    if !ok { let _ = std::fs::remove_file(&t); return Err("Required components could not be downloaded. Check your connection.".into()); } std::fs::rename(&t, to).map_err(|e| e.to_string())
}
/// The lists of the archive as text; they are fetched again after a week.
fn lists(say: &mut dyn FnMut(f64)) -> Result<Vec<String>, String> {
    let mut v = vec![]; for (i, l) in LISTS.iter().enumerate() {
        let f = cache().join(format!("{}.gz", l.replace('/', "-"))); let old = std::fs::metadata(&f).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_none_or(|e| e.as_secs() > 7 * 86400); let (pocket, part) = l.split_once('/').unwrap_or((l, "main"));
        if old { if let Err(e) = get(&format!("{SITE}/dists/{pocket}/{part}/binary-{DEB}/Packages.gz"), &f) { if !f.exists() { return Err(e); } } } say((i as f64 + 0.7) / LISTS.len() as f64);
        let mut t = vec![]; let r = std::fs::File::open(&f).map_err(|e| e.to_string())?; if flate2::read::MultiGzDecoder::new(std::io::BufReader::new(r)).read_to_end(&mut t).is_err() { let _ = std::fs::remove_file(&f); return Err("Required components could not be downloaded. Check your connection.".into()); } v.push(String::from_utf8_lossy(&t).into_owned()); say((i as f64 + 1.0) / LISTS.len() as f64);
    } Ok(v)
}
/// Where in the lists each package is told about.
pub fn index(l: &[String]) -> HashMap<&str, &str> { let mut m = HashMap::new(); for t in l { for p in t.split("\n\n") { if let Some(n) = p.trim_start().strip_prefix("Package: ").and_then(|r| r.lines().next()) { m.insert(n, p); } } } m }
fn line<'a>(p: &'a str, k: &str) -> Option<&'a str> { p.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(": ")) }
pub fn pack(p: &str) -> Option<Pack> { Some(Pack { file: line(p, "Filename")?.into(), sum: line(p, "SHA256")?.into(), size: line(p, "Size")?.parse().ok()?, needs: asked(&[line(p, "Pre-Depends").unwrap_or(""), line(p, "Depends").unwrap_or("")].join(", ")) }) }
/// “a (>= 1) | b, c:any” → [[a, b], [c]]
pub fn asked(s: &str) -> Vec<Vec<String>> { s.split(',').map(|g| g.split('|').filter_map(|n| n.split_whitespace().next()).map(|n| n.split(':').next().unwrap_or(n).to_string()).collect::<Vec<_>>()).filter(|g| !g.is_empty()).collect() }
/// Is this the package of that library, by the way Debian gives names?
/// libgspell-1.so.2 is in libgspell-1-2, libQt5Core.so.5 in libqt5core5t64.
pub fn fits(name: &str, lib: &str) -> bool {
    let Some((b, v)) = lib.split_once(".so") else { return false }; let v = v.trim_start_matches('.'); let b = b.to_lowercase().replace('_', "-"); let n = name.strip_suffix("t64").unwrap_or(name); let dash = if b.ends_with(|c: char| c.is_ascii_digit()) { "-" } else { "" };
    n == format!("{b}{dash}{v}") || v.contains('.') && n == format!("{b}{dash}{}", v.split('.').next().unwrap_or("")) || n == b || n == format!("{b}-{v}")
}
fn whole(f: &Path, p: &Pack) -> bool { let Ok(mut r) = std::fs::File::open(f) else { return false }; if r.metadata().map_or(0, |m| m.len()) != p.size { return false; } let mut h = Sha256::new(); let mut b = vec![0u8; 1 << 16]; loop { match r.read(&mut b) { Ok(0) => break, Ok(n) => h.update(&b[..n]), Err(_) => return false } } h.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>() == p.sum }
/// The packages around one, the nearest first.
pub fn around(first: &str, all: &HashMap<&str, &str>) -> Vec<(String, u32)> {
    let mut v: Vec<(String, u32)> = vec![]; let mut seen = HashSet::new(); let mut q = std::collections::VecDeque::from([(asked(first), 1u32)]);
    while let Some((g, deep)) = q.pop_front() { for a in g { let Some(n) = a.iter().find(|n| all.contains_key(n.as_str())) else { continue }; if v.len() > 900 || !seen.insert(n.clone()) { continue; } v.push((n.clone(), deep)); if deep < 7 { if let Some(p) = pack(all[n.as_str()]) { q.push_back((p.needs, deep + 1)); } } } } v
}
/// Fetches what is still missing into the program's own folder. `want` says what that is.
pub fn fetch(first: &str, root: &Path, want: &dyn Fn() -> Vec<String>, say: &mut dyn FnMut(f64)) -> Result<(), String> {
    let mut need = want(); if need.is_empty() { return Ok(()); } let l = lists(&mut |x| say(x * 0.5))?; let all = index(&l); let order = around(first, &all); let mut tried: HashSet<&str> = HashSet::new(); let begin = need.len(); let mut more = begin;
    while !need.is_empty() && tried.len() < MOST {
        let mut now: Vec<&str> = vec![]; for s in &need { if let Some((n, _)) = order.iter().find(|(n, _)| !tried.contains(n.as_str()) && !now.contains(&n.as_str()) && fits(n, s)) { now.push(n); } }
        // (nothing has such a name: a library that the package itself asks for may bring it)
        if now.is_empty() { let Some((n, _)) = order.iter().find(|(n, d)| *d < 2 && n.starts_with("lib") && !tried.contains(n.as_str()) && !crate::here(n)) else { break }; now.push(n); }
        for n in now { tried.insert(n); let Some(p) = pack(all[n]) else { continue }; let f = cache().join(p.file.rsplit('/').next().unwrap_or("x.deb")); if !whole(&f, &p) { get(&format!("{SITE}/{}", p.file), &f)?; if !whole(&f, &p) { let _ = std::fs::remove_file(&f); return Err("Required components could not be downloaded. Check your connection.".into()); } } deb::unpack(&f, root, &mut |_| ())?; let _ = std::fs::remove_file(&f); say(0.5 + 0.5 * tried.len() as f64 / (tried.len() + more) as f64); }
        need = want(); more = need.len();
    }
    Ok(())
}
/// Programs of GNOME and Xfce ask for their settings by a list made of all of them.
pub fn schemas(root: &Path, runtime: &Path) {
    let d = root.join("usr/share/glib-2.0/schemas"); if !d.is_dir() { return; } let t = root.with_extension("schemas"); let _ = std::fs::remove_dir_all(&t); if std::fs::create_dir_all(&t).is_err() { return; }
    for s in [runtime.join("usr/share/glib-2.0/schemas"), d.clone()] { for e in std::fs::read_dir(s).into_iter().flatten().flatten() { let n = e.file_name(); if n.to_string_lossy().ends_with(".xml") || n.to_string_lossy().ends_with(".override") { let _ = std::fs::copy(e.path(), t.join(n)); } } }
    let _ = crate::room(None).arg("glib-compile-schemas").arg(format!("--targetdir={}", d.display())).arg(&t).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status(); let _ = std::fs::remove_dir_all(&t);
}

#[cfg(test)]
mod tests { use super::*;
    #[test] fn names_of_debian() { for (n, l) in [("libquadmath0", "libquadmath.so.0"), ("libgspell-1-2", "libgspell-1.so.2"), ("libqt5core5t64", "libQt5Core.so.5"), ("libstdc++6", "libstdc++.so.6"), ("libclutter-1.0-0", "libclutter-1.0.so.0"), ("libboost-filesystem1.83.0", "libboost_filesystem.so.1.83.0"), ("libpython3.12t64", "libpython3.12.so.1.0"), ("libwebkit2gtk-4.1-0", "libwebkit2gtk-4.1.so.0")] { assert!(fits(n, l), "{n} {l}"); } assert!(!fits("libgspell-1-dev", "libgspell-1.so.2")); assert!(!fits("libfoo1", "libfoo.so.2")); }
    #[test] fn lists_are_read() {
        let l = vec!["Package: a\nFilename: pool/a.deb\nSize: 5\nSHA256: 00\nDepends: b (>= 1) | c, d:any\n\nPackage: c\nFilename: pool/c.deb\nSize: 5\nSHA256: 01\n\nPackage: d\nFilename: pool/d.deb\nSize: 5\nSHA256: 02\nDepends: a\n".to_string(), "Package: d\nFilename: pool/d2.deb\nSize: 6\nSHA256: 03\nDepends: a\n".to_string()]; let i = index(&l); assert_eq!(pack(i["d"]).unwrap().size, 6);
        assert_eq!(around("a", &i), [("a".to_string(), 1), ("c".to_string(), 2), ("d".to_string(), 2)]); assert_eq!(asked("x | y (= 2), z"), [vec!["x".to_string(), "y".into()], vec!["z".into()]]);
    }
}

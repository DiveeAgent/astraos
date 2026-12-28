//! What there is and what is installed: the lists of the repositories, signed
//! with a key that the system knows, and the folder of each package.
use sha2::Digest;
use std::collections::BTreeMap;
use std::io::Read;

pub const STATE: &str = "/var/tpkg";
pub const ROOT: &str = "/var/tpkg/root";
const CONF: &str = "/etc/tpkg";

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Pkg { pub name: String, pub version: String, pub kind: String, pub arch: String, pub depends: Vec<String>, pub what: String, pub size: u64, pub disk: u64, pub sha256: String, pub filename: String, pub repo: String, pub app: String, pub section: String }
/// Is this a name (of a package, a repository) and nothing else?
pub fn is_name(n: &str) -> bool { !n.is_empty() && !n.starts_with(['.', '-']) && n.chars().all(|c| c.is_ascii_alphanumeric() || "+-._".contains(c)) }
pub fn stanzas(t: &str) -> Vec<Pkg> {
    t.split("\n\n").filter_map(|b| { let mut p = Pkg::default(); for l in b.lines() { let Some((k, v)) = l.split_once(':') else { continue }; let v = v.trim().to_string(); match k.trim() { "Package" => p.name = v, "Version" => p.version = v, "Type" => p.kind = v, "Architecture" => p.arch = v, "Depends" => p.depends = v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(), "Description" => p.what = v, "Size" => p.size = v.parse().unwrap_or(0), "Installed-Size" => p.disk = v.parse::<u64>().unwrap_or(0) << 10, "SHA256" => p.sha256 = v, "Filename" => p.filename = v, "App-Name" => p.app = v, "Section" => p.section = v, _ => {} } } (is_name(&p.name) && (p.app.is_empty() || is_name(&p.app))).then_some(p) }).collect()
}
pub fn text(p: &str) -> String { std::fs::read_to_string(p).unwrap_or_default() }
pub fn names() -> Vec<String> { let mut v: Vec<String> = std::fs::read_dir(format!("{STATE}/installed")).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect(); v.sort(); v }
pub fn is_installed(n: &str) -> bool { std::path::Path::new(&format!("{STATE}/installed/{n}/manifest")).exists() }
pub fn installed() -> BTreeMap<String, Pkg> { names().into_iter().filter_map(|n| { let mut p = stanzas(&text(&format!("{STATE}/installed/{n}/manifest"))).into_iter().next()?; p.repo = text(&format!("{STATE}/installed/{n}/origin")); Some((p.name.clone(), p)) }).collect() }
pub fn available() -> BTreeMap<String, Pkg> {
    let mut m: BTreeMap<String, Pkg> = BTreeMap::new(); for s in sources() { for mut p in stanzas(&text(&format!("{STATE}/lists/{}.Packages", s.name))) { p.repo = s.name.clone(); if m.get(&p.name).is_none_or(|o| compare(&o.version, &p.version).is_lt()) { m.insert(p.name.clone(), p); } } } m
}
/// repo NAME ADDRESS [suite] [options]
#[derive(Clone, Debug, PartialEq)] pub struct Source { pub name: String, pub url: String, pub suite: String, pub insecure: bool }
pub fn sources() -> Vec<Source> { let mut t = text(&format!("{CONF}/sources.list")); let mut l: Vec<_> = std::fs::read_dir(format!("{CONF}/sources.list.d")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "list")).collect(); l.sort(); for p in l { t += "\n"; t += &std::fs::read_to_string(p).unwrap_or_default(); } read_sources(&t) }
fn read_sources(t: &str) -> Vec<Source> { t.lines().map(str::trim).filter(|l| !l.starts_with('#')).filter_map(|l| { let f: Vec<&str> = l.split_whitespace().collect(); (f.len() >= 3 && f[0] == "repo" && is_name(f[1])).then(|| Source { name: f[1].into(), url: f[2].trim_end_matches('/').into(), suite: f.get(3).filter(|x| !x.starts_with('[')).unwrap_or(&SUITE).to_string(), insecure: f.iter().any(|x| *x == "[insecure]" || *x == "[trusted]") }) }).collect() }
const SUITE: &str = if cfg!(target_arch = "aarch64") { "stable-aarch64" } else { "stable" };
/// github.com/OWNER/REPO: the list lies in git, the packages beside its releases.
fn github(url: &str) -> Option<(&str, &str)> { let mut i = url.strip_prefix("https://github.com/")?.trim_end_matches(".git").split('/'); Some((i.next()?, i.next()?)) }
pub fn index_url(s: &Source, f: &str) -> String { match github(&s.url) { Some((o, r)) => format!("https://raw.githubusercontent.com/{o}/{r}/main/dists/{}/{f}", s.suite), None => format!("{}/{f}", s.url) } }
pub fn package_url(s: &Source, f: &str) -> String { if f.starts_with("https://") || f.starts_with("http://") { return f.into(); } match github(&s.url) { Some((o, r)) => format!("https://github.com/{o}/{r}/releases/download/{f}"), None => format!("{}/{f}", s.url) } }
fn hex(s: &str) -> Option<Vec<u8>> { (s.len() % 2 == 0 && s.is_ascii()).then(|| (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect())? }
/// Which of the keys the system knows has signed it.
pub fn signed(d: &[u8], sig: &str) -> Option<String> {
    let sig = ed25519_dalek::Signature::from_slice(&hex(sig.split_whitespace().next()?)?).ok()?;
    std::fs::read_dir(format!("{CONF}/keys")).ok()?.flatten().find_map(|e| { let t = std::fs::read_to_string(e.path()).ok()?; let k: [u8; 32] = hex(t.lines().find(|l| !l.starts_with('#'))?.split_whitespace().next()?)?.try_into().ok()?; ed25519_dalek::VerifyingKey::from_bytes(&k).ok()?.verify_strict(d, &sig).ok()?; Some(e.file_name().to_string_lossy().into_owned()) })
}
pub fn compare(a: &str, b: &str) -> std::cmp::Ordering { let s = |v: &str| -> Vec<u64> { v.split(['.', '-', '_']).map(|x| x.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0)).collect() }; s(a).cmp(&s(b)) }
pub fn sum(b: &[u8]) -> String { sha2::Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect() }
pub fn sum_of(f: &str) -> Option<String> { let mut f = std::fs::File::open(f).ok()?; let mut h = sha2::Sha256::new(); let mut b = vec![0; 1 << 18]; loop { match f.read(&mut b).ok()? { 0 => break, n => h.update(&b[..n]) } } Some(h.finalize().iter().map(|b| format!("{b:02x}")).collect()) }
/// All of it or nothing: also when the power goes.
pub fn put(p: &str, b: &[u8]) -> Result<(), String> { let e = |e: std::io::Error| format!("{p}: {e}"); if let Some(d) = std::path::Path::new(p).parent() { std::fs::create_dir_all(d).map_err(e)?; } let n = format!("{p}.new"); std::fs::write(&n, b).map_err(e)?; std::fs::rename(&n, p).map_err(e) }
pub fn human(n: u64) -> String { let u = ["B", "KiB", "MiB", "GiB"]; let (mut x, mut i) = (n as f64, 0); while x >= 1024.0 && i < 3 { x /= 1024.0; i += 1; } if i == 0 { format!("{n} B") } else { format!("{x:.1} {}", u[i]) } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn a_list() {
        let l = stanzas("Package: htop\nVersion: 3.3.0-r0\nDepends: musl, libncursesw >= 6\nInstalled-Size: 2\n\nPackage: ../x\nVersion: 1\n\n"); assert_eq!(l.len(), 1); assert_eq!((l[0].disk, l[0].depends.len()), (2048, 2));
        let s = read_sources("# x\nrepo universe https://github.com/tnuproject/universev2 stable\nrepo local file:///var/tpkg/repo stable [trusted]\n"); assert_eq!(index_url(&s[0], "Packages"), "https://raw.githubusercontent.com/tnuproject/universev2/main/dists/stable/Packages"); assert_eq!(package_url(&s[0], "stable-x86_64/a.tpkg"), "https://github.com/tnuproject/universev2/releases/download/stable-x86_64/a.tpkg"); assert!(s[1].insecure); assert_eq!(package_url(&s[1], "a"), "file:///var/tpkg/repo/a");
    }
    #[test] fn versions() { assert!(compare("1.10-r0", "1.9-r4").is_gt()); assert!(compare("3.3.0-r1", "3.3.0-r0").is_gt()); assert!(compare("1.2", "1.2").is_eq()); }
}

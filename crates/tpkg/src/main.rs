//! tpkg: the packages of universev2 (https://github.com/tnuproject/universev2)
//! on astraOS. They are made for another C library than Debian's and have files
//! of the same names, so they live in a folder of their own (/var/tpkg/root) and
//! see it as the root of the system when they run; the homes, the devices and
//! the network are those of everybody. Each of their programs has its name in
//! /var/tpkg/bin, which is this program again: it starts them there (room.rs).
//! The programs with a window appear among the apps.
mod db;
mod room;
use db::*;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, Read, Write};
use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
use std::path::Path;
use std::process::Command;

const AGENT: &str = "tpkg/1.0 (astraOS)";
const VERSION: &str = "1.0.0";

fn root_only() -> bool { if unsafe { libc::geteuid() } != 0 { eprintln!("tpkg: this operation requires root (try: sudo tpkg ...)"); return false; } true }
fn confirm(yes: bool, q: &str) -> bool { if yes { return true; } print!("{q} [Y/n] "); let _ = std::io::stdout().flush(); let mut a = String::new(); if std::io::stdin().lock().read_line(&mut a).unwrap_or(0) == 0 { println!(); return false; } matches!(a.trim().to_lowercase().as_str(), "" | "y" | "yes" | "s" | "si" | "sì") }
/// For programs that show how far it is in their own way.
fn progress(t: &str) { if let Some(f) = std::env::var_os("TPKG_PROGRESS") { let _ = std::fs::write(f, format!("{t}\n")); } }
/// Only one at a time changes something.
fn alone() -> Result<std::fs::File, String> {
    use std::os::fd::AsRawFd; let _ = std::fs::create_dir_all(STATE); let f = std::fs::File::create(format!("{STATE}/lock")).map_err(|e| format!("{STATE}: {e}"))?;
    if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 { println!("Waiting for another tpkg to finish..."); unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX); } } Ok(f)
}

// ------------------------------------------------------------------ what is fetched

fn curl(a: &[&str]) -> Command { let mut c = Command::new("curl"); c.args(["--retry", "3", "--connect-timeout", "15", "--speed-limit", "200", "--speed-time", "60", "-A", AGENT]).args(a); c }
fn fetch(url: &str) -> Result<Vec<u8>, String> {
    if let Some(p) = url.strip_prefix("file://") { return std::fs::read(p).map_err(|e| format!("{p}: {e}")); } if !url.starts_with("https://") && !url.starts_with("http://") { return Err(format!("unsupported URL scheme: {url}")); }
    let o = curl(&["-fsSL", url]).stderr(std::process::Stdio::null()).output().map_err(|e| format!("curl: {e}"))?; if o.status.success() { Ok(o.stdout) } else { Err(why(url, o.status.code())) }
}
fn why(url: &str, code: Option<i32>) -> String { match code { Some(22) => format!("{url}: HTTP error (not found?)"), Some(6) => format!("{url}: could not resolve host (is the network up?)"), Some(7) => format!("{url}: could not connect"), Some(28) => format!("{url}: no answer (timeout)"), Some(23) => format!("{url}: could not be written (disk full?)"), c => format!("{url}: download failed (curl exit {})", c.unwrap_or(-1)) } }
fn verified(p: &Pkg, f: &str) -> bool { p.sha256.is_empty() || sum_of(f).is_some_and(|s| s == p.sha256) }
fn cached(p: &Pkg) -> String { format!("{STATE}/cache/{}", p.filename.rsplit('/').next().unwrap_or(&p.filename)) }
/// What is missing comes several at a time; what does not arrive or is not what
/// the signed list says is tried once more alone, and then says why.
fn download(plan: &[(Pkg, String)]) -> Result<(), String> {
    let todo: Vec<&(Pkg, String)> = plan.iter().filter(|(p, u)| !u.starts_with("file://") && !(Path::new(&cached(p)).exists() && verified(p, &cached(p)))).collect(); let _ = std::fs::create_dir_all(format!("{STATE}/cache")); let total: u64 = todo.iter().map(|(p, _)| p.size).sum(); let (mut n, mut bytes) = (0, 0);
    for some in todo.chunks(24) {
        progress(&format!("downloading {} of {} ({})", n + 1, todo.len(), some[0].0.name)); let parts: Vec<String> = some.iter().map(|(p, _)| format!("{}.part", cached(p))).collect(); let mut a = vec!["-fsL", "--parallel", "--parallel-max", "8"]; for ((_, u), f) in some.iter().zip(&parts) { a.extend(["-o", f, u]); } let _ = curl(&a).status();
        for ((p, u), f) in some.iter().zip(&parts) {
            if !verified(p, f) || !Path::new(f).exists() { let s = curl(&["-fsSL", "-o", f, u]).status().map_err(|e| format!("curl: {e}"))?; if !s.success() { let _ = std::fs::remove_file(f); return Err(why(u, s.code())); } if !verified(p, f) { let _ = std::fs::remove_file(f); return Err(format!("checksum mismatch for {}", p.name)); } }
            std::fs::rename(f, cached(p)).map_err(|e| format!("{f}: {e}"))?; n += 1; bytes += p.size; println!("Get: {} {} [{}] \x1b[32m✓ verified\x1b[0m", p.name, p.version, human(p.size));
        }
        if todo.len() > 24 { println!("     {n} of {} packages, {} of {}", todo.len(), human(bytes), human(total)); }
    }
    for (p, u) in plan { if let Some(f) = u.strip_prefix("file://") { if !Path::new(f).exists() { return Err(format!("{}: {f} is missing", p.name)); } if !verified(p, f) { return Err(format!("checksum mismatch for {}", p.name)); } } } Ok(())
}
fn update() -> i32 {
    if !root_only() { return 1; } let _ = std::fs::create_dir_all(format!("{STATE}/lists")); let mut st = 0;
    for s in sources() {
        let d = match fetch(&index_url(&s, "Packages")) { Ok(d) => d, Err(e) => { println!("\x1b[31mErr\x1b[0m {} {}: {e}", s.name, s.url); st = 1; continue; } };
        match fetch(&index_url(&s, "Packages.sig")) {
            Ok(g) => match signed(&d, &String::from_utf8_lossy(&g)) { Some(k) => println!("\x1b[32mSig\x1b[0m {}: good Ed25519 signature ({k})", s.name), None => { println!("\x1b[31mErr\x1b[0m {}: BAD signature on the package index, ignoring repository", s.name); st = 1; continue; } },
            Err(_) if !s.url.starts_with("file://") && !s.insecure => { println!("\x1b[31mErr\x1b[0m {}: index is not signed (add [insecure] to trust it)", s.name); st = 1; continue; } Err(_) => {}
        }
        if let Err(e) = put(&format!("{STATE}/lists/{}.Packages", s.name), &d) { println!("\x1b[31mErr\x1b[0m {e}"); st = 1; continue; } println!("\x1b[32mHit\x1b[0m {} {} {} [{} packages]", s.name, s.url, s.suite, stanzas(&String::from_utf8_lossy(&d)).len());
    }
    if st != 0 { println!("Some package lists could not be updated: the previous ones are used, where there are any."); return st; } println!("Reading package lists... Done");
    match upgradable().len() { 0 => println!("All packages are up to date."), n => println!("{n} package(s) can be upgraded. Run 'tpkg list --upgradable' to see them.") } 0
}
fn upgradable() -> Vec<(Pkg, Pkg)> { let av = available(); installed().into_values().filter_map(|i| av.get(&i.name).filter(|a| compare(&a.version, &i.version).is_gt()).map(|a| (i, a.clone()))).collect() }

// ------------------------------------------------------------------ laying them out and taking them away

/// What a package begins with: who it is, and with `all` its configuration files with their sums.
struct Head { pkg: Pkg, manifest: Vec<u8>, conf: Vec<(String, String)> }
fn open(f: &str) -> Result<tar::Archive<Box<dyn Read>>, String> { let mut r = std::io::BufReader::with_capacity(1 << 17, std::fs::File::open(f).map_err(|e| format!("{f}: {e}"))?); let gz = r.fill_buf().map_err(|e| format!("{f}: {e}"))?.starts_with(&[0x1f, 0x8b]); Ok(tar::Archive::new(if gz { Box::new(flate2::read::MultiGzDecoder::new(r)) } else { Box::new(r) })) }
fn head(f: &str, all: bool) -> Result<Head, String> {
    let mut a = open(f)?; let mut man = None; let mut conf = vec![]; let bad = |e: std::io::Error| format!("{f}: {e}");
    for e in a.entries().map_err(bad)? {
        let mut e = e.map_err(bad)?; let p = e.path().map_err(bad)?.to_string_lossy().into_owned(); if p == "TPKG/manifest" { let mut b = vec![]; e.read_to_end(&mut b).map_err(bad)?; man = Some(b); } else if let Some(p) = p.strip_prefix("files/") { if !all && man.is_some() { break; } if is_conf(p) && e.header().entry_type().is_file() { let mut b = vec![]; e.read_to_end(&mut b).map_err(bad)?; conf.push((format!("/{p}"), sum(&b))); } }
    }
    let manifest = man.ok_or("not a tpkg package (missing TPKG/manifest)")?; Ok(Head { pkg: stanzas(&String::from_utf8_lossy(&manifest)).into_iter().next().ok_or("invalid manifest")?, manifest, conf })
}
fn is_conf(p: &str) -> bool { let p = p.trim_start_matches('/'); p.starts_with("etc/") && !p.starts_with("etc/bootd/services/") && !p.starts_with("etc/init.d/") }
/// Those that somebody has changed since the package laid them out.
fn edited(name: &str, new: &[(String, String)]) -> Vec<String> {
    if !is_installed(name) { return vec![]; } let rec = text(&format!("{STATE}/installed/{name}/conffiles"));
    new.iter().filter(|(d, s)| { let at = format!("{ROOT}{d}"); if !std::fs::symlink_metadata(&at).is_ok_and(|m| m.is_file()) { return false; } let Some(now) = sum_of(&at) else { return false }; let was = rec.lines().find_map(|l| l.split_once("  ").filter(|(_, f)| f == d).map(|(h, _)| h.to_string())); now != *s && was.as_deref() != Some(&now) }).map(|(d, _)| d.clone()).collect()
}
/// Path -> how many packages have it.
struct Owned(BTreeMap<String, u32>);
impl Owned { fn read() -> Owned { let mut m = BTreeMap::new(); for n in names() { for l in text(&format!("{STATE}/installed/{n}/files")).lines() { *m.entry(l.to_string()).or_insert(0) += 1; } } Owned(m) } }
fn is_dir(p: &str) -> bool { std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir()) }
/// The name of a file in a package as one in the root: no way out of it.
fn inside(rel: &str) -> Option<String> { let mut v = vec![]; for c in Path::new(rel).components() { match c { std::path::Component::Normal(n) => v.push(n.to_str()?.to_string()), std::path::Component::CurDir | std::path::Component::RootDir => {} _ => return None } } (!v.is_empty()).then(|| format!("/{}", v.join("/"))) }
/// The folder a file goes to. No part of the way may be a link that leads out of the root.
fn folder(dest: &str) -> Result<(), String> {
    let mut at = String::from(ROOT); let parts: Vec<&str> = dest.trim_start_matches('/').split('/').collect(); for p in &parts[..parts.len() - 1] {
        at.push('/'); at.push_str(p); match std::fs::symlink_metadata(&at) { Ok(m) if m.is_dir() => {} Ok(m) if m.is_symlink() => { let t = std::fs::canonicalize(&at).map_err(|e| format!("{at}: {e}"))?; if !t.starts_with(ROOT) || !t.is_dir() { return Err(format!("{at} leads out of the packages' folder")); } at = t.to_string_lossy().into_owned(); } Ok(_) => { std::fs::remove_file(&at).and_then(|_| std::fs::create_dir(&at)).map_err(|e| format!("{at}: {e}"))?; } Err(_) => std::fs::create_dir(&at).map_err(|e| format!("{at}: {e}"))? }
    } Ok(())
}
fn lay(f: &str, origin: &str, own: &mut Owned) -> Result<Pkg, String> {
    let mut h = head(f, false)?; if is_installed(&h.pkg.name) { h = head(f, true)?; } let p = h.pkg; if !p.arch.is_empty() && p.arch != std::env::consts::ARCH && p.arch != "all" { return Err(format!("{}: architecture {} not supported", p.name, p.arch)); }
    let app = format!("/apps/{}", if p.app.is_empty() { capital(&p.name) } else { p.app.clone() }); let top = if p.kind == "app" { app.as_str() } else { "" }; let mine = edited(&p.name, &h.conf); if is_installed(&p.name) { take(&p.name, &mine, own)?; }
    let (mut files, mut conf, mut post): (Vec<String>, String, Option<Vec<u8>>) = (vec![], String::new(), None); let bad = |e: std::io::Error| format!("{}: {e}", p.name); let mut a = open(f)?;
    for e in a.entries().map_err(bad)? {
        let mut e = e.map_err(bad)?; let n = e.path().map_err(bad)?.to_string_lossy().into_owned(); if n == "TPKG/postinst" { let mut b = vec![]; e.read_to_end(&mut b).map_err(bad)?; post = Some(b); continue; } let Some(rel) = n.strip_prefix("files/").and_then(inside) else { if n.starts_with("files/") && n.contains("..") { return Err(format!("{}: {n} is no name for a file", p.name)); } continue };
        let dest = format!("{top}{rel}"); let at = format!("{ROOT}{dest}"); folder(&dest)?; let mode = e.header().mode().unwrap_or(0o644) & 0o7777; let ioe = |x: std::io::Error| format!("{at}: {x}");
        match e.header().entry_type() {
            tar::EntryType::Directory => { if !Path::new(&at).is_dir() { let _ = std::fs::remove_file(&at); std::fs::create_dir(&at).map_err(ioe)?; } }
            tar::EntryType::Symlink => { if is_dir(&at) { continue; } let _ = std::fs::remove_file(&at); let to = e.link_name().map_err(bad)?.ok_or("a link to nothing")?; symlink(to, &at).map_err(ioe)?; files.push(dest); }
            tar::EntryType::Link => { let to = e.link_name().map_err(bad)?.ok_or("a link to nothing")?.to_string_lossy().into_owned(); let to = inside(to.trim_start_matches("./").strip_prefix("files/").unwrap_or(&to)).ok_or("a link out of the package")?; let _ = std::fs::remove_file(&at); let from = format!("{ROOT}{top}{to}"); std::fs::hard_link(&from, &at).or_else(|_| std::fs::copy(&from, &at).map(|_| ())).map_err(ioe)?; files.push(dest); }
            t if t.is_file() => {
                let keep = mine.contains(&dest); let to = if keep { println!("  {dest}: changed on this system, kept (new version: {dest}.tpkg-new)"); format!("{at}.tpkg-new") } else { at.clone() }; if is_dir(&to) { return Err(format!("{to} is a folder")); } let _ = std::fs::remove_file(&to);
                let mut o = std::fs::File::create(&to).map_err(ioe)?; if is_conf(&dest) { let mut b = vec![]; e.read_to_end(&mut b).map_err(bad)?; o.write_all(&b).map_err(ioe)?; conf += &format!("{}  {dest}\n", sum(&b)); } else { std::io::copy(&mut e, &mut o).map_err(ioe)?; } o.set_permissions(std::fs::Permissions::from_mode(mode)).map_err(ioe)?; files.push(dest);
            }
            _ => {}
        }
    }
    if p.kind == "app" { files.push(app.clone()); } for f in &files { *own.0.entry(f.clone()).or_insert(0) += 1; } let db = format!("{STATE}/installed/{}", p.name); std::fs::create_dir_all(&db).map_err(|e| format!("{db}: {e}"))?;
    put(&format!("{db}/files"), (files.join("\n") + "\n").as_bytes())?; put(&format!("{db}/origin"), origin.as_bytes())?; if conf.is_empty() { let _ = std::fs::remove_file(format!("{db}/conffiles")); } else { put(&format!("{db}/conffiles"), conf.as_bytes())?; } put(&format!("{db}/manifest"), &h.manifest)?;
    if let Some(s) = post { room::script(&p.name, &s); } Ok(p)
}
/// The files of a package go, but for `keep` and what others have as well.
fn take(name: &str, keep: &[String], own: &mut Owned) -> Result<usize, String> {
    let l = std::fs::read_to_string(format!("{STATE}/installed/{name}/files")).map_err(|_| format!("package {name} is not installed"))?; let mut n = 0; let mut dirs = BTreeSet::new();
    for f in l.lines().rev() { let Some(f) = inside(f) else { continue }; if keep.contains(&f) { continue; } let at = format!("{ROOT}{f}"); if let Some(k) = own.0.get_mut(&f) { *k -= 1; if *k > 0 { continue; } own.0.remove(&f); } if is_dir(&at) { let _ = std::fs::remove_dir_all(&at); } else if std::fs::remove_file(&at).is_ok() { n += 1; } let mut p = Path::new(&f).parent(); while let Some(d) = p.filter(|d| d.components().count() > 2) { dirs.insert(d.to_path_buf()); p = d.parent(); } }
    // (folders that have become empty)
    for d in dirs.iter().rev() { let _ = std::fs::remove_dir(format!("{ROOT}{}", d.display())); } Ok(n)
}
fn capital(s: &str) -> String { let mut c = s.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str()) }

/// What the packages need of each other, the needed ones first.
fn resolve(names: &[String], av: &BTreeMap<String, Pkg>, inst: &BTreeMap<String, Pkg>) -> Result<Vec<Pkg>, String> {
    fn visit(n: &str, av: &BTreeMap<String, Pkg>, inst: &BTreeMap<String, Pkg>, o: &mut Vec<Pkg>, on: &mut Vec<String>, asked: bool) -> Result<(), String> {
        let n = n.split_whitespace().next().unwrap_or(n); if o.iter().any(|p| p.name == n) || !asked && inst.contains_key(n) || on.iter().any(|s| s == n) { return Ok(()); }
        let p = av.get(n).ok_or_else(|| format!("unable to locate package {n}"))?; if let Some(w) = elsewhere(p) { return Err(match on.first() { Some(f) => format!("{f} needs {n}: {w}"), None => format!("{n}: {w}") }); } on.push(n.into()); for d in &p.depends { visit(d, av, inst, o, on, false)?; } on.pop(); o.push(p.clone()); Ok(())
    }
    let mut o = vec![]; for n in names { visit(n, av, inst, &mut o, &mut vec![], true)?; } Ok(o)
}
/// What belongs to the kernel and the desktops of FreeTNU, and where it is here.
fn elsewhere(p: &Pkg) -> Option<&'static str> {
    Some(match p.name.as_str() {
        "steam" | "printing" => "it is in the Market", "protontnu" => "it is part of astraOS", "nvidia-driver" | "invidio" => "drivers are in Settings › General › Drivers",
        "glibc-runtime" | "glibc-runtime-32" | "appimage" => "astraOS runs such programs without it: open the file", "code" => "it is in the Market, or: sudo apt install", "cowsay" | "hello" => "this one is made for FreeTNU, but Debian has it: sudo apt install", "fortune" => "this one is made for FreeTNU, but Debian has it: sudo apt install fortune-mod", "localdns" | "fortune-data" | "calamares" | "darling" | "tuxjail" | "kcm-freetnu-update" | "maketnu" => "it is only for FreeTNU",
        n if n.starts_with("desktop-") => "it is only for FreeTNU", _ if p.section == "kernel" => "astraOS has the firmware and the drivers of Linux already", _ => return None,
    })
}
fn free() -> Option<u64> { let c = std::ffi::CString::new(STATE).ok()?; let mut s: libc::statvfs = unsafe { std::mem::zeroed() }; (unsafe { libc::statvfs(c.as_ptr(), &mut s) } == 0).then(|| s.f_bavail as u64 * s.f_frsize as u64) }

struct How { yes: bool, again: bool, only: bool, brief: bool }
fn install(names: &[String], h: How) -> i32 { match install_(names, h) { Ok(()) => 0, Err(e) => { eprintln!("\x1b[31mE:\x1b[0m {e}"); 100 } } }
fn install_(names: &[String], h: How) -> Result<(), String> {
    let _one = alone()?; if sources().iter().any(|s| !Path::new(&format!("{STATE}/lists/{}.Packages", s.name)).exists() && !s.url.starts_with("file://")) { update(); }
    let local: Vec<&String> = names.iter().filter(|n| n.ends_with(".tpkg") || n.contains('/')).collect(); let mut repo: Vec<String> = names.iter().filter(|n| !local.contains(n)).cloned().collect(); let (av, inst) = (available(), installed()); let mut heads = vec![]; for f in &local { heads.push(head(f, true)?.pkg); }
    for d in heads.iter().flat_map(|p| &p.depends) { let n = d.split_whitespace().next().unwrap_or(d); if !inst.contains_key(n) && !repo.iter().any(|r| r == n) && !heads.iter().any(|h| h.name == n) { repo.push(n.into()); } }
    let none = BTreeMap::new(); let plan: Vec<Pkg> = resolve(&repo, &av, if h.again { &none } else { &inst })?.into_iter().filter(|p| h.again && names.contains(&p.name) || inst.get(&p.name).is_none_or(|i| compare(&p.version, &i.version).is_gt())).collect();
    if !h.only { for n in &repo { let _ = std::fs::remove_file(auto(n)); } } if plan.is_empty() && local.is_empty() { for n in &repo { if let Some(i) = inst.get(n) { println!("{n} is already the newest version ({}).", i.version); } } return Ok(()); }
    if !plan.is_empty() {
        let total: u64 = plan.iter().map(|p| p.size).sum(); if !h.brief { println!("The following packages will be \x1b[1minstalled\x1b[0m:\n  {}\nNeed to get {} of archives.", plan.iter().map(|p| format!("{} ({}) [{}]", p.name, p.version, p.kind)).collect::<Vec<_>>().join("\n  "), human(total)); }
        let need = total + if h.only { 0 } else { plan.iter().map(|p| p.disk).sum::<u64>() }; if let Some(f) = free().filter(|f| *f < need) { return Err(format!("not enough free space: {} needed, {} free", human(need), human(f))); } if !confirm(h.yes, "Do you want to continue?") { println!("Abort."); return Err("nothing was changed".into()); }
    }
    let src: BTreeMap<String, Source> = sources().into_iter().map(|s| (s.name.clone(), s)).collect(); let mut all = vec![]; for p in plan { let s = src.get(&p.repo).ok_or(format!("{}: repository '{}' is no longer configured", p.name, p.repo))?; let u = package_url(s, &p.filename); all.push((p, u)); }
    download(&all)?; if h.only { return Ok(()); } room::prepare()?; let mut own = Owned::read(); let n = all.len(); let r = (|| {
        for (i, (p, u)) in all.iter().enumerate() { progress(&format!("installing {} of {n} ({})", i + 1, p.name)); let f = u.strip_prefix("file://").map_or_else(|| cached(p), String::from); if !verified(p, &f) { return Err(format!("checksum mismatch for {}", p.name)); } lay(&f, &p.repo, &mut own)?; if !names.contains(&p.name) && !inst.contains_key(&p.name) { put(&auto(&p.name), b"")?; } println!("Setting up {} ({})", p.name, p.version); if !u.starts_with("file://") { let _ = std::fs::remove_file(f); } }
        for f in &local { let q = lay(f, "local", &mut own)?; println!("Setting up {} ({}) from {f}", q.name, q.version); } Ok(())
    })(); room::settle(true); r
}
fn auto(n: &str) -> String { format!("{STATE}/installed/{n}/auto") }
fn remove(names: &[String], yes: bool) -> i32 {
    if !root_only() { return 1; } let _one = match alone() { Ok(f) => f, Err(e) => { eprintln!("E: {e}"); return 100; } }; let inst = installed(); let mut st = 0; let l: Vec<&String> = names.iter().filter(|n| { let h = inst.contains_key(*n); if !h { eprintln!("Package '{n}' is not installed, so not removed"); st = 1; } h }).collect(); if l.is_empty() { return st; }
    for n in &l { let u: Vec<&str> = inst.values().filter(|p| !l.contains(&&p.name) && p.depends.iter().any(|d| d.split_whitespace().next() == Some(n.as_str()))).map(|p| p.name.as_str()).collect(); if !u.is_empty() { eprintln!("E: {n} is required by: {}", u.join(", ")); return 1; } }
    println!("The following packages will be \x1b[1mREMOVED\x1b[0m:\n  {}", l.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" ")); if !confirm(yes, "Do you want to continue?") { println!("Abort."); return 1; }
    let mut own = Owned::read(); for n in l { match take(n, &[], &mut own) { Ok(c) => { let _ = std::fs::remove_dir_all(format!("{STATE}/installed/{n}")); println!("Removing {n} ({c} files)"); } Err(e) => { eprintln!("E: {e}"); st = 1; } } } let _ = room::prepare(); room::settle(true); st
}
/// Those that came because others needed them, when nobody does any more.
fn left_over(inst: &BTreeMap<String, Pkg>, auto: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut todo: Vec<&str> = inst.keys().map(|s| s.as_str()).filter(|n| !auto(n)).collect(); let mut seen: BTreeSet<&str> = todo.iter().copied().collect(); while let Some(n) = todo.pop() { for d in inst.get(n).map(|p| &p.depends[..]).unwrap_or(&[]) { if let Some((k, _)) = inst.get_key_value(d.split_whitespace().next().unwrap_or(d)) { if seen.insert(k) { todo.push(k); } } } }
    inst.keys().filter(|n| !seen.contains(n.as_str())).cloned().collect()
}

// ------------------------------------------------------------------ files of packages

fn build(dir: &str, out: Option<&String>) -> i32 {
    let r = (|| -> Result<String, String> {
        let m = std::fs::read_to_string(format!("{dir}/TPKG/manifest")).map_err(|_| format!("{dir}/TPKG/manifest not found"))?; let p = stanzas(&m).into_iter().next().ok_or("invalid manifest")?; let name = out.cloned().unwrap_or_else(|| format!("{}_{}.tpkg", p.name, p.version)); let bad = |e: std::io::Error| format!("{name}: {e}");
        let mut t = tar::Builder::new(flate2::write::GzEncoder::new(std::fs::File::create(&name).map_err(bad)?, flate2::Compression::best())); t.follow_symlinks(false);
        fn add<W: Write>(t: &mut tar::Builder<W>, base: &Path, rel: &Path) -> std::io::Result<()> { let full = base.join(rel); let m = std::fs::symlink_metadata(&full)?; let mut h = tar::Header::new_gnu(); h.set_uid(0); h.set_gid(0); h.set_mtime(m.mtime().max(0) as u64); h.set_mode(m.mode() & 0o7777); h.set_size(0);
            if m.is_dir() { h.set_entry_type(tar::EntryType::Directory); t.append_data(&mut h, rel, std::io::empty())?; let mut l: Vec<_> = std::fs::read_dir(&full)?.flatten().map(|e| e.file_name()).collect(); l.sort(); for n in l { add(t, base, &rel.join(n))?; } Ok(()) } else if m.is_symlink() { h.set_entry_type(tar::EntryType::Symlink); t.append_link(&mut h, rel, std::fs::read_link(&full)?) } else { h.set_size(m.len()); t.append_data(&mut h, rel, std::fs::File::open(&full)?) } }
        for d in ["TPKG", "files"] { if Path::new(dir).join(d).exists() { add(&mut t, dir.as_ref(), d.as_ref()).map_err(bad)?; } } t.into_inner().and_then(|g| g.finish()).map_err(bad)?; let n = std::fs::metadata(&name).map_err(bad)?.len(); Ok(format!("Built {name} ({}, sha256 {})", human(n), &sum_of(&name).unwrap_or_default()[..16]))
    })(); match r { Ok(t) => { println!("{t}"); 0 } Err(e) => { eprintln!("tpkg build: {e}"); 1 } }
}
/// Shows what a file is, asks, and becomes root to install it.
fn show_file(f: &str) -> i32 {
    let p = match head(f, false) { Ok(h) => h.pkg, Err(e) => { eprintln!("E: {f}: {e}"); return 1; } }; println!("\x1b[1m{}\x1b[0m {}\n{}\n", p.name, p.version, p.what); match installed().get(&p.name) { Some(i) => println!("Installed now: {}", i.version), None => println!("Not installed yet.") } if !p.depends.is_empty() { println!("Needs: {}", p.depends.join(", ")); }
    println!("\x1b[33mA package file is not checked against a repository's signature: install it only if you trust where it comes from.\x1b[0m\n"); if !confirm(false, "Install it?") { println!("Nothing was changed."); return 1; }
    let at = std::fs::canonicalize(f).map_or(f.to_string(), |p| p.to_string_lossy().into_owned()); if unsafe { libc::geteuid() } == 0 { return install(&[at], How { yes: true, again: false, only: false, brief: false }); } Command::new("sudo").args(["/usr/bin/tpkg", "install", "-y", &at]).status().map_or(1, |s| s.code().unwrap_or(1))
}
fn mirror(dir: &str) -> i32 {
    if !root_only() { return 1; } let Some(s) = sources().into_iter().find(|s| !s.url.starts_with("file://")) else { eprintln!("E: no remote repository configured"); return 1 }; let (d, g) = match (fetch(&index_url(&s, "Packages")), fetch(&index_url(&s, "Packages.sig"))) { (Ok(d), Ok(g)) => (d, g), (Err(e), _) | (_, Err(e)) => { eprintln!("E: {e}"); return 1; } }; if signed(&d, &String::from_utf8_lossy(&g)).is_none() { eprintln!("E: bad signature on the {} index", s.name); return 1; }
    let l = stanzas(&String::from_utf8_lossy(&d)); println!("Mirroring {} ({} packages, {}) into {dir}", s.name, l.len(), human(l.iter().map(|p| p.size).sum())); let mut bad = 0;
    for (i, p) in l.iter().enumerate() { let Some(to) = inside(&p.filename).map(|f| format!("{dir}{f}")) else { continue }; if Path::new(&to).exists() && verified(p, &to) { continue; } println!("[{}/{}] {}", i + 1, l.len(), p.name); let _ = std::fs::create_dir_all(Path::new(&to).parent().unwrap()); if !curl(&["-fsSL", "-o", &to, &package_url(&s, &p.filename)]).status().is_ok_and(|s| s.success()) || !verified(p, &to) { println!("W: {}: skipped", p.name); let _ = std::fs::remove_file(&to); bad += 1; } }
    for (n, b) in [("Packages", &d), ("Packages.sig", &g)] { if let Err(e) = put(&format!("{dir}/{n}"), b) { eprintln!("E: {e}"); return 1; } } println!("Done: {bad} failed. Offline repository: file://{dir}"); (bad > 0) as i32
}

fn usage() -> i32 {
    println!("tpkg {VERSION} — packages of universev2 on astraOS\n\nUsage: tpkg <command> [options] [packages]\n\n  update                  refresh package lists from repositories\n  upgrade                 upgrade all upgradable packages\n  install <pkg|file.tpkg> install packages (with dependencies)\n  open <file.tpkg>        show a package file and offer to install it\n  reinstall <pkg>         reinstall packages\n  remove <pkg>            remove packages\n  autoremove              remove packages that nothing needs any more\n  search <term>           search package names and descriptions\n  show <pkg>              show package details\n  list [--installed|--upgradable|--apps|--legacy]\n  files <pkg>             list files installed by a package\n  run <program> [args]    run a program of a package (its name alone does the same)\n  shell                   a shell among the packages\n  build <dir> [out.tpkg]  build a package from a directory\n  mirror <dir>            copy the whole repository\n  clean                   clear the download cache\n\nOptions: -y/--yes assume yes; -d/--download-only only fetch into the cache.\nThe packages lie in {ROOT} and do not touch the system, whose own packages are Debian's (apt)."); 0
}
fn main() { let a: Vec<String> = std::env::args().collect(); let me = a[0].rsplit('/').next().unwrap_or("tpkg").to_string(); std::process::exit(if me == "tpkg" { run(&a[1..]) } else { room::run(&me, &a[1..]) }); }
fn run(a: &[String]) -> i32 {
    if let Some("run") = a.first().map(|s| s.as_str()) { return match a.get(1) { Some(p) => room::run(p, &a[2..]), None => { eprintln!("usage: tpkg run <program> [args]"); 2 } }; }
    let has = |l: &[&str]| a.iter().any(|x| l.contains(&x.as_str())); let yes = has(&["-y", "--yes"]); let how = |again| How { yes, again, only: has(&["-d", "--download-only"]), brief: yes && has(&["-q", "--quiet"]) }; let w: Vec<String> = a.iter().filter(|x| !x.starts_with('-')).cloned().collect(); let Some(cmd) = w.first() else { return usage() }; let rest = &w[1..];
    match cmd.as_str() {
        "update" => { let _one = if unsafe { libc::geteuid() } == 0 { alone().ok() } else { None }; update() }
        "upgrade" | "full-upgrade" | "dist-upgrade" => { if !root_only() { return 1; } let u = upgradable(); if u.is_empty() { println!("0 upgraded, 0 newly installed, 0 to remove."); return 0; } for (i, n) in &u { println!("  {} {} → {}", i.name, i.version, n.version); } let marks: Vec<String> = u.iter().map(|(i, _)| i.name.clone()).filter(|n| Path::new(&auto(n)).exists()).collect(); let r = install(&u.iter().map(|(i, _)| i.name.clone()).collect::<Vec<_>>(), how(false)); for n in marks { let _ = put(&auto(&n), b""); } r }
        "install" => { if rest.is_empty() { eprintln!("E: no packages specified"); return 1; } if !root_only() { return 1; } install(rest, how(false)) } "reinstall" => { if !root_only() { return 1; } install(rest, how(true)) }
        "open" => match rest.first() { Some(f) => { let r = show_file(f); if has(&["--window"]) { print!("\nPress Enter to close. "); let _ = std::io::stdout().flush(); let _ = std::io::stdin().lock().read_line(&mut String::new()); } r } None => { eprintln!("usage: tpkg open <file.tpkg>"); 2 } },
        "remove" | "purge" | "uninstall" => remove(rest, yes), "autoremove" => { let i = installed(); let l = left_over(&i, &|n| Path::new(&auto(n)).exists()); if l.is_empty() { println!("Nothing to remove."); return 0; } remove(&l, yes) }
        "search" => { let q = rest.join(" ").to_lowercase(); let i = installed(); for p in available().values().filter(|p| (p.name.contains(&q) || p.what.to_lowercase().contains(&q)) && elsewhere(p).is_none()) { println!("\x1b[1;32m{}\x1b[0m/{} {} {} [{}]{}\n  {}\n", p.name, p.repo, p.version, p.arch, p.kind, if i.contains_key(&p.name) { " \x1b[36m[installed]\x1b[0m" } else { "" }, p.what); } 0 }
        "show" | "info" => { let (av, i) = (available(), installed()); let mut st = 0; for n in rest { let Some(p) = av.get(n).or(i.get(n)) else { eprintln!("E: no package {n}"); st = 1; continue }; println!("Package: {}\nVersion: {}\nType: {}\nArchitecture: {}\nDepends: {}\nSize: {}\nRepository: {}\nInstalled: {}\nDescription: {}\n", p.name, p.version, p.kind, p.arch, p.depends.join(", "), human(p.size), p.repo, i.get(n).map_or("no", |i| &i.version), p.what); } st }
        "list" => { let i = installed(); let up: BTreeSet<String> = upgradable().into_iter().map(|u| u.0.name).collect(); let mut m = if has(&["--installed", "--upgradable"]) { BTreeMap::new() } else { available() }; for (k, v) in &i { m.entry(k.clone()).or_insert_with(|| v.clone()); } for p in m.values() { if has(&["--upgradable"]) && !up.contains(&p.name) || has(&["--apps"]) && p.kind != "app" || has(&["--legacy"]) && p.kind != "legacy" { continue; } println!("\x1b[32m{}\x1b[0m/{} {} {} [{}]\x1b[36m{}\x1b[0m", p.name, if p.repo.is_empty() { "local" } else { &p.repo }, i.get(&p.name).map_or(&p.version, |i| &i.version), p.arch, p.kind, if up.contains(&p.name) { " [upgradable]" } else if i.contains_key(&p.name) { " [installed]" } else { "" }); } 0 }
        "files" => { for n in rest { match std::fs::read_to_string(format!("{STATE}/installed/{n}/files")) { Ok(t) => for l in t.lines() { println!("{ROOT}{l}"); }, Err(_) => println!("package {n} is not installed") } } 0 }
        "triggers" => { if !root_only() { return 1; } if let Err(e) = room::prepare() { eprintln!("E: {e}"); return 1; } room::settle(true); 0 } "shell" => room::run(if Path::new(&format!("{ROOT}/bin/bash")).exists() { "bash" } else { "sh" }, &[]),
        "build" => match rest.first() { Some(d) => build(d, rest.get(1)), None => { eprintln!("usage: tpkg build <dir> [out.tpkg]"); 1 } }, "mirror" => mirror(rest.first().map_or("/var/tpkg/repo", |s| s.as_str())), "clean" => { if !root_only() { return 1; } let _ = std::fs::remove_dir_all(format!("{STATE}/cache")); println!("Cache cleaned."); 0 }
        "help" => usage(), _ => { eprintln!("E: invalid operation {cmd}"); usage(); 1 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(n: &str, d: &[&str]) -> (String, Pkg) { (n.into(), Pkg { name: n.into(), version: "1".into(), depends: d.iter().map(|s| s.to_string()).collect(), ..Default::default() }) }
    #[test] fn the_needed_ones_first() {
        let av: BTreeMap<_, _> = [p("a", &["b", "c"]), p("b", &["c >= 1"]), p("c", &["a"]), p("steam", &["glibc-runtime"])].into(); let n = |v: Vec<Pkg>| v.into_iter().map(|p| p.name).collect::<Vec<_>>(); assert_eq!(n(resolve(&["a".into()], &av, &BTreeMap::new()).unwrap()), ["c", "b", "a"]);
        let inst: BTreeMap<_, _> = [p("c", &[])].into(); assert_eq!(n(resolve(&["a".into()], &av, &inst).unwrap()), ["b", "a"]); assert!(resolve(&["x".into()], &av, &inst).is_err_and(|e| e.contains("unable to locate"))); assert!(resolve(&["steam".into()], &av, &inst).is_err_and(|e| e.contains("Market")));
    }
    #[test] fn what_nobody_needs() { let i: BTreeMap<_, _> = [p("a", &["b"]), p("b", &[]), p("c", &["d"]), p("d", &[])].into(); assert_eq!(left_over(&i, &|n| n != "a"), ["c", "d"]); }
    #[test] fn no_way_out() { assert_eq!(inside("usr/bin/x").as_deref(), Some("/usr/bin/x")); assert_eq!(inside("./usr//bin/").as_deref(), Some("/usr/bin")); assert_eq!(inside("usr/../../etc/passwd"), None); assert_eq!(inside("."), None); }
}

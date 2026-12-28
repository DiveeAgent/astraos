//! Where the programs of the packages run: their folder is the root of the
//! system for them (bubblewrap), with the homes, the devices, the network and
//! the desktop of this computer in it.
use crate::db::*;
use std::collections::BTreeMap;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

const PLACES: [&str; 7] = ["/usr/local/sbin", "/usr/sbin", "/usr/bin", "/sbin", "/bin", "/apps/.bin", "/usr/local/bin"];
const BIN: &str = "/var/tpkg/bin";
const SHARE: &str = "/var/tpkg/share";
const BOX: &str = "/usr/bin/busybox";
/// Folders of this computer that are the same inside.
const SAME: [&str; 10] = ["/dev", "/proc", "/sys", "/run", "/tmp", "/var/tmp", "/home", "/root", "/media", "/mnt"];
/// What is known about people, names and the time.
const FACTS: [&str; 8] = ["passwd", "group", "hosts", "resolv.conf", "localtime", "timezone", "machine-id", "hostname"];

/// The folder as programs expect one, with the small tools that no package has:
/// those of busybox, after everything that packages bring.
pub fn prepare() -> Result<(), String> {
    let e = |p: &str| { let p = p.to_string(); move |e: std::io::Error| format!("{p}: {e}") }; let at = |p: &str| format!("{ROOT}{p}");
    for d in SAME.iter().copied().chain(["/usr/bin", "/bin", "/etc", "/usr/local/bin", "/usr/local/share/fonts", "/var/cache", "/var/lib", "/apps"]) { std::fs::create_dir_all(at(d)).map_err(e(d))?; } let _ = std::fs::set_permissions(ROOT, std::fs::Permissions::from_mode(0o755));
    for f in FACTS { let p = at(&format!("/etc/{f}")); if std::fs::symlink_metadata(&p).is_err() { std::fs::write(&p, "").map_err(e(&p))?; } }
    let (own, there) = (at("/usr/local/bin/busybox"), |p: &str| std::fs::symlink_metadata(p).is_ok()); if let Ok(m) = std::fs::metadata(BOX) { if std::fs::metadata(&own).map(|o| o.len()).ok() != Some(m.len()) {
        let _ = std::fs::remove_file(&own); std::fs::copy(BOX, &own).map_err(e(&own))?; let l = Command::new(BOX).arg("--list").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default(); for n in l.lines().filter(|n| is_name(n) && *n != "busybox") { let p = at(&format!("/usr/local/bin/{n}")); if !there(&p) { let _ = symlink("busybox", &p); } } } }
    for p in ["/bin/sh", "/usr/bin/env"] { let p = at(p); if !Path::new(&p).exists() && std::fs::canonicalize(Path::new(&p).parent().unwrap()).is_ok_and(|d| d.starts_with(ROOT)) && !links(&p) { let _ = std::fs::remove_file(&p); let _ = symlink("/usr/local/bin/busybox", &p); } } Ok(())
}
/// A link that leads to something inside (the way is the one the programs go).
fn links(p: &str) -> bool { let Ok(t) = std::fs::read_link(p) else { return false }; let t = t.to_string_lossy(); if t.starts_with('/') { Path::new(&format!("{ROOT}{t}")).exists() } else { Path::new(p).parent().unwrap().join(&*t).exists() } }

fn within(root: bool) -> Command {
    let mut c = Command::new("bwrap"); c.args(["--bind", ROOT, "/"]); for d in SAME { if d == "/root" && !root || !Path::new(d).exists() { continue; } c.args(["--dev-bind", d, d]); } for f in FACTS { let p = format!("/etc/{f}"); if let Ok(t) = std::fs::canonicalize(&p) { if Path::new(&format!("{ROOT}{p}")).exists() { c.arg("--ro-bind").arg(t).arg(&p); } } }
    if Path::new("/usr/share/fonts").exists() { c.args(["--ro-bind", "/usr/share/fonts", "/usr/local/share/fonts"]); } if root { c.args(["--cap-add", "ALL"]); }
    c.env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin:/apps/.bin:/usr/local/bin").env("XDG_DATA_DIRS", "/usr/local/share:/usr/share").env("TPKG_ROOM", "1"); for k in ["LD_LIBRARY_PATH", "LD_PRELOAD", "QT_STYLE_OVERRIDE", "QT_PLUGIN_PATH", "GTK_PATH", "GIO_MODULE_DIR", "XDG_CONFIG_DIRS"] { c.env_remove(k); } c
}
/// Where a program lies, as it is called inside.
fn place(n: &str) -> Option<String> { if n.contains('/') { let n = n.strip_prefix(ROOT).unwrap_or(n); return Some(n.into()); } PLACES.iter().map(|d| format!("{d}/{n}")).find(|p| { let r = format!("{ROOT}{p}"); std::fs::symlink_metadata(&r).is_ok_and(|m| m.is_file()) || links(&r) }) }
pub fn run(n: &str, a: &[String]) -> i32 {
    let Some(p) = place(n) else { eprintln!("tpkg: no package that is installed has the program {n}"); return 127 }; let root = unsafe { libc::geteuid() } == 0; let mut c = within(root);
    if let Ok(d) = std::env::current_dir() { let s = SAME.iter().any(|s| d.starts_with(s)); c.arg("--chdir").arg(if s { d.as_path() } else { Path::new("/") }); }
    let e = c.arg("--").arg(p).args(a).exec(); eprintln!("tpkg: bwrap: {e}"); 126
}
/// What a package does once it is there, and what brings the lists of all of them up to date.
pub fn script(name: &str, s: &[u8]) { let p = format!("{ROOT}/var/tmp/.tpkg-postinst"); if std::fs::write(&p, s).is_err() { return; } let r = within(true).args(["--bind", &p, "/.postinst", "--chdir", "/", "--", "/bin/sh", "/.postinst"]).stdin(Stdio::null()).status(); if !r.is_ok_and(|r| r.success()) { eprintln!("tpkg: {name}: the setup script did not end well"); } let _ = std::fs::remove_file(p); let _ = std::fs::remove_file(format!("{ROOT}/.postinst")); }
const AFTER: [(&str, &[&str]); 6] = [("/usr/share/glib-2.0/schemas", &["glib-compile-schemas", "/usr/share/glib-2.0/schemas"]), ("/usr/share/mime/packages", &["update-mime-database", "/usr/share/mime"]), ("/usr/lib/gdk-pixbuf-2.0", &["gdk-pixbuf-query-loaders", "--update-cache"]), ("/usr/lib/gio/modules", &["gio-querymodules", "/usr/lib/gio/modules"]), ("/usr/lib/gtk-3.0", &["gtk-query-immodules-3.0", "--update-cache"]), ("/usr/share/fontconfig", &["fc-cache", "-s"])];
pub fn settle(all: bool) {
    if all { for (d, c) in AFTER { if Path::new(&format!("{ROOT}{d}")).exists() && place(c[0]).is_some() { let _ = within(true).env("PKGSYSTEM_ENABLE_FSYNC", "0").args(["--chdir", "/", "--"]).args(c).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status(); } } } outside(); unsafe { libc::sync(); }
}
/// The programs as the rest of the system sees them: their names, and those with a window among the apps.
fn outside() {
    let mut bins: BTreeMap<String, ()> = BTreeMap::new(); let mut desk: BTreeMap<String, String> = BTreeMap::new();
    for p in names() { for f in text(&format!("{STATE}/installed/{p}/files")).lines() {
        let Some((d, n)) = f.rsplit_once('/') else { continue }; let r = format!("{ROOT}{f}"); if ["/usr/bin", "/bin", "/usr/sbin", "/sbin", "/usr/local/bin", "/apps/.bin"].contains(&d) || d.starts_with("/apps/") && d.ends_with("/bin") { if std::fs::symlink_metadata(&r).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0) || links(&r) { bins.insert(n.into(), ()); } if d.starts_with("/apps/") { let l = format!("{ROOT}/apps/.bin/{n}"); let _ = std::fs::create_dir_all(format!("{ROOT}/apps/.bin")); let _ = std::fs::remove_file(&l); let _ = symlink(f, l); } }
        if d == "/usr/share/applications" && n.ends_with(".desktop") { desk.insert(n.into(), r); }
    } }
    bins.remove("tpkg"); let _ = std::fs::create_dir_all(BIN); let _ = std::fs::create_dir_all(format!("{SHARE}/applications")); for n in bins.keys() { let l = format!("{BIN}/{n}"); if std::fs::symlink_metadata(&l).is_err() { let _ = symlink("/usr/bin/tpkg", l); } } for e in std::fs::read_dir(BIN).into_iter().flatten().flatten() { if !bins.contains_key(&*e.file_name().to_string_lossy()) { let _ = std::fs::remove_file(e.path()); } }
    for (n, r) in &desk { let to = format!("{SHARE}/applications/{n}"); match entry(&text(r), &|b| bins.contains_key(b)) { Some(t) => if text(&to) != t { let _ = put(&to, t.as_bytes()); }, None => { let _ = std::fs::remove_file(to); } } } for e in std::fs::read_dir(format!("{SHARE}/applications")).into_iter().flatten().flatten() { if !desk.contains_key(&*e.file_name().to_string_lossy()) { let _ = std::fs::remove_file(e.path()); } }
    for d in ["icons", "pixmaps", "man"] { let l = format!("{SHARE}/{d}"); if std::fs::symlink_metadata(&l).is_err() { let _ = symlink(format!("{ROOT}/usr/share/{d}"), l); } }
}
/// A program with a window as it is started from outside.
fn entry(t: &str, have: &dyn Fn(&str) -> bool) -> Option<String> {
    let mut o = String::new(); for l in t.lines() { let (k, v) = l.split_once('=').unwrap_or((l, "")); match k.trim() {
        "Exec" => { let v = v.trim(); let q = v.starts_with('"'); let (w, rest) = if q { v[1..].split_once('"').unwrap_or((&v[1..], "")) } else { v.split_once(' ').map_or((v, ""), |(a, _)| (a, &v[a.len()..])) }; let b = w.rsplit('/').next().unwrap_or(w); if !have(b) { return None; } o += &format!("Exec={BIN}/{b}{rest}\n"); }
        "TryExec" | "DBusActivatable" => {} "Icon" if v.trim().starts_with('/') => o += &format!("Icon={ROOT}{}\n", v.trim()), _ => { o += l; o.push('\n'); }
    } } o.contains("Exec=").then_some(o)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn started_from_outside() {
        let t = "[Desktop Entry]\nName=Kate\nExec=/usr/bin/kate -b %U\nTryExec=kate\nIcon=kate\n\n[Desktop Action new]\nExec=\"kate\" --new\n"; assert_eq!(entry(t, &|b| b == "kate").unwrap(), "[Desktop Entry]\nName=Kate\nExec=/var/tpkg/bin/kate -b %U\nIcon=kate\n\n[Desktop Action new]\nExec=/var/tpkg/bin/kate --new\n"); assert!(entry(t, &|_| false).is_none());
    }
}

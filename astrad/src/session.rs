//! The desktop, and everything it needs beside it.
use crate::people::{self, Pw};
use crate::{log, now};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

/// Who comes next, and whether the door is open.
#[derive(Clone, Debug)]
pub struct Next { pub user: String, pub open: bool }
const SETUP: &str = "astra-setup";

/// The text console keeps quiet: neither its letters nor its keyboard.
pub struct Vt(i32);
impl Vt {
    pub fn take() -> Vt { let f = unsafe { libc::open(c"/dev/tty0".as_ptr(), libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC) }; if f >= 0 { unsafe { libc::ioctl(f, 0x4B3A as _, 1); libc::ioctl(f, 0x4B45 as _, 4); } } Vt(f) }
}
impl Drop for Vt { fn drop(&mut self) { if self.0 >= 0 { unsafe { libc::ioctl(self.0, 0x4B45 as _, 3); libc::ioctl(self.0, 0x4B3A as _, 0); libc::close(self.0); } } } }

fn path() -> &'static str { "/System/Core:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin" }
/// A program with the rights of this person, and no more.
pub fn command(p: &Pw, prog: &str) -> Command { command_at(p, prog, 0, 0) }
/// The same, before all ordinary programs: from the start (`now`: SCHED_RR), or as soon as it asks (`may`). The
/// desktop does very little at a time but often; if it had to queue behind every busy program (Steam alone has
/// dozens), pictures would come late. The kernel sees to it that the others get some time in any case.
fn command_at(p: &Pw, prog: &str, now: i32, may: u64) -> Command {
    let mut c = Command::new(prog); let (uid, gid, g) = (p.uid, p.gid, people::groups(p)); let run = format!("/run/user/{uid}"); let conf: serde_json::Value = std::fs::read(format!("{}/.config/astra/settings.json", p.home)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default(); let lang = conf["lang"].as_str().unwrap_or("en").to_string(); let reg = conf["region"].as_str().unwrap_or("US").to_string();
    c.env_clear().env("HOME", &p.home).env("USER", &p.name).env("LOGNAME", &p.name).env("SHELL", &p.shell).env("PATH", path()).env("XDG_RUNTIME_DIR", &run).env("DBUS_SESSION_BUS_ADDRESS", format!("unix:path={run}/bus")).env("XDG_SESSION_TYPE", "wayland").env("XDG_CURRENT_DESKTOP", "astraOS").env("GTK_USE_PORTAL", "1").env("QT_QPA_PLATFORMTHEME", "xdgdesktopportal").env("QT_STYLE_OVERRIDE", "astra").env("XCURSOR_THEME", "astra").env("XCURSOR_SIZE", "24").env("XDG_SESSION_DESKTOP", "astraOS").env("XDG_SEAT", "seat0").env("XDG_VTNR", "1").env("LANG", format!("{lang}_{reg}.UTF-8")).env("LANGUAGE", &lang).env("XDG_DATA_DIRS", format!("{}/.local/share/flatpak/exports/share:/var/lib/flatpak/exports/share:/usr/local/share:/usr/share", p.home)).env("XDG_CONFIG_DIRS", "/etc/xdg").env("GTK_THEME_VARIANT", if conf["shade"] == "light" { "light" } else { "dark" });
    for (k, v) in std::fs::read_to_string("/etc/astra/environment").unwrap_or_default().lines().filter_map(|l| l.split_once('=')) { c.env(k.trim(), v.trim()); }
    // what the graphics driver in use needs programs to know (invidio decides at start)
    for (k, v) in std::fs::read_to_string("/run/invidio/env.sh").unwrap_or_default().lines().filter_map(|l| l.strip_prefix("export ")?.split_once('=')) { c.env(k.trim(), v.trim().trim_matches(['"', '\''])); }
    let d = if std::path::Path::new(&p.home).is_dir() { p.home.clone() } else { "/".into() }; c.current_dir(d).stdin(Stdio::null());
    unsafe { c.pre_exec(move || { libc::setsid(); if may > 0 { let l = libc::rlimit { rlim_cur: may, rlim_max: may }; libc::setrlimit(libc::RLIMIT_RTPRIO, &l); let l = libc::rlimit { rlim_cur: 31, rlim_max: 31 }; libc::setrlimit(libc::RLIMIT_NICE, &l); } if now > 0 { let n = now; libc::syscall(libc::SYS_sched_setscheduler, 0, libc::SCHED_RR, &n as *const i32); } if libc::setgroups(g.len() as _, g.as_ptr()) != 0 || libc::setgid(gid) != 0 || libc::setuid(uid) != 0 { return Err(std::io::Error::last_os_error()); } libc::umask(0o022); libc::signal(libc::SIGPIPE, libc::SIG_DFL); Ok(()) }); } c
}
fn out(name: &str) -> Stdio { let _ = std::fs::create_dir_all("/var/log/astra"); let p = format!("/var/log/astra/{name}.log"); if std::fs::metadata(&p).is_ok_and(|m| m.len() > 2 << 20) { let _ = std::fs::rename(&p, format!("{p}.1")); } std::fs::OpenOptions::new().create(true).append(true).open(p).map_or(Stdio::null(), Stdio::from) }
fn there(p: &str) -> bool { path().split(':').any(|d| std::path::Path::new(d).join(p).exists()) }
fn mkdir(d: &str, uid: u32, gid: u32) { let _ = std::fs::create_dir_all(d); let c = std::ffi::CString::new(d).unwrap(); unsafe { libc::chown(c.as_ptr(), uid, gid); libc::chmod(c.as_ptr(), 0o700); } }
/// The one who is there only until there is somebody.
fn setup_user() -> Pw { let home = "/run/astra-setup".to_string(); mkdir(&home, 970, 970); if people::pw(SETUP).is_none() { for (f, l) in [("/etc/group", format!("{SETUP}:x:970:\n")), ("/etc/passwd", format!("{SETUP}:x:970:970:Setup:{home}:/bin/false\n"))] { let t = std::fs::read_to_string(f).unwrap_or_default(); if !t.lines().any(|x| x.starts_with(SETUP)) { let nl = if t.ends_with('\n') || t.is_empty() { "" } else { "\n" }; let _ = std::fs::write(f, format!("{t}{nl}{l}")); } } }
    // it joins networks and pairs keyboards, as people do
    let t = std::fs::read_to_string("/etc/group").unwrap_or_default(); let n: String = t.lines().map(|l| { let f: Vec<&str> = l.split(':').collect(); if f.len() == 4 && ["netdev", "bluetooth", "audio", "video"].contains(&f[0]) && !f[3].split(',').any(|u| u == SETUP) { format!("{l}{}{SETUP}\n", if f[3].is_empty() { "" } else { "," }) } else { format!("{l}\n") } }).collect(); if n != t { let _ = std::fs::write("/etc/group", n); }
    people::pw(SETUP).unwrap_or(Pw { name: SETUP.into(), uid: 970, gid: 970, home, shell: "/bin/false".into(), full: "Setup".into() }) }
fn helpers(p: &Pw) -> Vec<Child> {
    let mut v = vec![]; let run = format!("/run/user/{}", p.uid); let _ = std::fs::remove_file(format!("{run}/bus")); let mut go = |n: &str, a: &[&str]| { if !there(n) { return; } match command_at(p, n, 0, if n.starts_with("pipewire") || n == "wireplumber" { 20 } else { 0 }).args(a).stdout(out("session")).stderr(out("session")).spawn() { Ok(c) => v.push(c), Err(e) => log(&format!("{n}: {e}")) } };
    go("dbus-daemon", &["--session", "--nofork", "--nopidfile", &format!("--address=unix:path={run}/bus")]); let t = Instant::now(); while !std::path::Path::new(&format!("{run}/bus")).exists() && t.elapsed().as_millis() < 600 { std::thread::sleep(Duration::from_millis(5)); }
    go("pipewire", &[]); go("wireplumber", &[]); go("pipewire-pulse", &[]); v
}
/// Whatever this person still has running ends.
fn sweep(uid: u32) { for sig in [libc::SIGTERM, libc::SIGKILL] { let mut n = 0; for e in std::fs::read_dir("/proc").into_iter().flatten().flatten() { let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<i32>().ok()) else { continue }; use std::os::unix::fs::MetadataExt; if e.metadata().is_ok_and(|m| m.uid() == uid) && pid > 1 { n += 1; unsafe { libc::kill(pid, sig); } } } if n == 0 { return; } for _ in 0..if sig == libc::SIGTERM { 15 } else { 5 } { std::thread::sleep(Duration::from_millis(40)); let left = std::fs::read_dir("/proc").into_iter().flatten().flatten().any(|e| { use std::os::unix::fs::MetadataExt; e.file_name().to_str().is_some_and(|s| s.parse::<i32>().is_ok()) && e.metadata().is_ok_and(|m| m.uid() == uid) }); if !left { return; } } } }

pub fn run() {
    let live = std::fs::read_to_string("/proc/cmdline").unwrap_or_default().split_whitespace().any(|w| w == "astra.live"); let vt = Vt::take(); if !live && !people::load().all.is_empty() && crate::rescue::wanted() { now().rescue.store(true, SeqCst); } let mut falls: Vec<Instant> = vec![]; let mut same: Option<(String, Vec<Child>)> = None; let mut open = false;
    while !now().ends.load(SeqCst) {
        let who = people::load(); let next = now().next.lock().unwrap().take(); if let Some(n) = &next { open = n.open; }
        let name = next.map(|n| n.user).or_else(|| who.all.iter().find(|p| p.user == who.last).or(who.all.first()).map(|p| p.user.clone())); let (p, setup) = match name.as_deref().and_then(people::pw) { Some(p) => (p, false), None => (setup_user(), true) }; let rescue = now().rescue.load(SeqCst); let (p, setup) = if rescue { (setup_user(), false) } else { (p, setup) };
        if !open { open = who.all.iter().any(|x| x.user == p.name && x.auto) && falls.is_empty(); }
        if same.as_ref().is_some_and(|s| s.0 != p.name) { let (n, kids) = same.take().unwrap(); if let Some(o) = people::pw(&n) { sweep(o.uid); } for mut k in kids { let _ = k.kill(); let _ = k.wait(); } }
        mkdir(&format!("/run/user/{}", p.uid), p.uid, p.gid); if same.is_none() { same = Some((p.name.clone(), helpers(&p))); }
        now().uid.store(p.uid, SeqCst); now().setup.store(setup, SeqCst); let mut c = command_at(&p, "/System/Core/sysboard", 10, 0); c.env("ASTRA_LOG", format!("/run/user/{}/sysboard.log", p.uid)).env("ASTRA_READY", format!("/run/user/{}/ready", p.uid)).env("RUST_BACKTRACE", "1").stdout(out("sysboard")).stderr(out("sysboard")); if rescue { c.env("ASTRA_RESCUE", crate::rescue::last().to_string()); } else if setup { c.env("ASTRA_SETUP", "1"); } else if !open { c.arg("--locked"); } if live { c.env("ASTRA_LIVE", "1"); } if falls.len() > 2 { c.env("ASTRA_SAFE", "1"); }
        let t = Instant::now(); match c.spawn() {
            Ok(mut k) => { now().board.store(k.id() as i32, SeqCst); let s = k.wait(); now().board.store(0, SeqCst); let ok = s.as_ref().is_ok_and(|s| s.success()); open = false; if now().ends.load(SeqCst) { break; } if !ok { log(&format!("sysboard ended after {:.1} s: {s:?}", t.elapsed().as_secs_f32())); falls.push(Instant::now()); falls.retain(|f| f.elapsed().as_secs() < 60); } if setup && now().next.lock().unwrap().is_none() { let w = people::load(); if let Some(f) = w.all.first() { *now().next.lock().unwrap() = Some(Next { user: f.user.clone(), open: true }); } } }
            Err(e) => { log(&format!("sysboard: {e}")); falls.push(Instant::now()); }
        }
        if falls.len() > 4 && !rescue && !setup && !live { log("the desktop does not start: the Recovery Tool comes"); now().rescue.store(true, SeqCst); falls.clear(); }
        if falls.len() > 6 { log("the desktop does not start: the text console is given back"); break; } if !falls.is_empty() && falls.len() > 1 { std::thread::sleep(Duration::from_millis(300 * falls.len() as u64)); }
    }
    if let Some((n, kids)) = same { if let Some(o) = people::pw(&n) { sweep(o.uid); } for mut k in kids { let _ = k.kill(); let _ = k.wait(); } } drop(vt);
}

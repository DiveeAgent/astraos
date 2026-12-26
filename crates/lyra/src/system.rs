//! How busy the computer is: programs, processor, memory, disks, network.
use crate::vm::{A, V, Vm};
use serde_json::{json, Value};
use std::fs::read_to_string;

type Fun = (&'static str, fn(&mut Vm, &mut A) -> Result<V, crate::vm::Stop>);
fn may(vm: &Vm) -> Result<(), crate::vm::Stop> { if vm.host.may("programs") { Ok(()) } else { Err("this app may not look at the others (allow: \"programs\")".into()) } }
pub const FUNS: &[Fun] = &[
    ("system.procs", |vm, _| { may(vm)?; crate::kit::js(|| Ok(procs().into())) }),
    ("system.load", |vm, _| { may(vm)?; crate::kit::js(|| Ok(load())) }),
    ("system.kill", |vm, a| { may(vm)?; let p = a.n("", 0, 0.0) as i32; if p < 2 { return Err("which program?".into()); } kill(p, a.b("force", 1, false))?; Ok(V::None) }),
];
#[cfg(unix)]
fn kill(p: i32, force: bool) -> Result<(), crate::vm::Stop> { if unsafe { libc::kill(p, if force { libc::SIGKILL } else { libc::SIGTERM }) } != 0 { return Err(if std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM) { "This program is part of the system" } else { "It has ended already" }.into()); } Ok(()) }
#[cfg(not(unix))]
fn kill(_: i32, _: bool) -> Result<(), crate::vm::Stop> { Err("This program is part of the system".into()) }
#[cfg(not(unix))]
fn procs() -> Vec<Value> { vec![] }
#[cfg(unix)]
fn user(uid: &str) -> String { static U: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new(); let u = U.get_or_init(|| read_to_string("/etc/passwd").unwrap_or_default().lines().filter_map(|l| { let f: Vec<&str> = l.split(':').collect(); (f.len() > 3).then(|| (f[2].to_string(), f[0].to_string())) }).collect()); u.iter().find(|x| x.0 == uid).map_or(uid.into(), |x| x.1.clone()) }
/// `cpu` counts seconds since the program started: two looks give its share.
#[cfg(unix)]
fn procs() -> Vec<Value> {
    if !std::path::Path::new("/proc/self/stat").exists() { return other(); }
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as f64; let tick = unsafe { libc::sysconf(libc::_SC_CLK_TCK) }.max(1) as f64; let mut o = vec![];
    for e in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned(); let Ok(pid) = n.parse::<u32>() else { continue }; let d = e.path();
        let Ok(s) = read_to_string(d.join("stat")) else { continue }; let (Some(a), Some(b)) = (s.find('('), s.rfind(')')) else { continue }; let f: Vec<&str> = s[b + 1..].split_whitespace().collect(); let g = |i: usize| f.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
        let cmd: Vec<String> = std::fs::read(d.join("cmdline")).unwrap_or_default().split(|b| *b == 0).filter(|w| !w.is_empty()).map(|w| String::from_utf8_lossy(w).into_owned()).collect();
        let st = read_to_string(d.join("status")).unwrap_or_default(); let uid = st.lines().find_map(|l| l.strip_prefix("Uid:")).and_then(|l| l.split_whitespace().next()).unwrap_or("0").to_string();
        let io = read_to_string(d.join("io")).unwrap_or_default(); let k = |n: &str| io.lines().find_map(|l| l.strip_prefix(n)).and_then(|v| v.trim().parse::<f64>().ok()).unwrap_or(0.0);
        o.push(json!({ "pid": pid, "name": &s[a + 1..b], "cmd": cmd, "state": f.first(), "parent": g(1), "cpu": (g(11) + g(12)) / tick, "threads": g(17), "mem": g(21) * page, "user": user(&uid), "mine": uid == unsafe { libc::getuid() }.to_string(), "kernel": cmd.is_empty(), "io": k("read_bytes:") + k("write_bytes:") }));
    }
    o
}
/// Where there is no /proc.
#[cfg(unix)]
fn other() -> Vec<Value> {
    let t = std::process::Command::new("ps").args(["-axo", "pid=,ppid=,uid=,time=,rss=,command="]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default(); let me = unsafe { libc::getuid() }.to_string();
    t.lines().filter_map(|l| { let mut w = l.split_whitespace(); let (pid, pp, uid, tm, rss) = (w.next()?.parse::<u32>().ok()?, w.next()?.parse::<u32>().ok()?, w.next()?, w.next()?, w.next()?.parse::<f64>().ok()?); let c: Vec<String> = w.map(Into::into).collect(); let s = tm.split(':').fold(0.0, |a, v| a * 60.0 + v.replace(',', ".").parse::<f64>().unwrap_or(0.0)); let n = c.first()?.rsplit('/').next()?.to_string(); Some(json!({ "pid": pid, "name": n, "cmd": c, "state": "S", "parent": pp, "cpu": s, "threads": 1, "mem": rss * 1024.0, "user": user(uid), "mine": uid == me, "kernel": false, "io": 0 })) }).collect()
}
fn load() -> Value {
    let stat = read_to_string("/proc/stat").unwrap_or_default(); let cores: Vec<Value> = stat.lines().filter(|l| l.starts_with("cpu") && l.as_bytes().get(3).is_some_and(|b| b.is_ascii_digit())).map(|l| { let v: Vec<f64> = l.split_whitespace().skip(1).filter_map(|x| x.parse().ok()).collect(); let all: f64 = v.iter().take(8).sum(); let idle = v.get(3).unwrap_or(&0.0) + v.get(4).unwrap_or(&0.0); json!([all - idle, all]) }).collect();
    let mem = read_to_string("/proc/meminfo").unwrap_or_default(); let m = |k: &str| mem.lines().find_map(|l| l.strip_prefix(k)).and_then(|l| l.trim_start_matches(':').split_whitespace().next()).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0) * 1024.0;
    let net = read_to_string("/proc/net/dev").unwrap_or_default(); let (mut i, mut o) = (0.0, 0.0); for l in net.lines().skip(2) { let Some((n, r)) = l.split_once(':') else { continue }; if n.trim() == "lo" { continue; } let v: Vec<f64> = r.split_whitespace().filter_map(|x| x.parse().ok()).collect(); i += v.first().unwrap_or(&0.0); o += v.get(8).unwrap_or(&0.0); }
    let dk = read_to_string("/proc/diskstats").unwrap_or_default(); let (mut r, mut w) = (0.0, 0.0); for l in dk.lines() { let v: Vec<&str> = l.split_whitespace().collect(); if v.len() < 11 || v[2].starts_with("loop") || v[2].starts_with("ram") || v[2].starts_with("dm-") { continue; } let part = std::path::Path::new("/sys/class/block").join(v[2]).join("partition").exists(); if part { continue; } r += v[5].parse::<f64>().unwrap_or(0.0) * 512.0; w += v[9].parse::<f64>().unwrap_or(0.0) * 512.0; }
    let up = read_to_string("/proc/uptime").ok().and_then(|s| s.split_whitespace().next().and_then(|v| v.parse::<f64>().ok())).unwrap_or(0.0);
    let hot = std::fs::read_dir("/sys/class/thermal").into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("thermal_zone")).filter_map(|e| read_to_string(e.path().join("temp")).ok()?.trim().parse::<f64>().ok()).fold(0.0, f64::max) / 1000.0;
    json!({ "cores": cores, "mem": { "total": m("MemTotal"), "free": m("MemAvailable"), "cache": m("Cached") + m("Buffers"), "swap": m("SwapTotal") - m("SwapFree"), "swaps": m("SwapTotal") }, "in": i, "out": o, "read": r, "write": w, "up": up, "hot": hot })
}

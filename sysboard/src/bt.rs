//! Bluetooth: the system's service, spoken to in lines of text.
use crate::host::Dev;
use std::io::{BufRead, Write};
use std::os::unix::net::UnixStream;

/// One request: its lines, or why not. A question (`confirm CODE`, `allow`,
/// `pin`, `show CODE`) goes to `q`, which answers.
pub fn ask(t: &str, q: &mut dyn FnMut(&str) -> String) -> Result<Vec<String>, String> {
    let s = UnixStream::connect("/run/tnu-btd.sock").map_err(|e| e.to_string())?; let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(90))); writeln!(&s, "{t}").map_err(|e| e.to_string())?; let mut v = vec![];
    for l in std::io::BufReader::new(&s).lines() { let l = l.map_err(|e| e.to_string())?; if l == "OK" { return Ok(v); } if let Some(e) = l.strip_prefix("ERR ") { return Err(e.into()); } if let Some(n) = l.strip_prefix("SHOW ") { q(&format!("show {n}")); continue; } if let Some(x) = l.strip_prefix("ASK ") { let a = q(x); let _ = writeln!(&s, "{a}"); continue; } v.push(l); } Err("the service went away".into())
}
pub fn plain(t: &str) -> Result<Vec<String>, String> { ask(t, &mut |_| "no".into()) }
/// (is there a radio, is it on, devices)
pub fn look() -> (bool, bool, Vec<Dev>) {
    let Ok(s) = plain("status") else { return (false, false, vec![]) }; let Some(l) = s.first() else { return (false, false, vec![]) }; let on = l.split('\t').nth(1) == Some("on");
    let v = plain("devices").unwrap_or_default().iter().filter_map(|l| { let f: Vec<&str> = l.split('\t').collect(); if f.len() < 6 { return None; } Some(Dev { mac: f[0].into(), kind: f[1].into(), paired: f[2].contains("paired"), on: f[2].split(',').any(|x| x == "connected"), battery: f[4].parse().ok(), name: f[5].into() }) }).collect(); (true, on, v)
}

//! Sites that a provider or a country blocks (Discord in some) open again.
//! zapret (bol-van, MIT licence) changes the first packets of a connection so
//! that the box in between does not read the name of the site; nothing goes to
//! a server of others, and nothing is hidden. It is fetched when it is wanted,
//! runs as nobody, and when it stops, the packets go on as they are.
use crate::log;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

const FROM: &str = "https://github.com/bol-van/zapret/releases/download/v72.13/zapret-v72.13-openwrt-embedded.tar.gz";
const SUM: &str = "b2a9f454523264899e0e7ba19c662e59e29fb20ebb354aa3631cd76885f4c2e6"; const SIZE: u64 = 3489340;
const PLACE: &str = "/var/lib/astra/zapret"; const TOOL: &str = "/var/lib/astra/zapret/nfqws"; const WANT: &str = "/var/lib/astra/zapret/want.json"; const NAMES: &str = "/var/lib/astra/zapret/sites.txt";
/// Discord and all that belongs to it.
const DISCORD: &str = "discord.com discord.gg discord.gift discord.new discord.media discordapp.com discordapp.net discordcdn.com discordstatus.com discord-attachments-uploads-prd.storage.googleapis.com dis.gd";
/// What helps depends on who blocks: these are tried one after the other.
const WAYS: [&str; 6] = [
    "--dpi-desync=fake,multidisorder --dpi-desync-split-pos=1,midsld --dpi-desync-repeats=6 --dpi-desync-fooling=badseq,md5sig",
    "--dpi-desync=fake --dpi-desync-ttl=4 --dpi-desync-repeats=3",
    "--dpi-desync=multidisorder --dpi-desync-split-pos=1,midsld",
    "--dpi-desync=multisplit --dpi-desync-split-pos=2,sniext+1 --dpi-desync-split-seqovl=1",
    "--dpi-desync=fakedsplit --dpi-desync-split-pos=1 --dpi-desync-ttl=6 --dpi-desync-fooling=md5sig",
    "--dpi-desync=fake,fakeddisorder --dpi-desync-split-pos=midsld --dpi-desync-ttl=3 --dpi-desync-autottl=1:3-20",
];
const MARK: &str = "0x40000000"; const QUEUE: &str = "210";
static RUNS: Mutex<Option<Child>> = Mutex::new(None);
/// What is being done, and what went wrong.
static NOW: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));
static ONE: Mutex<()> = Mutex::new(());

fn hold<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
fn want() -> Value { fs::read_to_string(WANT).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({ "on": false, "all": false, "sites": [], "way": 0 })) }
/// "https://www.Example.com/x" is "example.com"; what is no name of a site is left out.
fn site(s: &str) -> Option<String> { let s = s.trim().to_lowercase(); let s = s.split("://").last()?.split(['/', ':', '?']).next()?.trim_start_matches("www.").trim_matches('.').to_string(); (s.contains('.') && s.len() < 200 && s.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c)) && !s.starts_with('-')).then_some(s) }
fn args(way: usize, all: bool) -> Vec<String> {
    let w = WAYS[way.min(WAYS.len() - 1)]; let l = if all { String::new() } else { format!("--hostlist={NAMES} ") };
    format!("--qnum={QUEUE} --user=nobody --dpi-desync-fwmark={MARK} --filter-tcp=80 {l}--dpi-desync=fake,multisplit --dpi-desync-split-pos=method+2 --dpi-desync-fooling=md5sig --new --filter-tcp=443 {l}{w} --new --filter-udp=443 {l}--dpi-desync=fake --dpi-desync-repeats=6 --new --filter-udp=50000-65535 --filter-l7=discord,stun --dpi-desync=fake --dpi-desync-repeats=6").split(' ').map(String::from).collect()
}
/// Only the first packets of each connection go through it, and none if it is not there ("bypass").
fn rules() -> String { let q = format!("meta mark and {MARK} == 0 ct original packets 1-6 queue num {QUEUE} bypass"); format!("table inet astra_unblock {{ chain out {{ type filter hook postrouting priority mangle; policy accept;\noifname \"lo\" accept\ntcp dport {{ 80, 443 }} {q}\nudp dport {{ 443, 50000-65535 }} {q}\n}}\n}}\n") }
fn nft(text: &str) -> bool { use std::io::Write; let Ok(mut c) = Command::new("/usr/sbin/nft").args(["-f", "-"]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { return false }; if let Some(mut i) = c.stdin.take() { let _ = i.write_all(text.as_bytes()); } c.wait().is_ok_and(|s| s.success()) }
fn stop() { nft("table inet astra_unblock\ndelete table inet astra_unblock\n"); if let Some(mut c) = hold(&RUNS).take() { let _ = c.kill(); let _ = c.wait(); } }
fn run(way: usize, all: bool) -> Result<(), String> {
    stop(); let mut c = Command::new(TOOL).args(args(way, all)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?; std::thread::sleep(std::time::Duration::from_millis(250));
    if let Ok(Some(s)) = c.try_wait() { log(&format!("unblock: way {way} ended at once: {s}")); return Err("It could not be started".into()); } *hold(&RUNS) = Some(c); if !nft(&rules()) { stop(); return Err("It could not be started".into()); } Ok(())
}
/// Whether a site answers, and is itself: a page of the provider in its place has no right certificate.
fn opens(s: &str) -> bool { Command::new("curl").args(["-s", "-o", "/dev/null", "--max-time", "5", "--connect-timeout", "4", &format!("https://{s}/")]).stdin(Stdio::null()).status().is_ok_and(|s| s.success()) }
fn fetch() -> Result<(), String> {
    if Path::new(TOOL).exists() { return Ok(()); } fs::create_dir_all(PLACE).map_err(|e| e.to_string())?; let f = format!("{PLACE}/zapret.tar.gz"); let _ = fs::remove_file(&f); crate::nvidia::bring(FROM, &f, SIZE, &mut |_| {})?;
    if crate::update::sum(Path::new(&f)).ok().as_deref() != Some(SUM) { let _ = fs::remove_file(&f); return Err("The transferred data could not be verified".into()); }
    let at = format!("zapret-v72.13/binaries/linux-{}/nfqws", if cfg!(target_arch = "aarch64") { "arm64" } else { "x86_64" }); let ok = Command::new("tar").args(["xzf", &f, "-C", PLACE, "--strip-components=3", "--no-same-owner", &at]).status().is_ok_and(|s| s.success()); let _ = fs::remove_file(&f); if ok && Path::new(TOOL).exists() { Ok(()) } else { Err("The transferred data could not be verified".into()) }
}
fn names(sites: &[String]) { let mut l: Vec<String> = DISCORD.split(' ').map(String::from).collect(); l.extend(sites.iter().cloned()); let _ = fs::write(NAMES, l.join("\n") + "\n"); }
/// Fetches it, finds the way that helps here, and keeps it.
fn begin(mut w: Value, look: bool) -> Result<(), String> {
    *hold(&NOW) = ("get".into(), String::new()); fetch()?; let sites: Vec<String> = w["sites"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect(); names(&sites); let _ = fs::write(WANT, w.to_string()); let all = w["all"] == true; let way = w["way"].as_u64().unwrap_or(0) as usize;
    if look { *hold(&NOW) = ("look".into(), String::new()); let l: Vec<&str> = std::iter::once("discord.com").chain(sites.first().map(|x| x.as_str())).collect(); let (mut found, mut best) = (None, 0); for i in 0..WAYS.len() { let i = (i + way) % WAYS.len(); let n = if run(i, all).is_ok() { l.iter().filter(|s| opens(s)).count() } else { 0 }; if n > best { (found, best) = (Some(i), n); } if n == l.len() { break; } }
        if let Some(i) = found { run(i, all)?; } log(&format!("unblock: {found:?}, {best} of {}", l.len())); match found { Some(i) => w["way"] = i.into(), None => { run(way, all)?; w["on"] = true.into(); let _ = fs::write(WANT, w.to_string()); return Err("none".into()); } } } else { run(way, all)?; }
    w["on"] = true.into(); fs::write(WANT, w.to_string()).map_err(|e| e.to_string())
}
/// `on`, `all`, `sites`; with `look` the way is looked for again.
pub fn set(v: &Value) -> Result<Value, String> {
    let mut w = want(); if !hold(&NOW).0.is_empty() { return Err("busy".into()); } if let Some(a) = v["all"].as_bool() { w["all"] = a.into(); } if let Some(l) = v["sites"].as_array() { let mut l: Vec<String> = l.iter().filter_map(|x| site(x.as_str()?)).take(200).collect(); l.dedup(); w["sites"] = json!(l); }
    let on = v["on"].as_bool().unwrap_or(w["on"] == true); let first = on && w["on"] != true; if !on { stop(); w["on"] = false.into(); fs::create_dir_all(PLACE).and_then(|_| fs::write(WANT, w.to_string())).map_err(|e| e.to_string())?; return Ok(state()); }
    *hold(&NOW) = ("get".into(), String::new()); let look = first || v["look"] == true; std::thread::spawn(move || { let _one = hold(&ONE); let r = begin(w, look); if let Err(e) = &r { log(&format!("unblock: {e}")); } *hold(&NOW) = (String::new(), r.err().unwrap_or_default()); }); Ok(state())
}
pub fn state() -> Value { let mut w = want(); let n = hold(&NOW).clone(); w["busy"] = n.0.into(); w["wrong"] = n.1.into(); w["runs"] = hold(&RUNS).as_mut().is_some_and(|c| matches!(c.try_wait(), Ok(None))).into(); w }
/// When the computer starts.
pub fn start() { let w = want(); if w["on"] == true && Path::new(TOOL).exists() { let _ = run(w["way"].as_u64().unwrap_or(0) as usize, w["all"] == true).map_err(|e| log(&format!("unblock: {e}"))); } }

#[cfg(test)]
mod tests { use super::*;
    #[test] fn names_of_sites() { assert_eq!(site("https://www.Example.com/x?y"), Some("example.com".into())); assert_eq!(site(" roblox.com "), Some("roblox.com".into())); for x in ["", "x", "-a.b", "a b.c", "a.b;rm"] { assert_eq!(site(x), None, "{x}"); } }
    #[test] fn only_those_sites() { assert!(args(0, false).iter().filter(|a| a.starts_with("--hostlist=")).count() == 3 && !args(9, true).iter().any(|a| a.starts_with("--hostlist")) && args(1, true).iter().all(|a| !a.is_empty())); }
}

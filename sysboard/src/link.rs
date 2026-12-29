//! The line to `astra-link`, which keeps what a person has here and what
//! their account has the same, and is in touch with their other devices.
use crate::{board::Board, host::Reply};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::sync::{mpsc::Sender, Arc, Mutex};
use std::time::Duration;

#[derive(Default)]
pub struct Link { out: Arc<Mutex<Option<UnixStream>>>, pub state: Value, on: bool, /// the picture that is being put in place
    face: String, /// where the announcements lead to
    pub ways: Vec<String> }
fn sock() -> std::path::PathBuf { std::env::var_os("ASTRA_LINK").map(Into::into).unwrap_or_else(|| std::path::PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or("/tmp".into())).join("astra-link.sock")) }
/// Our own program for it, started with us and gone with us.
fn start() { let p = "/System/Core/astra-link"; if !cfg!(target_os = "linux") || !std::path::Path::new(p).exists() { return; } let mut c = std::process::Command::new(p); c.current_dir(crate::conf::home()).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()); #[cfg(target_os = "linux")] unsafe { use std::os::unix::process::CommandExt; c.pre_exec(|| { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM); Ok(()) }); } match c.spawn() { Ok(mut k) => { let _ = std::thread::Builder::new().name("link".into()).spawn(move || k.wait()); } Err(e) => crate::log(&format!("link: {e}")) } }
impl Link {
    /// Once somebody's desktop is there (not while the computer is set up).
    pub fn begin(&mut self, tx: Sender<Reply>, demo: bool) {
        if self.on || demo && std::env::var_os("ASTRA_LINK").is_none() { return; } self.on = true; let out = self.out.clone();
        std::thread::spawn(move || { let mut wait = 1; loop {
            let s = UnixStream::connect(sock()).ok().or_else(|| { start(); for _ in 0..20 { std::thread::sleep(Duration::from_millis(100)); if let Ok(s) = UnixStream::connect(sock()) { return Some(s); } } None });
            if let Some(s) = s { wait = 1; *out.lock().unwrap() = s.try_clone().ok(); if let Some(o) = out.lock().unwrap().as_mut() { { let _ = o.flush(); } } if tx.send((0, 8, Ok(json!({ "ev": "here" })))).is_err() { return; } crate::wake(); for l in BufReader::new(s).lines().map_while(Result::ok) { let Ok(mut v) = serde_json::from_str::<Value>(&l) else { continue }; let r = if let Some(n) = v["id"].as_u64() { (n >> 32, n as u32, if v["ok"] == true { Ok(v["with"].take()) } else { Err(v["with"].as_str().unwrap_or("").into()) }) } else { (0, 8, Ok(v)) }; if tx.send(r).is_err() { return; } crate::wake(); } *out.lock().unwrap() = None; if tx.send((0, 8, Ok(json!({ "ev": "phone", "do": "none" })))).is_err() { return; } crate::wake(); }
            std::thread::sleep(Duration::from_secs(wait)); wait = (wait * 2).min(60);
        } });
    }
    pub fn ask(&self, c: u32, id: u32, what: &str, with: Value) -> Result<(), String> { let l = format!("{}\n", json!({ "id": (c as u64) << 32 | id as u64, "do": what, "with": with })); self.out.lock().unwrap().as_mut().and_then(|s| s.write_all(l.as_bytes()).ok()).ok_or_else(|| "astraID is not responding".into()) }
}
impl Board {
    /// Ask astrad about the activation: what it knows ("device"), or anew.
    pub fn device_ask(&mut self, what: &'static str) { let tx = self.host.tx.clone(); let demo = self.host.demo; self.host.job(move || { let r = if demo { crate::host::demo_device() } else { crate::host::root(what, Value::Null) }; let _ = tx.send((0, 9, r)); crate::wake(); }); }
    pub fn device_is(&mut self, v: Value) {
        let old = std::mem::replace(&mut self.device, v); let d = &self.device; let known = old["state"].is_string();
        // (somebody has come in with their astraID, and with that the computer was activated: what waited for it goes on)
        if d["state"] == "active" && known && old["state"] != "active" { let _ = self.link.ask(0, 5, "wake", Value::Null); if old["state"] == "" { let (a, b) = (crate::lang::t("Your computer is activated"), crate::lang::t("The Market, astraID and all other astra Services are ready for you.")); self.notify_own("seal-check.fill", &a, &b); } }
        let d = &self.device; if d["state"] == "refused" && known && old["state"] != "refused" { let (a, b) = (crate::lang::t("This computer was refused"), crate::lang::t(crate::setup::why(d["why"].as_str().unwrap_or("")))); self.notify_own("shield-warning.fill", &a, &b); }
        // (the options close when the astraID is no longer one for developers)
        if self.conf.developer && self.device["developer"] == false { self.conf.developer = false; self.conf.save(); self.apply("developer"); self.apps.forget(); self.apps.refresh(false, &self.conf.lang); } self.stale = true;
    }
    /// The picture of the astraID is also that of the account on this computer.
    fn face_is(&mut self) {
        let s = &self.link.state; if !s["me"].is_object() { self.link.face.clear(); if !self.conf.face.is_empty() { self.conf.face.clear(); self.conf.save(); } return; }
        let (sum, file) = (s["face"]["sum"].as_str().unwrap_or("").to_string(), s["face"]["file"].clone()); if sum.is_empty() || sum == self.conf.face || sum == self.link.face || self.host.demo { return; } self.link.face = sum.clone();
        let tx = self.host.tx.clone(); self.host.job(move || { let r = crate::host::root("user.face", json!({ "face": file })); let _ = tx.send((0, 22, r.map(|_| sum.into()))); crate::wake(); });
    }
    pub fn face_done(&mut self, r: Result<Value, String>) { match r { Ok(v) => { self.conf.face = v.as_str().unwrap_or("").into(); self.conf.save(); if let Some(c) = self.clients.by_app("settings") { self.clients.send(c, &wire::ToApp::News("face".into())); } } Err(e) => crate::log(&format!("face: {e}")) } self.stale = true; }
    pub fn link_says(&mut self, v: Value) {
        match v["ev"].as_str().unwrap_or("") {
            "id" => { self.link.state = v["with"].clone(); self.face_is(); }
            // chosen on another computer
            "set" => { let k = v["k"].as_str().unwrap_or("").to_string(); if self.conf.get(&k) != v["v"] && self.conf.set(&k, v["v"].clone()) { self.apply(&k); } }
            "news" => { let k = v["with"].as_str().unwrap_or("").to_string(); let l: Vec<u32> = self.apps.all.iter().filter(|a| a.system).filter_map(|a| self.clients.by_app(&a.id)).collect(); for c in l { self.clients.send(c, &wire::ToApp::News(k.clone())); } if ["calendar", "reminders"].contains(&k.as_str()) && self.clients.by_app(&k).is_none() { if let Some(a) = self.apps.get(&k).cloned() { self.clients.launch(&a, &["quiet:".into()], &self.conf); } } }
            "out" => { let (a, b) = (crate::lang::t("You were signed out of astraID"), crate::lang::t("Sign in again in Settings to keep your devices in sync.")); self.notify_own("user-circle.fill", &a, &b); }
            "clip" => { let t = v["text"].as_str().unwrap_or("").to_string(); self.clip_in(&t); }
            // a few words to everybody who has an astraID
            "word" => { let w = &v["with"]; let g = |k: &str| w[k].as_str().unwrap_or("").to_string(); let way = g("link"); let way = if way.starts_with("https://") { way } else { String::new() }; self.link.ways.push(way.clone()); let act = crate::chores::WORD + self.link.ways.len() as u32; let b = if way.is_empty() { vec![] } else { vec![ui::Item { title: crate::lang::t("Learn More"), on: true, act, ..Default::default() }] };
                self.add_note(None, "astra", wire::Note { id: act, title: g("title"), text: g("text"), symbol: crate::notes::WORD.into(), buttons: b, tap: act, ..Default::default() }); }
            "here" => self.link_here(), "petal" => self.petal_says(v), "phone" => self.phone_says(v), "hand" => self.hand_hears(&v), "chat" => self.chat_says(v),
            // (the server does not know this computer any more: ask it again)
            "device" => self.device_ask("device.check"),
            _ => {}
        }
        self.stale = true;
    }
}

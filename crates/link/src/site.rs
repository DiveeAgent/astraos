//! astraID, from the side of a device.
use crate::{keys::{self, Key}, net::{ask, Answer, Body, Pen, Url, Ws}};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Someone who has come in on this device. Kept where only the person can read.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Me { pub base: String, pub token: String, pub key: String, pub id: String, pub name: String, pub mail: String, pub device: String, /// what the server was told this computer is called
    pub called: String }
fn good(a: Answer) -> Result<Value, String> { if (200..300).contains(&a.code) { return Ok(a.json()); } let e = a.json()["error"].as_str().unwrap_or("").to_string(); Err(if a.code == 401 { "out".into() } else if a.code == 423 { "device".into() } else if e.is_empty() { format!("The server answers {}", a.code) } else { e }) }
fn base(b: &str) -> Result<Url, String> { Url::read(b).ok_or_else(|| "The server address is not valid".into()) }
fn post(b: &str, p: &str, v: &Value) -> Result<Value, String> { good(ask(&base(b)?, "POST", p, &[], Body::Json(v), None)?) }
/// With an account or without one: something to read, a file to fetch (which is
/// there only when it is whole), a file to send. Our own addresses only.
pub fn get(b: &str, me: Option<&Me>, path: &str) -> Result<Value, String> { let t = me.map(|m| format!("Bearer {}", m.token)); let h: Vec<(&str, &str)> = t.iter().map(|t| ("Authorization", t.as_str())).collect(); good(ask(&base(b)?, "GET", path, &h, Body::None, None)?) }
pub fn save(b: &str, path: &str, to: &std::path::Path) -> Result<(), String> { let part = to.with_extension("part"); let e = |e: std::io::Error| e.to_string(); let mut f = std::fs::File::create(&part).map_err(e)?; let r = ask(&base(b)?, "GET", path, &[], Body::None, Some(&mut f)).and_then(good); drop(f); match r { Ok(_) => std::fs::rename(&part, to).map_err(e), Err(x) => { let _ = std::fs::remove_file(&part); Err(x) } } }
pub fn send(b: &str, me: &Me, path: &str, from: &std::path::Path) -> Result<Value, String> { let mut f = std::fs::File::open(from).map_err(|e| e.to_string())?; let n = f.metadata().map_err(|e| e.to_string())?.len(); let t = format!("Bearer {}", me.token); good(ask(&base(b)?, "POST", path, &[("Authorization", &t)], Body::From(&mut f, n), None)?) }
/// {ban, text, mail}: a person will look at the ban of this computer.
pub fn plea(b: &str, v: &Value) -> Result<Value, String> { good(ask(&base(b)?.sub("id"), "POST", "/api/device/plea", &[], Body::Json(v), None)?) }
/// (name, kind) as others will see this device.
fn device(d: (&str, &str)) -> Value { json!({ "name": d.0, "kind": d.1 }) }
impl Me {
    fn of(b: &str, v: &Value, key: &Key) -> Me { let s = |k: &str| v[k].as_str().unwrap_or("").to_string(); Me { base: b.into(), token: s("token"), key: keys::b64(key), id: s("id"), name: s("name"), mail: s("mail"), device: s("device"), called: String::new() } }
    /// A new account. The second is the way back, to be written down.
    pub fn new(b: &str, name: &str, mail: &str, word: &str, d: (&str, &str)) -> Result<(Me, String), String> { let n = keys::new(word); let v = post(b, "/api/id/new", &json!({ "name": name, "mail": mail, "salt": n.salt, "rounds": keys::ROUNDS, "auth": n.auth, "keys": n.keys, "back": n.back, "back_keys": n.back_keys, "device": device(d) }))?; Ok((Me::of(b, &v, &n.key), n.words)) }
    /// Err("code"): the number of the second step is wanted.
    pub fn enter(b: &str, mail: &str, word: &str, code: &str, d: (&str, &str)) -> Result<Me, String> { let s = post(b, "/api/id/salt", &json!({ "mail": mail }))?; let (auth, lid) = keys::from_word(word, s["salt"].as_str().unwrap_or(""), s["rounds"].as_u64().unwrap_or(0) as u32).ok_or("The server sent an invalid response")?; let v = post(b, "/api/id/in", &json!({ "mail": mail, "auth": auth, "code": code, "device": device(d) }))?; let key = keys::unlock(&lid, v["keys"].as_str().unwrap_or("")).ok_or("The encryption keys of this account could not be unlocked")?; Ok(Me::of(b, &v, &key)) }
    /// A new password, with the words that were written down.
    pub fn back(b: &str, mail: &str, words: &str, word: &str) -> Result<(), String> { let w = keys::unwords(words).ok_or("The recovery words are incomplete")?; let (back, lid) = keys::from_words(&w); let v = post(b, "/api/id/back", &json!({ "mail": mail, "back": back }))?; let key = keys::unlock(&lid, v["keys"].as_str().unwrap_or("")).ok_or("The recovery words do not match this account")?; let salt = keys::b64(&keys::random::<16>()); let (auth, lid) = keys::from_word(word, &salt, keys::ROUNDS).unwrap(); post(b, "/api/id/back", &json!({ "mail": mail, "back": back, "salt": salt, "rounds": keys::ROUNDS, "auth": auth, "keys": keys::close(&lid, "keys", &key) }))?; Ok(()) }
    pub fn key(&self) -> Key { keys::unb64(&self.key).and_then(|k| k.try_into().ok()).unwrap_or([0; 32]) }
    /// What a page asks of who is on this computer (`t`: its ticket, `here`: what our browser added to it).
    pub fn asked(&self, w: &Value) -> Result<Value, String> { let mut v = self.call("POST", "/api/enter/asked", Some(&json!({ "t": w["t"], "here": w["here"] })))?; v["me"] = json!({ "name": self.name, "mail": self.mail }); Ok(v) }
    /// The key of the person's things goes only to a page of our own, and closed so that only that page can open it.
    pub fn say_yes(&self, w: &Value) -> Result<Value, String> {
        let yes = w["yes"] == true; let mut v = json!({ "t": w["t"], "here": w["here"], "yes": yes, "mail": w["mail"] == true }); if yes { let q = self.call("POST", "/api/enter/asked", Some(&json!({ "t": w["t"], "here": w["here"] })))?; let id = base(&self.base)?.sub("id"); if q["client"] == "" && q["origin"].as_str() == Some(&id.origin()) { if let Some(o) = q["open"].as_str().filter(|o| !o.is_empty()) { let p = crate::drop::Pair::new(); if let Some(k) = p.close_for(o, "astra enter", &self.key()) { v["keys"] = k.into(); v["open"] = p.open.into(); } } } } self.call("POST", "/api/enter/answer", Some(&v))
    }
    fn data(&self) -> Key { keys::derive(&self.key(), "astra data") }
    pub fn call(&self, how: &str, path: &str, v: Option<&Value>) -> Result<Value, String> { let t = format!("Bearer {}", self.token); good(ask(&base(&self.base)?, how, path, &[("Authorization", &t)], v.map_or(Body::None, Body::Json), None)?) }
    pub fn close(&self, kind: &str, id: &str, v: &Value) -> String { keys::close(&self.data(), &format!("{kind}/{id}"), v.to_string().as_bytes()) }
    pub fn open(&self, kind: &str, id: &str, s: &str) -> Option<Value> { serde_json::from_slice(&keys::open(&self.data(), &format!("{kind}/{id}"), s)?).ok() }
    /// A name for something, that says nothing about it to others.
    pub fn name_of(&self, what: &[u8]) -> String { use hmac::{Hmac, Mac}; let mut m = <Hmac<sha2::Sha256> as Mac>::new_from_slice(&keys::derive(&self.key(), "astra names")).unwrap(); m.update(what); keys::hex(&m.finalize().into_bytes()[..16]) }
    /// A file, closed piece by piece so that it never has to be in memory whole.
    pub fn put_file(&self, id: &str, from: &mut dyn std::io::Read, size: u64) -> Result<(), String> { let mut c = Closer { from, key: keys::derive(&self.key(), "astra files"), id, left: size, n: 0, buf: vec![], at: 0 }; let all = size + pieces(size) * 28; let t = format!("Bearer {}", self.token); good(ask(&base(&self.base)?, "PUT", &format!("/api/blob/{id}"), &[("Authorization", &t)], Body::From(&mut c, all), None)?).map(|_| ()) }
    pub fn get_file(&self, id: &str, to: &mut dyn std::io::Write) -> Result<(), String> { let mut o = Opener { to, key: keys::derive(&self.key(), "astra files"), id, n: 0, buf: vec![] }; let t = format!("Bearer {}", self.token); let a = ask(&base(&self.base)?, "GET", &format!("/api/blob/{id}"), &[("Authorization", &t)], Body::None, Some(&mut o))?; let end = if (200..300).contains(&a.code) { o.end() } else { Ok(()) }; good(a)?; end }
    /// A file for the people of a conversation, closed with a key of its own. `tell` hears how far it is, and may say no. Its name on the server.
    pub fn give(&self, chat: &str, key: &Key, from: &std::path::Path, tell: &dyn Fn(u64) -> bool) -> Result<String, String> { let f = std::fs::File::open(from).map_err(|e| e.to_string())?; let size = f.metadata().map_err(|e| e.to_string())?.len(); let mut f = Counted { from: f, n: 0, tell }; let mut c = Closer { from: &mut f, key: *key, id: "mechat", left: size, n: 0, buf: vec![], at: 0 }; let all = size + pieces(size) * 28; let t = format!("Bearer {}", self.token); let v = good(ask(&base(&self.base)?, "POST", &format!("/api/chat/file?chat={chat}"), &[("Authorization", &t)], Body::From(&mut c, all), None)?)?; v["id"].as_str().map(String::from).ok_or_else(|| "The server sent an invalid response".into()) }
    pub fn bring(&self, id: &str, key: &Key, to: &mut dyn std::io::Write, tell: &dyn Fn(u64)) -> Result<(), String> { let mut w = Told { to, n: 0, tell }; let mut o = Opener { to: &mut w, key: *key, id: "mechat", n: 0, buf: vec![] }; let t = format!("Bearer {}", self.token); let a = ask(&base(&self.base)?, "GET", &format!("/api/chat/file/{id}"), &[("Authorization", &t)], Body::None, Some(&mut o))?; let end = if (200..300).contains(&a.code) { o.end() } else { Ok(()) }; good(a)?; end }
    /// Something that is not JSON (a face).
    pub fn fetch(&self, path: &str) -> Result<Vec<u8>, String> { let t = format!("Bearer {}", self.token); let a = ask(&base(&self.base)?, "GET", path, &[("Authorization", &t)], Body::None, None)?; if (200..300).contains(&a.code) { Ok(a.body) } else { Err(good(a).err().unwrap_or_default()) } }
    /// `key`: what others close things for us with (PetalDrop).
    pub fn live(&self, key: &str) -> Result<(Ws, Pen), String> { let t = format!("Bearer {}", self.token); let w = Ws::open(&base(&self.base)?, &format!("/api/live?key={key}"), &[("Authorization", &t)])?; let p = w.pen(); Ok((w, p)) }
}
struct Counted<'a> { from: std::fs::File, n: u64, tell: &'a dyn Fn(u64) -> bool }
impl std::io::Read for Counted<'_> { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { let k = std::io::Read::read(&mut self.from, b)?; self.n += k as u64; if !(self.tell)(self.n) { return Err(std::io::Error::other("stop")); } Ok(k) } }
struct Told<'a> { to: &'a mut dyn std::io::Write, n: u64, tell: &'a dyn Fn(u64) }
impl std::io::Write for Told<'_> { fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { let k = self.to.write(b)?; self.n += k as u64; (self.tell)(self.n); Ok(k) } fn flush(&mut self) -> std::io::Result<()> { self.to.flush() } }
pub const PIECE: usize = 1 << 20;
fn pieces(n: u64) -> u64 { n.div_ceil(PIECE as u64).max(1) }
fn label(id: &str, n: u64, last: bool) -> String { format!("{id}/{n}{}", if last { "/end" } else { "" }) }
struct Closer<'a> { from: &'a mut dyn std::io::Read, key: Key, id: &'a str, left: u64, n: u64, buf: Vec<u8>, at: usize }
impl std::io::Read for Closer<'_> { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { if self.at == self.buf.len() { if self.left == 0 && self.n > 0 { return Ok(0); } let k = (PIECE as u64).min(self.left) as usize; let mut p = vec![0; k]; self.from.read_exact(&mut p)?; self.left -= k as u64; self.buf = keys::close_raw(&self.key, &label(self.id, self.n, self.left == 0), &p); self.n += 1; self.at = 0; } let k = b.len().min(self.buf.len() - self.at); b[..k].copy_from_slice(&self.buf[self.at..self.at + k]); self.at += k; Ok(k) } }
struct Opener<'a> { to: &'a mut dyn std::io::Write, key: Key, id: &'a str, n: u64, buf: Vec<u8> }
impl Opener<'_> {
    fn piece(&mut self, b: &[u8], last: bool) -> std::io::Result<()> { let p = keys::open_raw(&self.key, &label(self.id, self.n, last), b).ok_or_else(|| std::io::Error::other("This file was damaged"))?; self.n += 1; self.to.write_all(&p) }
    fn end(&mut self) -> Result<(), String> { let b = std::mem::take(&mut self.buf); self.piece(&b, true).map_err(|e| e.to_string()) }
}
// (a whole piece waits until there is more, because the last one is closed differently)
impl std::io::Write for Opener<'_> { fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.buf.extend_from_slice(b); while self.buf.len() > PIECE + 28 { let r = self.buf.split_off(PIECE + 28); let p = std::mem::replace(&mut self.buf, r); self.piece(&p, false)?; } Ok(b.len()) } fn flush(&mut self) -> std::io::Result<()> { self.to.flush() } }

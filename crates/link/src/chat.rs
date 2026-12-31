//! MeChat from the computer: docs/chat.md. The server brings closed boxes; here
//! they are made and opened, kept, and told to whoever shows them. All of it
//! goes on when no window is open: what is written goes out, what comes is told.
use crate::{keys::{self, Key}, net::Pen, site::Me};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use ed25519_dalek::{Signer, SigningKey, Verifier, VerifyingKey};
use p256::elliptic_curve::sec1::ToEncodedPoint;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::{atomic::{AtomicBool, Ordering::SeqCst}, Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

pub type Say = Arc<dyn Fn(Value) + Send + Sync>;
/// So long something can be changed or taken back (the server counts the same).
pub const BACK: u64 = 3600;
/// The largest file, and what comes in by itself.
pub const MOST: u64 = 100 << 20;
const OWN: u64 = 30 << 20;

fn s<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
fn list(v: &Value, k: &str) -> Vec<String> { v[k].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect() }
fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs()) }
fn err(e: impl std::fmt::Display) -> String { e.to_string() }
fn hash(b: &[u8]) -> String { use sha2::Digest; keys::hex(&sha2::Sha256::digest(b)[..10]) }
/// No answer, or the server is busy: it is tried again.
fn away(e: &str) -> bool { ["not responding", "was lost", "reached", "network", "Too many tries", "Something went wrong here", "answers 5", "is full", "cannot prove"].iter().any(|w| e.contains(w)) }

/// The two pairs of a person, the same on all their devices: they come from the
/// key of the account, which the server does not have.
pub struct Ids { close: p256::SecretKey, sign: SigningKey, pub open: String }
impl Ids {
    pub fn of(k: &Key) -> Ids { let mut n = 0; let close = loop { if let Ok(s) = p256::SecretKey::from_slice(&keys::derive(k, &format!("mechat key {n}"))) { break s; } n += 1; }; let open = keys::b64(close.public_key().to_encoded_point(false).as_bytes()); Ids { close, sign: SigningKey::from_bytes(&keys::derive(k, "mechat sign")), open } }
    pub fn card(&self, who: &str) -> Value { json!({ "key": self.open, "sign": keys::b64(self.sign.verifying_key().as_bytes()), "proof": keys::b64(&self.sign.sign(format!("mechat {who} {}", self.open).as_bytes()).to_bytes()) }) }
    /// What two people have in common, for one box.
    fn with(&self, other: &str, label: &str) -> Option<Key> { let p = p256::PublicKey::from_sec1_bytes(&keys::unb64(other)?).ok()?; let x = p256::ecdh::diffie_hellman(self.close.to_nonzero_scalar(), p.as_affine()); Some(keys::derive(x.raw_secret_bytes(), label)) }
}
/// Is this card the one of this person?
pub fn proved(c: &Value) -> bool { signed(s(c, "sign"), format!("mechat {} {}", s(c, "id"), s(c, "key")).as_bytes(), s(c, "proof")) }
fn signed(sign: &str, m: &[u8], sig: &str) -> bool { (|| { let k = VerifyingKey::from_bytes(&keys::unb64(sign)?.try_into().ok()?).ok()?; k.verify(m, &ed25519_dalek::Signature::from_slice(&keys::unb64(sig)?).ok()?).ok() })().is_some() }
fn lid(chat: &str, epoch: u64, by: &str, to: &str) -> String { format!("mechat box {chat} {epoch} {by} {to}") }
fn label(chat: &str, epoch: u64, who: &str, id: &str) -> String { format!("mechat {chat} {epoch} {who} {id}") }
/// A word, signed by who says it and closed for those of the conversation.
pub fn wrap(i: &Ids, k: &Key, chat: &str, epoch: u64, who: &str, id: &str, body: &Value) -> String { let l = label(chat, epoch, who, id); let b = body.to_string(); let g = i.sign.sign(format!("{l}\n{b}").as_bytes()); keys::close(k, &l, json!({ "b": b, "s": keys::b64(&g.to_bytes()) }).to_string().as_bytes()) }
pub fn unwrap(k: &Key, sign: &str, chat: &str, epoch: u64, who: &str, id: &str, data: &str) -> Option<Value> { let l = label(chat, epoch, who, id); let v: Value = serde_json::from_slice(&keys::open(k, &l, data)?).ok()?; let b = v["b"].as_str()?; signed(sign, format!("{l}\n{b}").as_bytes(), v["s"].as_str()?).then(|| serde_json::from_str(b).ok())? }

/// A conversation as it is known here.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Room { view: Value, keys: BTreeMap<u64, String>, info: Value, own: Value }
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct State { who: String, on: bool, card: Value, rooms: BTreeMap<String, Room>, people: BTreeMap<String, Value>, conf: Value, later: Vec<Value>, out: VecDeque<Job>, #[serde(skip)] logs: HashMap<String, Vec<Value>>, #[serde(skip)] at: HashMap<String, u64> }
/// Something on its way out.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Job { chat: String, id: String, body: Value, files: Vec<Value>, at: u64, /// it did not go: why
    bad: String }
pub struct Chat { me: Me, ids: Ids, dir: PathBuf, say: Say, st: Mutex<State>, bell: Condvar, pen: Mutex<Option<Pen>>, /// this device is in use; who of the others is there
    here: AtomicBool, there: Mutex<HashMap<String, Value>>, going: AtomicBool, /// what is on the screen: nothing is told of it
    seen: Mutex<String>, busy: Mutex<HashSet<String>>, again: AtomicBool, turn: Mutex<()> }

/// What was said becomes what is shown: reactions, changes and votes go to the
/// word that they belong to. Which one was changed, if any.
pub fn fold(l: &mut Vec<Value>, e: Value) -> Option<usize> {
    let find = |l: &[Value], id: &str| l.iter().rposition(|m| m["id"] == id); let who = s(&e, "who").to_string(); let b = &e["body"]; let of = s(b, "of").to_string();
    match (s(&e, "kind"), s(b, "t")) {
        ("drop", _) => { let i = l.iter().rposition(|m| m["seq"] == e["of"])?; let m = &l[i]; l[i] = json!({ "id": m["id"], "seq": m["seq"], "who": m["who"], "time": m["time"], "t": "gone" }); Some(i) }
        ("new" | "in" | "out", _) => { l.push(json!({ "id": format!("s{}", e["seq"]), "seq": e["seq"], "who": who, "time": e["time"], "t": "sys", "what": e["kind"], "of": e["of"] })); Some(l.len() - 1) }
        (_, "react") => { let i = find(l, &of)?; if l[i]["t"] == "gone" { return None; } let x = s(b, "emoji").chars().take(12).collect::<String>(); if !l[i]["reacts"].is_object() { l[i]["reacts"] = json!({}); } let o = l[i]["reacts"].as_object_mut()?; if x.is_empty() { o.remove(&who); } else { o.insert(who, x.into()); } Some(i) }
        (_, "edit") => { let i = find(l, &of).filter(|i| l[*i]["who"] == who.as_str() && l[*i]["text"].is_string() && e["time"].as_u64() <= l[*i]["time"].as_u64().map(|t| t + BACK + 120))?; if !l[i]["was"].is_array() { l[i]["was"] = json!([]); } let old = l[i]["text"].clone(); l[i]["was"].as_array_mut()?.push(old); l[i]["text"] = b["text"].clone(); l[i]["edited"] = e["time"].clone(); if b.get("link").is_some() { l[i]["link"] = b["link"].clone(); } Some(i) }
        (_, "vote") => { let i = find(l, &of).filter(|i| l[*i]["t"] == "poll" || l[*i]["kind"] == "event")?; if !l[i]["votes"].is_object() { l[i]["votes"] = json!({}); } l[i]["votes"].as_object_mut()?.insert(who, b["picks"].clone()); Some(i) }
        // (a game: the turns come one after the other, and nobody plays twice)
        (_, "move") => { let i = find(l, &of).filter(|i| l[*i]["t"] == "game")?; if !l[i]["moves"].is_array() { l[i]["moves"] = json!([]); } let first = l[i]["who"].clone(); let m = l[i]["moves"].as_array_mut()?; if b["n"] != m.len() || m.last().map_or(first, |x| x["who"].clone()) == who.as_str() && b["n"] != 0 || m.len() > 1 && m[m.len() - 2]["who"] != who.as_str() { return None; } m.push(json!({ "who": who, "m": b["m"] })); Some(i) }
        _ => {
            let id = s(&e, "id"); if let Some(i) = find(l, id) { if l[i]["who"] != who.as_str() || l[i]["seq"].is_u64() { return None; } l.remove(i); }
            let mut m = b.clone(); if !m.is_object() { m = json!({ "t": "lost" }); } for k in ["id", "seq", "who", "time", "state"] { if !e[k].is_null() { m[k] = e[k].clone(); } } for k in ["reacts", "votes", "moves", "was", "edited"] { m.as_object_mut()?.remove(k); }
            // (what is on its way stays at the end)
            let at = if e["seq"].is_u64() { l.iter().rposition(|x| x["seq"].is_u64()).map_or(0, |i| i + 1) } else { l.len() }; l.insert(at, m); Some(at)
        }
    }
}
/// Is this something somebody said (and not only a sign of the conversation)?
fn word(m: &Value) -> bool { !matches!(s(m, "t"), "sys" | "gone") }

impl Chat {
    pub fn open(me: Me, data: &Path, say: Say) -> Arc<Chat> {
        let dir = data.join("chat"); let ids = Ids::of(&me.key()); let read = |p: &Path| std::fs::read(p).ok().and_then(|b| serde_json::from_slice::<State>(&b).ok()); let mut st = read(&dir.join("state.json")).unwrap_or_default();
        // (somebody else had this computer before: nothing of theirs is shown)
        if st.who != me.id { if !st.who.is_empty() { let _ = std::fs::remove_dir_all(&dir); } st = State { who: me.id.clone(), conf: json!({ "receipts": true, "typing": true, "previews": true }), ..Default::default() }; }
        let _ = std::fs::create_dir_all(dir.join("log")); for d in ["files", "thumbs", "faces"] { let _ = std::fs::create_dir_all(dir.join(d)); } { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)); }
        for c in st.rooms.keys() { let mut l = vec![]; let mut at = 0; if let Ok(f) = std::fs::File::open(dir.join("log").join(format!("{c}.jsonl"))) { for x in std::io::BufReader::new(f).lines().map_while(Result::ok) { let Ok(e) = serde_json::from_str::<Value>(&x) else { continue }; let n = e["seq"].as_u64().unwrap_or(0); if n <= at { continue; } at = n; fold(&mut l, e); } } st.logs.insert(c.clone(), l); st.at.insert(c.clone(), at); }
        for j in st.out.clone() { if let Some(l) = st.logs.get_mut(&j.chat) { fold(l, waiting(&me.id, &j)); } }
        let c = Arc::new(Chat { me, ids, dir, say, st: Mutex::new(st), bell: Condvar::new(), pen: Default::default(), here: Default::default(), there: Default::default(), going: AtomicBool::new(true), seen: Default::default(), busy: Default::default(), again: Default::default(), turn: Default::default() });
        for big in [false, true] { let w = Arc::downgrade(&c); std::thread::spawn(move || { let mut wait = 1; while let Some(c) = w.upgrade() { if !c.going.load(SeqCst) { return; } match c.push(big) { Some(true) => wait = 1, Some(false) => { drop(c); std::thread::sleep(Duration::from_secs(wait)); wait = (wait * 2).min(30); } None => c.rest() } } }); } c
    }
    /// The account goes from this computer. `wipe`: and what was said with it.
    pub fn end(&self, wipe: bool) { self.going.store(false, SeqCst); self.bell.notify_all(); *self.pen.lock().unwrap() = None; if wipe { let _st = self.st.lock().unwrap(); let _ = std::fs::remove_dir_all(&self.dir); } }
    fn keep(&self, st: &State) { if !self.going.load(SeqCst) { return; } use std::os::unix::fs::OpenOptionsExt; let (p, t) = (self.dir.join("state.json"), self.dir.join("state.new")); let r = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&t).and_then(|mut f| f.write_all(serde_json::to_string(st).unwrap_or_default().as_bytes())).and_then(|_| std::fs::rename(&t, &p)); if let Err(e) = r { eprintln!("astra-link: chat: {e}"); } }
    fn rest(&self) { let st = self.st.lock().unwrap(); let _ = self.bell.wait_timeout(st, Duration::from_secs(20)); }
    fn tell(&self, what: &str, mut v: Value) { v["ev"] = "chat".into(); v["do"] = what.into(); (self.say)(v); }
    fn api(&self, p: &str, v: Value) -> Result<Value, String> { self.me.call("POST", &format!("/api/chat/{p}"), Some(&v)) }

    // ---- the line to the server
    pub fn line(self: &Arc<Self>, p: Option<Pen>) { let on = p.is_some(); *self.pen.lock().unwrap() = p; if on { if self.here.load(SeqCst) { self.am_here(); } let c = self.clone(); std::thread::spawn(move || c.look()); } }
    fn am_here(&self) { if let Some(p) = self.pen.lock().unwrap().as_ref() { p.json(&json!({ "t": "chat.here", "on": self.here.load(SeqCst) })); } }
    fn around(&self, v: &Value) { self.there.lock().unwrap().insert(s(v, "who").into(), json!({ "on": v["on"] == true, "pc": v["pc"] == true, "at": v["at"].as_u64().unwrap_or(0) })); }
    /// Something came over it. True: it was for us.
    pub fn hear(self: &Arc<Self>, v: &Value) -> bool {
        // (chess is not closed: it is passed on as it comes)
        let t = s(v, "t"); if t == "chess" { let mut x = v.clone(); if let Some(o) = x.as_object_mut() { o.remove("t"); } x["what"] = v["do"].clone(); self.pictures(&mut x, &mut 0); self.tell("chess", x); return true; } if t != "chat" && !t.starts_with("chat.") { return false; } let chat = s(v, "chat").to_string();
        match t {
            "chat" => { let (c, e) = (self.clone(), v["entry"].clone()); std::thread::spawn(move || c.came(&chat, e)); }
            "chat.list" => { let c = self.clone(); std::thread::spawn(move || c.look()); }
            "chat.read" => { { let mut st = self.st.lock().unwrap(); if let Some(r) = st.rooms.get_mut(&chat) { r.view["read"] = v["read"].clone(); } self.keep(&st); } self.tell("read", json!({ "chat": chat })); }
            "chat.mark" => { { let mut st = self.st.lock().unwrap(); if let Some(p) = st.rooms.get_mut(&chat).and_then(|r| r.view["people"].as_array_mut()?.iter_mut().find(|p| p["id"] == v["who"])) { p["seen"] = v["seen"].clone(); p["got"] = v["got"].clone(); } } self.tell("mark", json!({ "chat": chat, "who": v["who"], "seen": v["seen"], "got": v["got"] })); }
            "chat.here" => { self.around(v); self.tell("here", json!({ "who": v["who"], "on": v["on"], "pc": v["pc"], "at": v["at"] })); }
            "chat.typing" => self.tell("typing", json!({ "chat": chat, "who": v["who"], "on": v["on"] })), _ => {}
        } true
    }
    /// Whoever is named in an answer has a sum of their picture: here it becomes the file. At most `more` of them are fetched.
    fn pictures(&self, v: &mut Value, more: &mut u32) {
        match v { Value::Array(l) => for x in l { self.pictures(x, more); }, Value::Object(o) => { if let (Some(i), Some(f)) = (o.get("id").and_then(|i| i.as_str()).map(String::from), o.get("face").and_then(|f| f.as_str()).map(String::from)) { let plain = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric()); let p = self.dir.join("faces").join(if plain(&f) { &f } else { "-" });
            if plain(&f) && plain(&i) && !p.exists() && *more > 0 { *more -= 1; if let Ok(b) = self.me.fetch(&format!("/api/chat/face/{i}")) { let _ = home::files::keep(&p, &b); } } o.insert("face".into(), if plain(&f) && p.exists() { json!(p) } else { json!("") }); }
            for x in o.values_mut() { self.pictures(x, more); } } _ => {} }
    }
    /// All that is new, from the beginning if need be. One at a time.
    pub fn look(self: &Arc<Self>) { if self.again.swap(true, SeqCst) { return; } let _one = self.turn.lock().unwrap(); self.again.store(false, SeqCst); if let Err(e) = self.look_() { if !away(&e) { eprintln!("astra-link: chat: {e}"); } } }
    fn look_(self: &Arc<Self>) -> Result<(), String> {
        if !self.st.lock().unwrap().on { let v = self.me.call("GET", "/api/chat/me", None)?; if v["on"] != true { return Ok(()); } let mut st = self.st.lock().unwrap(); st.on = true; st.card = v; }
        let v = self.me.call("GET", "/api/chat/list", None)?; self.there.lock().unwrap().clear(); for h in v["here"].as_array().into_iter().flatten() { self.around(h); } let mut faces = vec![]; let mut todo = vec![]; {
            let mut st = self.st.lock().unwrap(); let st = &mut *st;
            for (i, c) in v["people"].as_object().into_iter().flatten() { if !proved(c) { eprintln!("astra-link: chat: a card that is not right"); continue; } self.met(st, c); let _ = i; }
            for (i, p) in &st.people { let f = s(p, "face"); if !f.is_empty() && !self.dir.join("faces").join(f).exists() { faces.push((i.clone(), f.to_string())); } }
            let mut there = HashSet::new(); for h in v["chats"].as_array().into_iter().flatten() { let id = s(h, "id").to_string(); if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric()) { continue; } there.insert(id.clone()); self.room(st, h); if h["seq"].as_u64() > st.at.get(&id).copied() { todo.push(id); } }
            // (one that is not there any more: somebody has taken me out of it; what was said stays readable)
            for (i, r) in st.rooms.iter_mut() { if !there.contains(i) { r.view["state"] = "gone".into(); } }
            st.later = v["later"].as_array().into_iter().flatten().filter_map(|l| { let (c, e, i) = (s(l, "chat"), l["epoch"].as_u64()?, s(l, "id")); let k = st.rooms.get(c)?.key(e)?; let b = unwrap(&k, s(&self.ids.card(&self.me.id), "sign"), c, e, &self.me.id, i, s(l, "data"))?; let mut m = b; m["id"] = i.into(); m["chat"] = c.into(); m["at"] = l["at"].clone(); m["who"] = self.me.id.clone().into(); Some(m) }).collect(); self.keep(st);
        }
        for c in todo { self.fill(&c)?; } self.tell("list", json!({})); for (i, f) in faces { let p = self.dir.join("faces").join(&f); if let Ok(b) = self.me.fetch(&format!("/api/chat/face/{i}")) { let _ = home::files::keep(&p, &b); self.tell("list", json!({})); } } self.bell.notify_all(); Ok(())
    }
    /// A person, as the server gives them. If their key is another one than
    /// before, that is remembered until somebody has seen it.
    fn met(&self, st: &mut State, c: &Value) { let i = s(c, "id").to_string(); if i.is_empty() { return; } let old = st.people.get(&i).cloned().unwrap_or(Value::Null); let mut n = c.clone(); for k in ["sure", "mail"] { if !old[k].is_null() { n[k] = old[k].clone(); } } if old["key"].is_string() && (old["key"] != c["key"] || old["sign"] != c["sign"]) { n["changed"] = true.into(); n.as_object_mut().map(|o| o.remove("sure")); } else if old["changed"] == true { n["changed"] = true.into(); } st.people.insert(i, n); }
    fn room(&self, st: &mut State, h: &Value) {
        let id = s(h, "id").to_string(); let mut r = st.rooms.get(&id).cloned().unwrap_or_default(); for k in h["keys"].as_array().into_iter().flatten() { let Some(e) = k["epoch"].as_u64() else { continue }; if r.keys.contains_key(&e) { continue; } let by = s(k, "by"); let key = if by == self.me.id { Some(self.ids.open.clone()) } else { st.people.get(by).map(|p| s(p, "key").to_string()) }; let Some(k) = key.and_then(|p| self.ids.with(&p, &lid(&id, e, by, &self.me.id))).and_then(|x| keys::open(&x, "mechat key", s(k, "box"))) else { continue }; r.keys.insert(e, keys::b64(&k)); }
        // (the name and the picture of a group)
        if let Some(i) = serde_json::from_str::<Value>(s(h, "info")).ok().and_then(|i| { let e = i["e"].as_u64()?; serde_json::from_slice::<Value>(&keys::open(&r.key(e)?, &format!("mechat info {id} {e}"), s(&i, "b"))?).ok() }) { let mut i = i; if let Some(b) = i["pic"].as_str().and_then(|p| STANDARD.decode(p).ok()).filter(|b| b.len() < 200_000) { let p = self.dir.join("faces").join(hash(&b)); if !p.exists() { let _ = home::files::keep(&p, &b); } i["pic"] = json!(p); } r.info = i; }
        if let Some(o) = self.me.open("chat", &id, s(h, "own")) { r.own = o; } let mut v = h.clone(); for k in ["keys", "info", "own"] { v.as_object_mut().map(|o| o.remove(k)); } v["read"] = json!(v["read"].as_u64().max(r.view["read"].as_u64())); r.view = v; st.logs.entry(id.clone()).or_default(); st.at.entry(id.clone()).or_insert(0); st.rooms.insert(id, r);
    }
    /// One word came by itself. If some before it are missing, they are fetched.
    fn came(self: &Arc<Self>, chat: &str, e: Value) { let n = e["seq"].as_u64().unwrap_or(0); let (at, known) = { let st = self.st.lock().unwrap(); (st.at.get(chat).copied(), e["epoch"].as_u64().is_none_or(|x| x == 0 || st.rooms.get(chat).is_some_and(|r| r.keys.contains_key(&x)))) }; if at.is_none() || !known { return self.look(); } if Some(n) <= at { return; } if Some(n) == at.map(|a| a + 1) { let l = self.take(chat, vec![e]); self.after(chat, l); } else if let Err(e) = self.fill(chat) { eprintln!("astra-link: chat: {e}"); } }
    fn fill(self: &Arc<Self>, chat: &str) -> Result<(), String> {
        if !self.busy.lock().unwrap().insert(chat.into()) { return Ok(()); } let r: Result<Vec<Value>, String> = (|| { let mut new = vec![]; loop { let at = self.st.lock().unwrap().at.get(chat).copied().unwrap_or(0); let v = self.me.call("GET", &format!("/api/chat/log?chat={chat}&since={at}&most=500"), None)?; let l = v["list"].as_array().cloned().unwrap_or_default(); let top = v["seq"].as_u64().unwrap_or(0); if l.is_empty() { if top > at { self.st.lock().unwrap().at.insert(chat.into(), top); } break; } let last = l.last().and_then(|e| e["seq"].as_u64()).unwrap_or(0); new.extend(self.take(chat, l)); if last >= top { break; } } Ok(new) })();
        self.busy.lock().unwrap().remove(chat); self.after(chat, r?); Ok(())
    }
    /// Opened, kept, and put where they belong. What is new of the others.
    fn take(&self, chat: &str, l: Vec<Value>) -> Vec<Value> {
        let mut new = vec![]; let mut shown = vec![]; let mut lost = vec![]; { let mut st = self.st.lock().unwrap(); let st = &mut *st; let Some(r) = st.rooms.get(chat).cloned() else { return new }; let mut lines = String::new(); let mine = s(&self.ids.card(&self.me.id), "sign").to_string();
            for e in l { let n = e["seq"].as_u64().unwrap_or(0); if Some(n) <= st.at.get(chat).copied() { continue; } st.at.insert(chat.into(), n); let who = s(&e, "who"); let mut k = json!({ "seq": n, "id": e["id"], "who": who, "time": e["time"], "kind": e["kind"], "of": e["of"] });
                if e["gone"] == true { k["kind"] = "gone".into(); k["body"] = json!({ "t": "gone" }); } else if s(&e, "kind").is_empty() { let x = e["epoch"].as_u64().unwrap_or(0); let sign = if who == self.me.id { mine.clone() } else { st.people.get(who).map(|p| s(p, "sign").to_string()).unwrap_or_default() }; k["body"] = r.key(x).and_then(|key| unwrap(&key, &sign, chat, x, who, s(&e, "id"), s(&e, "data"))).unwrap_or(json!({ "t": "lost" })); self.pics(chat, &mut k); }
                lines += &format!("{k}\n"); let log = st.logs.entry(chat.into()).or_default(); if s(&k, "kind") == "drop" { if let Some(m) = log.iter().rfind(|m| m["seq"] == k["of"]) { lost.push((k["of"].as_u64().unwrap_or(0), s(m, "id").to_string())); } } let own = who == self.me.id; let kind = s(&k["body"], "t").to_string(); if let Some(i) = fold(log, k.clone()) { shown.push(log[i].clone()); if own { st.out.retain(|j| j.id != s(&k, "id")); } else if s(&k, "kind").is_empty() && kind != "gone" { let mut w = log[i].clone(); w["came"] = kind.into(); w["by"] = who.into(); w["n"] = n.into(); new.push(w); } } }
            if let Some(r) = st.rooms.get_mut(chat) { if let Some(t) = shown.last().and_then(|m| m["time"].as_u64()) { r.view["time"] = json!(r.view["time"].as_u64().max(Some(t))); } r.view["seq"] = json!(st.at.get(chat)); }
            let _ = std::fs::OpenOptions::new().create(true).append(true).open(self.dir.join("log").join(format!("{chat}.jsonl"))).and_then(|mut f| f.write_all(lines.as_bytes())); for (n, i) in lost { self.erase(chat, n, &i); } self.keep(st);
        } if shown.len() > 30 { self.tell("list", json!({})); } else { for m in shown { let m = self.show(chat, &m); self.tell("word", json!({ "chat": chat, "msg": m })); } } new
    }
    /// The small pictures inside go into files of their own.
    fn pics(&self, chat: &str, e: &mut Value) { let id: String = s(e, "id").chars().filter(|c| c.is_ascii_alphanumeric()).take(40).collect(); let put = |v: &mut Value, k: &str, n: String| { if let Some(b) = v[k].as_str().and_then(|p| STANDARD.decode(p).ok()).filter(|b| b.starts_with(&[0xff, 0xd8]) || b.starts_with(b"\x89PNG")) { let p = self.dir.join("thumbs").join(format!("{}-{id}-{n}", &chat[..12.min(chat.len())])); let _ = home::files::keep(&p, &b); v[k] = json!(p); } else { v.as_object_mut().map(|o| o.remove(k)); } }; for (i, f) in e["body"]["files"].as_array_mut().into_iter().flatten().enumerate() { if f.is_object() { put(f, "thumb", i.to_string()); f.as_object_mut().map(|o| o.remove("path")); } } if e["body"]["link"].is_object() { put(&mut e["body"]["link"], "pic", "link".into()); } }
    /// What comes after something new: files are fetched, the others hear that it is here, and it is told.
    fn after(self: &Arc<Self>, chat: &str, new: Vec<Value>) {
        let Some(last) = new.last().cloned() else { return }; let (state, mute, read) = { let st = self.st.lock().unwrap(); let Some(r) = st.rooms.get(chat) else { return }; (s(&r.view, "state").to_string(), r.own["mute"] == true, r.view["read"].as_u64().unwrap_or(0)) };
        let n = last["n"].as_u64().unwrap_or(0); if state == "in" { let (c, h) = (self.clone(), chat.to_string()); std::thread::spawn(move || { let _ = c.api("mark", json!({ "chat": h, "got": n })); }); for m in &new { if word(m) { for (i, f) in m["files"].as_array().into_iter().flatten().enumerate() { let small = f["size"].as_u64().unwrap_or(0) <= OWN && matches!(s(m, "t"), "pic" | "voice" | "sticker"); if small { let (c, h, id) = (self.clone(), chat.to_string(), s(m, "id").to_string()); std::thread::spawn(move || { let _ = c.fetch(&h, &id, i); }); } } } } }
        // (what was read on another device, what one is looking at, and what is only counted, is not told)
        let l: Vec<&Value> = new.iter().filter(|m| m["n"].as_u64().unwrap_or(0) > read && (matches!(s(m, "came"), "react") && m["who"] == self.me.id.as_str() || !matches!(s(m, "came"), "react" | "edit" | "vote" | "move" | "lost") || s(m, "came") == "move")).collect(); let Some(m) = l.last() else { return }; let named = m["at"].as_array().is_some_and(|a| a.iter().any(|x| *x == self.me.id.as_str())); if mute && !named || *self.seen.lock().unwrap() == chat || !matches!(state.as_str(), "in" | "asked") { self.tell("count", json!({ "n": self.count() })); return; }
        let st = self.st.lock().unwrap(); let r = &st.rooms[chat]; let p = st.people.get(s(m, "by")); let name = r.name(&st, s(m, "by")); let face = p.map(|p| s(p, "face")).filter(|f| !f.is_empty()).map(|f| self.dir.join("faces").join(f)).filter(|f| f.exists()); let v = json!({ "chat": chat, "group": r.view["group"], "title": r.info["title"], "name": name, "face": face, "came": m["came"], "msg": { "t": m["t"], "text": m["text"], "title": m["title"], "emoji": if s(m, "came") == "react" { m["reacts"][s(m, "by")].clone() } else { m["emoji"].clone() }, "effect": m["effect"], "kind": m["kind"], "files": m["files"].as_array().map_or(0, |f| f.len()), "video": m["files"][0]["kind"].as_str().is_some_and(|k| k.starts_with("video")) }, "more": l.len() - 1, "asked": state == "asked" }); drop(st); self.tell("note", v); self.tell("count", json!({ "n": self.count() }));
    }

    // ---- what is shown
    /// A word for the app: with the places of its files, and what is known of them.
    fn show(&self, chat: &str, m: &Value) -> Value { let mut m = m.clone(); let id = s(&m, "id").to_string(); m["mine"] = (m["who"] == self.me.id.as_str()).into(); for (i, f) in m["files"].as_array_mut().into_iter().flatten().enumerate() { let p = self.place(chat, &id, i, s(f, "name")); if p.exists() { f["path"] = json!(p); } f.as_object_mut().map(|o| o.remove("key")); } m }
    fn place(&self, chat: &str, id: &str, i: usize, name: &str) -> PathBuf { let n: String = name.chars().filter(|c| !c.is_control() && !"/\\:".contains(*c)).take(80).collect(); let n = n.trim_start_matches('.'); let id: String = id.chars().filter(|c| c.is_ascii_alphanumeric()).collect(); self.dir.join("files").join(chat).join(format!("{id}-{i}")).join(if n.is_empty() { "file" } else { n }) }
    fn unread(&self, st: &State, c: &str) -> usize { let Some(r) = st.rooms.get(c) else { return 0 }; let read = r.view["read"].as_u64().unwrap_or(0); st.logs.get(c).map_or(0, |l| l.iter().rev().filter(|m| m["seq"].is_u64()).take_while(|m| m["seq"].as_u64().unwrap_or(0) > read).filter(|m| word(m) && m["who"] != self.me.id.as_str()).count()) }
    pub fn count(&self) -> usize { let st = self.st.lock().unwrap(); st.rooms.iter().filter(|(_, r)| r.view["state"] == "in" && r.own["mute"] != true).map(|(c, _)| self.unread(&st, c)).sum() }
    fn about(&self, st: &State, c: &str) -> Value {
        let r = &st.rooms[c]; let l = st.logs.get(c); let last = l.and_then(|l| l.iter().rev().find(|m| m["t"] != "gone" && (word(m) || m["what"] != "new"))).map(|m| { let mut m = self.show(c, m); if let Some(o) = m.as_object_mut() { for k in ["was", "strokes", "link", "wave"] { o.remove(k); } } m }); let mut v = r.view.clone(); v["title"] = r.info["title"].clone(); v["pic"] = r.info["pic"].clone(); v["own"] = r.own.clone(); v["last"] = last.unwrap_or(Value::Null); v["unread"] = self.unread(st, c).into(); v
    }
    fn faces(&self, st: &State) -> Value { let there = self.there.lock().unwrap(); st.people.iter().map(|(i, p)| { let f = s(p, "face"); let f = self.dir.join("faces").join(if f.is_empty() { "-" } else { f }); (i.clone(), json!({ "id": i, "name": p["name"], "face": if f.exists() { json!(f) } else { json!("") }, "mail": p["mail"], "sure": p["sure"] == true, "changed": p["changed"] == true, "here": there.get(i) })) }).collect::<serde_json::Map<_, _>>().into() }

    // ---- what goes out
    fn new_id() -> String { keys::b64(&keys::random::<12>()).replace(['-', '_'], "x") }
    fn say_(&self, chat: &str, body: Value, files: Vec<Value>, at: u64) -> Result<Value, String> {
        let j = Job { chat: chat.into(), id: Chat::new_id(), body, files, at, bad: String::new() }; let id = j.id.clone(); let mut shown = None; { let mut st = self.st.lock().unwrap(); let r = st.rooms.get(chat).ok_or("This conversation is not here")?; if !matches!(s(&r.view, "state"), "in" | "asked") { return Err("You are not in this conversation any more".into()); } if at == 0 { if let Some(l) = st.logs.get_mut(chat) { let i = fold(l, waiting(&self.me.id, &j)); shown = i.map(|i| l[i].clone()); } } st.out.push_back(j); self.keep(&st); } self.bell.notify_all(); if let Some(m) = shown { let m = self.show(chat, &m); self.tell("word", json!({ "chat": chat, "msg": m })); } Ok(json!({ "id": id }))
    }
    /// The next one that waits. None: there is none; false: it has to be tried again.
    fn push(self: &Arc<Self>, big: bool) -> Option<bool> {
        let mut j = { let st = self.st.lock().unwrap(); if !st.on { return None; } st.out.iter().find(|j| j.bad.is_empty() && j.files.is_empty() != big).cloned()? };
        let r = self.bring(&mut j); let mut st = self.st.lock().unwrap(); match r {
            Ok(()) => { st.out.retain(|x| x.id != j.id); self.keep(&st); Some(true) }
            Err(e) if away(&e) || e == "epoch" => { if let Some(x) = st.out.iter_mut().find(|x| x.id == j.id) { *x = j; } self.keep(&st); Some(false) }
            Err(e) => { eprintln!("astra-link: chat: {e}"); let hidden = matches!(s(&j.body, "t"), "react" | "edit" | "vote" | "move"); if hidden || j.at > 0 { st.out.retain(|x| x.id != j.id); } else if let Some(x) = st.out.iter_mut().find(|x| x.id == j.id) { *x = j.clone(); x.bad = e.clone(); } if let Some(m) = st.logs.get_mut(&j.chat).and_then(|l| l.iter_mut().rfind(|m| m["id"] == j.id.as_str())) { m["state"] = "failed".into(); m["why"] = e.clone().into(); } self.keep(&st); drop(st); self.tell("failed", json!({ "chat": j.chat, "id": j.id, "why": e })); self.tell("list", json!({})); Some(true) }
        }
    }
    fn bring(self: &Arc<Self>, j: &mut Job) -> Result<(), String> {
        // the files first, each with a key of its own
        while let Some(f) = j.files.first().cloned() { let i = j.body["files"].as_array().map_or(0, |a| a.len()); let p = PathBuf::from(s(&f, "path")); let mut o = f.clone(); let k: Key = keys::random(); let n = std::fs::metadata(&p).map_err(|_| "The file is not there any more")?.len(); if n > MOST { return Err("This file is too large. 100 MB is the most.".into()); } let last = Mutex::new(Instant::now()); let r = self.me.give(&j.chat, &k, &p, &|d| { if !self.going.load(SeqCst) || !self.st.lock().unwrap().out.iter().any(|x| x.id == j.id) { return false; } let mut l = last.lock().unwrap(); if l.elapsed() > Duration::from_millis(120) || d == n { *l = Instant::now(); self.tell("up", json!({ "chat": j.chat, "id": j.id, "n": i, "part": if n == 0 { 1.0 } else { d as f64 / n as f64 } })); } true }); let id = match r { Ok(id) => id, Err(e) => { if !self.st.lock().unwrap().out.iter().any(|x| x.id == j.id) { return Ok(()); } return Err(e); } };
            o.as_object_mut().map(|o| o.remove("path")); o["id"] = id.into(); o["key"] = keys::b64(&k).into(); o["size"] = n.into(); if !j.body["files"].is_array() { j.body["files"] = json!([]); } j.body["files"].as_array_mut().unwrap().push(o); j.files.remove(0); let mut st = self.st.lock().unwrap(); if let Some(x) = st.out.iter_mut().find(|x| x.id == j.id) { *x = j.clone(); } self.keep(&st); }
        for turn in 0.. { let (e, k, stale) = { let st = self.st.lock().unwrap(); let r = st.rooms.get(&j.chat).ok_or("This conversation is not here")?; let e = r.view["epoch"].as_u64().unwrap_or(0); (e, r.key(e), r.view["stale"] == true) }; if stale { self.rekey(&j.chat)?; continue; } let Some(k) = k else { self.look(); return Err("epoch".into()) };
            let data = wrap(&self.ids, &k, &j.chat, e, &self.me.id, &j.id, &j.body); if data.len() > 90_000 { return Err("This message is too long".into()); } match self.api("send", json!({ "chat": j.chat, "id": j.id, "epoch": e, "data": data, "at": j.at })) { Ok(v) => { if j.at > 0 { self.look(); } else { self.came(&j.chat, v["entry"].clone()); } return Ok(()); } Err(e) if e == "epoch" && turn < 3 => { self.look(); let _one = self.turn.lock().unwrap(); } Err(e) => return Err(e) } } Ok(())
    }
    /// A new key for everybody who is in it, each box closed for one of them.
    fn boxes(&self, st: &State, chat: &str, epoch: u64, l: &[String]) -> Result<(Key, Value), String> { let k: Key = keys::random(); let mut o = serde_json::Map::new(); for i in l { let p = if *i == self.me.id { self.ids.open.clone() } else { st.people.get(i).map(|p| s(p, "key").to_string()).ok_or("Somebody of these does not have MeChat")? }; let x = self.ids.with(&p, &lid(chat, epoch, &self.me.id, i)).ok_or("A key is missing")?; o.insert(i.clone(), keys::close(&x, "mechat key", &k).into()); } Ok((k, o.into())) }
    fn info(&self, chat: &str, e: u64, k: &Key, i: &Value) -> String { let mut i = i.clone(); if let Some(p) = i["pic"].as_str() { i["pic"] = std::fs::read(p).map_or(Value::Null, |b| STANDARD.encode(b).into()); } json!({ "e": e, "b": keys::close(k, &format!("mechat info {chat} {e}"), i.to_string().as_bytes()) }).to_string() }
    fn rekey(self: &Arc<Self>, chat: &str) -> Result<(), String> { self.change(chat, &[], &[], json!({}), None, true) }
    /// People come, go or lead; the name and the picture change.
    fn change(self: &Arc<Self>, chat: &str, add: &[String], gone: &[String], admin: Value, info: Option<Value>, key: bool) -> Result<(), String> {
        for turn in 0..3 { let v = { let st = self.st.lock().unwrap(); let r = st.rooms.get(chat).ok_or("This conversation is not here")?; let e = r.view["epoch"].as_u64().unwrap_or(0); let mut l: Vec<String> = r.view["people"].as_array().into_iter().flatten().map(|p| s(p, "id").to_string()).filter(|i| !gone.contains(i)).collect(); for a in add { if !l.contains(a) { l.push(a.clone()); } } let new = key || !add.is_empty() || !gone.is_empty(); let mut i = r.info.clone(); if let Some(n) = &info { if !i.is_object() { i = json!({}); } for (k, v) in n.as_object().into_iter().flatten() { i[k] = v.clone(); } } let mut v = json!({ "chat": chat, "epoch": e, "add": add, "away": gone, "admin": admin }); let has = i.is_object(); if new { let (k, b) = self.boxes(&st, chat, e + 1, &l)?; v["keys"] = b; if has { v["info"] = self.info(chat, e + 1, &k, &i).into(); } } else if info.is_some() { let k = r.key(e).ok_or("epoch")?; v["info"] = self.info(chat, e, &k, &i).into(); } v };
            match self.api("people", v) { Ok(h) => { { let mut st = self.st.lock().unwrap(); self.room(&mut st, &h); self.keep(&st); } self.tell("list", json!({})); return Ok(()); } Err(e) if e == "epoch" && turn < 2 => { self.look(); } Err(e) => return Err(e) } } Err("epoch".into())
    }
    /// A file of a word comes here. Where it is then.
    pub fn fetch(&self, chat: &str, id: &str, n: usize) -> Result<Value, String> {
        let f = { let st = self.st.lock().unwrap(); st.logs.get(chat).and_then(|l| l.iter().rfind(|m| m["id"] == id)).map(|m| m["files"][n].clone()).filter(|f| f.is_object()).ok_or("It is not here")? }; let p = self.place(chat, id, n, s(&f, "name")); if p.exists() { return Ok(json!(p)); } let tag = p.display().to_string(); if !self.busy.lock().unwrap().insert(tag.clone()) { return Err("busy".into()); }
        let r = (|| { let k: Key = keys::unb64(s(&f, "key")).and_then(|k| k.try_into().ok()).ok_or("This file cannot be opened")?; std::fs::create_dir_all(p.parent().unwrap()).map_err(err)?; let t = p.with_file_name(".part"); let mut o = std::fs::File::create(&t).map_err(err)?; let size = f["size"].as_u64().unwrap_or(0); let last = Mutex::new(Instant::now()); let r = self.me.bring(s(&f, "id"), &k, &mut o, &|d| { let mut l = last.lock().unwrap(); if l.elapsed() > Duration::from_millis(120) { *l = Instant::now(); self.tell("down", json!({ "chat": chat, "id": id, "n": n, "part": if size == 0 { 1.0 } else { d as f64 / size as f64 } })); } }); if let Err(e) = r { let _ = std::fs::remove_file(&t); return Err(e); } std::fs::rename(&t, &p).map_err(err) })(); self.busy.lock().unwrap().remove(&tag); r?; self.tell("file", json!({ "chat": chat, "id": id, "n": n, "path": p })); Ok(json!(p))
    }

    // ---- what the desktop and the app want
    pub fn act(self: &Arc<Self>, what: &str, w: &Value) -> Result<Value, String> {
        let chat = s(w, "chat").to_string(); let yes = Ok(json!(true));
        match what {
            // who I am here, and how I can be found
            "chat.me" => { let st = self.st.lock().unwrap(); let mut v = st.card.clone(); if !v.is_object() { v = json!({}); } v["on"] = st.on.into(); v["me"] = json!({ "id": self.me.id, "name": self.me.name, "mail": self.me.mail }); v["conf"] = st.conf.clone(); if v["here"].is_boolean() && v["conf"].is_object() { v["conf"]["here"] = v["here"].clone(); } Ok(v) }
            "chat.start" => { let mut c = self.ids.card(&self.me.id); if let Some(f) = w["found"].as_bool() { c["found"] = f.into(); } let v = self.me.call("PUT", "/api/chat/me", Some(&c))?; { let mut st = self.st.lock().unwrap(); st.on = true; st.card = v.clone(); self.keep(&st); } self.look(); Ok(v) }
            "chat.set" => { if w["found"].is_boolean() || w["here"].is_boolean() || w["renew"] == true { let v = self.me.call("PUT", "/api/chat/me", Some(&json!({ "found": w["found"], "here": w["here"], "renew": w["renew"] == true })))?; self.st.lock().unwrap().card = v; } let mut st = self.st.lock().unwrap(); if !st.conf.is_object() { st.conf = json!({}); } for k in ["receipts", "typing", "previews", "effects"] { if w[k].is_boolean() { st.conf[k] = w[k].clone(); } } self.keep(&st); Ok(st.conf.clone()) }
            // {mail} or {code}: one; {mails}: those of one's contacts that are here
            "chat.find" => { let v = self.api("find", w.clone())?; let l: Vec<Value> = v.as_array().cloned().unwrap_or(vec![v.clone()]); { let mut st = self.st.lock().unwrap(); for c in &l { if !proved(c) { return Err("These keys are not right".into()); } self.met(&mut st, c); let m = if s(w, "mail").is_empty() { s(c, "mail").to_string() } else { s(w, "mail").to_lowercase() }; if !m.is_empty() { if let Some(p) = st.people.get_mut(s(c, "id")) { p["mail"] = m.into(); } } } self.keep(&st); } for c in &l { let f = self.dir.join("faces").join(s(c, "face")); if !s(c, "face").is_empty() && !f.exists() { if let Ok(b) = self.me.fetch(&format!("/api/chat/face/{}", s(c, "id"))) { let _ = home::files::keep(&f, &b); } } } let st = self.st.lock().unwrap(); let all = self.faces(&st); let o: Vec<Value> = l.iter().map(|c| all[s(c, "id")].clone()).collect(); Ok(if v.is_array() { o.into() } else { o[0].clone() }) }
            "chat.list" => { let st = self.st.lock().unwrap(); let mut l: Vec<Value> = st.rooms.iter().filter(|(_, r)| !matches!(s(&r.view, "state"), "out" | "no")).map(|(c, _)| self.about(&st, c)).collect(); l.sort_by_key(|c| std::cmp::Reverse(c["last"]["time"].as_u64().max(c["made"].as_u64()))); Ok(json!({ "chats": l, "people": self.faces(&st), "me": self.me.id, "on": st.on, "no": st.rooms.iter().filter(|(_, r)| r.view["state"] == "no").map(|(c, _)| self.about(&st, c)).collect::<Vec<_>>() })) }
            // the last words of one, or those before `before`
            "chat.open" => { let st = self.st.lock().unwrap(); if !st.rooms.contains_key(&chat) { return Err("This conversation is not here".into()); } let l = &st.logs[&chat]; let most = w["most"].as_u64().unwrap_or(80) as usize; let end = w["before"].as_str().and_then(|b| l.iter().position(|m| m["id"] == b)).unwrap_or(l.len()); let from = if let Some(i) = w["to"].as_str().and_then(|b| l.iter().position(|m| m["id"] == b)) { i.saturating_sub(20).min(end.saturating_sub(most)) } else { end.saturating_sub(most) }; Ok(json!({ "list": l[from..end].iter().map(|m| self.show(&chat, m)).collect::<Vec<_>>(), "more": from > 0, "room": self.about(&st, &chat), "later": st.later.iter().filter(|m| m["chat"] == chat.as_str()).collect::<Vec<_>>() })) }
            // {chat, body, files: [paths], at}
            "chat.send" => { let mut b = w["body"].clone(); if !b.is_object() || s(&b, "t").is_empty() { return Err("There is nothing to send".into()); } if s(&b, "text").len() > 20_000 { return Err("This message is too long".into()); } let at = w["at"].as_u64().unwrap_or(0); /* (a phone has looked at a film itself: {path, still, secs}) */ let l: Vec<Value> = w["files"].as_array().into_iter().flatten().map(|f| if f.is_string() { json!({ "path": f }) } else { f.clone() }).collect(); let room = 40_000 / l.len().max(1); let id = keys::hex(&keys::random::<4>()); if let Some(p) = b["link"]["pic"].as_str() { b["link"]["pic"] = upright(Path::new(p)).and_then(|i| tiny(&i, 26_000)).map_or(Value::Null, |b| STANDARD.encode(b).into()); } let mut files = vec![]; for (i, f) in l.iter().enumerate() { files.push(self.ready(Path::new(s(f, "path")), s(&b, "t"), room, &format!("{id}-{i}"), f)?); } if s(&b, "t") == "pic" && files.iter().any(|f| !s(f, "kind").starts_with("image/") && !s(f, "kind").starts_with("video/")) { b["t"] = "file".into(); } let r = self.say_(&chat, b, files.clone(), at)?; // (one's own copy lies where the others have theirs)
                for (i, f) in files.iter().enumerate() { let p = self.place(&chat, s(&r, "id"), i, s(f, "name")); if at == 0 { let from = PathBuf::from(s(f, "path")); let _ = std::fs::create_dir_all(p.parent().unwrap()); if std::fs::hard_link(&from, &p).is_err() { let _ = std::fs::copy(&from, &p); } } } if !files.is_empty() && at == 0 { let st = self.st.lock().unwrap(); if let Some(m) = st.logs.get(&chat).and_then(|l| l.iter().rfind(|m| m["id"] == r["id"])) { let m = self.show(&chat, m); drop(st); self.tell("word", json!({ "chat": chat, "msg": m })); } } Ok(r) }
            "chat.retry" => { { let mut st = self.st.lock().unwrap(); for j in st.out.iter_mut().filter(|j| w["id"] == j.id.as_str()) { j.bad.clear(); } if let Some(m) = st.logs.get_mut(&chat).and_then(|l| l.iter_mut().rfind(|m| m["id"] == w["id"])) { m["state"] = "sending".into(); } self.keep(&st); } self.bell.notify_all(); self.tell("list", json!({})); yes }
            // taken back: one that is on its way, one that waits for its time, or one that was said
            "chat.drop" => { let id = s(w, "id").to_string(); let seq = { let mut st = self.st.lock().unwrap(); if st.later.iter().any(|m| m["id"] == id.as_str()) { drop(st); self.api("drop", json!({ "id": id }))?; self.st.lock().unwrap().later.retain(|m| m["id"] != id.as_str()); self.tell("list", json!({})); return yes; } let m = st.logs.get(&chat).and_then(|l| l.iter().rfind(|m| m["id"] == id.as_str())).cloned().ok_or("It is not here")?; if m["seq"].is_u64() { m["seq"].clone() } else { st.out.retain(|j| j.id != id); if let Some(l) = st.logs.get_mut(&chat) { l.retain(|m| m["id"] != id.as_str()); } self.keep(&st); drop(st); self.tell("lost", json!({ "chat": chat, "id": id })); return yes; } }; self.api("drop", json!({ "chat": chat, "seq": seq })) }
            // what one sees is read, and not told any more (`only`: read, but one does not look at it)
            "chat.seen" => { if w["only"] != true { *self.seen.lock().unwrap() = chat.clone(); } if chat.is_empty() { return yes; } let (n, hide) = { let mut st = self.st.lock().unwrap(); let hide = st.conf["receipts"] == false; let at = st.at.get(&chat).copied().unwrap_or(0); let Some(r) = st.rooms.get_mut(&chat) else { return yes }; if r.view["state"] != "in" || r.view["read"].as_u64() >= Some(at) { return yes; } r.view["read"] = at.into(); let own = r.own["hide"] == true; self.keep(&st); (at, hide || own) }; self.tell("read", json!({ "chat": chat })); self.tell("count", json!({ "n": self.count() })); self.api("mark", json!({ "chat": chat, "read": n, "hide": hide })) }
            // chess with others: {path, with} asks the server, with `with` it tells it something; {set} changes oneself
            "chat.chess" => { let p = s(w, "path"); if p.is_empty() || p.contains("..") || !p.bytes().all(|b| b.is_ascii_alphanumeric() || b"/-_?=&.".contains(&b)) { return Err(format!("unknown: {p}")); } let p = format!("/api/chess/{p}"); let mut v = if w["set"].is_object() { self.me.call("PUT", &p, Some(&w["set"])) } else if w["with"].is_object() { self.me.call("POST", &p, Some(&w["with"])) } else { self.me.call("GET", &p, None) }?; self.pictures(&mut v, &mut 24); Ok(v) }
            // somebody uses this device, or not any more
            "chat.here" => { let on = w["on"] == true; if self.here.swap(on, SeqCst) != on { self.am_here(); } yes }
            "chat.typing" => { let ok = self.st.lock().unwrap().conf["typing"] != false; if ok { if let Some(p) = self.pen.lock().unwrap().as_ref() { p.json(&json!({ "t": "chat.typing", "chat": chat, "on": w["on"] == true })); } } yes }
            "chat.turn" => { self.api("turn", json!({ "chat": chat, "to": w["to"] }))?; let to = s(w, "to"); { let mut st = self.st.lock().unwrap(); if to == "out" { st.logs.remove(&chat); st.at.remove(&chat); st.rooms.remove(&chat); st.out.retain(|j| j.chat != chat); let _ = std::fs::remove_file(self.dir.join("log").join(format!("{chat}.jsonl"))); let _ = std::fs::remove_dir_all(self.dir.join("files").join(&chat)); } else if let Some(r) = st.rooms.get_mut(&chat) { r.view["state"] = to.into(); } self.keep(&st); } self.look(); self.tell("list", json!({})); yes }
            // away from this computer, when one is not in it any more
            // {who, why, text}: to those who run the server, in one's own words
            "chat.report" => { self.api("report", json!({ "who": w["who"], "why": w["why"], "text": w["text"] }))?; yes }
            "chat.forget" => { let mut st = self.st.lock().unwrap(); if st.rooms.get(&chat).is_some_and(|r| r.view["state"] == "gone") { st.rooms.remove(&chat); st.logs.remove(&chat); st.at.remove(&chat); let _ = std::fs::remove_file(self.dir.join("log").join(format!("{chat}.jsonl"))); let _ = std::fs::remove_dir_all(self.dir.join("files").join(&chat)); self.keep(&st); } drop(st); self.tell("list", json!({})); yes }
            // with one person (always the same one), or a group
            "chat.new" => { let with = list(w, "with"); let group = w["group"] == true || with.len() > 1; if with.is_empty() { return Err("With whom?".into()); } if !group { let id = pair(&self.me.id, &with[0]); if self.st.lock().unwrap().rooms.get(&id).is_some_and(|r| matches!(s(&r.view, "state"), "in" | "asked")) { return Ok(json!(id)); } }
                let mut l = with.clone(); l.push(self.me.id.clone()); let id = if group { format!("g{}", keys::hex(&keys::random::<15>())) } else { pair(&self.me.id, &with[0]) }; let e = if group { 1 } else { self.st.lock().unwrap().rooms.get(&id).map_or(1, |r| r.view["epoch"].as_u64().unwrap_or(0) + 1) };
                let (k, b) = self.boxes(&self.st.lock().unwrap(), &id, e, &l)?; let i = if group { self.info(&id, e, &k, &json!({ "title": s(w, "title"), "pic": self.face_of(s(w, "pic")) })) } else { String::new() }; let h = self.api("new", json!({ "id": id, "with": with, "group": group, "keys": b, "info": i }))?; { let mut st = self.st.lock().unwrap(); self.room(&mut st, &h); self.keep(&st); } let _ = self.fill(&id); self.tell("list", json!({})); Ok(json!(id)) }
            "chat.people" => { let mut i = json!({}); if w["title"].is_string() { i["title"] = w["title"].clone(); } if w["pic"].is_string() { i["pic"] = self.face_of(s(w, "pic")); } let has = i.as_object().is_some_and(|o| !o.is_empty()); let t = i["title"].clone(); self.change(&chat, &list(w, "add"), &list(w, "away"), if w["admin"].is_object() { w["admin"].clone() } else { json!({}) }, has.then_some(i), false)?; if t.is_string() { let _ = self.say_(&chat, json!({ "t": "named", "title": t }), vec![], 0); } yes }
            // pinned, muted, a name of one's own, a background: for one's other devices too
            "chat.own" => { let o = { let mut st = self.st.lock().unwrap(); let r = st.rooms.get_mut(&chat).ok_or("This conversation is not here")?; if !r.own.is_object() { r.own = json!({}); } for (k, v) in w["with"].as_object().into_iter().flatten() { r.own[k] = v.clone(); } let o = r.own.clone(); self.keep(&st); o }; self.tell("list", json!({})); self.api("mark", json!({ "chat": chat, "own": self.me.close("chat", &chat, &o) })) }
            "chat.fetch" => self.fetch(&chat, s(w, "id"), w["n"].as_u64().unwrap_or(0) as usize),
            "chat.search" => { let q = fold_case(s(w, "q")); if q.is_empty() { return Ok(json!([])); } let st = self.st.lock().unwrap(); let mut o = vec![]; for (c, l) in &st.logs { if !chat.is_empty() && *c != chat { continue; } if !st.rooms.get(c).is_some_and(|r| matches!(s(&r.view, "state"), "in" | "gone")) { continue; } for m in l.iter().rev() { if !word(m) { continue; } let hit = [&m["text"], &m["title"], &m["q"], &m["link"]["title"], &m["files"][0]["name"]].iter().any(|x| x.as_str().is_some_and(|x| fold_case(x).contains(&q))); if hit { let mut x = self.show(c, m); x["chat"] = c.clone().into(); o.push(x); if o.len() > 400 { break; } } } } o.sort_by_key(|m| std::cmp::Reverse(m["time"].as_u64())); o.truncate(150); Ok(o.into()) }
            // everything that was sent, not said: pictures, files, links
            "chat.things" => { let st = self.st.lock().unwrap(); Ok(st.logs.get(&chat).into_iter().flatten().rev().filter(|m| m["files"].is_array() || m["link"].is_object() || !matches!(s(m, "t"), "text" | "sys" | "gone" | "lost" | "named")).take(600).map(|m| self.show(&chat, m)).collect::<Vec<_>>().into()) }
            // the same number is with the other one, if nobody is between
            "chat.safety" => { let mut st = self.st.lock().unwrap(); let who = s(w, "who").to_string(); let p = st.people.get_mut(&who).ok_or("It is not here")?; if w["sure"].is_boolean() { p["sure"] = w["sure"].clone(); } if w["ok"] == true || w["sure"] == true { p.as_object_mut().map(|o| o.remove("changed")); } let n = safety(&[(&self.me.id, &self.ids.open, s(&self.ids.card(&self.me.id), "sign")), (&who, s(p, "key"), s(p, "sign"))]); let sure = p["sure"] == true; self.keep(&st); Ok(json!({ "digits": n, "sure": sure })) }
            _ => Err(format!("unknown: {what}")),
        }
    }
    fn face_of(&self, p: &str) -> Value { picture(p).map_or(Value::Null, |b| { let p = self.dir.join("faces").join(hash(&b)); let _ = home::files::keep(&p, &b); json!(p) }) }
    /// What was taken back is not kept here either.
    fn erase(&self, chat: &str, seq: u64, id: &str) { let p = self.dir.join("log").join(format!("{chat}.jsonl")); if let Ok(t) = std::fs::read_to_string(&p) { let o: String = t.lines().map(|l| { let Ok(mut e) = serde_json::from_str::<Value>(l) else { return String::new() }; if e["seq"] == seq || !id.is_empty() && e["body"]["of"] == id { e["kind"] = if e["seq"] == seq { "gone" } else { "" }.into(); e["body"] = json!({ "t": if e["seq"] == seq { "gone" } else { "react" } }); format!("{e}\n") } else { format!("{l}\n") } }).collect(); let _ = home::files::keep(&p, o.as_bytes()); } let id: String = id.chars().filter(|c| c.is_ascii_alphanumeric()).take(40).collect(); if id.is_empty() { return; } for d in std::fs::read_dir(self.dir.join("files").join(chat)).into_iter().flatten().flatten() { if d.file_name().to_string_lossy().starts_with(&format!("{id}-")) { let _ = std::fs::remove_dir_all(d.path()); } } for d in std::fs::read_dir(self.dir.join("thumbs")).into_iter().flatten().flatten() { if d.file_name().to_string_lossy().contains(&format!("-{id}-")) { let _ = std::fs::remove_file(d.path()); } } }
    /// What has to be known of a file before it goes: its kind, size, and a small picture of it.
    fn ready(&self, p: &Path, t: &str, room: usize, id: &str, known: &Value) -> Result<Value, String> {
        let m = std::fs::metadata(p).map_err(|_| "The file is not there any more")?; if m.is_dir() { return Err("A folder cannot be sent. Compress it first.".into()); } let mut name = p.file_name().map_or("file".into(), |n| n.to_string_lossy().to_string()); let mut kind = crate::drop::kind(p); let mut o = json!({ "path": p }); let own = self.dir.join("files").join("out"); let _ = std::fs::create_dir_all(&own);
        if t == "voice" && kind != "audio/mp4" { let to = own.join(format!("{id}.m4a")); if std::process::Command::new("ffmpeg").args(["-v", "quiet", "-y", "-i"]).arg(p).args(["-ac", "1", "-c:a", "aac", "-b:a", "56k"]).arg(&to).status().is_ok_and(|s| s.success()) { o["path"] = json!(to); kind = "audio/mp4".into(); name = "voice.m4a".into(); } }
        if kind.starts_with("image/") && kind != "image/svg+xml" { if let Some(i) = upright(p) {
            // (a photo goes without where and when it was taken, and not larger than one can see)
            let mut i = i; if t == "sticker" { let to = own.join(format!("{id}.png")); if cut(&mut i).save_with_format(&to, image::ImageFormat::Png).is_ok() { o["path"] = json!(to); kind = "image/png".into(); name = "sticker.png".into(); } } else if t != "file" && (matches!(kind.as_str(), "image/jpeg") || matches!(kind.as_str(), "image/png" | "image/bmp") && m.len() > 3 << 20) { if i.width().max(i.height()) > 3000 { i = i.resize(3000, 3000, image::imageops::FilterType::Triangle); } let to = own.join(format!("{id}.jpg")); if let Ok(f) = std::fs::File::create(&to) { if image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(f), 87).encode_image(&i.to_rgb8()).is_ok() { o["path"] = json!(to); kind = "image/jpeg".into(); name = format!("{}.jpg", p.file_stem().map_or("photo".into(), |n| n.to_string_lossy().to_string())); } } }
            o["w"] = i.width().into(); o["h"] = i.height().into(); if let Some(b) = tiny(&i, room) { o["thumb"] = STANDARD.encode(b).into(); } } }
        if known["secs"].is_number() { o["secs"] = known["secs"].clone(); } if let Some(i) = known["still"].as_str().and_then(|p| upright(Path::new(p))) { o["w"] = i.width().into(); o["h"] = i.height().into(); if let Some(b) = tiny(&i, room) { o["thumb"] = STANDARD.encode(b).into(); } }
        else if kind.starts_with("video/") { let to = own.join(format!("{id}-still.jpg")); let _ = std::process::Command::new("ffmpeg").args(["-v", "quiet", "-y", "-ss", "0.5", "-i"]).arg(p).args(["-frames:v", "1"]).arg(&to).status(); if !to.exists() { let _ = std::process::Command::new("ffmpeg").args(["-v", "quiet", "-y", "-i"]).arg(p).args(["-frames:v", "1"]).arg(&to).status(); } if let Some(i) = upright(&to) { o["w"] = i.width().into(); o["h"] = i.height().into(); if let Some(b) = tiny(&i, room) { o["thumb"] = STANDARD.encode(b).into(); } } let _ = std::fs::remove_file(&to); }
        if o["secs"].is_null() && (kind.starts_with("video/") || kind.starts_with("audio/")) { if let Ok(x) = std::process::Command::new("ffprobe").args(["-v", "quiet", "-show_entries", "format=duration", "-of", "csv=p=0"]).arg(p).output() { if let Ok(n) = String::from_utf8_lossy(&x.stdout).trim().parse::<f64>() { o["secs"] = json!((n * 10.0).round() / 10.0); } } }
        let n = std::fs::metadata(s(&o, "path")).map_err(err)?.len(); if n > MOST { return Err("This file is too large. 100 MB is the most.".into()); } o["size"] = n.into(); o["name"] = name.into(); o["kind"] = kind.into(); Ok(o)
    }
}
impl Room {
    fn key(&self, e: u64) -> Option<Key> { keys::unb64(self.keys.get(&e)?)?.try_into().ok() }
    /// How somebody is called here.
    fn name(&self, st: &State, who: &str) -> String { if self.view["group"] != true { if let Some(n) = self.own["name"].as_str().filter(|n| !n.is_empty()) { return n.into(); } } st.people.get(who).map_or(String::new(), |p| s(p, "name").into()) }
}
/// One's own word, before the server has it.
fn waiting(me: &str, j: &Job) -> Value { let mut b = j.body.clone(); if !j.files.is_empty() { let mut l = b["files"].as_array().cloned().unwrap_or_default(); for f in &j.files { let mut f = f.clone(); if let Some(o) = f.as_object_mut() { o.remove("thumb"); } l.push(f); } b["files"] = l.into(); } if let Some(o) = b["link"].as_object_mut() { o.remove("pic"); } json!({ "id": j.id, "who": me, "time": now(), "kind": "", "body": b, "state": if j.bad.is_empty() { "sending" } else { "failed" } }) }
/// The name of the conversation of two people (the server works it out in the same way).
pub fn pair(a: &str, b: &str) -> String { use sha2::Digest; let (a, b) = if a < b { (a, b) } else { (b, a) }; format!("p{}", &keys::hex(&sha2::Sha256::digest(format!("chat {a} {b}").as_bytes()))[..30]) }
/// Sixty digits that two people can compare.
pub fn safety(l: &[(&str, &str, &str)]) -> String { use sha2::Digest; let mut v: Vec<String> = l.iter().map(|x| { let mut h = sha2::Sha512::digest(format!("mechat safety {} {} {}", x.0, x.1, x.2).as_bytes()); for _ in 0..5200 { let mut n = sha2::Sha512::new(); n.update(h); n.update(x.1.as_bytes()); h = n.finalize(); } h.chunks(5).take(6).map(|c| format!("{:05}", c.iter().fold(0u64, |n, b| n << 8 | *b as u64) % 100_000)).collect::<Vec<_>>().join(" ") }).collect(); v.sort(); v.join(" ") }
fn fold_case(t: &str) -> String { t.to_lowercase().chars().map(|c| match c { 'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' => 'a', 'è' | 'é' | 'ê' | 'ë' => 'e', 'ì' | 'í' | 'î' | 'ï' => 'i', 'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o', 'ù' | 'ú' | 'û' | 'ü' => 'u', 'ç' => 'c', 'ñ' => 'n', c => c }).collect() }
fn upright(p: &Path) -> Option<image::DynamicImage> { use image::ImageDecoder; let mut d = image::ImageReader::open(p).ok()?.with_guessed_format().ok()?.into_decoder().ok()?; let o = d.orientation().ok(); let mut i = image::DynamicImage::from_decoder(d).ok()?; if let Some(o) = o { i.apply_orientation(o); } Some(i) }
/// As good as there is room for.
fn tiny(i: &image::DynamicImage, room: usize) -> Option<Vec<u8>> { for (z, q) in [(420, 62), (320, 58), (240, 52), (160, 50), (96, 48), (48, 40)] { let k = i.thumbnail(z, z).to_rgb8(); let mut b = vec![]; image::codecs::jpeg::JpegEncoder::new_with_quality(&mut b, q).encode_image(&k).ok()?; if b.len() * 4 / 3 <= room.min(26_000) { return Some(b); } } None }
/// A picture as a sticker: small, and one that has no shape of its own gets round corners and a white edge.
fn cut(i: &mut image::DynamicImage) -> image::RgbaImage {
    if i.width().max(i.height()) > 380 { *i = i.resize(380, 380, image::imageops::FilterType::Triangle); } let mut b = i.to_rgba8(); if b.pixels().any(|p| p[3] < 250) { return b; } let (w, h) = (b.width() as f32, b.height() as f32); let r = w.min(h) * 0.17;
    for (x, y, p) in b.enumerate_pixels_mut() { let (x, y) = (x as f32 + 0.5, y as f32 + 0.5); let (dx, dy) = ((x - w / 2.0).abs() - (w / 2.0 - r), (y - h / 2.0).abs() - (h / 2.0 - r)); let d = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r; let e = (d + 9.0).clamp(0.0, 1.0); for c in 0..3 { p[c] = (p[c] as f32 * (1.0 - e) + 255.0 * e) as u8; } p[3] = ((0.5 - d).clamp(0.0, 1.0) * 255.0) as u8; } b
}
/// The picture of a group: square and small.
fn picture(p: &str) -> Option<Vec<u8>> { if p.is_empty() { return None; } let i = upright(Path::new(p))?.resize_to_fill(256, 256, image::imageops::FilterType::Triangle).to_rgb8(); let mut b = vec![]; image::codecs::jpeg::JpegEncoder::new_with_quality(&mut b, 84).encode_image(&i).ok()?; Some(b) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn only_for_them() {
        let (a, b, c) = (Ids::of(&[1; 32]), Ids::of(&[2; 32]), Ids::of(&[3; 32])); assert_eq!(Ids::of(&[1; 32]).open, a.open); let mut k = a.card("anna"); k["id"] = "anna".into(); assert!(proved(&k)); k["id"] = "eva".into(); assert!(!proved(&k));
        let l = lid("c1", 1, "anna", "bea"); let x = keys::close(&a.with(&b.open, &l).unwrap(), "mechat key", &[9; 32]); assert_eq!(keys::open(&b.with(&a.open, &l).unwrap(), "mechat key", &x).unwrap(), [9; 32]); assert!(keys::open(&c.with(&a.open, &l).unwrap(), "mechat key", &x).is_none()); assert!(keys::open(&b.with(&a.open, &lid("c2", 1, "anna", "bea")).unwrap(), "mechat key", &x).is_none());
        let sign = s(&a.card("anna"), "sign").to_string(); let w = wrap(&a, &[9; 32], "c1", 1, "anna", "w1", &json!({ "t": "text", "text": "ciao" })); let o = |sign: &str, who: &str, id: &str| unwrap(&[9; 32], sign, "c1", 1, who, id, &w); assert_eq!(o(&sign, "anna", "w1").unwrap()["text"], "ciao"); assert!(o(&sign, "bea", "w1").is_none() && o(&sign, "anna", "w2").is_none() && o(s(&b.card("bea"), "sign"), "anna", "w1").is_none());
        let n = safety(&[("anna", &a.open, &sign), ("bea", &b.open, "x")]); assert_eq!(n.len(), 71); assert_eq!(n, safety(&[("bea", &b.open, "x"), ("anna", &a.open, &sign)])); assert_ne!(n, safety(&[("anna", &c.open, &sign), ("bea", &b.open, "x")]));
    }
    #[test] fn words_and_what_belongs_to_them() {
        let mut l = vec![]; let mut n = 0; let mut say = |l: &mut Vec<Value>, who: &str, id: &str, time: u64, b: Value| { n += 1; fold(l, json!({ "seq": n, "id": id, "who": who, "time": time, "kind": "", "body": b })) }; say(&mut l, "a", "1", 10, json!({ "t": "text", "text": "Ciao", "reacts": { "b": "x" } })); assert!(l[0]["reacts"].is_null(), "nobody can say what others think");
        assert_eq!(say(&mut l, "b", "2", 11, json!({ "t": "react", "of": "1", "emoji": "❤️" })), Some(0)); assert_eq!(l[0]["reacts"]["b"], "❤️"); say(&mut l, "b", "3", 12, json!({ "t": "react", "of": "1", "emoji": "" })); assert_eq!(l[0]["reacts"], json!({})); assert!(say(&mut l, "b", "4", 12, json!({ "t": "edit", "of": "1", "text": "Falso" })).is_none()); say(&mut l, "a", "5", 13, json!({ "t": "edit", "of": "1", "text": "Ciao!" })); assert_eq!((l[0]["text"].as_str(), l[0]["was"][0].as_str()), (Some("Ciao!"), Some("Ciao"))); assert!(say(&mut l, "a", "6", 9999, json!({ "t": "edit", "of": "1", "text": "tardi" })).is_none());
        // on its way, and then there: it does not change its place among those that are there
        fold(&mut l, json!({ "id": "7", "who": "a", "time": 20, "kind": "", "state": "sending", "body": { "t": "text", "text": "due" } })); say(&mut l, "b", "8", 21, json!({ "t": "text", "text": "tre" })); assert_eq!((l[1]["id"].as_str(), l[2]["state"].as_str()), (Some("8"), Some("sending"))); say(&mut l, "a", "7", 22, json!({ "t": "text", "text": "due" })); assert_eq!((l.len(), l[2]["seq"].is_u64(), l[2]["state"].is_null()), (3, true, true)); assert!(say(&mut l, "a", "7", 23, json!({ "t": "text", "text": "again" })).is_none());
        say(&mut l, "a", "g", 30, json!({ "t": "game", "kind": "row" })); assert!(say(&mut l, "b", "m0", 31, json!({ "t": "move", "of": "g", "n": 0, "m": 4 })).is_some()); assert!(say(&mut l, "b", "m1", 31, json!({ "t": "move", "of": "g", "n": 1, "m": 5 })).is_none(), "not twice"); assert!(say(&mut l, "a", "m2", 32, json!({ "t": "move", "of": "g", "n": 1, "m": 5 })).is_some()); assert!(say(&mut l, "c", "m3", 33, json!({ "t": "move", "of": "g", "n": 2, "m": 6 })).is_none(), "only the two who play");
        let of = l[0]["seq"].clone(); fold(&mut l, json!({ "seq": 99, "id": "", "who": "a", "time": 40, "kind": "drop", "of": of })); assert_eq!((l[0]["t"].as_str(), l[0].get("text")), (Some("gone"), None));
    }
}

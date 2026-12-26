//! Keeps what is on this computer and what the account has the same.
//!
//! Each kind of thing is a table of named items. What was the same last time
//! is written down (`state.json`), so it is known who has changed what: what
//! changed here goes up, what changed elsewhere comes down. If both changed
//! the same one the later wins, except for notes, where both are kept. If a
//! lot is suddenly missing here nothing is deleted elsewhere until the person
//! says so.
use crate::{keys, photos, site::Me};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

pub type Items = BTreeMap<String, Value>;
pub const KINDS: &[&str] = &["contacts", "calendar", "reminders", "notes", "settings", "photos"];
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Kind { pub off: bool, pub since: u64, /// name → (the server's number of it, what it was)
    pub items: BTreeMap<String, (u64, String)>, pub last: u64, /// so many are missing: ask first
    pub ask: usize, pub sure: bool, pub error: String }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct State { pub who: String, pub kinds: HashMap<String, Kind>, /// the last announcement that was shown here
    pub news: u64 }
pub struct Places { pub home: PathBuf }
/// What the person's settings have in common on all computers; the rest
/// belongs to this one (its screen, its sound, its apps).
pub const SHARED: &[&str] = &["shade", "accent", "wallpaper", "solid", "calm", "speed", "dock", "dock_size", "dock_zoom", "dock_hide", "widgets", "bar_percent", "lang", "region", "h24", "city", "place", "night_warm", "sound_ui", "natural", "tap_click", "miria_voice", "miria_web", "search", "corners", "openers"];

impl Places {
    pub fn here() -> Places { Places { home: std::env::var_os("HOME").map_or("/tmp".into(), PathBuf::from) } }
    pub fn data(&self) -> PathBuf { self.home.join(".local/share/astra") }
    pub fn conf(&self) -> PathBuf { std::env::var_os("ASTRA_CONFIG").map(PathBuf::from).unwrap_or_else(|| self.home.join(".config/astra")) }
    /// The person's folder of this kind, wherever it was put.
    pub fn folder(&self, n: &str) -> PathBuf { let key = format!("XDG_{}_DIR=", n.to_uppercase()); std::fs::read_to_string(self.home.join(".config/user-dirs.dirs")).ok().and_then(|t| t.lines().find_map(|l| l.trim().strip_prefix(&key).map(|v| PathBuf::from(v.trim_matches('"').replace("$HOME", &self.home.display().to_string()))))).filter(|p| *p != self.home).unwrap_or_else(|| self.home.join(n)) }
    fn file(&self, k: &str) -> PathBuf { match k { "contacts" | "calendar" => self.data().join(format!("{k}.json")), "reminders" => self.data().join("apps/reminders/store.json"), "notes" => self.data().join("apps/notes/notes"), "settings" => self.conf().join("settings.json"), _ => self.folder("Pictures") } }
    /// When it was changed last, to know whether to look at all.
    pub fn stamp(&self, k: &str) -> u64 { let t = |p: &Path| std::fs::metadata(p).ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_millis() as u64); let p = self.file(k); match k { "notes" => std::fs::read_dir(&p).into_iter().flatten().flatten().map(|e| t(&e.path())).fold(t(&p), |a, b| a.wrapping_mul(31).wrapping_add(b)), "photos" => photos::stamp(&p), _ => t(&p) } }
    pub fn read(&self, k: &str) -> Option<Items> {
        let j = || -> Option<Value> { match std::fs::read(self.file(k)) { Ok(b) => serde_json::from_slice(&b).ok(), Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(Value::Null), Err(_) => None } }; let by_id = |v: &Value, pre: &str, o: &mut Items| for i in v.as_array().into_iter().flatten() { if let Some(n) = i["id"].as_str().and_then(|n| name(&format!("{pre}{n}"))) { o.insert(n, i.clone()); } }; let mut o = Items::new();
        match k { "contacts" | "calendar" => by_id(&j()?, "", &mut o), "reminders" => { let v = j()?; by_id(&v["items"], "", &mut o); by_id(&v["lists"], "list-", &mut o); }
            "notes" => for e in std::fs::read_dir(self.file(k)).into_iter().flatten().flatten() { if e.path().extension().is_some_and(|x| x == "json") { let v: Value = serde_json::from_slice(&std::fs::read(e.path()).ok()?).ok()?; if let Some(n) = v["id"].as_str().and_then(name) { o.insert(n, v); } } }
            "settings" => { let v = j()?; for s in SHARED { if let Some(x) = v.get(*s) { if *s == "wallpaper" && x.as_str().is_some_and(|x| x.starts_with('/')) { continue; } o.insert(s.to_string(), json!({ "k": s, "v": x })); } } } _ => return None } Some(o)
    }
    /// Some(value): it is so now. None: it is gone.
    pub fn write(&self, k: &str, ch: &[(String, Option<Value>)], tell: &dyn Fn(Value)) -> std::io::Result<()> {
        let p = self.file(k); let into = |l: &mut Vec<Value>, id: &str, v: &Option<Value>| { let at = l.iter().position(|x| x["id"].as_str().and_then(name).as_deref() == Some(id)); match (at, v) { (Some(i), Some(v)) => l[i] = v.clone(), (Some(i), None) => { l.remove(i); } (None, Some(v)) => l.push(v.clone()), _ => {} } }; let old = || std::fs::read(&p).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok());
        match k { "contacts" | "calendar" => { let mut l = old().and_then(|v| v.as_array().cloned()).unwrap_or_default(); for (i, v) in ch { into(&mut l, i, v); } put(&p, &Value::Array(l)) }
            "reminders" => { let mut o = old().filter(|v| v.is_object()).unwrap_or(json!({})); for (f, pre) in [("items", ""), ("lists", "list-")] { let mut l = o[f].as_array().cloned().unwrap_or_default(); for (i, v) in ch { match i.strip_prefix("list-") { Some(i) if !pre.is_empty() => into(&mut l, i, v), None if pre.is_empty() => into(&mut l, i, v), _ => {} } } o[f] = l.into(); } put(&p, &o) }
            "notes" => { for (i, v) in ch { let f = p.join(format!("{i}.json")); match v { Some(v) => put(&f, v)?, None => { let _ = std::fs::remove_file(f); } } } Ok(()) }
            "settings" => { for (i, v) in ch { if let (true, Some(v)) = (SHARED.contains(&i.as_str()), v) { tell(json!({ "ev": "set", "k": i, "v": v["v"] })); } } Ok(()) } _ => Ok(()) }
    }
}
/// Names of items may only have letters, numbers and lines.
fn name(s: &str) -> Option<String> { (!s.is_empty() && s.len() <= 80 && !s.starts_with('.') && !s.contains("..") && s.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))).then(|| s.to_string()) }
/// Beside it first, so that a power cut leaves the old or the new one.
pub fn put(p: &Path, v: &Value) -> std::io::Result<()> { home::files::keep(p, &serde_json::to_vec_pretty(v)?) }
/// The same thing has the same sum, whatever the order of its fields.
pub fn sum(v: &Value) -> String { fn w(v: &Value, o: &mut String) { match v { Value::Object(m) => { let mut k: Vec<_> = m.iter().collect(); k.sort_by_key(|x| x.0); o.push('{'); for (a, b) in k { o.push_str(a); o.push(':'); w(b, o); o.push(','); } o.push('}'); } Value::Array(l) => { o.push('['); for x in l { w(x, o); o.push(','); } o.push(']'); } Value::Number(n) => match n.as_f64() { Some(f) => o.push_str(&f.to_string()), None => o.push_str(&n.to_string()) }, _ => o.push_str(&v.to_string()) } } let mut o = String::new(); w(v, &mut o); use sha2::Digest; keys::hex(&sha2::Sha256::digest(o.as_bytes())[..12]) }
fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs()) }

pub struct Engine { pub me: Me, pub places: Places, pub state: State }
impl Engine {
    pub fn open(me: Me, places: Places) -> Engine { let mut state: State = std::fs::read(places.data().join("id/state.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default(); if state.who != me.id { state = State { who: me.id.clone(), ..Default::default() }; } Engine { me, places, state } }
    pub fn keep(&self) { let _ = put(&self.places.data().join("id/state.json"), &json!(self.state)); }
    /// One kind, both ways. How many came down and went up.
    pub fn sync(&mut self, k: &str, tell: &dyn Fn(Value)) -> Result<(usize, usize), String> {
        let mut st = self.state.kinds.get(k).cloned().unwrap_or_default(); let r = if k == "photos" { photos::sync(&self.me, &self.places, &mut st, tell) } else { self.both(k, &mut st, tell) }; match &r { Ok(_) => { st.error.clear(); st.last = now(); } Err(e) => st.error = e.clone() } self.state.kinds.insert(k.into(), st); self.keep(); r
    }
    fn both(&self, k: &str, st: &mut Kind, tell: &dyn Fn(Value)) -> Result<(usize, usize), String> {
        // a computer that is new to the account takes its settings from there, and does not put its own in their place
        if k == "settings" && st.since == 0 && st.items.is_empty() { let here = self.places.read(k).ok_or("It could not be read here")?; let (d, _, _) = exchange(&self.me, k, st, vec![], &here, &sum, &|c| self.places.write(k, c, tell).map_err(|e| e.to_string()))?; if d > 0 { return Ok((d, 0)); } }
        let (mut down, mut up) = (0, 0); for _ in 0..4 {
            let here = self.places.read(k).ok_or("It could not be read here")?; let mut out = vec![]; for (i, v) in &here { let s = sum(v); let o = st.items.get(i); if o.is_none_or(|o| o.1 != s) { out.push((i.clone(), o.map_or(0, |o| o.0), Some(v.clone()), s)); } }
            for (i, r) in gone(st, |i| here.contains_key(i)) { if k != "settings" { out.push((i, r, None, String::new())); } }
            let more = out.len() > 500; out.truncate(500); let (d, u, again) = exchange(&self.me, k, st, out, &here, &sum, &|c| self.places.write(k, c, tell).map_err(|e| e.to_string()))?; down += d; up += u; if d > 0 { tell(json!({ "ev": "news", "with": k })); } if !again && !more { break; }
        } Ok((down, up))
    }
}
/// What was here last time and is not any more. A lot at once is not believed.
pub fn gone(st: &mut Kind, there: impl Fn(&str) -> bool) -> Vec<(String, u64)> { let l: Vec<_> = st.items.iter().filter(|(i, _)| !there(i)).map(|(i, o)| (i.clone(), o.0)).collect(); if l.len() > 10 && l.len() * 2 > st.items.len() && !st.sure { st.ask = l.len(); return vec![]; } st.ask = 0; st.sure = false; l }
type Out = Vec<(String, u64, Option<Value>, String)>;
/// Sends these and takes in what is new. (came down, went up, once more)
pub fn exchange(me: &Me, k: &str, st: &mut Kind, out: Out, here: &Items, mark: &dyn Fn(&Value) -> String, take: &dyn Fn(&[(String, Option<Value>)]) -> Result<(), String>) -> Result<(usize, usize, bool), String> {
    let puts: Vec<Value> = out.iter().map(|(i, r, v, _)| match v { Some(v) => json!({ "id": i, "rev": r, "data": me.close(k, i, v) }), None => json!({ "id": i, "rev": r, "gone": true }) }).collect(); let a = me.call("POST", "/api/sync", Some(&json!({ "kind": k, "since": st.since, "put": puts })))?;
    let mut again = false; let mut ch: Vec<(String, Option<Value>)> = vec![]; let clash: HashMap<&str, &Value> = a["clash"].as_array().into_iter().flatten().filter_map(|c| Some((c["id"].as_str()?, c))).collect(); let mine: HashMap<&str, &(String, u64, Option<Value>, String)> = out.iter().map(|o| (o.0.as_str(), o)).collect();
    for i in a["items"].as_array().into_iter().flatten().chain(clash.values().copied()) {
        let (Some(id), Some(rev)) = (i["id"].as_str().and_then(name), i["rev"].as_u64()) else { continue }; let dead = i["gone"] == true; if st.items.get(&id).is_some_and(|o| o.0 >= rev) { continue; }
        // (what comes back is what was just sent)
        if let Some(m) = mine.get(id.as_str()).filter(|_| !clash.contains_key(id.as_str())) { match &m.2 { Some(_) => { st.items.insert(id, (rev, m.3.clone())); } None => { st.items.remove(&id); } } continue; }
        let v = if dead { None } else { let Some(v) = me.open(k, &id, i["data"].as_str().unwrap_or("")) else { eprintln!("link: {k}/{id} cannot be opened"); continue }; Some(v) };
        // both have changed it
        if let Some(m) = mine.get(id.as_str()) { let theirs = v.as_ref().map(mark).unwrap_or_default(); if theirs == m.3 { st.items.insert(id, (rev, theirs)); continue; } let t = |v: &Option<Value>| v.as_ref().and_then(|v| v["time"].as_f64()).unwrap_or(0.0); let later = m.2.is_some() && (v.is_none() || t(&m.2) >= t(&v)); if later { st.items.insert(id.clone(), (rev, "changed".into())); again = true; if k != "notes" || v.is_none() { continue; } }
            if let (true, Some(old)) = (k == "notes", if later { v.clone() } else { m.2.clone() }) { let mut o = old; let n = keys::hex(&keys::random::<10>()); o["id"] = n.clone().into(); ch.push((n, Some(o))); again = true; } if later { continue; } }
        match &v { Some(v) => { let s = mark(v); if here.get(&id).is_none_or(|h| mark(h) != s) { ch.push((id.clone(), Some(v.clone()))); } st.items.insert(id, (rev, s)); } None => { if here.contains_key(&id) { ch.push((id.clone(), None)); } st.items.remove(&id); } }
    }
    if !ch.is_empty() { take(&ch)?; } st.since = a["at"].as_u64().unwrap_or(st.since); Ok((ch.len(), puts.len() - clash.len(), again))
}

//! Mail for Lyra: accounts that stay connected, and the words that are kept
//! apart from everything else.
use crate::kit::{js, Says};
use crate::vm::{Stop, Vm, A, V};
use post::{html::{self, Bit, Block}, imap::Imap, mime, smtp, Lock};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

type Res = Result<V, Stop>;
#[derive(Clone, Default)]
struct Side { host: String, port: u16, lock: u8, user: String, word: String }
struct Desk { reads: Side, sends: Side, line: Option<Imap>, used: std::time::Instant }
fn desks() -> &'static Mutex<HashMap<String, Arc<Mutex<Desk>>>> { static D: OnceLock<Mutex<HashMap<String, Arc<Mutex<Desk>>>>> = OnceLock::new(); D.get_or_init(Default::default) }
fn lock(s: u8) -> Lock { match s { 1 => Lock::Start, 2 => Lock::None, _ => Lock::Tls } }
fn side(v: &Value) -> Side { let s = |k: &str| v[k].as_str().unwrap_or("").trim().to_string(); Side { host: s("host"), port: v["port"].as_f64().or(v["port"].as_str().and_then(|p| p.parse().ok())).unwrap_or(0.0) as u16, lock: match v["lock"].as_str() { Some("start") => 1, Some("none") => 2, _ => 0 }, user: s("user"), word: v["word"].as_str().unwrap_or("").into() } }
fn may(vm: &Vm) -> Result<(), Stop> { if vm.host.may("network") { Ok(()) } else { Err("this app may not use the network (allow: \"network\")".into()) } }
/// With the line of this account; if it fell, it is made again once.
fn with<T>(id: &str, box_: Option<&str>, f: impl Fn(&mut Imap) -> post::Out<T>) -> post::Out<T> {
    let d = desks().lock().unwrap().get(id).cloned().ok_or("This account is not open")?; let mut d = d.lock().unwrap_or_else(|e| e.into_inner());
    for turn in 0..2 {
        let fresh = d.line.is_none(); if fresh { let s = d.reads.clone(); d.line = Some(Imap::open(&s.host, s.port, lock(s.lock), &s.user, &s.word)?); } let old = d.used.elapsed().as_secs() > 1500; d.used = std::time::Instant::now(); if old && !fresh { d.line = None; continue; }
        let l = d.line.as_mut().unwrap(); let r = (|| { if let Some(b) = box_ { if l.at != b { l.enter(b)?; } } f(l) })();
        match r { Err(e) if e.contains("connection was closed") || e.contains("does not answer") || e.contains("cannot prove") => { d.line = None; if turn == 1 || fresh { return Err(e); } } r => return r }
    } Err("The server is not responding".into())
}
fn who(v: &[mime::Who]) -> Value { v.iter().map(|w| json!({ "name": w.name, "mail": w.mail })).collect::<Vec<_>>().into() }
fn row(r: &post::imap::Row) -> Value { json!({ "uid": r.uid, "seen": r.seen, "star": r.star, "answered": r.answered, "size": r.size, "time": r.time, "from": who(&r.from), "to": who(&r.to), "cc": who(&r.cc), "subject": r.subject, "gist": r.gist, "files": r.files, "id": r.id, "refs": r.refs }) }
fn bits(v: &[Bit]) -> Value { v.iter().map(|b| json!({ "text": b.text, "bold": b.bold, "italic": b.italic, "link": b.link })).collect::<Vec<_>>().into() }
fn block(b: &Block) -> Value { match b { Block::Text(v) => json!({ "kind": "text", "bits": bits(v) }), Block::Head(v) => json!({ "kind": "head", "bits": bits(v) }), Block::Item(v) => json!({ "kind": "item", "bits": bits(v) }), Block::Quote(v) => json!({ "kind": "quote", "bits": bits(v) }), Block::Line => json!({ "kind": "line" }), Block::Image { src, about, w, h } => json!({ "kind": "image", "src": src, "about": about, "w": w, "h": h }) } }
fn people(v: &V) -> Vec<mime::Who> { match v { V::List(l) => l.borrow().iter().flat_map(people).collect(), V::Map(_) => { let j = v.json(); let s = |k: &str| j[k].as_str().unwrap_or("").to_string(); vec![mime::Who { name: s("name"), mail: s("mail") }] } v => mime::people(&v.text()) } }
/// A message that was opened, with its files put where the app can take them.
fn opened(raw: &[u8], dir: &std::path::Path) -> Value {
    let l = mime::read(raw); let mut files = vec![]; let mut inside: HashMap<String, String> = HashMap::new(); for (i, f) in l.files.iter().enumerate() { let d = dir.join(i.to_string()); let p = d.join(if f.name.is_empty() { "file" } else { &f.name }); let _ = std::fs::create_dir_all(&d); if std::fs::metadata(&p).map(|m| m.len()).ok() != Some(f.data.len() as u64) { let _ = std::fs::write(&p, &f.data); } let s = p.says(); let shown = !f.id.is_empty() && l.html.contains(&format!("cid:{}", f.id)); if shown { inside.insert(f.id.clone(), s.clone()); } files.push(json!({ "name": f.name, "kind": f.kind, "size": f.data.len(), "path": s, "inside": shown })); }
    let mut b: Vec<Value> = if l.html.trim().is_empty() { html::from_text(&l.text).iter().map(block).collect() } else { html::blocks(&l.html).iter().map(block).collect() }; for x in &mut b { if let Some(c) = x["src"].as_str().and_then(|s| s.strip_prefix("cid:")) { let p = inside.get(c).cloned().unwrap_or_default(); x["src"] = p.into(); } } b.retain(|x| x["kind"] != "image" || x["src"].as_str().is_some_and(|s| s.starts_with('/') || s.starts_with("https://") || s.starts_with("http://")));
    let words = html::text(&html::blocks(&l.html)); let words = if l.text.trim().len() < words.len() / 3 { words } else { l.text.clone() }; let h = &l.heads; json!({ "blocks": b, "text": words, "files": files, "from": who(&mime::people(h.get("from"))), "to": who(&mime::people(h.get("to"))), "cc": who(&mime::people(h.get("cc"))), "reply": who(&mime::people(h.get("reply-to"))), "subject": h.text("subject"), "time": mime::date(h.get("date")), "id": h.get("message-id"), "refs": h.get("references"), "list": h.get("list-unsubscribe") })
}
fn cache(vm: &Vm, id: &str) -> Result<PathBuf, Stop> { if id.is_empty() || !id.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c)) { return Err("what account?".into()); } Ok(crate::kit::cache(vm).join("post").join(id)) }
fn secret(vm: &Vm) -> PathBuf { let id = vm.host.id.replace(['/', '.'], "_"); PathBuf::from(crate::kit::home()).join(".local/share/astra/secrets").join(format!("{id}.json")) }
fn hidden(p: &std::path::Path) -> Value { std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| json!({})) }

pub const FUNS: &[(&str, fn(&mut Vm, &mut A) -> Res)] = &[
    // words that nobody else reads: a file of its own, for this person alone
    ("secret.get", |vm, a| { let k = a.s("", 0); Ok(hidden(&secret(vm))[&k].as_str().map(|s| s.to_string()).into()) }),
    ("secret.set", |vm, a| { let (k, v) = (a.s("", 0), a.s("", 1)); let p = secret(vm); let mut j = hidden(&p); if v.is_empty() { j.as_object_mut().map(|o| o.remove(&k)); } else { j[&k] = v.into(); } let d = p.parent().unwrap(); std::fs::create_dir_all(d).and_then(|_| crate::kit::mine(d)).and_then(|_| { let t = p.with_extension("new"); let _ = std::fs::remove_file(&t); let mut f = std::fs::OpenOptions::new(); f.write(true).create_new(true); #[cfg(unix)] std::os::unix::fs::OpenOptionsExt::mode(&mut f, 0o600); let mut f = f.open(&t)?; std::io::Write::write_all(&mut f, j.to_string().as_bytes())?; f.sync_all()?; home::files::swap(&t, &p) }).map_err(|_| Stop::from("The word could not be kept"))?; Ok(V::None) }),
    // post.open(id, reads: [host, port, lock, user, word], sends: […]) → the folders
    ("post.open", |vm, a| { may(vm)?; let id = a.s("", 0); let (r, s) = (a.take("reads", 1).map(|v| v.json()).unwrap_or_default(), a.take("sends", 2).map(|v| v.json()).unwrap_or_default()); js(move || { let (r, s) = (side(&r), side(&s)); let l = Imap::open(&r.host, r.port, lock(r.lock), &r.user, &r.word)?; desks().lock().unwrap().insert(id.clone(), Arc::new(Mutex::new(Desk { reads: r, sends: s, line: Some(l), used: std::time::Instant::now() }))); Ok(true.into()) }) }),
    ("post.close", |_, a| { let id = a.s("", 0); desks().lock().unwrap().remove(&id); Ok(V::None) }),
    ("post.folders", |vm, a| { may(vm)?; let id = a.s("", 0); js(move || with(&id, None, |l| l.folders()).map(|v| v.iter().map(|f| json!({ "path": f.path, "name": f.name, "role": f.role, "depth": f.depth })).collect::<Vec<_>>().into())) }),
    ("post.unseen", |vm, a| { may(vm)?; let (id, b) = (a.s("", 0), a.s("", 1)); js(move || with(&id, None, |l| l.unseen(&b)).map(|n| n.into())) }),
    // the newest `count` after the first `skip`
    ("post.list", |vm, a| { may(vm)?; let (id, b, skip, n) = (a.s("", 0), a.s("", 1), a.n("skip", 2, 0.0) as u32, a.n("count", 3, 50.0) as u32); js(move || with(&id, None, |l| { let x = l.enter(&b)?; let top = x.count.saturating_sub(skip); let rows = if top == 0 { vec![] } else { l.rows(&format!("{}:{top}", top.saturating_sub(n.max(1) - 1).max(1)), false)? }; Ok(json!({ "count": x.count, "stamp": x.stamp, "rows": rows.iter().map(row).collect::<Vec<_>>() })) })) }),
    ("post.find", |vm, a| { may(vm)?; let (id, b, q) = (a.s("", 0), a.s("", 1), a.s("", 2)); js(move || with(&id, Some(&b), |l| { let v = l.find(&q)?; if v.is_empty() { return Ok(json!([])); } let s = v.iter().take(100).map(|u| u.to_string()).collect::<Vec<_>>().join(","); Ok(l.rows(&s, true)?.iter().map(row).collect::<Vec<_>>().into()) })) }),
    // what was read once is kept, to be there also without a network
    ("post.read", |vm, a| { may(vm)?; let (id, b, uid, stamp) = (a.s("", 0), a.s("", 1), a.n("", 2, 0.0) as u32, a.n("stamp", 3, 0.0) as u32); let k: String = b.bytes().map(|c| if c.is_ascii_alphanumeric() { (c as char).to_string() } else { format!("_{c:02x}") }).collect(); let d = cache(vm, &id)?.join(format!("{k}-{stamp}-{uid}")); js(move || { let f = d.join("message.eml"); let raw = match std::fs::read(&f) { Ok(b) => b, Err(_) => { let r = with(&id, Some(&b), |l| l.whole(uid))?; let _ = std::fs::create_dir_all(&d); let _ = std::fs::write(&f, &r); r } }; let mut v = opened(&raw, &d); v["path"] = f.says().into(); Ok(v) }) }),
    ("post.file", |vm, a| { let p = crate::kit::reach(vm, &a.s("", 0))?; let d = crate::kit::cache(vm).join("post/files").join(format!("{:x}", crate::kit::now().to_bits())); js(move || { let b = std::fs::read(&p).map_err(|_| "This file cannot be read".to_string())?; if b.len() > 80 << 20 { return Err("This message is too large".into()); } Ok(opened(&b, &d)) }) }),
    ("post.flag", |vm, a| { may(vm)?; let (id, b, u, f, on) = (a.s("", 0), a.s("", 1), uids(&a.at(2)), a.s("", 3), a.b("on", 4, true)); let f = match f.as_str() { "seen" => "\\Seen", "star" => "\\Flagged", "answered" => "\\Answered", _ => return Err("seen, star or answered".into()) }; js(move || with(&id, Some(&b), |l| l.flag(&u, f, on)).map(|_| true.into())) }),
    ("post.move", |vm, a| { may(vm)?; let (id, b, u, to) = (a.s("", 0), a.s("", 1), uids(&a.at(2)), a.s("", 3)); js(move || with(&id, Some(&b), |l| l.go(&u, &to)).map(|_| true.into())) }),
    ("post.wipe", |vm, a| { may(vm)?; let (id, b, u) = (a.s("", 0), a.s("", 1), uids(&a.at(2))); js(move || with(&id, Some(&b), |l| l.wipe(&u)).map(|_| true.into())) }),
    ("post.folder", |vm, a| { may(vm)?; let (id, n) = (a.s("", 0), a.s("", 1)); js(move || with(&id, None, |l| l.make(&n)).map(|_| true.into())) }),
    // post.send(id, from:, to:, cc:, bcc:, subject:, text:, files:, answers:, thread:, keep: "Sent", only: false)
    ("post.send", |vm, a| {
        may(vm)?; let id = a.s("", 0); let p = |a: &mut A, k: &str| a.take(k, usize::MAX).map(|v| people(&v)).unwrap_or_default(); let (to, cc, bcc) = (p(a, "to"), p(a, "cc"), p(a, "bcc")); let from = p(a, "from").into_iter().next().ok_or("who writes?")?; let mut files = vec![]; if let Some(V::List(l)) = a.take("files", usize::MAX) { for f in l.borrow().iter() { files.push(crate::kit::reach(vm, &f.text())?); } }
        let t = crate::kit::now(); let mut d = mime::Draft { from, to, cc, bcc, subject: a.s("subject", usize::MAX), text: a.s("text", usize::MAX), answers: a.s("answers", usize::MAX), thread: a.s("thread", usize::MAX), time: t, id: format!("{:x}.{:x}", (t * 1e6) as u64, crate::kit::seed()), files: vec![], ..Default::default() }; let (keep, only) = (a.s("keep", usize::MAX), a.b("only", usize::MAX, false));
        js(move || {
            for f in &files { let n = f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(); d.files.push(mime::Piece { kind: mime::kind(&n).into(), data: std::fs::read(f).map_err(|_| format!("{n}: this file cannot be read"))?, name: n, id: String::new() }); } if d.files.iter().map(|f| f.data.len()).sum::<usize>() > 35 << 20 { return Err("These files are too large for a message".into()); }
            let b = mime::write(&d); if !only { let k = desks().lock().unwrap().get(&id).cloned().ok_or("This account is not open")?; let s = k.lock().unwrap_or_else(|e| e.into_inner()).sends.clone(); let all: Vec<String> = d.to.iter().chain(&d.cc).chain(&d.bcc).map(|w| w.mail.clone()).collect(); smtp::send(&s.host, s.port, lock(s.lock), &s.user, &s.word, &d.from.mail, &all, &b)?; }
            // (a copy that cannot be kept does not mean that it was not sent)
            let kept = keep.is_empty() || with(&id, None, |l| l.keep(&keep, if only { "\\Seen \\Draft" } else { "\\Seen" }, &b)).is_ok(); if only && !kept { return Err("The draft could not be kept".into()); } Ok(json!({ "kept": kept }))
        })
    }),
    ("post.people", |_, a| Ok(people(&a.at(0)).iter().map(|w| V::map([("name", w.name.as_str().into()), ("mail", w.mail.as_str().into())])).collect::<Vec<_>>().into())),
];
fn uids(v: &V) -> String { match v { V::List(l) => l.borrow().iter().map(|v| v.text()).collect::<Vec<_>>().join(","), v => v.text() } }

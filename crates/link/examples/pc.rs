//! A computer without a desktop, to try the phone out with.
//! pc BASE new|in MAIL WORD: what happens is said line by line; `do {json}` on stdin says it to the phone,
//! `ask`, `stream what {json} FILE`, `photos DIR`, `sync DIR`, `drop yes`.
use link::{net::{Msg, PASS}, phone::Phones, site::Me, sync::{Engine, Places}};
use serde_json::{json, Value};
use std::io::BufRead; use std::io::Write; use std::sync::Arc; use std::time::Duration;
fn out(v: Value) { println!("{v}"); let _ = std::io::stdout().flush(); }
fn main() {
    let a: Vec<String> = std::env::args().collect(); *PASS.lock().unwrap() = std::env::var("ASTRA_PASS").ok(); let d = ("Ada’s computer", "computer"); let me = if a[2] == "new" { Me::new(&a[1], "Ada Trial", &a[3], &a[4], d).expect("new").0 } else { Me::enter(&a[1], &a[3], &a[4], "", d).expect("in") };
    let p: Arc<Phones> = Phones::new(&me, Box::new(out)); if let Ok(adb) = std::env::var("ASTRA_ADB") { *p.door.lock().unwrap() = Some(Box::new(move |port| { let o = std::process::Command::new(&adb).args(["forward", "tcp:0", &format!("tcp:{port}")]).output().ok()?; let n: u16 = String::from_utf8_lossy(&o.stdout).trim().parse().ok()?; Some(([127, 0, 0, 1], n).into()) })); }
    { let (p, me) = (p.clone(), me.clone()); std::thread::spawn(move || loop { match me.live("") { Ok((mut w, pen)) => { p.line(Some(pen.clone())); out(json!({ "ev": "line" })); while let Some(m) = w.read() { match m { Msg::Text(t) => { let v: Value = serde_json::from_str(&t).unwrap_or_default(); if v["t"] == "who" { p.who(&v); } if !p.hear(&v) { out(json!({ "ev": "live", "with": v })); } } Msg::Bytes(b) => { p.bytes(&b); } } } p.line(None); } Err(e) => out(json!({ "ev": "error", "why": e })) } std::thread::sleep(Duration::from_secs(1)); }); }
    for l in std::io::stdin().lock().lines().map_while(Result::ok) { let mut w = l.splitn(3, ' '); let (c, x, y) = (w.next().unwrap_or(""), w.next().unwrap_or(""), w.next().unwrap_or("")); let to = p.first().unwrap_or_default();
        let r: Result<Value, String> = match c { "do" => Ok(json!(p.say(&to, x, serde_json::from_str(y).unwrap_or(json!({}))))), "ask" => p.ask(&to, x, serde_json::from_str(y).unwrap_or(json!({})), Duration::from_secs(20)),
            "stream" => { let (j, f) = y.rsplit_once(' ').unwrap_or(("{}", "/dev/null")); p.stream(&to, x, serde_json::from_str(j).unwrap_or(json!({})), Duration::from_secs(60)).and_then(|mut s| { let mut o = std::fs::File::create(f).unwrap(); let (mut n, mut pics) = (0, 0); let t = std::time::Instant::now(); let most = s.what["what"] == "screen"; while let Some((k, b)) = s.next() { if k <= 3 { let _ = o.write_all(&b); n += b.len(); } if k == 2 || k == 3 { pics += 1; } if k == 4 { out(json!({ "ev": "size", "with": String::from_utf8_lossy(&b) })); } if most && t.elapsed() > Duration::from_secs(12) { break; } } Ok(json!({ "bytes": n, "pictures": pics, "direct": s.direct, "whole": s.whole(), "ms": t.elapsed().as_millis() as u64, "what": s.what })) }) }
            "photos" => { let d = std::path::PathBuf::from(x); p.photos(&to, "Phone", &d, &d.join("state.json"), &|_| {}).map(|n| json!(n)) }
            "sync" => Engine::open(me.clone(), Places { home: x.into() }).sync("contacts", &out).map(|r| json!(r)), "list" => Ok(p.list()), _ => Err("?".into()) };
        out(match r { Ok(v) => json!({ "ev": "done", "do": c, "what": x, "with": v }), Err(e) => json!({ "ev": "done", "do": c, "what": x, "error": e }) }); }
}

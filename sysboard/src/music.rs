//! What plays in programs that are not ours. The browser (Apple Music, YouTube
//! Music, ...), Spotify and the others tell it on the bus of Linux programs
//! (MPRIS), and take from there what one presses in the player.
use bus::{Bus, V};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Instant;
use wire::Live;

const PRE: &str = "org.mpris.MediaPlayer2."; const AT: &str = "/org/mpris/MediaPlayer2"; const ROOT: &str = "org.mpris.MediaPlayer2"; const FACE: &str = "org.mpris.MediaPlayer2.Player";
/// `app`: as the program calls itself. `since`: when it began to play.
#[derive(Clone)]
pub struct Play { pub name: String, owner: String, pub app: String, live: Live, rate: f64, stamp: Instant, pub since: Instant }
impl Play {
    /// As it is at this moment: nobody tells how the time goes by.
    pub fn now(&self) -> Live { let mut l = self.live.clone(); if l.on { l.at += self.stamp.elapsed().as_secs_f64() * self.rate; } if l.of > 0.0 { l.at = l.at.min(l.of); } l }
}
static ALL: Mutex<Vec<Play>> = Mutex::new(vec![]); static BUS: Mutex<Option<Bus>> = Mutex::new(None); static NEWS: AtomicBool = AtomicBool::new(false);
/// Whether something has changed since one asked last.
pub fn news() -> bool { NEWS.swap(false, Relaxed) }
pub fn all() -> Vec<Play> { ALL.lock().unwrap().clone() }
fn said() { NEWS.store(true, Relaxed); crate::wake(); }

pub fn start() { std::thread::spawn(|| loop { if let Ok((b, rx)) = Bus::session() { *BUS.lock().unwrap() = Some(b.clone()); serve(&b, &rx); *BUS.lock().unwrap() = None; ALL.lock().unwrap().clear(); said(); } std::thread::sleep(std::time::Duration::from_secs(5)); }); }
fn serve(b: &Bus, rx: &std::sync::mpsc::Receiver<bus::Msg>) {
    for r in ["type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0namespace='org.mpris.MediaPlayer2'", "type='signal',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged',path='/org/mpris/MediaPlayer2'", "type='signal',interface='org.mpris.MediaPlayer2.Player',member='Seeked',path='/org/mpris/MediaPlayer2'"] { if let Err(e) = b.hear(r) { crate::log(&format!("music: {e}")); } }
    for n in b.names() { if ours(&n) { if let Some(o) = b.owner(&n) { take(b, &n, &o); } } }
    while let Ok(m) = rx.recv() {
        // (what was said while we were reading is read once)
        let mut again: Vec<String> = vec![]; for m in std::iter::once(m).chain(rx.try_iter()) {
            if m.name == "NameOwnerChanged" { let (n, new) = (m.arg(0).str(), m.arg(2).str()); if !ours(n) { continue; } ALL.lock().unwrap().retain(|p| p.name != n); if new.is_empty() { said(); } else { take(b, n, new); } }
            else if m.path == AT && !again.contains(&m.from) { again.push(m.from.clone()); }
        }
        for o in again { let n: Vec<String> = ALL.lock().unwrap().iter().filter(|p| p.owner == o).map(|p| p.name.clone()).collect(); for n in n { take(b, &n, &o); } }
    }
}
/// Our browser and Firefox say the same name here: the program behind it tells which it is.
fn planet(b: &Bus, owner: &str) -> bool { let d = "org.freedesktop.DBus"; b.call(d, "/org/freedesktop/DBus", d, "GetConnectionUnixProcessID", vec![owner.into()]).ok().and_then(|r| r.first()?.num()).is_some_and(|p| std::fs::read(format!("/proc/{}/cmdline", p as u32)).is_ok_and(|c| ["/usr/lib/firefox-esr/", "/usr/lib/firefox/"].iter().any(|h| c.starts_with(h.as_bytes())))) }
fn ours(n: &str) -> bool { n.starts_with(PRE) && !n.ends_with(".playerctld") }
/// Ask one of them what it plays.
fn take(b: &Bus, name: &str, owner: &str) {
    let Some(p) = b.all(owner, AT, FACE) else { return }; let old = ALL.lock().unwrap().iter().find(|p| p.name == name).cloned();
    let app = old.as_ref().map(|o| o.app.clone()).filter(|a| !a.is_empty()).unwrap_or_else(|| { let r = b.all(owner, AT, ROOT); let g = |k: &str| r.as_ref().and_then(|r| r.at(k)).map_or(String::new(), |v| v.str().to_string()); let d = g("DesktopEntry"); if planet(b, owner) { "planet".into() } else if d.is_empty() { name[PRE.len()..].split('.').next().unwrap_or("").to_string() } else { d } });
    let (mut live, url) = read(&p); live.image = picture(&url); let since = old.filter(|o| o.live.on || !live.on).map_or_else(Instant::now, |o| o.since); let rate = p.at("Rate").and_then(|r| r.num()).filter(|r| *r > 0.0).unwrap_or(1.0);
    let new = Play { name: name.into(), owner: owner.into(), app, live, rate, stamp: Instant::now(), since }; let mut a = ALL.lock().unwrap(); match a.iter_mut().find(|p| p.name == name) { Some(p) => *p = new, None => a.push(new) } drop(a); said();
}
/// What it says of itself, and where the picture of it is.
fn read(p: &V) -> (Live, String) {
    let none = V::B(false); let m = p.at("Metadata").unwrap_or(&none); let s = |k: &str| m.at(k).map_or(String::new(), |v| v.str().trim().to_string()); let n = |v: Option<&V>| v.and_then(|v| v.num().or_else(|| v.str().parse().ok())).unwrap_or(0.0).max(0.0) / 1e6;
    let who = m.at("xesam:artist").map_or(String::new(), |v| if v.str().is_empty() { v.list().iter().map(|a| a.str()).filter(|a| !a.is_empty()).collect::<Vec<_>>().join(", ") } else { v.str().into() }); let album = s("xesam:album"); let site = s("xesam:url").split("://").nth(1).and_then(|u| u.split('/').next()).map_or(String::new(), |h| h.trim_start_matches("www.").to_string());
    let sub = match (who.is_empty(), album.is_empty()) { (false, false) if who != album => format!("{who} — {album}"), (false, _) => who, (true, false) => album, _ => site };
    let up = p.at("PlaybackStatus").map_or("", |v| v.str()); let title = if up == "Stopped" { String::new() } else { s("xesam:title") };
    (Live { kind: "music".into(), title, sub, image: String::new(), on: up == "Playing", at: n(p.at("Position")), of: n(m.at("mpris:length")), act: 0 }, s("mpris:artUrl"))
}
fn room() -> std::path::PathBuf { crate::conf::home().join(".cache/astra/covers") }
/// The picture as a file; one that lies on the web comes a little later.
fn picture(url: &str) -> String {
    if let Some(p) = url.strip_prefix("file://") { let b = p.as_bytes(); let (mut o, mut i) = (vec![], 0); while i < b.len() { if b[i] == b'%' { if let Some(n) = p.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) { o.push(n); i += 3; continue; } } o.push(b[i]); i += 1; } return String::from_utf8_lossy(&o).into(); }
    if url.starts_with('/') { return url.into(); } if !url.starts_with("https://") && !url.starts_with("http://") { return String::new(); }
    let url = url.replace("https://open.spotify.com/image/", "https://i.scdn.co/image/"); use std::hash::{Hash, Hasher}; let mut h = std::collections::hash_map::DefaultHasher::new(); url.hash(&mut h); let f = room().join(format!("{:016x}", h.finish())); let to = f.display().to_string(); if f.exists() { return to; }
    static GET: Mutex<Vec<String>> = Mutex::new(vec![]); { let mut g = GET.lock().unwrap(); if g.contains(&to) { return to; } g.push(to.clone()); } let t = to.clone();
    std::thread::spawn(move || { let _ = std::fs::create_dir_all(room()); tidy(); let part = format!("{t}.part"); crate::host::run("curl", &["-sfL", "--proto", "=https,http", "-m", "20", "--max-filesize", "8000000", "-o", &part, &url]); if std::fs::metadata(&part).is_ok_and(|m| m.len() > 100) { let _ = std::fs::rename(&part, &t); } else { let _ = std::fs::remove_file(&part); } GET.lock().unwrap().retain(|g| *g != t); said(); }); to
}
/// Only the covers of late are kept.
fn tidy() { let mut v: Vec<_> = std::fs::read_dir(room()).into_iter().flatten().flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect(); v.sort(); for (_, p) in v.iter().take(v.len().saturating_sub(60)) { let _ = std::fs::remove_file(p); } }

/// What one pressed: "play", "next", "prev", or "open" for its window.
pub fn tell(name: &str, k: &str) {
    let (face, what) = match k { "next" => (FACE, "Next"), "prev" => (FACE, "Previous"), "open" => (ROOT, "Raise"), _ => (FACE, "PlayPause") }; let Some(b) = BUS.lock().unwrap().clone() else { if k == "play" { for p in ALL.lock().unwrap().iter_mut().filter(|p| p.name == name) { p.live = p.now(); p.stamp = Instant::now(); p.live.on = !p.live.on; } said(); } return };
    let n = name.to_string(); std::thread::spawn(move || { if let Err(e) = b.call(&n, AT, face, what, vec![]) { crate::log(&format!("music: {n}: {e}")); } });
}
/// (to look at it without a bus)
pub fn demo(v: &serde_json::Value) { let s = |k: &str| v[k].as_str().unwrap_or("").to_string(); let n = |k: &str| v[k].as_f64().unwrap_or(0.0); ALL.lock().unwrap().push(Play { name: s("name"), owner: String::new(), app: s("app"), live: Live { kind: "music".into(), title: s("title"), sub: s("sub"), image: picture(&s("image")), on: v["on"] != false, at: n("at"), of: n("of"), act: 0 }, rate: 1.0, stamp: Instant::now(), since: Instant::now() }); said(); }

#[test] fn what_they_say() {
    use bus::{any, dict, list}; let p = dict(vec![("PlaybackStatus", "Playing".into()), ("Position", V::X(61_500_000)), ("Metadata", dict(vec![("mpris:trackid", V::O("/x".into())), ("mpris:length", V::T(183_000_000)), ("xesam:title", " Notte ".into()), ("xesam:album", "Città".into()), ("xesam:artist", list(vec!["Anna".into(), "Marco".into()])), ("mpris:artUrl", "file:///tmp/a%20b%C3%A0.png".into())]))]);
    let (l, u) = read(&p); assert_eq!((l.title.as_str(), l.sub.as_str(), l.on, l.at, l.of), ("Notte", "Anna, Marco — Città", true, 61.5, 183.0)); assert_eq!(picture(&u), "/tmp/a bà.png");
    let p = dict(vec![("PlaybackStatus", "Paused".into()), ("Metadata", dict(vec![("xesam:title", "A film".into()), ("xesam:url", any("https://www.youtube.com/watch?v=1"))]))]); let (l, _) = read(&p); assert_eq!((l.sub.as_str(), l.on, l.of), ("youtube.com", false, 0.0));
    assert!(read(&dict(vec![("PlaybackStatus", "Stopped".into()), ("Metadata", dict(vec![("xesam:title", "x".into())]))])).0.title.is_empty()); assert!(read(&V::B(true)).0.title.is_empty());
}

//! What programs of Linux expect of a desktop, on their bus: choosing a file,
//! asking something, notifications, showing a file in its folder, staying awake,
//! light or dark. They get our windows for it, not those of a toolkit.
use crate::board::*;
use crate::lang::t;
use bus::{dict, list, Bus, Msg as Call, CALL, V};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use wire::Note;

const IMPL: &str = "org.freedesktop.impl.portal."; const NAME: &str = "org.freedesktop.impl.portal.desktop.astra"; const DESK: &str = "/org/freedesktop/portal/desktop";
const NOTES: &str = "org.freedesktop.Notifications"; const FILES: &str = "org.freedesktop.FileManager1"; const SAVER: &str = "org.freedesktop.ScreenSaver"; const PROPS: &str = "org.freedesktop.DBus.Properties"; const POWER: &str = "org.freedesktop.PowerManagement.Inhibit";
/// The numbers of notes that came over the bus begin here.
pub const BASE: u32 = 1 << 30;
/// What the board is to do for one of them.
pub enum Job { Note { app: String, name: String, note: Note }, Gone(u32), Ask { id: u32, icon: String, title: String, text: String, yes: String, no: Option<String> }, AskOff(u32), Open(Vec<String>), Show(Vec<String>), Shot(u32, bool), Pick(u32), Cast(crate::cast::Ask), CastOff(String) }
/// Who waits for an answer: the call, the name of the question, the window that is asked.
struct Wait { call: Call, at: String, pid: Option<u32> }
/// A note, and what its presses are called: `Some(app)` if it came through the portal.
struct Told { from: String, portal: Option<(String, String)>, acts: Vec<String> }
#[derive(Default)]
struct All { bus: Option<Bus>, jobs: Vec<Job>, waits: HashMap<u32, Wait>, told: HashMap<u32, Told>, holds: Vec<(u32, String, String)>, ids: u32, casts: HashMap<String, (u32, bool)>, look: (bool, String), env: Vec<(String, String)> }
static ALL: Mutex<Option<All>> = Mutex::new(None);
fn with<R>(f: impl FnOnce(&mut All) -> R) -> R { let mut g = ALL.lock().unwrap(); f(g.get_or_insert_with(Default::default)) }
fn job(j: Job) { with(|a| a.jobs.push(j)); crate::wake(); }
fn next() -> u32 { with(|a| { a.ids += 1; a.ids }) }
/// The person has stopped showing it.
pub fn ended(session: &str) { if let Some(b) = with(|a| a.casts.remove(session).and(a.bus.clone())) { b.signal(session, &format!("{IMPL}Session"), "Closed", vec![]); } }
/// Whether a program wants the screen to stay on.
pub fn held() -> bool { ALL.lock().unwrap().as_ref().is_some_and(|a| !a.holds.is_empty()) }

/// Light or dark and the colour, for those who ask, and what our chooser is started with.
pub fn look(dark: bool, accent: &str, env: Vec<(String, String)>) {
    let b = with(|a| { a.env = env; let new = (dark, accent.to_string()); if a.look == new { return None; } a.look = new; a.bus.clone() });
    if let Some(b) = b { for (n, l) in all_looks(dark, accent) { for (k, v) in l.into_iter().filter(|x| n == "org.freedesktop.appearance" || matches!(x.0, "color-scheme" | "gtk-theme")) { b.signal(DESK, &format!("{IMPL}Settings"), "SettingChanged", vec![n.into(), k.into(), bus::any(v)]); } } }
}
fn looks(dark: bool, accent: &str) -> Vec<(&'static str, V)> {
    let c = u32::from_str_radix(accent.trim_start_matches('#'), 16).unwrap_or(0xff0084); let p = |s: u32| V::D(((c >> s) & 255) as f64 / 255.0);
    vec![("color-scheme", V::U(if dark { 1 } else { 2 })), ("accent-color", V::R(vec![p(16), p(8), p(0)])), ("contrast", V::U(0))]
}

/// What a program in a sandbox cannot read by itself: the settings of GTK, above all where the buttons of a window are.
fn all_looks(dark: bool, accent: &str) -> Vec<(&'static str, Vec<(&'static str, V)>)> {
    let t = |v: &str| V::from(v); vec![("org.freedesktop.appearance", looks(dark, accent)), ("org.gnome.desktop.wm.preferences", vec![("button-layout", t(crate::kin::LAYOUT)), ("action-double-click-titlebar", t("toggle-maximize")), ("action-middle-click-titlebar", t("none")), ("action-right-click-titlebar", t("menu"))]),
        ("org.gnome.desktop.interface", vec![("color-scheme", t(if dark { "prefer-dark" } else { "prefer-light" })), ("gtk-theme", t(if dark { "Astra-dark" } else { "Astra" })), ("icon-theme", t("Astra")), ("cursor-theme", t("astra")), ("cursor-size", V::I(24)), ("font-name", t("Inter 10")), ("document-font-name", t("Inter 10")), ("monospace-font-name", t("JetBrains Mono 10")), ("font-antialiasing", t("grayscale")), ("font-hinting", t("none")), ("font-rgba-order", t("rgb")), ("text-scaling-factor", V::D(1.0)), ("enable-animations", V::B(true)), ("gtk-enable-primary-paste", V::B(true)), ("toolkit-accessibility", V::B(false))])]
}

pub fn start() { std::thread::spawn(|| loop { if let Ok((b, rx)) = Bus::session() { with(|a| a.bus = Some(b.clone())); for n in [NAME, NOTES, FILES, SAVER, "org.freedesktop.PowerManagement"] { if !b.be(n) { crate::log(&format!("bus: {n} is somebody else")); } } let _ = b.hear("type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg2=''"); while let Ok(m) = rx.recv() { take(&b, m); } with(|a| { a.bus = None; a.holds.clear(); }); } std::thread::sleep(std::time::Duration::from_secs(5)); }); }

fn take(b: &Bus, m: Call) {
    if m.kind != CALL { if m.name == "NameOwnerChanged" { let who = m.arg(0).str().to_string(); with(|a| a.holds.retain(|h| h.1 != who)); } return; }
    let s = |i: usize| m.arg(i).str().to_string(); let face = m.face.as_str(); let part = face.strip_prefix(IMPL).unwrap_or(""); let opt = |i: usize, k: &str| m.arg(i).at(k).cloned();
    let text = |i: usize, k: &str| opt(i, k).map_or(String::new(), |v| v.str().to_string());
    match (part, m.name.as_str()) {
        _ if face == PROPS && s(0) == "org.freedesktop.impl.portal.ScreenCast" => { let l = [("AvailableSourceTypes", 3u32), ("AvailableCursorModes", 3), ("version", 4)]; if m.name == "GetAll" { b.answer(&m, vec![dict(l.iter().map(|(k, v)| (*k, V::U(*v))).collect())]); } else { b.answer(&m, vec![bus::any(V::U(l.iter().find(|x| x.0 == s(1)).map_or(0, |x| x.1)))]); } }
        _ if face == PROPS => { let of = s(0); let v = V::U(match of.strip_prefix(IMPL) { Some("Settings" | "Screenshot" | "Notification") => 2, Some("FileChooser") => 3, _ => 1 }); if m.name == "GetAll" { b.answer(&m, vec![dict(if of.starts_with(IMPL) { vec![("version", v)] } else { vec![] })]); } else if m.name == "Get" { b.answer(&m, vec![bus::any(v)]); } else { b.answer(&m, vec![]); } }
        _ if face == "org.freedesktop.DBus.Peer" => b.answer(&m, vec![]),
        _ if face == "org.freedesktop.DBus.Introspectable" => b.answer(&m, vec!["<node/>".into()]),
        ("Settings", "ReadAll") => { let want: Vec<String> = m.arg(0).list().iter().map(|v| v.str().to_string()).collect(); let ok = |ns: &str| want.is_empty() || want.iter().any(|w| w.is_empty() || w == ns || w.strip_suffix('*').is_some_and(|p| ns.starts_with(p))); let (d, c) = with(|a| a.look.clone()); b.answer(&m, vec![V::A("{sa{sv}}".into(), all_looks(d, &c).into_iter().filter(|n| ok(n.0)).map(|(n, l)| V::E(Box::new(n.into()), Box::new(dict(l)))).collect())]); }
        ("Settings", "Read" | "ReadOne") => { let (d, c) = with(|a| a.look.clone()); match all_looks(d, &c).into_iter().find(|n| n.0 == s(0)).and_then(|n| n.1.into_iter().find(|l| l.0 == s(1))) { Some(l) => b.answer(&m, vec![bus::any(l.1)]), None => b.refuse(&m, "org.freedesktop.portal.Error.NotFound", "there is no such setting") } }
        ("ScreenCast", "CreateSession") => { with(|a| a.casts.insert(s(1), (1, true))); b.answer(&m, vec![V::U(0), dict(vec![("session_id", s(1).rsplit('/').next().unwrap_or("astra").into())])]); }
        ("ScreenCast", "SelectSources") => { let k = opt(3, "types").and_then(|v| v.num()).map_or(1, |n| n as u32) & 3; let hand = opt(3, "cursor_mode").and_then(|v| v.num()).is_some_and(|n| n as u32 == 2); with(|a| a.casts.insert(s(1), (if k == 0 { 1 } else { k }, hand))); b.answer(&m, vec![V::U(0), dict(vec![])]); }
        ("ScreenCast", "Start") => match with(|a| a.casts.get(&s(1)).copied()) { Some((k, hand)) => { let id = next(); let j = Job::Cast(crate::cast::Ask { id, session: s(1), app: s(2), screen: k & 1 != 0, wins: k & 2 != 0, hand, what: crate::cast::What::Screen }); wait(id, m, None); job(j); } None => b.answer(&m, vec![V::U(2), dict(vec![])]) },
        ("Session", "Close") => { let p = m.path.clone(); with(|a| a.casts.remove(&p)); b.answer(&m, vec![]); job(Job::CastOff(p)); }
        ("FileChooser", what) => { let q = question(what, &m); choose(b, m, q); }
        ("Access", "AccessDialog") => { let id = next(); let (yes, no) = (text(6, "grant_label"), text(6, "deny_label")); let body = [s(4), s(5)].into_iter().filter(|x| !x.trim().is_empty()).collect::<Vec<_>>().join("\n"); let j = Job::Ask { id, icon: "hand.fill".into(), title: s(3), text: body, yes: if yes.is_empty() { t("Allow") } else { key(&yes) }, no: Some(if no.is_empty() { t("Don’t Allow") } else { key(&no) }) }; wait(id, m, None); job(j); }
        ("AppChooser", "ChooseApplication") => { let l: Vec<String> = m.arg(3).list().iter().map(|v| v.str().to_string()).collect(); let last = text(4, "last_choice"); let c = l.iter().find(|c| *c == "astra-open").or(l.iter().find(|c| **c == last)).or(l.first()).cloned().unwrap_or_default(); b.answer(&m, vec![V::U(if c.is_empty() { 2 } else { 0 }), dict(vec![("choice", c.as_str().into())])]); }
        ("AppChooser", _) => b.answer(&m, vec![]),
        ("Email", _) => { let all = |k: &str| { let v = opt(3, k); v.map_or(vec![], |v| if v.str().is_empty() { v.list().iter().map(|x| x.str().to_string()).collect() } else { vec![v.str().to_string()] }) }; let mut to = all("address"); to.extend(all("addresses")); let mut q = vec![]; for (k, v) in [("cc", all("cc").join(",")), ("bcc", all("bcc").join(",")), ("subject", text(3, "subject")), ("body", text(3, "body"))] { if !v.is_empty() { q.push(format!("{k}={}", web(&v))); } } job(Job::Open(vec![format!("mailto:{}{}{}", to.join(","), if q.is_empty() { "" } else { "?" }, q.join("&"))])); b.answer(&m, vec![V::U(0), dict(vec![])]); }
        ("Screenshot", "PickColor") => { let id = next(); wait(id, m, None); job(Job::Pick(id)); }
        ("Screenshot", "Screenshot") => { let id = next(); let live = opt(3, "interactive").and_then(|v| v.yes()).unwrap_or(false); wait(id, m, None); job(Job::Shot(id, live)); }
        ("Inhibit", "Inhibit") => { if m.arg(3).num().unwrap_or(0.0) as u32 & 12 != 0 { let id = next(); let at = s(0); with(|a| a.holds.push((id, String::new(), at))); crate::wake(); } b.answer(&m, vec![]); }
        ("Inhibit", "CreateMonitor") => b.answer(&m, vec![V::U(0)]), ("Inhibit", _) => b.answer(&m, vec![]),
        ("Notification", "AddNotification") => { let (app, id) = (s(0), s(1)); let n = m.arg(2); let g = |k: &str| n.at(k).map_or(String::new(), |v| v.str().to_string()); let mut acts = vec![]; let mut buttons = vec![]; if let Some(d) = n.at("default-action") { acts.push(d.str().to_string()); } let tap = acts.len() as u32; for x in n.at("buttons").map_or(&[][..], |v| v.list()) { acts.push(x.at("action").map_or(String::new(), |v| v.str().into())); buttons.push(ui::kit::item(&key(x.at("label").map_or("", |v| v.str())), acts.len() as u32)); }
            let old = with(|a| a.told.iter().find(|(_, t)| t.portal.as_ref().is_some_and(|p| *p == (app.clone(), id.clone()))).map(|x| *x.0)); let no = old.unwrap_or_else(|| BASE + next()); with(|a| a.told.insert(no, Told { from: String::new(), portal: Some((app.clone(), id)), acts })); let pic = n.at("icon").and_then(|i| match i.bare() { V::R(v) if v.first().is_some_and(|k| k.str() == "bytes") => v.get(1).map(|d| keep(no, &d.bare().bytes())), V::R(v) if v.first().is_some_and(|k| k.str() == "file") => v.get(1).map(|d| d.str().to_string()), _ => None }).unwrap_or_default();
            let quiet = g("priority") == "low"; job(Job::Note { app: app.clone(), name: String::new(), note: Note { id: no, title: g("title"), text: plain(&g("body")), image: pic, buttons, tap, quiet, ..Default::default() } }); b.answer(&m, vec![]); }
        ("Notification", _) => { let k = (s(0), s(1)); let no = with(|a| { let n = a.told.iter().find(|(_, t)| t.portal.as_ref() == Some(&k)).map(|x| *x.0); if let Some(n) = n { a.told.remove(&n); } n }); if let Some(n) = no { job(Job::Gone(n)); } b.answer(&m, vec![]); }
        ("Request", "Close") => { b.answer(&m, vec![]); let at = m.path.clone(); let (w, ids) = with(|a| { a.holds.retain(|h| h.2 != at); let ids: Vec<u32> = a.waits.iter().filter(|w| w.1.at == at).map(|w| *w.0).collect(); (ids.iter().filter_map(|i| a.waits.remove(i)).collect::<Vec<_>>(), ids) }); for w in w { if let Some(p) = w.pid { unsafe { libc::kill(p as i32, libc::SIGTERM); } } } for i in ids { job(Job::AskOff(i)); } }
        _ if face == NOTES => match m.name.as_str() {
            "Notify" => { let no = note(&m); b.answer(&m, vec![V::U(no)]); }
            "CloseNotification" => { let n = m.arg(0).num().unwrap_or(0.0) as u32; b.answer(&m, vec![]); closed(n, 3); job(Job::Gone(n)); }
            "GetCapabilities" => b.answer(&m, vec![list(["body", "actions", "icon-static", "persistence", "body-markup"].map(String::from).to_vec())]),
            "GetServerInformation" => b.answer(&m, vec!["astraOS".into(), "astraOS".into(), env!("CARGO_PKG_VERSION").into(), "1.2".into()]),
            _ => unknown(b, &m) },
        _ if face == FILES => { let l: Vec<String> = m.arg(0).list().iter().map(|v| file(v.str())).filter(|f| !f.is_empty()).collect(); b.answer(&m, vec![]); job(Job::Show(l)); }
        _ if face == SAVER || face == POWER => match m.name.as_str() {
            "Inhibit" => { let id = next(); with(|a| a.holds.push((id, m.from.clone(), String::new()))); crate::wake(); b.answer(&m, vec![V::U(id)]); }
            "UnInhibit" => { let n = m.arg(0).num().unwrap_or(0.0) as u32; with(|a| a.holds.retain(|h| h.0 != n)); b.answer(&m, vec![]); }
            "GetActive" | "HasInhibit" => b.answer(&m, vec![V::B(false)]), "GetActiveTime" | "GetSessionIdleTime" => b.answer(&m, vec![V::U(0)]), "SetActive" => b.answer(&m, vec![V::B(false)]), _ => b.answer(&m, vec![]) },
        _ => unknown(b, &m),
    }
}
fn unknown(b: &Bus, m: &Call) { b.refuse(m, "org.freedesktop.DBus.Error.UnknownMethod", "this is not known here"); }
/// "_Open" is what GTK calls "Open".
fn key(s: &str) -> String { let mut o = String::new(); let mut c = s.chars().peekable(); while let Some(x) = c.next() { if x == '_' { if c.peek() == Some(&'_') { o.push('_'); c.next(); } } else { o.push(x); } } o }
/// Without the marks some programs put into their notes.
fn plain(s: &str) -> String { let mut o = String::new(); let mut c = s.chars().peekable(); while let Some(x) = c.next() { if x == '<' && c.peek().is_some_and(|n| n.is_ascii_alphabetic() || *n == '/') { for y in c.by_ref() { if y == '>' { break; } } } else { o.push(x); } } for (a, b) in [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'"), ("&#39;", "'"), ("&amp;", "&")] { o = o.replace(a, b); } o.trim().into() }
fn hexed(s: &str, keep: &[u8]) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || keep.contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
fn web(s: &str) -> String { hexed(s, b"-_.~") }
pub fn uri(p: &str) -> String { format!("file://{}", hexed(p, b"-_.~/!$&'()*+,;=:@")) }
/// The path in a file: address.
fn file(u: &str) -> String { let p = u.strip_prefix("file://").unwrap_or(u); let b = p.as_bytes(); let (mut o, mut i) = (vec![], 0); while i < b.len() { if b[i] == b'%' { if let Some(n) = b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok()) { o.push(n); i += 3; continue; } } o.push(b[i]); i += 1; } String::from_utf8_lossy(&o).into() }

// ---- notes
fn room() -> std::path::PathBuf { crate::conf::home().join(".cache/astra/notes") }
fn keep(n: u32, b: &[u8]) -> String { let d = room(); let _ = std::fs::create_dir_all(&d); let mut v: Vec<_> = std::fs::read_dir(&d).into_iter().flatten().flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect(); v.sort(); for (_, p) in v.iter().take(v.len().saturating_sub(80)) { let _ = std::fs::remove_file(p); } let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64); let f = d.join(format!("{s:x}-{n}")); if b.is_empty() || std::fs::write(&f, b).is_err() { return String::new(); } f.display().to_string() }
/// (width, height, stride, with alpha, bits, channels, bytes), as programs send a picture
fn drawn(v: &V) -> Option<Vec<u8>> {
    let l = v.list(); let n = |i: usize| l.get(i).and_then(|v| v.num()).unwrap_or(0.0) as usize; let (w, h, st, ch) = (n(0), n(1), n(2), n(5)); let d = l.get(6)?.bytes(); if w == 0 || h == 0 || w > 2048 || h > 2048 || !(3..=4).contains(&ch) || st < w * ch || d.len() < st * (h - 1) + w * ch { return None; }
    let px = (0..h).flat_map(|y| { let d = &d; (0..w).map(move |x| { let p = &d[y * st + x * ch..]; let a = if ch == 4 { p[3] as u32 } else { 255 }; let m = |c: u8| (c as u32 * a + 127) / 255; a << 24 | m(p[0]) << 16 | m(p[1]) << 8 | m(p[2]) }) }).collect(); Some(gfx::Image::from(w as i32, h as i32, px).png())
}
fn note(m: &Call) -> u32 {
    let s = |i: usize| m.arg(i).str().to_string(); let h = m.arg(6); let old = m.arg(1).num().unwrap_or(0.0) as u32; let no = if with(|a| a.told.contains_key(&old)) { old } else { BASE + next() };
    let l: Vec<String> = m.arg(5).list().iter().map(|v| v.str().to_string()).collect(); let (mut acts, mut buttons, mut tap) = (vec![], vec![], 0); for p in l.chunks(2) { let [k, n] = p else { continue }; acts.push(k.clone()); if k == "default" { tap = acts.len() as u32; } else if !n.trim().is_empty() { buttons.push(ui::kit::item(n, acts.len() as u32)); } }
    let pic = ["image-data", "image_data", "icon_data"].iter().find_map(|k| h.at(k)).and_then(drawn).map(|b| keep(no, &b)).or_else(|| ["image-path", "image_path"].iter().find_map(|k| h.at(k)).map(|v| file(v.str())).or_else(|| Some(file(&s(2)))).filter(|p| p.starts_with('/'))).unwrap_or_default();
    let app = h.at("desktop-entry").map(|v| v.str().trim_end_matches(".desktop").to_string()).filter(|x| !x.is_empty()).unwrap_or_else(|| s(0)); let quiet = h.at("urgency").and_then(|u| u.num()) == Some(0.0); buttons.truncate(3);
    with(|a| { if a.told.len() > 400 { a.told.clear(); } a.told.insert(no, Told { from: m.from.clone(), portal: None, acts }) }); job(Job::Note { app, name: s(0), note: Note { id: no, title: plain(&s(3)), text: plain(&s(4)), image: pic, buttons, tap, quiet, ..Default::default() } }); no
}
/// The person pressed it: `act` counts from 1; 0 is the note itself, when it said nothing of that.
pub fn pressed(no: u32, act: u32) {
    let Some((b, told)) = with(|a| Some((a.bus.clone()?, a.told.get(&no).map(|t| (t.from.clone(), t.portal.clone(), t.acts.get(act.wrapping_sub(1) as usize).cloned()))?))) else { return }; let (from, portal, what) = told;
    if let Some(w) = what { match portal { Some((app, id)) => b.signal(DESK, &format!("{IMPL}Notification"), "ActionInvoked", vec![app.as_str().into(), id.as_str().into(), w.as_str().into(), V::A("v".into(), vec![])]), None => { let _ = b.send(&Call { kind: bus::SIGNAL, path: "/org/freedesktop/Notifications".into(), face: NOTES.into(), name: "ActionInvoked".into(), dest: from, body: vec![V::U(no), w.as_str().into()], ..Default::default() }); } } } closed(no, 2);
}
/// 2: by the person, 3: by the program.
pub fn closed(no: u32, why: u32) { if no < BASE { return; } if let Some((b, t)) = with(|a| { let t = a.told.remove(&no)?; Some((a.bus.clone()?, t)) }) { if t.portal.is_none() { let _ = b.send(&Call { kind: bus::SIGNAL, path: "/org/freedesktop/Notifications".into(), face: NOTES.into(), name: "NotificationClosed".into(), dest: t.from, body: vec![V::U(no), V::U(why)], ..Default::default() }); } } }

// ---- questions
fn wait(id: u32, call: Call, pid: Option<u32>) { let at = call.arg(0).str().to_string(); with(|a| a.waits.insert(id, Wait { call, at, pid })); }
/// `code`: 0 yes, 1 they changed their mind, 2 it went wrong.
pub fn done(id: u32, code: u32, more: Vec<(&str, V)>) { if let Some((b, w)) = with(|a| { let w = a.waits.remove(&id)?; Some((a.bus.clone()?, w)) }) { b.answer(&w.call, vec![V::U(code), dict(more)]); } }
/// What our chooser is to ask, from what the program said.
fn question(what: &str, m: &Call) -> Value {
    let o = m.arg(4); let g = |k: &str| o.at(k).map_or(String::new(), |v| v.str().to_string()); let on = |k: &str| o.at(k).and_then(|v| v.yes()).unwrap_or(false); let path = |k: &str| o.at(k).map_or(String::new(), |v| String::from_utf8_lossy(&v.bytes()).trim_end_matches('\0').to_string());
    let saving = what == "SaveFile"; let folder = what == "SaveFiles" || on("directory"); let old = path("current_file"); let mut from = path("current_folder"); let mut name = g("current_name"); if !old.is_empty() { let p = std::path::Path::new(&old); if from.is_empty() { from = p.parent().map_or(String::new(), |d| d.display().to_string()); } if name.is_empty() { name = p.file_name().map_or(String::new(), |n| n.to_string_lossy().into()); } }
    if !std::path::Path::new(&from).is_dir() { let d = crate::conf::home(); let l = d.join("Downloads"); from = if saving && l.is_dir() { l } else { d }.display().to_string(); }
    let globs = std::fs::read_to_string("/usr/share/mime/globs2").unwrap_or_default(); let filters: Vec<Value> = o.at("filters").map_or(vec![], |f| f.list().iter().map(|f| { let l = f.list(); json!({ "name": l.first().map_or("", |n| n.str()), "kinds": l.get(1).and_then(|r| kinds(r.list(), &globs)) }) }).collect());
    let now = o.at("current_filter").and_then(|c| c.list().first().map(|n| n.str().to_string())); let at = now.and_then(|n| filters.iter().position(|f| f["name"] == n.as_str())).unwrap_or(0);
    let title = m.arg(3).str().trim().trim_end_matches(" - Mozilla Firefox").trim_end_matches(" — Mozilla Firefox").to_string(); json!({ "title": if title.is_empty() { if saving { t("Save") } else if folder { t("Choose a folder") } else { t("Open") } } else { title }, "yes": key(&g("accept_label")), "saving": saving, "folder": folder, "many": on("multiple"), "from": from, "name": name, "filters": filters, "filter": at })
}
/// The endings a filter lets through; none: all of them.
fn kinds(rules: &[V], globs: &str) -> Option<Vec<String>> {
    let mut o: Vec<String> = vec![]; for r in rules { let l = r.list(); let (how, what) = (l.first().and_then(|n| n.num()).unwrap_or(0.0), l.get(1).map_or("", |v| v.str())); if how == 0.0 {
        // "*.[jJ][pP][gG]" is how some say that large letters do not matter
        let mut e = String::new(); let mut c = what.strip_prefix("*.")?.chars(); while let Some(x) = c.next() { if x == '[' { let f = c.next()?; for y in c.by_ref() { if y == ']' { break; } } e.push(f); } else { e.push(x); } } if e.contains(['*', '?']) || e.is_empty() { return None; } o.push(e.to_lowercase()); }
        else { if what == "*/*" || what == "application/octet-stream" { return None; } let all = what.strip_suffix('*'); let text = what == "text/plain"; for l in globs.lines().filter(|l| !l.starts_with('#')) { let mut p = l.split(':'); let (_, Some(k), Some(g)) = (p.next(), p.next(), p.next()) else { continue }; if k == what || all.is_some_and(|a| k.starts_with(a)) || text && k.starts_with("text/") { if let Some(e) = g.strip_prefix("*.") { o.push(e.to_lowercase()); } } } } }
    o.sort(); o.dedup(); if o.is_empty() { None } else { Some(o) }
}
/// (written over several lines)
fn answer(o: &str) -> Value { o.split_once("picked ").and_then(|(_, r)| serde_json::Deserializer::from_str(r).into_iter::<Value>().next()?.ok()).unwrap_or_default() }
/// Our chooser is a program of its own: it says at its end what was chosen.
fn choose(b: &Bus, m: Call, q: Value) {
    let id = next(); let names: Vec<String> = if m.name == "SaveFiles" { m.arg(4).at("files").map_or(vec![], |f| f.list().iter().map(|n| String::from_utf8_lossy(&n.bytes()).trim_end_matches('\0').to_string()).collect()) } else { vec![] }; let all = m.arg(4).at("filters").cloned(); let saving = m.name == "SaveFile";
    let run = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("astra-run"))).filter(|p| p.exists()).unwrap_or("/System/Core/astra-run".into()); let mut c = std::process::Command::new(run); c.args(["/System/Applications/Choose.apkg", &q.to_string()]).envs(with(|a| a.env.clone())).current_dir(crate::conf::home()).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
    let k = match c.spawn() { Ok(k) => k, Err(e) => { crate::log(&format!("choose: {e}")); b.answer(&m, vec![V::U(2), dict(vec![])]); return; } }; wait(id, m, Some(k.id()));
    std::thread::spawn(move || {
        let o = k.wait_with_output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default(); let v = answer(&o);
        let mut l: Vec<String> = v["files"].as_array().map_or(vec![], |f| f.iter().filter_map(|f| f.as_str()).map(String::from).collect()); if l.is_empty() { return done(id, 1, vec![]); } if !names.is_empty() { let d = l.remove(0); l = names.iter().map(|n| { let p = std::path::Path::new(&d); let n = std::path::Path::new(n).file_name().map_or("file".into(), |n| n.to_string_lossy().into_owned()); let (a, e) = n.rsplit_once('.').map_or((n.as_str(), String::new()), |(a, e)| (a, format!(".{e}"))); let mut f = p.join(&n); let mut i = 2; while f.exists() { f = p.join(format!("{a} {i}{e}")); i += 1; } f.display().to_string() }).collect(); }
        let mut more = vec![("uris", list(l.iter().map(|f| uri(f)).collect())), ("choices", V::A("(ss)".into(), vec![]))]; if !saving { more.push(("writable", V::B(true))); } if let Some(f) = all.as_ref().and_then(|a| a.list().get(v["filter"].as_u64().unwrap_or(0) as usize)) { more.push(("current_filter", f.clone())); } done(id, 0, more);
    });
}

impl Board {
    /// What the programs of others asked for since the last time.
    pub fn portal_tick(&mut self) {
        let jobs = { let mut g = ALL.lock().unwrap(); match g.as_mut() { Some(a) if !a.jobs.is_empty() => std::mem::take(&mut a.jobs), _ => return } }; self.stale = true;
        for j in jobs { match j {
            Job::Note { app, name, note } => { let mut id = self.apps.by_wm(&app); if self.apps.get(&id).is_none() { if let Some(a) = self.apps.all.iter().find(|a| !name.is_empty() && a.name.eq_ignore_ascii_case(&name)) { id = a.id.clone(); } else { self.apps.guest(&id, if name.is_empty() { crate::lang::cap(&app) } else { name }, String::new()); } } self.add_note(None, &id, note); }
            Job::Gone(n) => { let l: Vec<u64> = self.notes.list.iter().filter(|e| e.n.id == n).map(|e| e.id).collect(); for i in l { self.notes.close(i); } }
            Job::Ask { id, icon, title, text, yes, no } => { self.no(); self.dialog = Some(crate::control::Dialog { icon, title, text, yes, red: false, go: Some(Box::new(Msg::Bus(id, true))), or: no.map(|n| (n, Box::new(Msg::Bus(id, false)))), only: false }); self.about.show(true); }
            Job::AskOff(id) => if matches!(self.dialog.as_ref().and_then(|d| d.go.as_deref()), Some(Msg::Bus(i, _)) if *i == id) { self.dialog = None; self.about.show(false); },
            Job::Open(l) => for f in l { self.open_file(&f); }, Job::Show(l) => for f in l { self.start_with("files", &f); },
            Job::Cast(a) => self.cast_ask(a), Job::CastOff(s) => self.cast_off(&s),
            Job::Pick(id) => self.pick_start(crate::pick::For::Portal(id)),
            Job::Shot(id, live) => self.shot_for(id, live),
        } }
    }
    pub fn portal_said(&mut self, id: u32, yes: bool) { self.dialog = None; self.about.show(false); done(id, if yes { 0 } else { 1 }, vec![]); }
}

#[test] fn filters() {
    let g = "#c\n50:image/png:*.png\n50:image/jpeg:*.jpg\n50:image/jpeg:*.JPEG\n50:text/x-python:*.py\n50:application/pdf:*.pdf\n"; let r = |v: Vec<(u32, &str)>| V::A("(us)".into(), v.into_iter().map(|(a, b)| V::R(vec![V::U(a), b.into()])).collect());
    let k = |v| kinds(r(v).list(), g); let s = |v: &[&str]| Some(v.iter().map(|x| x.to_string()).collect::<Vec<_>>());
    assert_eq!(k(vec![(0, "*.[jJ][pP][gG]"), (0, "*.PNG")]), s(&["jpg", "png"])); assert_eq!(k(vec![(1, "image/*")]), s(&["jpeg", "jpg", "png"])); assert_eq!(k(vec![(0, "*")]), None); assert_eq!(k(vec![(0, "*.*")]), None); assert_eq!(k(vec![(1, "application/pdf"), (0, "*.tar.gz")]), s(&["pdf", "tar.gz"])); assert_eq!(k(vec![]), None); assert_eq!(k(vec![(1, "text/plain")]), s(&["py"]));
}
#[test] fn words_of_others() {
    assert_eq!(key("_Open __x"), "Open _x"); assert_eq!(plain("<b>Anna</b>: 1 &lt; 2 &amp; <a href=\"x\">so</a>\n"), "Anna: 1 < 2 & so"); assert_eq!(plain("a < b"), "a < b"); assert_eq!(uri("/a b/è.txt"), "file:///a%20b/%C3%A8.txt"); assert_eq!(file(&uri("/a b/è%.txt")), "/a b/è%.txt");
    let v = V::R(vec![V::I(2), V::I(1), V::I(8), V::B(true), V::I(8), V::I(4), V::A("y".into(), [255u8, 0, 0, 255, 0, 255, 0, 128].map(V::Y).to_vec())]); assert_eq!(&drawn(&v).unwrap()[..4], b"\x89PNG"); assert!(drawn(&V::R(vec![V::I(900), V::I(900), V::I(3600), V::B(true), V::I(8), V::I(4), V::A("y".into(), vec![])])).is_none());
}
#[test] fn what_a_program_asks() {
    let m = Call { kind: CALL, name: "OpenFile".into(), body: vec![V::O("/h".into()), "".into(), "".into(), "Datei".into(), dict(vec![("accept_label", "_Take".into()), ("multiple", V::B(true)), ("current_folder", V::A("y".into(), b"/usr\0".map(V::Y).to_vec())), ("filters", V::A("(sa(us))".into(), vec![V::R(vec!["All".into(), V::A("(us)".into(), vec![V::R(vec![V::U(0), "*".into()])])]), V::R(vec!["Pictures".into(), V::A("(us)".into(), vec![V::R(vec![V::U(0), "*.png".into()])])])])), ("current_filter", V::R(vec!["Pictures".into(), V::A("(us)".into(), vec![])]))])], ..Default::default() };
    let q = question("OpenFile", &m); assert_eq!((q["title"].as_str(), q["yes"].as_str(), q["many"].as_bool(), q["from"].as_str(), q["filter"].as_u64()), (Some("Datei"), Some("Take"), Some(true), Some("/usr"), Some(1))); assert_eq!(q["filters"][1]["kinds"][0], "png"); assert!(q["filters"][0]["kinds"].is_null());
    assert_eq!(answer("x\npicked {\n  \"files\": [\n    \"/a b\"\n  ],\n  \"filter\": 0\n}\n")["files"][0], "/a b"); assert!(answer("nothing").is_null());
}

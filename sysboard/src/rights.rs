//! A program asks for the rights of the administrator (`pkexec`, or a service
//! that asks polkit): polkit wants the desktop to ask the person, and here is
//! the window that does. The password is checked by polkit's own helper and by
//! nobody else; it is kept no longer than the helper needs it.
use crate::board::*;
use crate::lang::{t, tf};
use bus::{dict, Bus, Msg as Call, CALL, V};
use std::collections::VecDeque;
use std::io::{BufRead, Write};
use std::process::{Command, Stdio};
use std::sync::Mutex;

const POLKIT: &str = "org.freedesktop.PolicyKit1"; const AT: &str = "/org/freedesktop/PolicyKit1/Authority"; const FACE: &str = "org.freedesktop.PolicyKit1.Authority"; const ME: &str = "/org/astraos/Agent";
const HELPER: &str = "/usr/lib/polkit-1/polkit-agent-helper-1";
const NOBODY: &str = "";
#[derive(Clone, Debug, PartialEq)]
pub enum R { Word(String), Go }
/// Somebody who waits: what for, the program, and whose password it takes.
struct Ask { call: Call, cookie: String, text: String, what: String, user: String, name: String, tries: u8 }
#[derive(Default)]
struct All { bus: Option<Bus>, wait: VecDeque<Ask>, /// the first one is on the screen
    shown: bool, word: String, wrong: bool, busy: bool, new: bool }
static ALL: Mutex<Option<All>> = Mutex::new(None);
fn with<X>(f: impl FnOnce(&mut All) -> X) -> X { f(ALL.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default)) }
fn news() { with(|a| a.new = true); crate::wake(); }

/// Tells polkit, for as long as it runs, that this desktop asks for its people.
pub fn start() { std::thread::spawn(|| loop {
    if let Ok((b, rx)) = Bus::system() {
        with(|a| a.bus = Some(b.clone())); let _ = b.hear("type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.freedesktop.PolicyKit1'"); let me = b.clone(); std::thread::spawn(move || enlist(&me));
        while let Ok(m) = rx.recv() { take(&b, m); } with(|a| { a.bus = None; a.wait.clear(); }); news();
    } std::thread::sleep(std::time::Duration::from_secs(5)); }); }
fn enlist(b: &Bus) {
    let id = std::env::var("XDG_SESSION_ID").unwrap_or_default(); if id.is_empty() { return; } let lang = tongue::which(); let lang = if lang.contains('-') { lang.replace('-', "_") } else { format!("{lang}_{}", if lang == "en" { "US".into() } else { lang.to_uppercase() }) };
    // (polkit is started by the bus when somebody calls it: that can take a moment)
    if let Err(e) = b.call_for(POLKIT, AT, FACE, "RegisterAuthenticationAgent", vec![V::R(vec!["unix-session".into(), dict(vec![("session-id", id.as_str().into())])]), format!("{lang}.UTF-8").as_str().into(), ME.into()], 25) { crate::log(&format!("rights: {e}")); }
}
fn take(b: &Bus, m: Call) {
    if m.kind != CALL { if m.name == "NameOwnerChanged" && !m.arg(2).str().is_empty() { let b = b.clone(); std::thread::spawn(move || enlist(&b)); } return; }
    // (only polkit itself may ask: anybody else could make the window say what they like)
    if m.face != "org.freedesktop.PolicyKit1.AuthenticationAgent" { return b.refuse(&m, "org.freedesktop.DBus.Error.UnknownMethod", "unknown"); }
    let b2 = b.clone(); std::thread::spawn(move || { if b2.owner(POLKIT).as_deref() != Some(m.from.as_str()) { return b2.refuse(&m, "org.freedesktop.DBus.Error.AccessDenied", "only polkit"); } match m.name.as_str() {
        "BeginAuthentication" => match question(&m) { Some(a) => { with(|x| x.wait.push_back(a)); news(); } None => b2.refuse(&m, "org.freedesktop.PolicyKit1.Error.Failed", "nobody can allow this") },
        "CancelAuthentication" => { let c = m.arg(0).str().to_string(); let off = with(|x| { let i = x.wait.iter().position(|a| a.cookie == c)?; if i == 0 { x.shown = false; } x.wait.remove(i) }); if let Some(a) = off { b2.refuse(&a.call, "org.freedesktop.PolicyKit1.Error.Cancelled", "cancelled"); } b2.answer(&m, vec![]); news(); }
        _ => b2.refuse(&m, "org.freedesktop.DBus.Error.UnknownMethod", "unknown") } });
}
/// Whose password it takes: one's own, if one may; else that of the first who may.
fn chosen(l: &[u32], me: u32) -> Option<u32> { l.iter().find(|u| **u == me).or(l.iter().find(|u| **u != 0)).or(l.first()).copied() }
fn question(m: &Call) -> Option<Ask> {
    let ids: Vec<u32> = m.arg(5).list().iter().filter(|i| i.list().first().is_some_and(|k| k.str() == "unix-user")).filter_map(|i| i.list().get(1)?.at("uid")?.num().map(|n| n as u32)).collect();
    let (uid, name) = (chosen(&ids, unsafe { libc::getuid() })?, std::fs::read_to_string("/etc/passwd").unwrap_or_default()); let f: Vec<&str> = name.lines().map(|l| l.split(':').collect::<Vec<_>>()).find(|f| f.len() > 4 && f[2].parse() == Ok(uid))?;
    let of = |k: &str| m.arg(3).at(k).map(|v| v.str().to_string()).filter(|s| !s.is_empty()).or_else(|| m.arg(3).list().iter().find_map(|e| if let V::E(n, v) = e { (n.str() == k).then(|| v.str().to_string()) } else { None })); let what = of("command_line").or_else(|| of("program")).filter(|w| !m.arg(1).str().contains(w.as_str())).unwrap_or_default();
    let full = f[4].split(',').next().unwrap_or("").to_string(); /* (root has no password here: when only that one is asked for, there is nobody who may) */ Some(Ask { cookie: m.arg(4).str().into(), text: m.arg(1).str().into(), what, user: f[0].into(), name: if uid == 0 { NOBODY.into() } else if full.is_empty() { f[0].into() } else { full }, tries: 0, call: m.clone() })
}
/// polkit's own program looks at the password and tells polkit itself what came of it.
fn check(user: &str, cookie: &str, word: &str) -> bool {
    let Ok(mut c) = Command::new(HELPER).arg(user).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { crate::log("rights: the helper of polkit is missing"); return false }; let (Some(mut i), Some(o)) = (c.stdin.take(), c.stdout.take()) else { return false };
    let _ = writeln!(i, "{cookie}"); let mut ok = false; let mut said = false;
    for l in std::io::BufReader::new(o).lines().map_while(Result::ok) { if l.starts_with("PAM_PROMPT_ECHO") { if said { break; } said = true; let _ = writeln!(i, "{word}"); let _ = i.flush(); } else if l.starts_with("SUCCESS") { ok = true; } else if l.starts_with("FAILURE") { break; } } drop(i); let _ = c.wait(); ok
}
/// The person does not want to.
pub fn no() { let off = with(|x| { if !x.shown { return None; } x.shown = false; x.word.clear(); x.wrong = false; Some((x.wait.pop_front()?, x.bus.clone()?)) }); if let Some((a, b)) = off { b.refuse(&a.call, "org.freedesktop.PolicyKit1.Error.Cancelled", "the person said no"); } news(); }
/// The word that is being written, whether the last one was wrong, whether it is being looked at, and what else the window tells.
pub fn state() -> (String, bool, bool) { with(|x| (x.word.clone(), x.wrong, x.busy)) }

/// There is no password to ask for.
pub fn nobody() -> bool { with(|x| x.shown && x.wait.front().is_some_and(|a| a.name == NOBODY)) }

impl Board {
    pub fn rights_do(&mut self, r: R) { match r {
        R::Word(w) => with(|x| x.word = w),
        R::Go if nobody() => { self.no(); self.handle(Msg::Settings("apps".into())); }
        R::Go => { let Some((user, cookie, word)) = with(|x| { if x.busy || x.word.is_empty() { return None; } let a = x.wait.front()?; let v = (a.user.clone(), a.cookie.clone(), x.word.clone()); x.busy = true; Some(v) }) else { return };
            std::thread::spawn(move || { let ok = check(&user, &cookie, &word); let end = with(|x| { x.busy = false; x.word.clear(); let a = x.wait.front_mut().filter(|a| a.cookie == cookie)?; a.tries += 1; x.wrong = !ok; if !ok && a.tries < 3 { return None; } x.wrong = false; x.shown = false; Some((x.wait.pop_front()?, x.bus.clone()?)) }); if let Some((a, b)) = end { if ok { b.answer(&a.call, vec![]); } else { b.refuse(&a.call, "org.freedesktop.PolicyKit1.Error.Failed", "the password was wrong"); } } news(); }); }
    } self.stale = true; }
    pub fn rights_tick(&mut self) {
        let (new, shown, next) = { let mut g = ALL.lock().unwrap_or_else(|e| e.into_inner()); let Some(a) = g.as_mut() else { return }; if !a.new { return; } a.new = false; let open = a.shown; if !open && !a.wait.is_empty() { a.shown = true; a.word.clear(); a.wrong = false; } (!open && a.shown, a.shown, a.wait.front().map(|a| (a.text.clone(), a.what.clone(), a.name.clone()))) }; self.stale = true;
        let ours = matches!(self.dialog.as_ref().and_then(|d| d.go.as_deref()), Some(Msg::Rights(_))); if !shown { if ours { self.dialog = None; self.about.show(false); } return; } let Some((text, what, name)) = next.filter(|_| new || !ours) else { return };
        if ours { self.dialog = None; } self.close_panels(); self.dialog = Some(crate::control::Dialog { icon: "lock-key.fill".into(), title: t("A program asks for administrator rights"), text: if name == NOBODY { t("Nobody on this computer has administrator rights. Turn them on in Settings, under Apps.") } else { format!("{text}{}{what}\n\n{}", if what.is_empty() { "" } else { "\n" }, tf("Enter the password of {} to allow this.", &name)) }, yes: t(if name == NOBODY { "Open Settings" } else { "Allow" }), red: false, go: Some(Box::new(Msg::Rights(R::Go))), or: None, only: false }); self.about.show(true); self.about.ui.focus = 0;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn whose_password() { assert_eq!((chosen(&[0, 1000, 1001], 1001), chosen(&[0, 1000], 1005), chosen(&[0], 7), chosen(&[], 7)), (Some(1001), Some(1000), Some(0), None)); }
}

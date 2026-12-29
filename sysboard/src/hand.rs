//! The phone as the mouse and the keyboard of this computer (MyAstra). It asks each time, and only the
//! person who sits here lets it in; a computer that is locked is never moved from outside.
use crate::{board::*, input::{Act, InB}, keymap::Keymap, lang::{t, tf}, near::num};
use serde_json::{json, Value};
use std::collections::HashMap;
use ui::Item;
use wire::Note;

enum Do { Act(Act), Text(String) }
#[derive(Default)]
pub struct Hand { /// the phone that moves things here now
    pub who: String, /// the one that asks, and until when
    asks: (String, f64), todo: Vec<Do>, keys: Vec<u32>, held: Vec<u8>, /// which key writes a letter on the keyboard that is chosen: its code, and whether with shift or AltGr
    map: Option<(String, HashMap<char, (u32, bool, bool)>)> }

const SHIFT: u32 = 42; const ALTGR: u32 = 100;
/// Only what one needs from a sofa: nothing that turns the computer off.
fn code(k: &str) -> Option<u32> {
    Some(match k { "enter" => 28, "backspace" => 14, "delete" => 111, "escape" => 1, "tab" => 15, "space" => 57, "up" => 103, "down" => 108, "left" => 105, "right" => 106, "home" => 102, "end" => 107, "pageup" => 104, "pagedown" => 109, "super" => 125, "f11" => 87, "play" => 164, "next" => 163, "prev" => 165, "louder" => 115, "quieter" => 114, "mute" => 113, "brighter" => 225, "darker" => 224,
        k if k.len() == 1 => { let c = k.as_bytes()[0]; [("qwertyuiop", 16), ("asdfghjkl", 30), ("zxcvbnm", 44), ("1234567890", 2)].iter().find_map(|(r, n)| r.bytes().position(|x| x == c).map(|i| n + i as u32))? } _ => return None })
}
fn held(k: &str) -> Option<u32> { Some(match k { "ctrl" => 29, "shift" => SHIFT, "alt" => 56, "super" => 125, _ => return None }) }
/// Every letter that is on this keyboard, by the shortest way to it.
fn letters(layout: &str) -> HashMap<char, (u32, bool, bool)> {
    let mut o = HashMap::new(); for (s, a) in [(false, false), (true, false), (false, true), (true, true)] { let mut k = Keymap::load(layout); if s { k.press(SHIFT, true, false); } if a { k.press(ALTGR, true, false); }
        for c in (2..14).chain(16..28).chain(30..42).chain(43..54).chain([57, 86]) { let t = k.press(c, true, false).text; k.press(c, false, false); let mut l = t.chars(); if let (Some(x), None) = (l.next(), l.next()) { if !x.is_control() { o.entry(x).or_insert((c, s, a)); } } } } o
}
/// How far something goes that a finger moves on glass: a little for small steps, much for quick ones.
fn far(x: f32, y: f32, speed: f32) -> (f32, f32) { let k = 2f32.powf((speed - 0.5) * 2.4) * (0.9 + 1.9 * (x.hypot(y) / 22.0).min(1.3)); (x * k, y * k) }

impl Hand {
    pub fn on(&self) -> bool { !self.who.is_empty() }
    pub fn asking(&self) -> bool { !self.asks.0.is_empty() }
    fn key(&mut self, c: u32, d: bool) { self.todo.push(Do::Act(Act::Key(c, d))); if d { self.keys.push(c); } else { self.keys.retain(|x| *x != c); } }
    /// What it held is let go: no button and no key stays down when the phone goes.
    fn let_go(&mut self) { for c in std::mem::take(&mut self.keys).into_iter().rev() { self.todo.push(Do::Act(Act::Key(c, false))); } for b in std::mem::take(&mut self.held) { self.todo.push(Do::Act(Act::In(InB::Button(b, false)))); } }
    fn hear(&mut self, l: &Value, speed: f32) {
        for x in l.as_array().into_iter().flatten().take(400) { let f = |i: usize| (x[i].as_f64().unwrap_or(0.0) as f32).clamp(-4000.0, 4000.0); match x[0].as_str().unwrap_or("") {
            "m" => { let (a, b) = far(f(1), f(2), speed); if a != 0.0 || b != 0.0 { self.todo.push(Do::Act(Act::Move(a, b))); } }
            "b" => { let (b, d) = (x[1].as_u64().unwrap_or(0).min(2) as u8, x[2] == true); self.held.retain(|q| *q != b); if d { self.held.push(b); } self.todo.push(Do::Act(Act::In(InB::Button(b, d)))); }
            "w" => { self.todo.push(Do::Act(Act::In(InB::Wheel(f(1) * -1.6, f(2) * -1.6, false)))); }
            "W" => self.todo.push(Do::Act(Act::In(InB::WheelEnd))),
            "k" => { let Some(c) = code(x[1].as_str().unwrap_or("")) else { continue }; let m: Vec<u32> = x[2].as_str().unwrap_or("").split('+').filter_map(held).collect(); for q in &m { self.key(*q, true); } self.key(c, true); self.key(c, false); for q in m.iter().rev() { self.key(*q, false); } }
            "t" => { let s: String = x[1].as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(2000).collect(); if !s.is_empty() { match self.todo.last_mut() { Some(Do::Text(q)) => q.push_str(&s), _ => self.todo.push(Do::Text(s)) } } }
            _ => {}
        } }
    }
}

impl Board {
    fn phone_name(&self, id: &str) -> String { self.near.phones.iter().find(|p| p["id"] == id).and_then(|p| p["name"].as_str().map(Into::into)).unwrap_or_else(|| t("Phone")) }
    fn hand_note(&mut self, title: String, text: String, buttons: Vec<Item>, stay: f32) { let id = num("hand"); self.hand_shut(); self.add_note(None, "phone", Note { id, title, text, symbol: "cursor-click.fill".into(), buttons, tap: 0, ..Default::default() }); let i = self.notes.list[0].id; if let Some(t) = self.notes.toasts.iter_mut().find(|t| t.id == i) { t.left = stay; } }
    fn hand_shut(&mut self) { let l: Vec<u64> = self.notes.list.iter().filter(|e| e.app == "phone" && e.n.id == num("hand")).map(|e| e.id).collect(); for i in l { self.notes.close(i); } }
    /// What the phone says about it: it wants to (`on`), it is let in or gone (`now`).
    pub fn hand_says(&mut self, from: &str, v: &Value) {
        if let Some(now) = v["now"].as_bool() {
            if !now { if self.hand.who == from { self.hand.who.clear(); self.hand.let_go(); self.hand_shut(); crate::wake(); } return; }
            self.hand.who = from.into(); self.hand.asks.0.clear(); if !self.free() { self.hand_end("locked"); return; } let n = self.phone_name(from); self.hand_note(tf("{} controls this computer", &n), t("Pointer and keyboard are on the phone."), vec![Item { title: t("Stop"), act: 3, ..Default::default() }], 5.0); return;
        }
        if v["on"] != true { if self.hand.asks.0 == from { self.hand.asks.0.clear(); self.hand_shut(); } return; }
        if !self.free() { self.link_do("phone.hand", json!({ "to": from, "on": false, "why": "locked" })); return; }
        if self.conf.hand { self.link_do("phone.hand", json!({ "to": from, "on": true })); return; }
        self.hand.asks = (from.into(), self.now + 60.0); let n = self.phone_name(from); let b = |s: &str, on: bool, act: u32| Item { title: t(s), on, act, ..Default::default() };
        self.hand_note(tf("{} wants to control this computer", &n), t("It will move the pointer and write here, until you stop it."), vec![b("Don't Allow", false, 2), b("Allow", true, 1)], 60.0); crate::sound::play("note");
    }
    /// A button of that notice.
    pub fn hand_tap(&mut self, act: u32) {
        let to = std::mem::take(&mut self.hand.asks.0); self.hand_shut(); match act { 1 if !to.is_empty() => self.link_do("phone.hand", json!({ "to": to, "on": true })), 3 => self.hand_end("stop"), _ if !to.is_empty() => self.link_do("phone.hand", json!({ "to": to, "on": false, "why": "no" })), _ => {} }
    }
    pub fn hand_end(&mut self, why: &str) { if self.hand.who.is_empty() { return; } let to = std::mem::take(&mut self.hand.who); self.hand.todo.clear(); self.hand.let_go(); self.hand_shut(); self.link_do("phone.hand", json!({ "to": to, "on": false, "why": why })); self.stale = true; crate::wake(); }
    pub fn hand_hears(&mut self, v: &Value) { if self.hand.on() && v["from"] == self.hand.who.as_str() && self.free() { let s = self.conf.mouse_speed; self.hand.hear(&v["l"], s); crate::wake(); } }
    /// Locked, or nobody answered: it is over.
    pub fn hand_tick(&mut self) { if self.hand.on() && !self.free() { self.hand_end("locked"); } if self.hand.asking() && (self.now > self.hand.asks.1 || !self.free()) { self.hand_tap(2); } if !self.hand.todo.is_empty() && !self.puts.iter().any(|p| !matches!(p.1, WayOut::Back)) { crate::wake(); } }
    /// What it did since the last time, as if a mouse and a keyboard had done it.
    pub fn hand_acts(&mut self) -> Vec<Act> {
        if self.hand.todo.is_empty() || self.puts.iter().any(|p| !matches!(p.1, WayOut::Back)) { return vec![]; } let l = std::mem::take(&mut self.hand.todo); let mut o = vec![]; let mut l = l.into_iter();
        while let Some(d) = l.next() { match d { Do::Act(a) => o.push(a), Do::Text(s) => {
            let k = self.conf.keys.clone(); if self.hand.map.as_ref().is_none_or(|m| m.0 != k) { self.hand.map = Some((k.clone(), letters(&k))); } let m = &self.hand.map.as_ref().unwrap().1;
            // (what this keyboard does not have, such as a word in another writing, is put there whole)
            if self.pen.on() || s.chars().any(|c| !m.contains_key(&c)) { self.put(&s); /* (the rest waits until that is there) */ self.hand.todo = l.collect(); return o; }
            for c in s.chars() { let (c, s, a) = m[&c]; if s { o.push(Act::Key(SHIFT, true)); } if a { o.push(Act::Key(ALTGR, true)); } o.push(Act::Key(c, true)); o.push(Act::Key(c, false)); if a { o.push(Act::Key(ALTGR, false)); } if s { o.push(Act::Key(SHIFT, false)); } }
        } } } o
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_phone_moves_and_writes() {
        let mut h = Hand::default(); h.hear(&json!([["m", 3, 0], ["b", 0, true], ["b", 0, false], ["k", "c", "ctrl"], ["t", "a"], ["t", "b"], ["k", "power", ""], ["w", 0, 5], ["W"]]), 0.5);
        let a: Vec<String> = h.todo.iter().map(|d| match d { Do::Act(a) => format!("{a:?}"), Do::Text(s) => s.clone() }).collect(); assert_eq!(a.len(), 10, "{a:?}"); assert!(a[0].starts_with("Move(")); assert_eq!(&a[3..8], ["Key(29, true)", "Key(46, true)", "Key(46, false)", "Key(29, false)", "ab"]);
        // whoever goes leaves nothing pressed
        h.todo.clear(); h.hear(&json!([["b", 0, true]]), 0.5); h.let_go(); assert!(matches!(h.todo.last(), Some(Do::Act(Act::In(InB::Button(0, false)))))); assert!(h.held.is_empty() && h.keys.is_empty());
        // a computer that is locked is not moved, and one that is locked meanwhile lets go
        let mut b = Board::new(1280, 800, 1.0, crate::conf::Conf::default(), true); b.setup = None; b.lock.on = false; let from = |b: &mut Board, v: Value| b.hand_says("tel", &v); from(&mut b, json!({ "on": true })); assert!(b.hand.asking()); b.hand_tap(1); from(&mut b, json!({ "now": true })); assert!(b.hand.on());
        b.hand_hears(&json!({ "from": "other", "l": [["b", 0, true]] })); assert!(b.hand_acts().is_empty()); b.hand_hears(&json!({ "from": "tel", "l": [["b", 0, true]] })); assert_eq!(b.hand_acts().len(), 1);
        b.lock_now(); b.hand_tick(); assert!(!b.hand.on()); assert_eq!(b.hand_acts().len(), 1); b.hand_hears(&json!({ "from": "tel", "l": [["b", 0, true]] })); assert!(b.hand_acts().is_empty()); from(&mut b, json!({ "on": true })); assert!(!b.hand.asking());
        let m = letters("us"); assert_eq!(m[&'a'], (30, false, false)); assert_eq!(m[&'A'], (30, true, false)); assert_eq!(m[&' '].0, 57); let m = letters("it"); assert_eq!(m[&'è'].1, false); assert!(m[&'@'].2);
    }
}

//! A computer whose keyboard and mouse do nothing cannot be asked why. So the
//! first meeting (and the stick) says it by itself: when nothing to type or
//! point with is found, or nothing comes from it for long, a sheet shows what
//! the system sees of the computer, to be photographed. Whoever types or moves
//! the mouse never meets it, unless they ask for it where the networks are.
use crate::board::*;
use crate::lang::t;
use gfx::{hex, rect, white, Lay, Rec, Style};
use serde_json::Value;
use sysanim::{Anim, Spring};

/// When the first question is due, when a computer counts as mute, how often the sheet is renewed.
const FIRST: f32 = 12.0;
const MUTE: f32 = 150.0;
const AGAIN: f32 = 6.0;
pub struct Parts { t: f32, next: f32, touched: bool, asked: bool, by_hand: bool, lines: Vec<String>, on: bool, a: Anim, told: bool }
impl Default for Parts { fn default() -> Parts { Parts { t: 0.0, next: 0.0, touched: false, asked: false, by_hand: false, lines: vec![], on: false, a: Anim::at(0.0), told: false } } }
#[cfg(test)]
impl Parts { pub fn on(&self) -> bool { self.on } }
impl Board {
    /// Somebody typed, or moved the mouse. true: that closed the sheet, and does nothing else.
    pub fn parts_touch(&mut self, i: &In) -> bool {
        let p = &mut self.parts; p.touched = true; if !p.on { return false; } let go = !p.by_hand || matches!(i, In::Button(_, true) | In::Key(_, true)); if go { p.on = false; p.a.set_with(0.0, Spring::new(0.35, 1.0)); self.stale = true; } true
    }
    /// A driver that failed is left out by the kernel, and the rest goes on. Whoever
    /// misses the device is told once, when the desktop has been there for a moment.
    fn parts_left_out(&mut self) {
        self.parts.told = true; if self.host.demo { return; } let s = std::fs::read_to_string("/proc/driver/failed").unwrap_or_default();
        if careful(&s) { self.notify_own("warning.fill", &t("astraOS started carefully"), &t("The last start stopped, so this one goes without graphics acceleration and sound, and perhaps more. Open Settings › General › About this computer to see the hardware report.")); return; }
        if !left_out(&s) { return; }
        self.notify_own("warning.fill", &t("Some hardware is not in use"), &t("A driver stopped working, so astraOS started without it. Open Settings › General › About this computer to see the hardware report."));
    }
    pub fn parts_show(&mut self) { let p = &mut self.parts; p.by_hand = true; p.on = true; p.a.set_with(1.0, Spring::new(0.42, 0.95)); self.parts_ask(); self.stale = true; }
    fn parts_ask(&mut self) {
        let p = &mut self.parts; if p.asked { return; } p.asked = true; let tx = self.host.tx.clone(); let demo = self.host.demo;
        self.host.job(move || { let r = if demo { Ok(serde_json::json!({ "hands": false, "lines": std::env::var("ASTRA_DEMO_PARTS").unwrap_or("astraOS, FreeTNU\nno xHCI controller\nnetwork: no card is used".into()).lines().collect::<Vec<_>>() })) } else { crate::host::root("parts", Value::Null) }; let _ = tx.send((0, 25, r)); crate::wake(); });
    }
    pub fn parts_say(&mut self, r: Result<Value, String>) {
        let p = &mut self.parts; p.asked = false; let Ok(v) = r else { return }; p.lines = v["lines"].as_array().into_iter().flatten().filter_map(|l| l.as_str().map(String::from)).collect(); self.stale = true;
        if !p.touched && !p.on && !p.lines.is_empty() && (v["hands"] != true || p.t >= MUTE) { p.on = true; p.by_hand = false; p.a.set_with(1.0, Spring::new(0.6, 1.0)); }
    }
    pub fn parts_tick(&mut self, dt: f32) -> bool {
        let first = self.setup.is_some(); let p = &mut self.parts; let go = p.a.tick(dt); p.t += dt; if !first && !p.on { if !p.told && p.t > 20.0 && !self.lock.on { self.parts_left_out(); } return go; } if p.on || !p.touched { p.next += dt; let due = if p.on { AGAIN } else if p.t < MUTE { FIRST } else { AGAIN }; if p.next >= due { p.next = 0.0; if !self.host.demo || p.on { self.parts_ask(); } } } go
    }
    pub fn parts_draw(&mut self, c: &mut Rec) {
        let p = &self.parts; let k = p.a.val().clamp(0.0, 1.0); if k < 0.004 { return; } let (w, h) = (self.w, self.h);
        c.with(|c| {
            c.fade(k); c.fill(rect(0.0, 0.0, w, h), 0.0, hex(0x0c0c0e).with_a(0.985)); let m = 44.0f32.min(w * 0.04); let lay = |x: f32| Lay { width: x, ..Default::default() };
            let a = gfx::text(&t("Hardware report"), &Style::new(24.0, 650), &lay(w - 2.0 * m)); c.text(&a, m, m, white(1.0));
            let b = gfx::text(&t(if p.by_hand { "Take a photo of this page and send it to us. Press any key to close it." } else { "No keyboard or mouse has answered yet. Take a photo of this page and send it to us; it closes as soon as you type or move the mouse." }), &Style::new(14.5, 450), &lay(w - 2.0 * m)); c.text(&b, m, m + a.h + 6.0, white(0.72));
            let top = m + a.h + b.h + 26.0; let room = h - top - m; let n = p.lines.len().max(1); let two = n as f32 * 17.0 > room && w > 1100.0; let cols = if two { 2 } else { 1 }; let per = n.div_ceil(cols); let size = (room / per as f32 / 1.36).clamp(8.5, 13.0); let step = size * 1.36; let cw = (w - 2.0 * m - (cols - 1) as f32 * 28.0) / cols as f32;
            for (i, l) in p.lines.iter().enumerate() { let y = top + (i % per) as f32 * step; if y + step > h - m * 0.4 { continue; } let x = m + (i / per) as f32 * (cw + 28.0); let s = gfx::text(l, &Style { mono: true, ..Style::new(size, 450) }, &Lay { width: cw, lines: 1, ..Default::default() }); c.text(&s, x, y, white(0.92)); }
        });
    }
}
/// Is a device among it (and not only a program that was ended)?
fn left_out(s: &str) -> bool { s.lines().any(|l| l.contains("going on without it")) }
/// Has the kernel started without what most often makes a computer stop (its laststop.rs)?
fn careful(s: &str) -> bool { s.lines().any(|l| l.contains("careful start ")) }
#[cfg(test)]
mod tests {
    use crate::{board::{Board, In}, conf::Conf};
    use serde_json::json;
    fn new() -> Board { let mut b = Board::new(1440, 900, 1.0, Conf::default(), true); b.start_setup(); b }
    #[test] fn it_comes_by_itself_only_where_nobody_can_type() {
        let say = |hands: bool| Ok(json!({ "hands": hands, "lines": ["one", "two"] }));
        let mut b = new(); b.parts_say(say(true)); assert!(!b.parts.on(), "a keyboard is there: nothing to report"); b.parts_say(say(false)); assert!(b.parts.on()); b.input(In::Move(5.0, 5.0)); assert!(!b.parts.on(), "the mouse works after all"); b.parts_say(say(false)); assert!(!b.parts.on(), "and it does not come back");
        let mut b = new(); for _ in 0..200 { b.parts_tick(1.0); } b.parts_say(say(true)); assert!(b.parts.on(), "a keyboard is there and says nothing for minutes");
    }
    #[test] fn what_was_left_out() { assert!(super::left_out("em0 failed, going on without it: KASSERT (k+1 k+2)\n")); assert!(!super::left_out("")); assert!(!super::left_out("tar failed, the program is ended: x\n")); }
    #[test] fn a_careful_start() { assert!(super::careful("the last start stopped after 3 s (0.5.24): x\ncareful start 1: without graphics driver, sound\n")); assert!(!super::careful("the last start stopped after 3 s (0.5.24, careful): x\n")); }
    #[test] fn asked_for() { let mut b = new(); b.input(In::Move(5.0, 5.0)); b.parts_show(); assert!(b.parts.on()); b.input(In::Move(9.0, 9.0)); assert!(b.parts.on(), "it stays while the mouse moves"); b.input(In::Button(0, true)); assert!(!b.parts.on()); }
}

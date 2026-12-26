//! For eyes, ears and hands that need something else: a closer look at the
//! screen, a pointer that is easy to find, other colours, one key at a time,
//! and what is chosen read aloud.
use crate::{board::Board, lang::t};
use gfx::{rect, white, Rec};
use sysanim::{Anim, Spring};

/// So much closer at the most.
const MOST: f32 = 12.0;
pub struct Eyes { /// how much closer everything is
    pub zoom: Anim, last: f32, /// how much of the other colours, and which they are
    mix: Anim, kind: u8, /// a message lights up the screen
    flash: Anim, /// the pointer grows while it is shaken
    big: Anim, turns: Vec<(f64, f32)>, way: f32, far: f32, /// Shift, Ctrl, Alt, Super: 1 for the next key, 2 until it is pressed again
    pub stuck: [u8; 4], chips: Anim, shown: [u8; 4], reads: u32 }
impl Eyes {
    pub fn new() -> Eyes { let s = Spring::new(0.34, 0.92); Eyes { zoom: Anim::at(1.0).with(s), last: 2.0, mix: Anim::at(0.0).with(s), kind: 0, flash: Anim::at(0.0), big: Anim::at(1.0).with(Spring::new(0.3, 0.8)), turns: vec![], way: 0.0, far: 0.0, stuck: [0; 4], chips: Anim::at(0.0).with(Spring::new(0.3, 0.8)), shown: [0; 4], reads: 0 } }
    pub fn tick(&mut self, dt: f32, now: f64) -> bool {
        if self.big.goal() > 1.0 { let rests = self.turns.last().is_none_or(|t| now - t.0 > 0.45); if rests { self.big.set(1.0); self.turns.clear(); } else { ui::later(0.1); } }
        let s = self.stuck != [0; 4]; if s { self.shown = self.stuck; } self.chips.set(s as u8 as f32); self.zoom.tick(dt) | self.mix.tick(dt) | self.flash.tick(dt) | self.big.tick(dt) | self.chips.tick(dt)
    }
    pub fn near(&self) -> bool { self.zoom.val() > 1.002 }
    /// Shaken: it turns around several times within a second, and each time goes some way.
    fn shaken(&mut self, dx: f32, now: f64) {
        if dx == 0.0 { return; } if dx.signum() != self.way { if self.far > 70.0 { self.turns.push((now, self.far)); } self.way = dx.signum(); self.far = 0.0; } self.far += dx.abs(); self.turns.retain(|t| now - t.0 < 0.9); if self.turns.len() >= 4 { self.big.set(3.0); }
    }
}
fn kind(s: &str) -> u8 { match s { "gray" => 1, "red" => 2, "green" => 3, "blue" => 4, "invert" => 5, "strong" => 6, _ => 0 } }

impl Board {
    /// How large the pointer is drawn (in steps: each is a picture of its own).
    pub fn pointer_size(&self) -> f32 { (self.conf.pointer.clamp(1.0, 4.0) * self.eyes.big.val().clamp(1.0, 3.2) * 8.0).round() / 8.0 }
    pub fn eyes_moved(&mut self, x: f32, _y: f32) { if self.conf.shake && self.grab == crate::board::Grab::None { let dx = x - self.mouse[0]; let now = self.now; self.eyes.shaken(dx, now); } if self.eyes.near() { self.dirty = true; } }
    /// Closer (above 1), further away (below), or as it was before (0).
    pub fn closer(&mut self, k: f32) {
        let z = self.eyes.zoom.goal(); let to = if k == 0.0 { if z > 1.0 { self.eyes.last = z; 1.0 } else { self.eyes.last.max(1.5) } } else { (z * k).clamp(1.0, MOST) }; let to = if to < 1.04 { 1.0 } else { to }; if to > 1.0 { self.eyes.last = to; } self.eyes.zoom.set(to); self.dirty = true;
    }
    pub fn eyes_look(&mut self) { let k = kind(&self.conf.filter); if k != 0 { self.eyes.kind = k; } self.eyes.mix.set(if k == 0 { 0.0 } else { self.conf.filter_how.clamp(0.1, 1.0) }); if !self.conf.zoom { self.eyes.zoom.set(1.0); } if !self.conf.sticky { self.eyes.stuck = [0; 4]; } }
    pub fn eyes_flash(&mut self) { if self.conf.flash { self.eyes.flash.snap(0.75); self.eyes.flash.set_with(0.0, Spring::new(0.7, 1.0)); self.dirty = true; } }
    /// Over everything: which keys are held, the light of a message, and the other colours.
    pub fn eyes_draw(&mut self, c: &mut Rec) {
        let full = rect(0.0, 0.0, self.w, self.h); let th = self.theme; let a = self.eyes.chips.val().clamp(0.0, 1.0);
        if a > 0.004 { let mut x = self.w - 16.0; for (i, s) in ["arrow-fat-up", "caret-up", "option", "command"].iter().enumerate().rev() { let k = self.eyes.shown[i]; if k == 0 { continue; } x -= 46.0; let r = rect(x, crate::bar::H + 12.0 - 20.0 * (1.0 - a), 40.0, 40.0); c.with(|c| { c.fade(a); c.glass(r, [12.0; 4], th.look(ui::Glass::Panel)); c.shadow(r, 12.0, 14.0, 5.0, gfx::black(0.3), true); c.ring(r, 12.0, if k == 2 { 2.0 } else { 1.0 }, if k == 2 { th.accent.into() } else { th.rim() }); c.symbol(&format!("{s}{}", if k == 2 { ".fill" } else { ".bold" }), rect(r.cx() - 10.0, r.cy() - 10.0, 20.0, 20.0), if k == 2 { th.accent } else { th.tone(ui::Tone::Text) }); }); } }
        let f = self.eyes.flash.val(); if f > 0.004 { c.fill(full, 0.0, white(f.clamp(0.0, 1.0))); }
        let m = self.eyes.mix.val(); if m > 0.004 && self.eyes.kind != 0 { c.glass(full, [0.0; 4], gfx::Look::filter(self.eyes.kind, m)); }
    }
    /// Closer and further away, and reading aloud: these work everywhere.
    pub fn eyes_key(&mut self, k: &ui::Key) -> bool {
        let n = k.name.as_str(); if k.alt && !k.cmd && n == "escape" && self.free() { self.read_aloud(); return true; } if !(self.conf.zoom && self.mods[2] && k.alt) { return false; }
        match n { "=" | "+" => self.closer(1.35), "-" | "_" => self.closer(1.0 / 1.35), "0" | "8" => if !k.repeat { self.closer(0.0) }, _ => return false } true
    }
    /// What is chosen in the window in front is read aloud; once more: silence.
    pub fn read_aloud(&mut self) {
        if self.eyes.reads != 0 && self.miria.heard.lock().unwrap().run == self.eyes.reads { self.hush(); return; }
        let s = match self.top() { Some(i) => self.wins[i].ui.chosen(), None => None }; let s = s.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| self.clip.clone()); self.read_out(&s);
    }
    pub fn hush(&mut self) { self.eyes.reads = 0; self.brain_stop(); }
    pub fn read_out(&mut self, s: &str) {
        let s: String = s.trim().chars().take(20_000).collect(); if s.is_empty() { return; } if self.host.demo { self.said.push(format!("aloud: {s}")); return; }
        // (in the voice of its own language, if that is here)
        let own = self.conf.lang.clone(); let Some(l) = crate::talk::guess(&s.chars().take(800).collect::<String>(), &own).map(String::from).into_iter().chain([own]).find(|l| crate::models::voice(l).is_some()) else { let (a, b) = (t("The voice is not installed"), t("Reading aloud requires an additional download, available in Settings > Miria.")); self.notify_own("speaker-high.fill", &a, &b); return; };
        self.brain_stop(); let sh = self.miria.heard.clone(); let run = sh.lock().unwrap().run; self.eyes.reads = run; self.host.job(move || { crate::voice::say(&s, &l, &sh, run); let mut g = sh.lock().unwrap(); if g.run == run { g.run += 1; } });
    }
}
#[cfg(test)]
mod tests {
    use crate::board::{Board, In};
    fn board() -> Board { let mut b = Board::new(1440, 900, 1.0, crate::conf::Conf { done: true, ..Default::default() }, true); b.setup = None; b }
    #[test] fn closer_and_back() {
        let mut b = board(); b.input(In::Move(300.0, 200.0)); b.closer(2.0); for _ in 0..200 { b.tick(1.0 / 60.0); } assert!((b.eyes.zoom.val() - 2.0).abs() < 0.01); b.closer(0.0); for _ in 0..200 { b.tick(1.0 / 60.0); } assert!(!b.eyes.near()); b.closer(0.0); assert_eq!(b.eyes.zoom.goal(), 2.0); for _ in 0..90 { b.closer(1.4); } assert!(b.eyes.zoom.goal() <= super::MOST);
    }
    #[test] fn a_shaken_pointer_grows() {
        let mut b = board(); b.input(In::Move(300.0, 200.0)); let mut go = |shake: bool| { for i in 0..60 { let x = if shake { 300.0 + 40.0 * ((i % 8) as f32 - 4.0).abs() } else { 300.0 + 4.0 * i as f32 }; b.input(In::Move(x, 200.0)); b.tick(1.0 / 60.0); } b.pointer_size() }; assert_eq!(go(false), 1.0); assert!(go(true) > 2.0); for _ in 0..6 { go(false); } assert_eq!(go(false), 1.0);
    }
    #[test] fn grey_is_grey() {
        let mut b = board(); b.conf.filter = "gray".into(); b.eyes_look(); for _ in 0..200 { b.tick(1.0 / 60.0); } b.dirty = true; b.frame(); assert!(b.screen.px().iter().step_by(977).all(|p| { let v = [p >> 16 & 255, p >> 8 & 255, p & 255]; v.iter().max().unwrap() - v.iter().min().unwrap() <= 1 }));
    }
}

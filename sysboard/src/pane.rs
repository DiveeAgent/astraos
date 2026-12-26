//! A part of the desktop that is made of views: what is pressed in it
//! becomes a message for the board.
use crate::board::Msg;
use gfx::{rect, Rec, Rect};
use sysanim::{Anim, Spring};
use ui::{Out, Theme, Ui, Val, View};

pub enum H { M(Msg), B(fn(bool) -> Msg), N(fn(f64) -> Msg), S(fn(String) -> Msg), Ks(String, fn(String, String) -> Msg) }
#[derive(Default)]
pub struct Acts(pub Vec<H>);
impl Acts {
    fn put(&mut self, h: H) -> u32 { self.0.push(h); self.0.len() as u32 }
    pub fn on(&mut self, m: Msg) -> u32 { self.put(H::M(m)) }
    pub fn flag(&mut self, f: fn(bool) -> Msg) -> u32 { self.put(H::B(f)) }
    pub fn num(&mut self, f: fn(f64) -> Msg) -> u32 { self.put(H::N(f)) }
    pub fn text(&mut self, f: fn(String) -> Msg) -> u32 { self.put(H::S(f)) }
    pub fn text_of(&mut self, k: &str, f: fn(String, String) -> Msg) -> u32 { self.put(H::Ks(k.into(), f)) }
    pub fn msg(&self, act: u32, v: Val) -> Option<Msg> { Some(match (self.0.get((act as usize).checked_sub(1)?)?, v) { (H::M(m), _) => m.clone(), (H::B(f), Val::Bool(b)) => f(b), (H::N(f), Val::Num(n)) => f(n), (H::S(f), Val::Str(s) | Val::Drop(s)) => f(s), (H::Ks(k, f), Val::Str(s)) => f(k.clone(), s), _ => return None }) }
}
pub struct Pane { pub ui: Ui, pub acts: Acts, pub open: Anim, pub r: Rect, /// how it comes: from where it slides, how small it begins
    pub from: [f32; 2], pub small: f32, pub pivot: [f32; 2], pub shown: bool, set: bool }
impl Pane {
    pub fn new(t: Theme) -> Pane { Pane { ui: Ui::new(100.0, 100.0, t), acts: Acts::default(), open: Anim::at(0.0).with(Spring::new(0.4, 0.74)), r: Rect::default(), from: [0.0, 0.0], small: 0.92, pivot: [0.5, 0.5], shown: false, set: false } }
    pub fn slide(mut self, x: f32, y: f32) -> Pane { self.from = [x, y]; self.small = 1.0; self }
    pub fn grow(mut self, k: f32, px: f32, py: f32) -> Pane { self.small = k; self.pivot = [px, py]; self }
    pub fn spring(mut self, s: Spring) -> Pane { self.open.spring = s; self }
    pub fn show(&mut self, on: bool) { if on != self.shown { self.shown = on; if on { self.set = false; /* what it showed the last time does not come along, however late the first picture is */ if self.open.val() < 0.05 { self.ui.root = None; } } self.open.set_with(on as u8 as f32, if on { self.open.spring } else { Spring::new(0.24, 1.0) }); } }
    /// Away at once, with nothing of it left on the screen.
    pub fn gone(&mut self) { self.shown = false; self.open.snap(0.0); }
    pub fn there(&self) -> bool { self.shown || self.open.moving }
    pub fn view(&mut self, r: Rect, f: impl FnOnce(&mut Acts) -> View) { let mut a = Acts::default(); let v = f(&mut a); self.acts = a; let first = !self.set; if first && self.open.val() < 0.05 { self.ui.root = None; } self.set = true; self.ui.resize(r.w, r.h, !first); self.ui.set(v); self.r = r; }
    pub fn tick(&mut self, dt: f32) -> bool { let a = self.open.tick(dt); if !self.there() { return a; } self.ui.tick(dt) | a }
    pub fn draw(&mut self, rec: &mut Rec) {
        if !self.there() { return; } let t = self.open.val(); let k = t.clamp(0.0, 1.0); let r = self.r; let keep = rec.fluid;
        rec.with(|c| { c.shift(r.x + self.from[0] * (1.0 - t), r.y + self.from[1] * (1.0 - t)); let z = self.small + (1.0 - self.small) * t; if (z - 1.0).abs() > 0.0005 { c.zoom(z, r.w * self.pivot[0], r.h * self.pivot[1]); } if self.from == [0.0; 2] || self.small != 1.0 { c.fade((k * 1.5).min(1.0)); } c.fluid = keep || self.open.moving; self.ui.draw(c, None); }); rec.fluid = keep;
    }
    pub fn has(&self, x: f32, y: f32) -> bool { self.shown && self.ui.over_any(x - self.r.x, y - self.r.y) }
    /// What was done in it since the last time.
    pub fn take(&mut self) -> (Vec<Msg>, Vec<Out>) { let mut m = vec![]; let mut o = vec![]; for x in std::mem::take(&mut self.ui.out) { match x { Out::Event(e) => m.extend(self.acts.msg(e.act, e.val)), x => o.push(x) } } (m, o) }
}
#[allow(unused)]
pub fn zero() -> Rect { rect(0.0, 0.0, 0.0, 0.0) }

//! A window: where it is, how it moves, and the surface its content is
//! painted on.
use crate::frame::Frame;
use gfx::{rect, Image, Rec, Rect, Region, Renderer};
use std::sync::Arc;
use sysanim::{Anim, Motion, Spring};
use ui::{Behind, Theme, Ui, View};
use wire::Spec;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Owner { /// a window of the board itself
    Own(u8), Client(u32, u32), Way(u32) }
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Fit { #[default] Free, All, Left, Right, Top, Bottom, TopLeft, TopRight, BottomLeft, BottomRight, Full }

pub struct Win {
    pub id: u32, pub gen: u32, pub owner: Owner, pub app: String, pub title: String, pub spec: Spec, pub ui: Ui, pub acts: crate::pane::Acts,
    pub r: Rect, pub at: Motion<4>, pub open: Anim, pub dying: bool, pub min: bool, pub down: Anim, pub focus: Anim, pub lift: Anim, pub old: Option<Rect>, pub fit: Fit, pub space: i32, /// stays over the others, on every desktop
    pub above: bool, /// by which name its place is kept
    pub stay: String, /// where it waits while another app has the desk
    pub little_at: crate::aside::Little, /// made little: how it was before (place, smallest size, whether it was above)
    pub little: Option<(Rect, (f32, f32), bool)>, /// when it came to the front: the largest has the keys
    pub turn: u64, pub ready: bool, /// the glass under the three buttons: there while something lies below them
    /// the newest picture of a film that was drawn here
    films: u64, pub veil: Anim, pub lights: Anim, /// which of the three is held, how deep, and how it is pulled
    pub hold: (u8, Anim, sysanim::Gel), pub age: f32,
    pub img: Option<Arc<Image>>, rend: Renderer, pub behind: Vec<Behind>, pub damage: Region, px: (i32, i32), theme: Theme,
    /// a program that draws itself: its surfaces
    pub way: Option<crate::win::Way>,
}
/// One surface of a program that draws itself: which part of the picture, and
/// where it lies in the window.
#[derive(Clone)]
pub struct Layer { pub img: Arc<Image>, pub src: Rect, pub dst: Rect }
/// `frame`: who draws the bar with the three buttons.
/// `pops`: menus and the like, which may reach beyond the window.
/// `mist`, `fog`: where what is behind the window and behind its menus is blurred, and how round that is.
#[derive(Clone, Default)]
pub struct Way { pub frame: Frame, pub layers: Vec<Layer>, pub pops: Vec<Layer>, pub damage: Vec<(u64, Region)>, pub size: (f32, f32), pub mist: Vec<(Rect, f32)>, pub fog: Vec<(Rect, f32)> }
pub const RADIUS: f32 = 14.0;

impl Win {
    pub fn new(id: u32, owner: Owner, app: &str, spec: Spec, r: Rect, theme: Theme) -> Win {
        let mut open = Anim::at(0.0).with(Spring::new(0.42, 0.72)); open.set(0.0);
        Win { id, gen: 0, owner, app: app.into(), title: spec.title.clone(), ui: Ui::plain(r.w, r.h, theme), acts: Default::default(), spec, r, at: Motion::new(r.arr()).with(Spring::new(0.42, 0.76)).eps(0.05), open, dying: false, min: false, down: Anim::at(0.0).with(Spring::new(0.46, 0.86)), focus: Anim::at(0.0).with(Spring::SMOOTH), lift: Anim::at(0.0).with(Spring::new(0.3, 0.7)), old: None, fit: Fit::Free, space: 0, above: false, stay: String::new(), little_at: Default::default(), little: None, turn: 0, ready: false, films: 0, veil: Anim::at(0.0).with(Spring::new(0.3, 0.8)), lights: Anim::at(0.0).with(Spring::QUICK), hold: (0, Anim::at(0.0), Default::default()), age: 0.0, img: None, rend: Renderer::fast(), behind: vec![], damage: Region::default(), px: (0, 0), theme, way: None }
    }
    /// The first content is there: now it may appear.
    pub fn show(&mut self, v: View) { self.ui.set(v); self.appear(); }
    pub fn appear(&mut self) { if !self.ready { self.ready = true; self.open.set(1.0); } }
    pub fn close(&mut self) { if !self.dying { self.dying = true; self.open.set_with(0.0, Spring::new(0.24, 1.0)); } }
    pub fn go(&mut self, r: Rect) { self.r = r; self.at.go_with(r.arr(), Spring::new(0.42, 0.76)); }
    pub fn put(&mut self, r: Rect) { self.r = r; self.at.jump(r.arr()); }
    pub fn seen(&self) -> bool { self.ready && !self.min && !self.dying }
    pub fn tick(&mut self, dt: f32) -> bool { self.age += dt; if self.way.is_none() && self.ready && self.lit() { let v = (self.ui.under(46.0, 26.0) > 3.0) as u8 as f32; if self.veil.goal() != v { self.veil.set(v); } } self.at.tick(dt) | self.little_at.tick(dt) | self.open.tick(dt) | self.down.tick(dt) | self.focus.tick(dt) | self.lift.tick(dt) | self.lights.tick(dt) | self.veil.tick(dt) | self.hold.1.tick(dt) | self.hold.2.tick(dt) | (self.way.is_none() && self.ready && self.ui.tick(dt)) }
    /// What was painted is lost: once more from the beginning.
    pub fn anew(&mut self) { self.img = None; self.rend.forget(); self.px = (0, 0); self.ui.dirty = true; }
    /// Paint the content, if it has changed. true: the surface is new.
    pub fn paint(&mut self, scale: f32, theme: Theme) -> bool {
        if self.way.is_some() || !self.ready { return !self.damage.is_empty(); }
        if theme != self.theme { self.theme = theme; self.ui.retheme(theme); }
        // it is laid out anew while it grows: nothing is ever stretched
        let (w, h) = (((self.at.x[2] * scale).round() as i32).max(8), ((self.at.x[3] * scale).round() as i32).max(8));
        self.ui.resize(w as f32 / scale, h as f32 / scale, false); if (w, h) == self.px && !self.ui.dirty { return false; }
        // (a little larger than needed: so it is not made anew at every step)
        let room = |v: i32| (v + 127) / 128 * 128; let fits = self.img.as_ref().is_some_and(|i| i.w >= w && i.h >= h && i.w <= room(w) + 256 && i.h <= room(h) + 256);
        if !fits { self.img = Some(Image::bare(room(w), room(h))); self.rend.forget(); } let img = self.img.clone().unwrap();
        let mut rec = Rec::fast(w, h, scale); let mut b = vec![]; self.ui.draw(&mut rec, Some(&mut b)); if (w, h) != self.px { self.rend.forget(); } self.px = (w, h); self.behind = b;
        let also = gfx::assets::films(&mut self.films); let d = self.rend.draw(&rec.list, &img, &also, true); for r in d.0 { self.damage.add(r); } !self.damage.is_empty()
    }
    /// A program that has the whole screen and does not take its size (a game made for a smaller one, one
    /// that has not answered) is shown as large as it goes, in the middle: how much larger, and where it begins.
    pub fn seat(&self) -> Option<(f32, f32, f32)> {
        let (w, h) = self.way.as_ref().filter(|_| self.fit == Fit::Full)?.size; if w < 1.0 || h < 1.0 || (self.r.w - w).abs() < 1.6 && (self.r.h - h).abs() < 1.6 { return None; }
        let k = (self.r.w / w).min(self.r.h / h); Some((k, (self.r.w - w * k) / 2.0, (self.r.h - h * k) / 2.0))
    }
    pub fn size_px(&self) -> (f32, f32) { match &self.way { Some(w) => w.size, None => (self.px.0 as f32, self.px.1 as f32) } }
    pub fn src(&self) -> Rect { match &self.way { Some(w) => rect(0.0, 0.0, w.size.0, w.size.1), None => rect(0.0, 0.0, self.px.0 as f32, self.px.1 as f32) } }
    pub fn now(&self) -> Rect { Rect::from(self.at.x) }
    pub fn radius(&self) -> f32 { if self.fit == Fit::Full { 0.0 } else { RADIUS } }
    /// Does the board draw the three buttons?
    pub fn lit(&self) -> bool { !self.spec.bare && self.fit != Fit::Full && self.way.as_ref().is_none_or(|w| w.frame != Frame::Own) }
    /// How far down the middle of the three buttons is, and how much of the program's own bar lies under a cloth of ours.
    pub fn line(&self) -> f32 { match self.way.as_ref().map(|w| w.frame) { Some(Frame::Bar) => 17.0, Some(Frame::Over { line, .. }) => line, _ => 26.0 } }
    pub fn hides(&self) -> f32 { match self.way.as_ref().map(|w| w.frame) { Some(Frame::Over { hide, .. }) if self.fit != Fit::Full => hide, _ => 0.0 } }
    /// A press there is one on the bar, not on what the program has under it.
    pub fn on_cloth(&self, x: f32, y: f32) -> bool { let h = self.hides(); h > 0.0 && (0.0..h).contains(&x) && (0.0..2.0 * self.line()).contains(&y) }
    pub fn lights_at(&self, x: f32, y: f32) -> Option<u8> { if !self.lit() { return None; } crate::board::lights_at(x, y + 26.0 - self.line()) }
    /// Room at the top that belongs to the frame (only programs that do not
    /// draw one themselves). Who has the whole screen has all of it.
    pub fn top(&self) -> f32 { if self.fit != Fit::Full && self.way.as_ref().is_some_and(|w| w.frame == Frame::Bar) { 34.0 } else { 0.0 } }
}

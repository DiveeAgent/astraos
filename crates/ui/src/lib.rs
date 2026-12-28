//! The toolkit: a window says what it shows (`view`), and this keeps it,
//! moves it, draws it, and tells what the user does with it.
pub mod qr;
pub mod code;
pub mod draw;
pub mod edit;
pub mod kit;
pub mod node;
pub mod theme;
pub mod view;
pub use draw::Behind;
pub use kit::*;
pub use theme::Theme;
pub use view::*;

use gfx::{rect, Rec, Rect};
use node::{Ex, Node};
use sysanim::{Gel, Scroller, Speed, Spring};

#[derive(Clone, Default, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Key { pub name: String, pub text: String, pub cmd: bool, pub ctrl: bool, pub alt: bool, pub shift: bool, pub repeat: bool }
impl Key {
    pub fn combo(&self) -> String { format!("{}{}{}{}{}", if self.cmd { "cmd+" } else { "" }, if self.ctrl && !self.cmd { "ctrl+" } else { "" }, if self.alt { "alt+" } else { "" }, if self.shift && self.name.len() > 1 || self.shift && (self.cmd || self.ctrl || self.alt) { "shift+" } else { "" }, self.name) }
    pub fn plain(name: &str) -> Key { Key { name: name.into(), ..Default::default() } }
}
/// What comes out: for the app, or for the system around the window.
#[derive(Clone, Debug, PartialEq)]
pub enum Out { Event(Event), Menu(Vec<Item>, Rect, bool), Copy(String), Paste, Drag(String, Rect), Drop(Act), /// to be read aloud
    Say(String) }
/// What the menu of a text field does; the text itself sees to it (`text_do`), the app hears nothing of it.
pub const SAY: Act = u32::MAX - 10; pub const CUT: Act = u32::MAX - 9; pub const COPY: Act = u32::MAX - 8; pub const PASTE: Act = u32::MAX - 7; pub const ALL: Act = u32::MAX - 6; pub const UNDO: Act = u32::MAX - 5; pub const REDO: Act = u32::MAX - 4;
pub fn is_text(a: Act) -> bool { (SAY..=REDO).contains(&a) }
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Cursor { #[default] Arrow, Hand, Text, Grab, Grabbing, Wait, Cross, EastWest, NorthSouth }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Grab { None, Term(u32), Tap(u32, [f32; 2]), Slide(u32), Segment(u32), Edit(u32, u8), Bar(u32, f32), Pull(u32, [f32; 2]) }

pub struct Ui { /// written in the letters of the desktop itself (`gfx::Letters`)
    pub round: bool, rest: f32, met: u32, known: Vec<u64>, pub root: Option<Node>, pub w: f32, pub h: f32, pub theme: Theme, pub out: Vec<Out>, ids: u32, hover: Vec<u32>, grab: Grab, pub focus: u32, /// another window is in front: nobody writes here, and no caret is seen
    pub back: bool, ring: bool, pub mouse: Option<[f32; 2]>, now: f64, last: (f64, [f32; 2], u8), pub dirty: bool, still: f32, tipped: bool, pan: Option<u32>, speed: Speed, arrived: u32, waits: bool, /// something is moving
    pub busy: bool, /// the last press of the right button found something that has a menu
    pub menued: bool, seen: bool, fit: [u16; 2], /// since when the text cursor has been left alone, and how much of it was seen last
    beat: f64, lit: f32 }

thread_local! { static PASSED: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) }; static LATER: std::cell::Cell<f32> = const { std::cell::Cell::new(f32::MAX) }; }
/// Time went by in which nothing was drawn (and no `tick` came).
pub fn pass(dt: f32) { PASSED.with(|p| p.set(p.get() + dt as f64)); }
/// Nothing moves now, but something will in `s` seconds.
pub fn later(s: f32) { LATER.with(|l| l.set(l.get().min(s.max(0.001)))); }
/// How soon somebody wants to be asked again; asked once per picture.
pub fn soon() -> f32 { LATER.with(|l| l.replace(f32::MAX)) }
/// The text cursor `t` seconds after the last key: how much of it is seen, and
/// how long that stays so (None: it is changing). It is still most of the time,
/// so that a window with a text field in it costs nothing, and stays on for
/// good when nobody has written for a while.
fn lit(t: f32) -> (f32, Option<f32>) {
    let p = t - 0.55; if p < 0.0 { return (1.0, Some(-p)); } if t > 20.0 { return (1.0, None); } let p = p % 1.15; let soft = |k: f32| k * k * (3.0 - 2.0 * k);
    if p < 0.16 { (1.0 - soft(p / 0.16), None) } else if p < 0.5 { (0.0, Some(0.5 - p)) } else if p < 0.62 { (soft((p - 0.5) / 0.12), None) } else { (1.0, Some(1.15 - p)) }
}

impl Ui {
    pub fn new(w: f32, h: f32, theme: Theme) -> Ui { Ui::with(w, h, theme, gfx::Letters::now()) }
    fn with(w: f32, h: f32, theme: Theme, round: bool) -> Ui { let theme = Theme { quiet: !round, ..theme }; Ui { round, rest: 0.0, met: 0, known: vec![], root: None, w, h, theme, out: vec![], ids: 0, hover: vec![], grab: Grab::None, focus: 0, back: false, ring: false, mouse: None, now: 0.0, last: (-9.0, [0.0; 2], 0), dirty: true, still: 0.0, tipped: false, pan: None, speed: Speed::default(), arrived: 0, waits: false, busy: false, menued: false, seen: false, fit: [0; 2], beat: 0.0, lit: 1.0 } }
    /// For windows and apps, whatever the letters around are.
    pub fn plain(w: f32, h: f32, theme: Theme) -> Ui { Ui::with(w, h, theme, false) }
    pub fn set(&mut self, v: View) { let _l = gfx::Letters::round(self.round);
        let ch = match &mut self.root { Some(r) if std::mem::discriminant(&r.kind) == std::mem::discriminant(&v.kind) => r.update(v, &mut self.ids), r => { *r = Some(Node::new(v, &mut self.ids, false)); true } };
        if ch { self.place(self.seen); self.autofocus(); }
    }
    fn place(&mut self, anim: bool) { let (w, h) = (self.w, self.h); if let Some(r) = &mut self.root { r.place(rect(0.0, 0.0, w, h), anim); } self.waits |= gfx::assets::missed(); self.dirty = true; self.term_fit(); }
    fn term_fit(&mut self) { fn f(n: &Node) -> Option<(Act, [u16; 2])> { if let Kind::Term { size, fit, .. } = &n.kind { let c = gfx::text("0", &gfx::Style { mono: true, lead: 1.35, ..gfx::Style::new(*size, 400) }, &Default::default()); return Some((*fit, [((n.r.w - n.m.pad[0] - n.m.pad[2]) / c.w) as u16, ((n.r.h - n.m.pad[1] - n.m.pad[3]) / c.h) as u16])); } n.kids.iter().find_map(f) } if let Some((a, s)) = self.root.as_ref().and_then(f) { if s != self.fit { self.fit = s; self.emit(a, Val::Pt(s[0] as f32, s[1] as f32)); } } }
    /// The natural size, no larger than this.
    pub fn wants(&mut self, w: f32, h: f32) -> [f32; 2] { let _l = gfx::Letters::round(self.round); let s = self.root.as_mut().map_or([0.0; 2], |r| r.measure([w, h])); self.waits |= gfx::assets::missed(); s }
    pub fn resize(&mut self, w: f32, h: f32, anim: bool) { let _l = gfx::Letters::round(self.round); if (w, h) != (self.w, self.h) || !self.seen { self.w = w; self.h = h; self.place(anim); } }
    pub fn retheme(&mut self, t: Theme) { let t = Theme { quiet: !self.round, ..t }; if t != self.theme { self.theme = t; self.dirty = true; } }
    fn emit(&mut self, act: Act, val: Val) { if act != 0 { self.out.push(Out::Event(Event { act, val })); } }
    fn autofocus(&mut self) {
        fn find(n: &Node, fresh: bool) -> Option<u32> { if n.gone { return None; } if n.m.focus && (fresh || n.tr.goal() == 1.0) { return Some(writes(n).unwrap_or(n.id)); } n.kids.iter().rev().find_map(|k| find(k, fresh)) }
        // one that has just appeared comes first; one that was only made anew, because things around it moved, has not
        fn new(n: &Node, after: u32, known: &[u64]) -> Option<u32> { if n.gone { return None; } if n.m.focus && !(n.m.key != 0 && known.contains(&n.m.key)) { let i = writes(n).unwrap_or(n.id); if i.max(n.id) > after { return Some(i); } } n.kids.iter().rev().find_map(|k| new(k, after, known)) }
        fn keys(n: &Node, v: &mut Vec<u64>) { if n.gone { return; } if n.m.focus && n.m.key != 0 { v.push(n.m.key); } for k in &n.kids { keys(k, v); } }
        let mut now = vec![]; if let Some(r) = &self.root { keys(r, &mut now); } let known = std::mem::replace(&mut self.known, now);
        let after = std::mem::replace(&mut self.met, self.ids); if let Some(i) = self.root.as_ref().and_then(|r| new(r, after, &known)) { self.focus = i; return; }
        let there = self.root.as_mut().is_some_and(|r| r.find(self.focus).is_some_and(|n| !n.gone && matches!(n.kind, Kind::Field { .. } | Kind::Editor { .. }))) || self.root.as_ref().and_then(|r| find(r, true)).is_none() && self.focus != 0 && self.root.as_mut().is_some_and(|r| r.find(self.focus).is_some_and(|n| !n.gone)); if !there { self.focus = self.root.as_ref().and_then(|r| find(r, true)).unwrap_or(0); }
    }
    pub fn focus_key(&mut self, key: u64) { fn f(n: &Node, k: u64) -> Option<u32> { if n.m.key == k && !n.gone { return Some(writes(n).unwrap_or(n.id)); } n.kids.iter().find_map(|c| f(c, k)) } if let Some(i) = self.root.as_ref().and_then(|r| f(r, key)) { self.focus = i; self.dirty = true; } }

    /// Let time pass. true: it has to be drawn.
    pub fn tick(&mut self, dt: f32) -> bool { let _l = gfx::Letters::round(self.round);
        self.now += dt as f64; self.busy = self.root.as_mut().is_some_and(|r| r.tick(dt)); let mut go = self.busy;
        let a = gfx::assets::arrived(); if a != self.arrived { self.arrived = a; if self.waits { self.waits = false; if let Some(r) = &mut self.root { forget(r); } self.place(true); } }
        // what was written is told once the fingers rest
        let mut told = vec![]; if let Some(r) = &mut self.root { tell(r, &mut told); } for (a, s) in told { self.emit(a, Val::Str(s)); }
        let mut seen = vec![]; if let Some(r) = self.root.as_mut().filter(|r| r.shows) { shown(r, rect(0.0, 0.0, self.w, self.h), &mut seen); } for (a, v) in seen { self.emit(a, v); }
        if self.focus != 0 && !self.back {
            let at = self.now + PASSED.with(|p| p.get()); let n = self.root.as_mut().and_then(|r| r.find(self.focus)); let on = n.is_some_and(|n| match (&n.kind, &n.ex) { (Kind::Field { .. } | Kind::Editor { .. }, Ex::Edit(e)) => { if e.blink <= dt * 1.5 { self.beat = at; } !e.has_sel() } (Kind::Term { .. }, _) => true, _ => false });
            if on { let t = (at - self.beat) as f32; let (a, rest) = lit(t); /* (in a few steps: more of them nobody sees, and each is a picture) */ let a = (a * 6.0).round() / 6.0; if a != self.lit { self.lit = a; go = true; } match rest { Some(s) => later(s), None => if t <= 20.0 { later(0.03) } } }
        }
        self.still += dt; if self.still > 0.7 && !self.tipped { self.tipped = true; go |= self.tip().is_some(); }
        let d = go || self.dirty; if d { self.dirty = true; } d
    }
    /// The words that explain what lies under the pointer.
    pub fn tip(&self) -> Option<(String, Rect)> { if !self.tipped || self.grab != Grab::None { return None; } let r = self.root.as_ref()?; let id = *self.hover.iter().rev().find(|i| find(r, **i).is_some_and(|n| !n.m.tip.is_empty()))?; Some((find(r, id)?.m.tip.clone(), r.where_is(id)?)) }
    pub fn draw(&mut self, rec: &mut Rec, behind: Option<&mut Vec<Behind>>) { let _l = gfx::Letters::round(self.round);
        self.dirty = false; let live = self.seen; self.seen = true; rec.fluid = self.busy || rec.fluid; let Some(r) = &mut self.root else { return };
        let mut c = draw::Cx { t: self.theme, rec, behind, mouse: self.mouse, org: [0.0; 2], focus: self.focus, ring: self.ring, now: (self.now % 3600.0) as f32, waits: false, live, gel: None, apart: None, lit: if self.back { 0.0 } else { self.lit }, over: false }; r.draw(&mut c); self.waits |= c.waits; if self.waits && gfx::assets::arrived() != self.arrived { self.arrived = u32::MAX; }
    }

    fn path(&self, x: f32, y: f32) -> Vec<u32> { let mut p = vec![]; if let Some(r) = &self.root { hit(r, x, y, &mut p); } p }
    /// Is there something here that takes a click? (Otherwise the window can
    /// be moved by it.)
    pub fn takes(&self, x: f32, y: f32) -> bool { let Some(r) = &self.root else { return false }; self.path(x, y).iter().any(|i| find(r, *i).is_some_and(|n| !n.m.bar && (n.m.tap != 0 || n.m.twice != 0 || !n.m.menu.is_empty() || n.m.drag.is_some() || matches!(n.kind, Kind::Toggle { .. } | Kind::Check { .. } | Kind::Slider { .. } | Kind::Segment { .. } | Kind::Field { .. } | Kind::Editor { .. } | Kind::Term { .. })))) }
    /// The window was taken here, but not moved: a tab in its title is pressed by that.
    pub fn tapped(&mut self, x: f32, y: f32) { if self.root.as_ref().is_some_and(|r| self.path(x, y).iter().any(|i| find(r, *i).is_some_and(|n| n.m.bar && n.m.tap != 0))) { self.down(x, y, 0, false); self.up(x, y); } }
    pub fn over_any(&self, x: f32, y: f32) -> bool { !self.path(x, y).is_empty() }
    fn enter(&mut self, p: Vec<u32>) {
        if p == self.hover { return; } let old = std::mem::replace(&mut self.hover, p); let Some(r) = &mut self.root else { return }; let mut out = vec![];
        for i in &old { if !self.hover.contains(i) { if let Some(n) = r.find(*i) { n.hover.set(0.0); if n.m.over != 0 { out.push((n.m.over, Val::Bool(false))); } } } }
        for i in &self.hover { if !old.contains(i) { if let Some(n) = r.find(*i) { n.hover.set(1.0); if n.m.over != 0 { out.push((n.m.over, Val::Bool(true))); } } } }
        for (a, v) in out { self.emit(a, v); } if self.tipped { self.dirty = true; } self.still = 0.0; self.tipped = false;
    }
    pub fn leave(&mut self) { if self.mouse.take().is_some() { if self.grab == Grab::None { self.enter(vec![]); } self.dirty = true; } }
    pub fn moved(&mut self, x: f32, y: f32) { let _l = gfx::Letters::round(self.round);
        self.mouse = Some([x, y]); let p = self.path(x, y); let light = self.root.as_ref().is_some_and(|r| p.iter().any(|i| find(r, *i).is_some_and(|n| n.m.light || n.m.moved != 0))); if light { self.dirty = true; let m: Vec<(Act, Val)> = self.root.as_ref().map(|r| p.iter().filter_map(|i| find(r, *i).filter(|n| n.m.moved != 0).and_then(|n| r.where_is(*i).map(|w| (n.m.moved, Val::Pt(x - w.x, y - w.y))))).collect()).unwrap_or_default(); for (a, v) in m { self.emit(a, v); } }
        match self.grab {
            Grab::None => self.enter(p),
            Grab::Tap(id, from) => { let inside = p.contains(&id); let Some(r) = &mut self.root else { return }; let at = r.where_is(id); if let Some(n) = r.find(id) { let near = inside || at.is_some_and(|w| w.inset(-34.0).has(x, y)); if n.m.bar { return; } if near { n.press.down(); } else if n.press.goal() > 0.5 { n.press.set_with(0.0, Gel::UP); } let (dx, dy) = (x - from[0], y - from[1]); if let Kind::Toggle { on, .. } = &n.kind { let to = if dx.abs() > 9.0 { dx > 0.0 } else { *on }; n.val.set(to as u8 as f32); n.gel.reach(dx, dy * 0.6, 7.0); } else if let Some(w) = at { n.gel.pull(dx, dy, w.w, w.h); } self.dirty = true; if (x - from[0]).hypot(y - from[1]) > 7.0 { if let (Some(d), Some(at)) = (n.m.drag.clone(), at) { n.press.set(0.0); n.gel.free(); self.grab = Grab::None; self.out.push(Out::Drag(d, at)); } } } }
            Grab::Pull(id, from) => self.pull(id, from, x, y, 1),
            Grab::Term(id) => self.pick(id, 'm', x, y), Grab::Slide(id) => self.slide(id, x, y, false), Grab::Segment(id) => self.seg(id, x, y), Grab::Edit(id, how) => self.select(id, x, y, how),
            Grab::Bar(id, off) => { let Some(r) = &mut self.root else { return }; let Some(w) = r.where_is(id) else { return }; if let Some(n) = r.find(id) { if let (Ex::Scroll(s), Kind::Scroll { across, .. }) = (&mut n.ex, &n.kind) { let (p, page) = if *across { (x - w.x, w.w) } else { (y - w.y, w.h) }; let l = (page * page / (page + s.s.max)).max(28.0); let k = ((p - off) / (page - l).max(1.0)).clamp(0.0, 1.0) * s.s.max; s.s.jump(k); s.s.idle = 0.0; s.s.moving = true; } } self.dirty = true; }
        }
    }
    fn pull(&mut self, id: u32, from: [f32; 2], x: f32, y: f32, how: u8) { let Some((a, w)) = self.root.as_ref().and_then(|r| Some((find(r, id)?.m.pull, r.where_is(id)?))) else { return }; self.emit(a, Val::Pull([x - w.x, y - w.y, x - from[0], y - from[1]], how)); self.dirty = true; }
    fn slide(&mut self, id: u32, x: f32, y: f32, first: bool) {
        let Some(r) = &mut self.root else { return }; let Some(w) = r.where_is(id) else { return }; let Some(n) = r.find(id) else { return }; let Kind::Slider { v, act, up, fat, marks, .. } = &mut n.kind else { return };
        let k = if *up { 1.0 - (y - w.y) / w.h } else if *fat { (x - w.x) / w.w } else { (x - w.x - 10.0) / (w.w - 20.0) }.clamp(0.0, 1.0); let k = k.clamp(0.0, 1.0); let k = if *marks > 1 { (k * (*marks - 1) as f32).round() / (*marks - 1) as f32 } else { k };
        { let g = &mut n.gel; let past = |p: f32, n: f32| if p < 0.0 { p } else { (p - n).max(0.0) }; let (dx, dy) = (past(x - w.x, w.w), past(y - w.y, w.h)); let s = if *up { [dx * 0.25, dy] } else { [dx, dy * 0.25] }; g.reach(s[0], s[1], 16.0); self.dirty = true; } if (*v - k).abs() < 0.0005 && !first { return; } *v = k; let a = *act; n.val.set_with(k, if first || *marks > 1 { Spring::new(0.3, 0.72) } else { Spring::new(0.1, 1.0) }); self.emit(a, Val::Num(k as f64)); self.dirty = true;
    }
    fn seg(&mut self, id: u32, x: f32, y: f32) { let Some(r) = &mut self.root else { return }; let Some(w) = r.where_is(id) else { return }; let Some(n) = r.find(id) else { return }; { let past = |p: f32, n: f32| if p < 0.0 { p } else { (p - n).max(0.0) }; n.gel.reach(past(x - w.x, w.w), past(y - w.y, w.h) * 0.5, 9.0); self.dirty = true; } let Kind::Segment { items, sel, act } = &mut n.kind else { return }; let k = crate::node::cells(items, w.w - 6.0).iter().rposition(|c| x - w.x - 3.0 >= c[0]).unwrap_or(0) as u16; if k != *sel { *sel = k; n.val.set(k as f32); let a = *act; self.emit(a, Val::Num(k as f64)); } }
    fn select(&mut self, id: u32, x: f32, y: f32, how: u8) {
        let Some(r) = &mut self.root else { return }; let Some(w) = r.where_is(id) else { return }; let Some(n) = r.find(id) else { return }; let pad = n.m.pad; let first = how & 128 != 0;
        let (bx, by) = match &n.kind { Kind::Field { bare, center, secret, .. } => { let Ex::Edit(e) = &n.ex else { return }; let (l, tw) = (if *bare { 0.0 } else { 11.0 }, e.lines.first().map_or(0.0, |l| l.t.w)); if *secret { return; } let room = w.w - pad[0] - pad[2] - 2.0 * l; (x - w.x - pad[0] - l + e.scroll.x[0] - if *center { ((room - tw) / 2.0).max(0.0) } else { 0.0 }, 1.0) } Kind::Editor { numbers, grow, .. } => { let Ex::Edit(e) = &n.ex else { return }; let (side, top) = node::editor_edge(*grow); (x - w.x - pad[0] - side - if *numbers { 44.0 } else { 0.0 } + e.scroll.x[0], y - w.y - pad[1] - top + e.scroll.x[1]) } _ => return };
        if let Ex::Edit(e) = &mut n.ex { if how & 127 == 1 && first && e.many && e.tick(bx, by) { self.grab = Grab::None; self.dirty = true; return; } let at = e.hit(bx, by); match how & 127 { 2 if first => e.word(at), 3 if first => e.line(at), 4 if { let p = e.place(at); (p.0 - bx).abs() < 14.0 && by > p.1 - 3.0 && by < p.1 + p.2 + 3.0 } => e.word(at), 2 | 3 => {} _ => e.go_to(at, !first) } e.goal = None; } self.dirty = true;
    }
    /// The button goes down. `n`: 0 left, 1 right.
    pub fn down(&mut self, x: f32, y: f32, button: u8, shift: bool) { let _l = gfx::Letters::round(self.round);
        self.moved(x, y); self.ring = false; self.tipped = false; self.still = 0.0; let near = (x - self.last.1[0]).hypot(y - self.last.1[1]) < 6.0 && self.now - self.last.0 < 0.42; let clicks = if near { self.last.2 % 3 + 1 } else { 1 }; self.last = (self.now, [x, y], clicks);
        let p = self.path(x, y); let Some(r) = &mut self.root else { return }; let mut focus = 0;
        if button == 1 { self.menued = true; for i in p.iter().rev() { if let Some(n) = find(r, *i) { if n.m.alt != 0 { let a = n.m.alt; let o = self.origin(*i); self.emit(a, Val::Pt(x - o[0], y - o[1])); return; } if !n.m.ctx.is_empty() { let m = n.m.ctx.clone(); self.out.push(Out::Menu(m, rect(x, y, 0.0, 0.0), true)); return; } if matches!(n.kind, Kind::Field { .. } | Kind::Editor { .. } | Kind::Term { .. }) { return self.text_menu(*i, x, y); } } } self.menued = false; return; }
        for i in p.iter().rev() {
            let w = r.where_is(*i).unwrap_or_default(); let Some(n) = r.find(*i) else { continue }; let id = *i;
            match &n.kind {
                Kind::Toggle { .. } | Kind::Check { .. } => { n.press.down(); self.grab = Grab::Tap(id, [x, y]); break; }
                Kind::Slider { .. } => { n.press.down(); self.grab = Grab::Slide(id); self.slide(id, x, y, true); break; }
                Kind::Segment { .. } => { n.press.down(); self.grab = Grab::Segment(id); self.seg(id, x, y); break; }
                Kind::Editor { .. } if matches!(&n.ex, Ex::Edit(e) if e.hint.as_ref().is_some_and(|h| h.r.has(x, y))) => { focus = id; if let Ex::Edit(e) = &mut n.ex { if let Some(h) = &mut e.hint { let i = h.top + ((y - h.r.y - 5.0) / edit::HINT_H).max(0.0) as usize; if i < h.list.len() && i < h.top + edit::HINTS { h.sel = i; e.take_hint(); } } } self.place(true); break; }
                Kind::Field { .. } | Kind::Editor { .. } => { focus = id; self.grab = Grab::Edit(id, clicks); self.select(id, x, y, if shift { clicks } else { clicks | 128 }); break; }
                Kind::Term { .. } => { focus = id; self.grab = Grab::Term(id); self.pick(id, 'd', x, y); break; }
                Kind::Scroll { across, bar: true, .. } if !*across && x > w.right() - 13.0 => if let Ex::Scroll(s) = &mut n.ex { if s.s.max > 1.0 { let page = w.h; let l = (page * page / (page + s.s.max)).max(28.0); let at = s.s.at / s.s.max * (page - l); let q = y - w.y; let off = if q >= at && q <= at + l { q - at } else { l / 2.0 }; n.press.set(1.0); self.grab = Grab::Bar(id, off); self.moved(x, y); break; } },
                Kind::Scroll { .. } => if let Ex::Scroll(s) = &mut n.ex { if s.s.moving { s.s.release(0.0); } },
                _ => {}
            }
            if n.m.pull != 0 { if n.m.tap != 0 { n.press.down(); } self.grab = Grab::Pull(id, [x, y]); self.pull(id, [x, y], x, y, 0); if self.focus != 0 { focus = self.focus; } break; }
            if n.m.tap != 0 || n.m.twice != 0 || !n.m.menu.is_empty() || n.m.drag.is_some() { if !n.m.bar { n.press.down(); } self.grab = Grab::Tap(id, [x, y]); if !n.m.menu.is_empty() { let m = n.m.menu.clone(); self.out.push(Out::Menu(m, w, false)); } if self.focus != 0 { focus = self.focus; } break; }
        }
        if focus != self.focus { self.blur(); self.focus = focus; } self.dirty = true;
    }
    /// The menu of a text field: for what is chosen, or for the word that was hit.
    fn text_menu(&mut self, id: u32, x: f32, y: f32) {
        if self.focus != id { self.blur(); self.focus = id; } let (mut sel, mut secret, mut some, mut undo, mut redo, mut term) = (false, false, false, false, false, false);
        // (what is chosen stays, if it was hit; otherwise the word below the pointer is chosen)
        let old = self.editing(id).map_or((0, 0), |e| (e.from, e.at)); self.select(id, x, y, 1 | 128); let at = self.editing(id).map_or(0, |e| e.at);
        if old.0 != old.1 && at >= old.0.min(old.1) && at <= old.0.max(old.1) { if let Some(e) = self.editing(id) { (e.from, e.at) = old; } } else { self.select(id, x, y, 4 | 128); }
        if let Some(n) = self.root.as_mut().and_then(|r| r.find(id)) { term = matches!(n.kind, Kind::Term { .. }); secret = matches!(n.kind, Kind::Field { secret: true, .. }); if let Ex::Edit(e) = &mut n.ex { if e.has_sel() && e.selected().trim().is_empty() { let a = e.at; e.go_to(a, false); } sel = e.has_sel(); some = !e.s.is_empty(); (undo, redo) = e.can(); } }
        let i = |t: &str, a: Act, s: &str, k: &str, off: bool| item(t, a).sym(s).keys(k).off(off); let mut v = vec![];
        if term { v.extend([i("Copy", COPY, "copy", "cmd+shift+c", false), i("Paste", PASTE, "clipboard-text", "cmd+shift+v", false)]); } else { if undo || redo { v.extend([i("Undo", UNDO, "arrow-u-up-left", "cmd+z", !undo), i("Redo", REDO, "arrow-u-up-right", "cmd+shift+z", !redo), line()]); } v.extend([i("Cut", CUT, "scissors", "cmd+x", !sel || secret), i("Copy", COPY, "copy", "cmd+c", !sel || secret), i("Paste", PASTE, "clipboard-text", "cmd+v", false), line(), i("Select All", ALL, "selection-all", "cmd+a", !some)]); if sel && !secret { v.extend([line(), i("Read Aloud", SAY, "speaker-high", "alt+escape", false)]); } }
        self.out.push(Out::Menu(v, rect(x, y, 0.0, 0.0), true)); self.dirty = true;
    }
    fn editing(&mut self, id: u32) -> Option<&mut edit::Edit> { match &mut self.root.as_mut()?.find(id)?.ex { Ex::Edit(e) => Some(e), _ => None } }
    /// Something was chosen in the menu of a text field.
    pub fn text_do(&mut self, a: Act) { let _l = gfx::Letters::round(self.round);
        if a == SAY { if let Some(s) = self.chosen() { self.out.push(Out::Say(s)); } return; }
        let term = self.root.as_mut().and_then(|r| r.find(self.focus)).is_some_and(|n| matches!(n.kind, Kind::Term { .. })); let (n, shift) = match a { CUT => ("x", false), COPY => ("c", term), PASTE => ("v", term), ALL => ("a", false), UNDO => ("z", false), REDO => ("z", true), _ => return };
        self.key(&Key { name: n.into(), cmd: !term, ctrl: term, shift, ..Default::default() });
    }
    /// The words that are chosen where one writes.
    pub fn chosen(&mut self) -> Option<String> { let _l = gfx::Letters::round(self.round); let n = self.root.as_mut()?.find(self.focus)?; if matches!(n.kind, Kind::Field { secret: true, .. }) { return None; } match &n.ex { Ex::Edit(e) if e.has_sel() => Some(e.selected().to_string()), _ => None } }
    fn blur(&mut self) { let mut t = vec![]; if let Some(n) = self.root.as_mut().and_then(|r| r.find(self.focus)) { if let Ex::Edit(e) = &mut n.ex { if e.changed { e.quiet = 9.0; } e.hint = None; if matches!(n.kind, Kind::Field { .. }) { e.from = e.at; } } tell(n, &mut t); } for (a, s) in t { self.emit(a, Val::Str(s)); } }
    /// What was pressed is let go, and nothing comes of it.
    pub fn cancel(&mut self) { let g = std::mem::replace(&mut self.grab, Grab::None); if let Grab::Tap(i, _) | Grab::Slide(i) | Grab::Segment(i) | Grab::Pull(i, _) = g { if let Some(n) = self.root.as_mut().and_then(|r| r.find(i)) { n.press.up(); n.gel.free(); } } self.dirty = true; }
    /// Where a view begins, in the window.
    fn origin(&self, id: u32) -> [f32; 2] { self.root.as_ref().and_then(|r| r.where_is(id)).map_or([0.0; 2], |w| [w.x, w.y]) }
    pub fn up(&mut self, x: f32, y: f32) { let _l = gfx::Letters::round(self.round);
        let g = std::mem::replace(&mut self.grab, Grab::None); if let Grab::Term(id) = g { self.pick(id, 'u', x, y); } if let Grab::Pull(id, from) = g { self.pull(id, from, x, y, 2); if (x - from[0]).hypot(y - from[1]) < 5.0 { if let Some(a) = self.root.as_ref().and_then(|r| find(r, id)).map(|n| n.m.tap).filter(|a| *a != 0) { let o = self.origin(id); self.emit(a, Val::Pt(x - o[0], y - o[1])); } } } let p = self.path(x, y); let clicks = self.last.2; self.dirty = true;
        let id = match g { Grab::Tap(i, _) | Grab::Slide(i) | Grab::Segment(i) | Grab::Bar(i, _) | Grab::Pull(i, _) => i, _ => 0 }; let mut out = vec![]; let mut linked = 0; let o = self.origin(id); let mut hit = false;
        if let Some(n) = self.root.as_mut().and_then(|r| r.find(id)) {
            n.press.up(); n.gel.free(); hit = matches!(g, Grab::Tap(..)) && p.contains(&id); let pulled = if let (Grab::Tap(_, f), Kind::Toggle { on, .. }) = (g, &n.kind) { let dx = x - f[0]; if dx.abs() > 9.0 { Some((dx > 0.0) != *on) } else { None } } else { None };
            if let (Grab::Tap(..), true, false) = (g, pulled.unwrap_or(p.contains(&id)), n.gone) {
                match &mut n.kind { Kind::Toggle { on, act } | Kind::Check { on, act, .. } => { *on = !*on; out.push((*act, Val::Bool(*on))); n.val.set(*on as u8 as f32); } Kind::Text(t) if !t.links.is_empty() => linked = n.m.tap, _ => { if clicks == 2 && n.m.twice != 0 { out.push((n.m.twice, Val::None)); } else if n.m.tap != 0 { out.push((n.m.tap, Val::Pt(x - o[0], y - o[1]))); } } }
            }
        }
        if hit { if let Some(r) = self.root.as_mut().filter(|r| find(r, id).is_some_and(|n| !n.m.bar)) { r.ripple(id); } }
        for (a, v) in out { self.emit(a, v); } if linked != 0 { if let Some(u) = self.root.as_ref().and_then(|r| link(r, id, x, y)) { self.emit(linked, Val::Str(u)); } } if self.mouse.is_some() { self.enter(p); } else { self.enter(vec![]); }
    }
    /// Letters of a terminal are chosen with the pointer.
    fn pick(&mut self, id: u32, what: char, x: f32, y: f32) { let Some(r) = &mut self.root else { return }; let Some(w) = r.where_is(id) else { return }; let Some(n) = r.find(id) else { return }; if let Kind::Term { act, size, .. } = &n.kind { let (a, c) = (*act, term_cell(*size)); let p = n.m.pad; self.emit(a, Val::Str(format!("\0{what} {} {}", ((x - w.x - p[0]) / c[0]).floor(), ((y - w.y - p[1]) / c[1]).floor()))); } }
    /// The place where another program's picture is shown, if it is; it is drawn anew.
    pub fn live(&mut self, name: &str) -> Option<[f32; 2]> { fn f(n: &Node, s: &str) -> Option<[f32; 2]> { if let Kind::Image { src, .. } = &n.kind { if src.strip_prefix("live:") == Some(s) { return Some([n.r.w - n.m.pad[0] - n.m.pad[2], n.r.h - n.m.pad[1] - n.m.pad[3]]); } } n.kids.iter().find_map(|k| f(k, s)) } let r = self.root.as_ref().and_then(|r| f(r, name)); if r.is_some() { self.dirty = true; } r }
    /// Everything that is written here, to see what is not translated.
    /// Texts that do not fit where they are shown: cut off with "…", or broken in the middle of a word.
    pub fn short(&self) -> Vec<String> { let _l = gfx::Letters::round(self.round);
        fn f(n: &Node, o: &mut Vec<String>) {
            match (&n.kind, &n.ex) {
                (Kind::Text(k), node::Ex::Text(x)) => if let Some(t) = &x.t { if t.cut || node::broken(t, &k.s) { o.push(k.s.clone()); } },
                (Kind::Segment { items, .. }, _) => { let c = node::cells(items, n.r.w - 6.0); for (i, c) in items.iter().zip(c) { if !i.starts_with("symbol:") && node::segment_w(i) - 24.0 > c[1] { o.push(i.clone()); } } }
                _ => {}
            }
            for k in &n.kids { f(k, o); }
        }
        let mut o = vec![]; if let Some(r) = &self.root { f(r, &mut o); } o
    }
    pub fn says(&self) -> Vec<String> { fn f(n: &Node, o: &mut Vec<String>) { match &n.kind { Kind::Text(t) => o.push(t.s.clone()), Kind::Field { hint, .. } => o.push(hint.clone()), Kind::Segment { items, .. } => o.extend(items.iter().cloned()), _ => {} } if !n.m.tip.is_empty() { o.push(n.m.tip.clone()); } for k in &n.kids { f(k, o); } } let mut o = vec![]; if let Some(r) = &self.root { f(r, &mut o); } o }
    pub fn grabbed(&self) -> bool { self.grab != Grab::None }
    fn scroller(&mut self, x: f32, y: f32, across: bool, d: f32) -> Option<u32> {
        let p = self.path(x, y); let r = self.root.as_mut()?; let mut any = None;
        for i in p.iter().rev() { if let Some(n) = r.find(*i) { if let Kind::Term { .. } = n.kind { return Some(*i); } if let (Ex::Edit(e), Kind::Editor { .. }) = (&n.ex, &n.kind) { if if across { matches!(n.kind, Kind::Editor { grow: 0, mono: true, .. }) } else { e.height > n.r.h + 1.0 } { return Some(*i); } } if let (Ex::Scroll(s), Kind::Scroll { across: a, .. }) = (&n.ex, &n.kind) { if *a == across && s.s.max > 0.5 { if any.is_none() { any = Some(*i); } if (d < 0.0 && s.s.at > 0.5) || (d > 0.0 && s.s.at < s.s.max - 0.5) { return Some(*i); } } } } } any
    }
    /// How far what is shown at this place has been moved up: more than 0, and something lies under the edge.
    /// (A list may lie in another: the one inside stands still while the one around it moves.)
    pub fn under(&mut self, x: f32, y: f32) -> f32 { let p = self.path(x, y); let Some(r) = self.root.as_mut() else { return 0.0 }; p.iter().filter_map(|i| r.find(*i).and_then(|n| match (&n.ex, &n.kind) { (Ex::Scroll(s), Kind::Scroll { across: false, .. }) => Some(s.s.at), (Ex::Edit(e), Kind::Editor { .. }) => Some(e.scroll.to[1]), _ => None })).fold(0.0, f32::max) }
    /// Two fingers move, or a wheel turns (`step`). true: something scrolls.
    pub fn wheel(&mut self, x: f32, y: f32, dx: f32, dy: f32, step: bool) -> bool { let _l = gfx::Letters::round(self.round);
        if self.pan.is_none() { let p = self.path(x, y); let at = self.root.as_ref().and_then(|r| p.iter().rev().find_map(|i| find(r, *i).filter(|n| n.m.wheel != 0).and_then(|n| r.where_is(*i).map(|w| (n.m.wheel, w))))); if let Some((a, w)) = at { self.emit(a, Val::Pull([x - w.x, y - w.y, dx, dy], 1)); return true; } }
        let across = dx.abs() > dy.abs(); let d = if across { dx } else { dy }; let id = match self.pan { Some(i) if !step => Some(i), _ => { self.speed.reset(); self.scroller(x, y, across, d).or_else(|| if step { self.scroller(x, y, true, d) } else { None }) } }; let Some(id) = id else { return false }; if !step { self.pan = Some(id); }
        self.dirty = true; let now = self.now as f32; let s = &mut self.speed; let p = s.get(now); let _ = p; self.last.0 = -9.0;
        let term = self.root.as_mut().and_then(|r| r.find(id)).and_then(|n| if let Kind::Term { act, size, .. } = &n.kind { Some((*act, term_cell(*size)[1])) } else { None }); if let Some((a, h)) = term { self.rest += d / h; let k = self.rest.trunc(); if k != 0.0 { self.rest -= k; self.emit(a, Val::Num(-k as f64)); } return true; }
        if let Some(n) = self.root.as_mut().and_then(|r| r.find(id)) { match &mut n.ex { Ex::Scroll(s) => { if step { s.s.wheel(d); } else { s.s.drag(d); let at = s.sp; let _ = at; s.sp.add(now, s.s.at, 0.0); } } Ex::Edit(e) => { let most = (e.height + if matches!(n.kind, Kind::Editor { grow: 1.., .. }) || e.height <= n.r.h + 1.0 { 0.0 } else { 40.0 } - n.r.h).max(0.0); let g = [(e.scroll.to[0] + if step { 0.0 } else { dx }).max(0.0), (e.scroll.to[1] + dy).clamp(0.0, most)]; if step { e.scroll.go(g) } else { e.scroll.jump(g) } e.blink = 0.06; } _ => {} } }
        if let Some([x, y]) = self.mouse { let p = self.path(x, y); if self.grab == Grab::None { self.enter(p); } } true
    }
    /// The fingers leave: it glides on.
    pub fn wheel_end(&mut self) { let now = self.now as f32; if let Some(n) = self.pan.take().and_then(|i| self.root.as_mut().and_then(|r| r.find(i))) { if let Ex::Scroll(s) = &mut n.ex { let v = s.sp.get(now)[0]; s.sp.reset(); s.s.release(v); } } self.dirty = true; }
    pub fn scroll_state(&mut self, id: u32) -> Option<&mut Scroller> { match self.root.as_mut()?.find(id).map(|n| &mut n.ex) { Some(Ex::Scroll(s)) => Some(&mut s.s), _ => None } }

    /// A key. true: somebody took it.
    pub fn key(&mut self, k: &Key) -> bool { let _l = gfx::Letters::round(self.round);
        self.still = 0.0; self.tipped = false; self.beat = self.now + PASSED.with(|p| p.get()); let combo = k.combo(); let id = self.focus; let mut out: Vec<Out> = vec![]; let mut took = false; self.dirty = true;
        // (keys that the app wants for itself although somebody writes)
        let claimed: Vec<&str> = ["up", "down", "enter", "escape", "cmd+v"].into_iter().filter(|c| self.root.as_ref().is_some_and(|r| shortcut(r, c).is_some())).collect(); let first = |c: &str| claimed.contains(&c);
        if let Some(n) = self.root.as_mut().and_then(|r| r.find(id)) {
            match (&mut n.ex, &n.kind) {
                (Ex::Edit(e), Kind::Field { act, done, secret, .. }) => match k.name.as_str() {
                    "enter" => if *done != 0 { e.sent = true; let (a, s) = (*done, e.s.clone()); out.push(Out::Event(Event { act: a, val: Val::Str(s) })); took = true; }, "escape" | "up" | "down" | "tab" => {}
                    "c" | "x" if k.cmd && !k.shift => { took = true; if e.has_sel() && !*secret { out.push(Out::Copy(e.selected().into())); if k.name == "x" { e.insert(""); } } } "v" if k.cmd => { took = true; out.push(Out::Paste); }
                    _ => { took = e.key(k); if e.changed { e.changed = false; let s = e.s.clone(); e.told.push(s.clone()); if e.told.len() > 64 { e.told.remove(0); } out.push(Out::Event(Event { act: *act, val: Val::Str(s) })); } }
                },
                // one that grows with what is written: a message
                (Ex::Edit(e), Kind::Editor { grow: 1.., act, done, .. }) => { let bare = !k.cmd && !k.ctrl && !k.alt; match k.name.as_str() {
                    "up" | "down" | "enter" | "escape" if bare && !k.shift && first(&k.name) => {} "escape" | "tab" => {}
                    "enter" if !k.shift && *done != 0 => { took = true; e.expand(0); e.changed = false; e.sent = true; out.push(Out::Event(Event { act: *done, val: Val::Str(e.s.clone()) })); }
                    "c" | "x" if k.cmd && !k.shift => { took = true; if e.has_sel() { out.push(Out::Copy(e.selected().into())); if k.name == "x" { e.insert(""); } } } "v" if k.cmd && !first("cmd+v") => { took = true; out.push(Out::Paste); } "v" if k.cmd => {}
                    _ => took = e.key(k),
                } if std::mem::take(&mut e.changed) { let s = e.s.clone(); e.told.push(s.clone()); if e.told.len() > 64 { e.told.remove(0); } out.push(Out::Event(Event { act: *act, val: Val::Str(s) })); } }
                (Ex::Edit(e), Kind::Editor { .. }) => match k.name.as_str() { "escape" if e.hint.is_none() => {} "c" | "x" if k.cmd && !k.shift => { took = true; if !e.has_sel() { let a = e.at; e.line(a); } out.push(Out::Copy(e.selected().into())); if k.name == "x" { e.insert(""); } } "v" if k.cmd => { took = true; out.push(Out::Paste); } _ => took = e.key(k) },
                (_, Kind::Term { act, .. }) => { if k.name == "v" && (k.cmd && !k.ctrl || k.ctrl && k.shift) { out.push(Out::Paste); took = true; } else if k.name == "c" && (k.cmd && !k.ctrl || k.ctrl && k.shift) { out.push(Out::Event(Event { act: *act, val: Val::Str("\0c".into()) })); took = true; } else if let Some(s) = term_key(k) { out.push(Out::Event(Event { act: *act, val: Val::Str(s) })); took = true; } }
                _ => {}
            }
            if matches!(n.ex, Ex::Edit(_)) && took { self.last.0 = -9.0; }
        }
        let relayout = took && self.root.as_mut().and_then(|r| r.find(id)).is_some_and(|n| matches!(n.ex, Ex::Edit(_))); self.out.extend(out);
        if relayout { self.grown(id); self.place(true); return true; } if took { return true; }
        if let Some(a) = self.root.as_ref().and_then(|r| shortcut(r, &combo)) { if self.focus != 0 { let keep = self.focus; self.blur(); self.focus = keep; } self.emit(a, Val::None); return true; }
        match k.name.as_str() {
            // (somebody who wants every key: a letter as it is, the others by name)
            _ if self.root.as_ref().is_some_and(|r| shortcut(r, "any").is_some()) && !k.cmd => { let a = self.root.as_ref().and_then(|r| shortcut(r, "any")).unwrap(); let s = if k.text.is_empty() || k.ctrl || k.text.chars().any(|c| c.is_control()) { combo } else { k.text.clone() }; self.emit(a, Val::Str(s)); true }
            "tab" => { let mut all = vec![]; if let Some(r) = &self.root { stops(r, &mut all); } if all.is_empty() { return false; } let i = all.iter().position(|a| *a == self.focus); let n = all.len(); let i = match i { None => if k.shift { n - 1 } else { 0 }, Some(i) => if k.shift { (i + n - 1) % n } else { (i + 1) % n } }; self.blur(); self.focus = all[i]; self.ring = true; if let Some(Ex::Edit(e)) = self.root.as_mut().and_then(|r| r.find(all[i])).map(|n| &mut n.ex) { if !e.many { e.all(); } } true }
            "enter" | "space" | " " if self.ring => { let r = self.root.as_ref().and_then(|r| r.where_is(id)); let mut ev = None; if let Some(n) = self.root.as_mut().and_then(|r| r.find(id)) { n.press.kick(6.0); match &mut n.kind { Kind::Toggle { on, act } | Kind::Check { on, act, .. } => { *on = !*on; n.val.set(*on as u8 as f32); ev = Some((*act, Val::Bool(*on))); } _ => if n.m.tap != 0 { ev = Some((n.m.tap, Val::None)); } else if let (false, Some(r)) = (n.m.menu.is_empty(), r) { let m = n.m.menu.clone(); self.out.push(Out::Menu(m, r, false)); return true; } } } match ev { Some((a, v)) => { self.emit(a, v); true } None => false } }
            _ => false,
        }
    }
    pub fn paste(&mut self, s: &str) { let _l = gfx::Letters::round(self.round); let id = self.focus; let mut ev = None; if let Some(n) = self.root.as_mut().and_then(|r| r.find(id)) { match (&mut n.ex, &n.kind) { (Ex::Edit(e), Kind::Field { act, .. } | Kind::Editor { act, grow: 1.., .. }) => { e.insert(s); e.changed = false; e.told.push(e.s.clone()); ev = Some((*act, e.s.clone())); } (Ex::Edit(e), _) => e.insert(s), (_, Kind::Term { act, .. }) => ev = Some((*act, s.into())), _ => {} } } if let Some((a, s)) = ev { self.emit(a, Val::Str(s)); } self.grown(id); self.place(true); }
    /// What grows with its text has another height now.
    fn grown(&mut self, id: u32) { if let Some(r) = &mut self.root { if r.find(id).is_some_and(|n| matches!(n.kind, Kind::Editor { grow: 1.., .. })) { r.grown(id); } } }
    /// Text is being said or written by someone else (dictation).
    pub fn writes(&mut self) -> bool { let id = self.focus; self.root.as_mut().and_then(|r| r.find(id)).is_some_and(|n| matches!(n.ex, Ex::Edit(_)) || matches!(n.kind, Kind::Term { .. })) }
    /// Choose a part of what is in the field where one writes.
    pub fn mark(&mut self, a: usize, b: usize) { let _l = gfx::Letters::round(self.round); let id = self.focus; if let Some(Ex::Edit(e)) = self.root.as_mut().and_then(|r| r.find(id)).map(|n| &mut n.ex) { let f = |mut i: usize| { i = i.min(e.s.len()); while !e.s.is_char_boundary(i) { i -= 1; } i }; let (a, b) = (f(a), f(b)); e.from = a; e.at = b; self.dirty = true; } }
    pub fn cursor(&self) -> Cursor { let Some(r) = &self.root else { return Cursor::Arrow }; for i in self.hover.iter().rev() { if let Some(n) = find(r, *i) { match n.kind { Kind::Field { .. } | Kind::Editor { .. } | Kind::Term { .. } => return Cursor::Text, Kind::Text(ref t) if !t.links.is_empty() => return if self.mouse.and_then(|m| link(r, *i, m[0], m[1])).is_some() { Cursor::Hand } else { Cursor::Arrow }, _ => {} } match n.m.cursor { 1 => return Cursor::Hand, 2 => return Cursor::EastWest, 3 => return Cursor::NorthSouth, 4 => return Cursor::Cross, _ => {} } } } Cursor::Arrow }
    /// Something is dropped here: who wants it?
    pub fn drop_at(&mut self, x: f32, y: f32, what: &str) -> bool { let p = self.path(x, y); let Some(r) = &self.root else { return false }; let a = p.iter().rev().find_map(|i| find(r, *i).map(|n| n.m.drop).filter(|a| *a != 0)); match a { Some(a) => { self.emit(a, Val::Drop(what.into())); true } None => false } }
    pub fn drag_over(&mut self, x: f32, y: f32) { let p = self.path(x, y); let q: Vec<u32> = match &self.root { Some(r) => p.into_iter().filter(|i| find(r, *i).is_some_and(|n| n.m.drop != 0)).collect(), None => vec![] }; self.enter(q); self.dirty = true; }
    /// All commands with a key, for the menu bar.
    pub fn rect_of(&self, key: u64) -> Option<Rect> { self.root.as_ref()?.find_key(key) }
}

/// The word that leads somewhere at this place of the text `id`.
fn link(root: &Node, id: u32, x: f32, y: f32) -> Option<String> {
    let r = root.where_is(id)?; let n = find(root, id)?; let (Kind::Text(t), Ex::Text(e)) = (&n.kind, &n.ex) else { return None }; let l = e.t.as_ref()?; let (lx, ly) = (x - r.x, y - r.y - if l.lines.len() <= 1 { (r.h - l.h) / 2.0 } else { 0.0 });
    if ly < 0.0 || ly > l.h { return None; } let i = l.hit(lx, ly); let c = l.caret(i); if (c.0 - lx).abs() > t.size { return None; } let i = if c.0 > lx && i > 0 { i - 1 } else { i } as u32; t.links.iter().find(|k| k.0 <= i && i < k.1).map(|k| k.2.clone())
}
/// Who has come into sight since the last picture (`c`: what is seen of the place it lies in).
fn shown(n: &mut Node, c: Rect, out: &mut Vec<(Act, Val)>) {
    if n.gone { return; } let r = n.r.shift(n.m.shift[0], n.m.shift[1]); let (x0, y0, x1, y1) = (r.x.max(c.x), r.y.max(c.y), r.right().min(c.right()), r.bottom().min(c.bottom())); let sees = x1 > x0 && y1 > y0;
    if n.m.show != 0 { if sees && !n.inside { out.push((n.m.show, Val::None)); } n.inside = sees; }
    if let (Ex::Scroll(s), Kind::Scroll { tells: a @ 1.., .. }) = (&mut n.ex, &n.kind) { let e = s.s.aim() >= s.s.max - 60.0; if e != s.ended { s.ended = e; out.push((*a, Val::Bool(e))); } }
    let o = n.origin(); let c = if n.m.clip || matches!(n.kind, Kind::Scroll { .. }) { rect(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0)) } else { c }.shift(-r.x - o[0], -r.y - o[1]);
    for k in n.kids.iter_mut().filter(|k| k.shows) { shown(k, c, out); }
}
fn forget(n: &mut Node) { n.forget(); for k in &mut n.kids { forget(k); } }
/// The first place to write in, if `n` holds one.
fn writes(n: &Node) -> Option<u32> { if n.gone { return None; } if matches!(n.kind, Kind::Field { .. } | Kind::Editor { .. } | Kind::Term { .. }) { return Some(n.id); } n.kids.iter().find_map(writes) }
fn tell(n: &mut Node, out: &mut Vec<(Act, String)>) { if let (Ex::Edit(e), Kind::Editor { act, .. }) = (&mut n.ex, &n.kind) { if e.changed && e.quiet > 0.22 { e.changed = false; e.told.push(e.s.clone()); if e.told.len() > 12 { e.told.remove(0); } out.push((*act, e.s.clone())); } } for k in &mut n.kids { tell(k, out); } }
fn find(n: &Node, id: u32) -> Option<&Node> { if n.id == id { return Some(n); } n.kids.iter().find_map(|k| find(k, id)) }
fn wants(n: &Node) -> bool { let m = &n.m; m.tap != 0 || m.twice != 0 || m.alt != 0 || m.over != 0 || m.moved != 0 || m.pull != 0 || m.wheel != 0 || !m.menu.is_empty() || !m.ctx.is_empty() || m.drag.is_some() || m.drop != 0 || m.hover.is_some() || m.light || !m.tip.is_empty() || matches!(n.kind, Kind::Toggle { .. } | Kind::Check { .. } | Kind::Slider { .. } | Kind::Segment { .. } | Kind::Field { .. } | Kind::Editor { .. } | Kind::Term { .. } | Kind::Scroll { .. }) }
/// Which parts lie under this point, from the outside in. true: it is taken
/// (what lies below gets nothing of it).
fn hit(n: &Node, x: f32, y: f32, p: &mut Vec<u32>) -> bool {
    if n.gone || n.m.off || n.alpha.goal() < 0.02 { return false; } let r = Rect::from(n.at.x).shift(n.shift.x[0], n.shift.x[1]); let inside = r.has(x, y); if !inside && (n.m.clip || matches!(n.kind, Kind::Scroll { .. })) { return false; }
    let o = n.origin(); let (lx, ly) = (x - r.x, y - r.y); p.push(n.id); let len = p.len();
    for k in n.kids.iter().rev() { if hit(k, lx - o[0], ly - o[1], p) { return true; } }
    p.truncate(len); if inside && (wants(n) || n.m.bg.is_some() || n.m.glass.is_some()) { return true; } p.pop(); false
}
fn shortcut(n: &Node, c: &str) -> Option<Act> { if n.gone || n.m.off { return None; } n.kids.iter().rev().find_map(|k| shortcut(k, c)).or_else(|| n.m.keys.iter().find(|k| k.0 == c).map(|k| k.1)) }
fn term_cell(size: f32) -> [f32; 2] { let c = gfx::text("0", &gfx::Style { mono: true, lead: 1.35, ..gfx::Style::new(size, 400) }, &Default::default()); [c.w, c.h] }
fn stops(n: &Node, v: &mut Vec<u32>) { if n.gone || n.m.off { return; } if n.m.tap != 0 && n.m.press.is_some() || !n.m.menu.is_empty() || matches!(n.kind, Kind::Toggle { .. } | Kind::Check { .. } | Kind::Field { .. } | Kind::Editor { .. } | Kind::Term { .. }) { v.push(n.id); } for k in &n.kids { stops(k, v); } }
fn term_key(k: &Key) -> Option<String> {
    let m = 1 + k.shift as u8 + 2 * k.alt as u8 + 4 * k.ctrl as u8; let arrow = |c: char| if m > 1 { format!("\x1b[1;{m}{c}") } else { format!("\x1b[{c}") };
    Some(match k.name.as_str() { "enter" => "\r".into(), "backspace" => if k.alt { "\x1b\x7f".into() } else { "\x7f".into() }, "tab" => if k.shift { "\x1b[Z".into() } else { "\t".into() }, "escape" => "\x1b".into(), "up" => arrow('A'), "down" => arrow('B'), "right" => arrow('C'), "left" => arrow('D'), "home" => arrow('H'), "end" => arrow('F'), "delete" => "\x1b[3~".into(), "pageup" => "\x1b[5~".into(), "pagedown" => "\x1b[6~".into(), "insert" => "\x1b[2~".into(),
        "f1" => "\x1bOP".into(), "f2" => "\x1bOQ".into(), "f3" => "\x1bOR".into(), "f4" => "\x1bOS".into(), "f5" => "\x1b[15~".into(), "f6" => "\x1b[17~".into(), "f7" => "\x1b[18~".into(), "f8" => "\x1b[19~".into(), "f9" => "\x1b[20~".into(), "f10" => "\x1b[21~".into(), "f12" => "\x1b[24~".into(),
        n if k.ctrl && n.len() == 1 => { let c = n.as_bytes()[0].to_ascii_lowercase(); if c.is_ascii_lowercase() { ((c - b'a' + 1) as char).to_string() } else { match c { b'[' => "\x1b".into(), b'\\' => "\x1c".into(), b']' => "\x1d".into(), b' ' => "\0".into(), _ => return None } } }
        _ if k.text.is_empty() || k.cmd => return None, _ => if k.alt { format!("\x1b{}", k.text) } else { k.text.clone() } })
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The tabs of Terminal: the window is moved by them, and a press without a pull chooses one.
    #[test] fn a_tab_in_the_title_moves_the_window() {
        let tab = |i: u32, bar: bool| { let v = row().h(30.0).fill_w().tap(i); if bar { v.titlebar() } else { v } }; let mut u = Ui::new(400.0, 200.0, Theme::default());
        u.set(column().align(Side::Fill).fill().add(row().h(52.0).add(tab(1, false)).add(tab(2, true)))); u.tick(0.016); assert!(u.takes(100.0, 26.0)); assert!(!u.takes(300.0, 26.0)); assert!(u.out.is_empty());
        u.tapped(300.0, 26.0); assert!(u.out.iter().any(|o| matches!(o, Out::Event(e) if e.act == 2)), "{:?}", u.out.len()); u.out.clear(); u.tapped(100.0, 26.0); assert!(u.out.is_empty());
    }
    /// The bar at the side of Settings: a picture, and below it a list in the list.
    #[test] fn what_lies_under_the_buttons_is_seen_in_a_list_inside_a_list_too() {
        let v = kit::sidebar(vec![row().h(56.0).tap(1), scroll(column().kids((0..30).map(|i| kit::side_item(symbol("gear", 14.0), &format!("Line {i}"), false, 2 + i)).collect::<Vec<_>>())).fill()]);
        let mut u = Ui::new(226.0, 400.0, Theme::default()); u.set(v); u.tick(0.016); assert_eq!(u.under(46.0, 26.0), 0.0);
        for d in [30.0, 40.0, 60.0, 200.0] { assert!(u.wheel(100.0, 200.0, 0.0, d, false)); u.wheel_end(); for _ in 0..120 { u.tick(0.016); } assert!(u.under(46.0, 26.0) > 3.0, "after {d}"); }
        u.wheel(100.0, 200.0, 0.0, -900.0, false); u.wheel_end(); for _ in 0..200 { u.tick(0.016); } assert!(u.under(46.0, 26.0) < 3.0);
    }
}

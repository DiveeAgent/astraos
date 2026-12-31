//! The dock: icons that grow under the pointer, hop while their app starts,
//! and can be moved about.
use crate::board::*;
use crate::conf::Conf;
use crate::lang::t;
use crate::pane::Acts;
use crate::win::{Fit, Owner, Win};
use gfx::{black, rect, white, Align, Lay, Rec, Rect, Style};
use sysanim::{Gel, Anim, Spring};
use ui::{item, line, Glass, Theme, Tone};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { App, Pad, Line(u8), Folder, Trash }
pub struct It { pub id: String, pub kind: Kind, icon: String, name: String, grow: Anim, x: Anim, press: Anim, gel: Gel, hop: f32, busy: f32, run: bool, /// how wide the mark below it is
    mark: Anim, badge: String, gone: bool, pub r: Rect }
pub struct Dock { pub items: Vec<It>, hover: Anim, mx: Anim, over: Option<usize>, label: Anim, lx: Anim, said: String, shown: Anim, near: bool, pub bar: Rect, away: Option<(String, [f32; 2])>, first: bool, /// how large it is now: as large as was asked for, or as the screen has room for
    size: Anim, asked: f32, side: Edge }
/// The edge that the dock lies on. All is reckoned as if it were the one below;
/// for the left and the right one it is turned.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Edge { k: u8, w: f32, h: f32 }
impl Edge {
    fn of(c: &Conf, w: f32, h: f32) -> Edge { Edge { k: match c.dock_side.as_str() { "left" => 1, "right" => 2, _ => 0 }, w, h } }
    fn top(&self) -> f32 { crate::bar::H }
    /// How long the edge is, and how far it is to the other one.
    fn space(&self) -> (f32, f32) { if self.k == 0 { (self.w, self.h) } else { (self.h - self.top(), self.w) } }
    fn turn(&self, v: Rect) -> Rect { match self.k { 0 => v, 1 => rect(self.w - v.y - v.h, self.top() + v.x, v.h, v.w), _ => rect(v.y, self.top() + v.x, v.h, v.w) } }
    fn back(&self, r: Rect) -> Rect { match self.k { 0 => r, 1 => rect(r.y - self.top(), self.w - r.x - r.w, r.h, r.w), _ => rect(r.y - self.top(), r.x, r.h, r.w) } }
    fn point(&self, x: f32, y: f32) -> (f32, f32) { match self.k { 0 => (x, y), 1 => (y - self.top(), self.w - x), _ => (y - self.top(), x) } }
}
const HOP: f32 = 0.46;
/// How wide a line is, what is beside the icons, and what always stays free beside the dock.
const LINE: f32 = 13.0;
const PAD: f32 = 10.0;
const EDGE: f32 = 8.0;
/// An icon, and the gap beside it.
fn cell(s: f32) -> (f32, f32) { ((s * 0.9).round(), (s * 0.13).round()) }

fn it(id: &str, kind: Kind, first: bool) -> It { let mut g = Anim::at(if first { 1.0 } else { 0.0 }).with(Spring::new(0.42, 0.7)); g.set(1.0); It { id: id.into(), kind, icon: String::new(), name: String::new(), grow: g, x: Anim::at(f32::NAN).with(Spring::new(0.36, 0.78)), press: Anim::at(0.0).with(Spring::QUICK), gel: Gel::default(), hop: -1.0, busy: 0.0, run: false, mark: Anim::at(0.0).with(Spring::new(0.4, 0.58)).eps(0.03), badge: String::new(), gone: false, r: Rect::default() } }
impl Dock {
    pub fn new(_: Theme) -> Dock { Dock { items: vec![], hover: Anim::at(0.0).with(Spring::new(0.24, 0.92)), mx: Anim::at(0.0).with(Spring::new(0.10, 1.0)), over: None, label: Anim::at(0.0).with(Spring::QUICK), lx: Anim::at(0.0).with(Spring::new(0.2, 0.86)), said: String::new(), shown: Anim::at(0.0).with(Spring::new(0.5, 0.78)), near: false, bar: Rect::default(), away: None, first: true, size: Anim::at(f32::NAN).with(Spring::new(0.42, 0.86)), asked: 0.0, side: Edge { k: 0, w: 0.0, h: 0.0 } } }
    /// What it takes from the screen: on the left, on the right, below.
    pub fn gaps(&self, c: &Conf) -> [f32; 3] { let r = self.room(c); match c.dock_side.as_str() { "left" => [r, 0.0, 0.0], "right" => [0.0, r, 0.0], _ => [0.0, 0.0, r] } }
    pub fn room(&self, c: &Conf) -> f32 { let s = self.size.goal(); (if s.is_nan() { c.dock_size } else { s }) + 16.0 + 10.0 + 4.0 }
    /// The size at which all of it lies on a screen that is so wide.
    fn fits(&self, want: f32, w: f32) -> f32 { let l = self.items.iter().filter(|i| !i.gone && matches!(i.kind, Kind::Line(_))).count() as f32; let n = self.items.iter().filter(|i| !i.gone).count() as f32 - l; let mut s = want; while s > 14.0 { let (ic, g) = cell(s); if n * (ic + g) + l * LINE + 2.0 * (PAD + EDGE) <= w { break; } s -= 1.0; } s.max(14.0) }
    pub fn bounce(&mut self, id: &str) { if let Some(i) = self.items.iter_mut().find(|i| i.id == id && i.kind == Kind::App) { if i.hop < 0.0 { i.hop = 0.0; } i.busy = 8.0; } }
    /// Still on its way: a hop now and then.
    pub fn nudge(&mut self, id: &str) { if let Some(i) = self.items.iter_mut().find(|i| i.id == id && i.hop < 0.0) { i.hop = 0.0; i.busy = 0.0; } }
    /// A window has just gone in.
    pub fn gulp(&mut self, id: &str) { if let Some(i) = self.items.iter_mut().find(|i| i.id == id && !i.gone) { i.grow.kick(2.6); } }
    pub fn landed(&mut self, id: &str) { if let Some(i) = self.items.iter_mut().find(|i| i.id == id) { i.busy = 0.0; } }
    pub fn leave(&mut self) { self.over = None; self.hover.set(0.0); self.label.set(0.0); }
    /// Where a window goes when it is put away.
    pub fn place_of(&self, w: &Win) -> Rect { let r = self.items.iter().find(|i| i.id == w.app && i.kind == Kind::App).map_or(self.bar.mid(48.0, 48.0), |i| i.r); let k = (r.w / w.r.w).min(r.h / w.r.h); r.mid(w.r.w * k, w.r.h * k) }
    fn at(&self, x: f32) -> Option<usize> { self.items.iter().position(|i| !matches!(i.kind, Kind::Line(_)) && !i.gone && { let r = self.side.back(i.r); x >= r.x - 4.0 && x < r.right() + 4.0 }) }
}

impl Board {
    /// Which icons belong into it now?
    pub fn dock_sync(&mut self) {
        let mut want: Vec<(String, Kind)> = vec![("pad".into(), Kind::Pad)]; let alive: Vec<String> = { let mut v: Vec<String> = vec![]; for a in self.wins.iter().filter(|w| !w.dying).map(|w| w.app.clone()).chain(self.clients.apps()).chain(self.clients.strangers()) { if !v.contains(&a) && a != "astra" { v.push(a); } } v };
        for a in &self.conf.dock { want.push((a.clone(), Kind::App)); } let mut more: Vec<&String> = alive.iter().filter(|a| !self.conf.dock.contains(a) && (self.apps.guests.iter().any(|g| g.id == **a) || self.apps.get(a).is_none_or(|x| !x.hidden))).collect(); more.sort(); if !more.is_empty() { want.push(("line".into(), Kind::Line(0))); for a in more { want.push((a.clone(), Kind::App)); } } want.push(("line2".into(), Kind::Line(1))); want.push(("downloads".into(), Kind::Folder)); want.push(("trash".into(), Kind::Trash));
        if let Some(a) = self.active().map(|w| w.app.clone()) { self.notes.read(&a); } let coming = self.clients.coming(); let first = self.dock.first; self.dock.first = false; let mut old = std::mem::take(&mut self.dock.items); let mut new = vec![];
        for (id, k) in &want { let mut i = match old.iter().position(|i| i.id == *id) { Some(p) => old.remove(p), None => it(id, *k, first) }; if i.gone { i.gone = false; i.grow.set(1.0); } i.run = *k == Kind::App && alive.contains(id) && !coming.contains(id); i.badge = if id == crate::chat::APP { crate::chat::mark(self.near.unread) } else { let b = self.clients.badge(id); if b.is_empty() && *k == Kind::App && self.conf.badges { match self.notes.unread(id) { 0 => b, n => n.min(99).to_string() } } else { b } }; (i.icon, i.name) = match k { Kind::App => (self.apps.icon(id), self.apps.name(id)), Kind::Pad => ("launchpad".into(), t("Apps")), Kind::Folder => ("downloads".into(), t("Downloads")), Kind::Trash => (if self.trash_full() { "trash-full" } else { "trash" }.into(), t("Trash")), _ => Default::default() }; new.push(i); }
        for mut o in old { if !o.gone { o.gone = true; o.grow.set_with(0.0, Spring::new(0.3, 1.0)); } let at = new.iter().position(|n| self.dock.side.back(n.r).x > self.dock.side.back(o.r).x).unwrap_or(new.len()); new.insert(at, o); } self.dock.items = new;
    }
    fn trash_full(&self) -> bool { std::fs::read_dir(crate::conf::home().join(".local/share/Trash/files")).is_ok_and(|mut d| d.next().is_some()) }
    pub fn dock_tick(&mut self, dt: f32) -> bool {
        let e = Edge::of(&self.conf, self.w, self.h); if e.k != self.dock.side.k && !self.dock.first { self.dock.shown.snap(0.0); self.dock.leave(); } self.dock.side = e;
        let full = self.full_here() && !self.mission_on; let under = self.conf.dock_smart && { let b = e.back(self.dock.bar); let top = e.space().1 - self.dock.room(&self.conf) + 6.0; self.wins.iter().any(|w| w.seen() && w.space == self.space && { let r = e.back(w.r); r.bottom() > top && r.right() > b.x && r.x < b.right() }) }; let away = (full || (self.conf.dock_hide || under) && !self.mission_on) && !self.dock.near && self.pad.pane.open.goal() < 0.5; self.dock.shown.set(if away { 0.0 } else { 1.0 });
        let front = self.active().map(|w| w.app.clone()); let (w, h) = e.space(); let (want, z) = (self.conf.dock_size, self.conf.dock_zoom); let d = &mut self.dock; let fit = d.fits(want, w); let was = d.size.goal(); if was.is_nan() || d.asked != want { d.asked = want; d.size.snap(fit); } else if was != fit { d.size.set(fit); } let mut go = d.size.tick(dt); let s = d.size.val(); go |= d.hover.tick(dt) | d.mx.tick(dt) | d.label.tick(dt) | d.lx.tick(dt) | d.shown.tick(dt);
        for i in &mut d.items { i.mark.set(if !i.run { 0.0 } else if front.as_deref() == Some(i.id.as_str()) { 14.0 } else { 5.0 }); go |= i.grow.tick(dt) | i.press.tick(dt) | i.gel.tick(dt) | i.mark.tick(dt); if i.hop >= 0.0 { go = true; let a = (i.hop / HOP).floor(); i.hop += dt * sysanim::speed(); i.busy -= dt; if (i.hop / HOP).floor() > a && i.busy <= 0.0 { i.hop = -1.0; } } }
        let n = d.items.len(); d.items.retain(|i| !(i.gone && !i.grow.moving)); go |= n != d.items.len();
        // at rest
        let (ic, g) = if d.size.moving { (s * 0.9, s * 0.13) } else { cell(s) }; let p = PAD; let wd = |i: &It| match i.kind { Kind::Line(_) => LINE, _ => ic + g } * i.grow.val().max(0.0); let total: f32 = d.items.iter().map(wd).sum(); let x0 = (w - total) / 2.0;
        // under the pointer they grow: around it, as far as there is room, and where there is none the others give way
        let hov = d.hover.val().clamp(0.0, 1.2); let m = d.mx.val().clamp(x0, x0 + total); let reach = s * 2.5; let (lo, wide) = (p + EDGE, w - 2.0 * (p + EDGE));
        let lay = |at: f32| { let bump = |c: f32| { let q = ((c - at) / reach).abs(); if q >= 1.0 { 0.0 } else { let c = (q * std::f32::consts::FRAC_PI_2).cos(); c * c } }; let line = |i: &It| matches!(i.kind, Kind::Line(_));
            let mut x = x0; let mut lines = 0.0; let mut v: Vec<(f32, f32)> = d.items.iter().map(|i| { let r = wd(i); let k = if line(i) { lines += r; 1.0 } else { 1.0 + z * hov * bump(x + r / 2.0) }; x += r; (r, k) }).collect();
            let full: f32 = v.iter().map(|(r, k)| r * k).sum(); let f = ((wide - lines) / (full - lines).max(1.0)).min(1.0); for (i, q) in d.items.iter().zip(&mut v) { if !line(i) { q.1 *= f; } }
            let mut x = x0; let mut out = 0.0; let mut anchor = None; let place: Vec<(f32, f32, f32)> = v.into_iter().map(|(r, k)| { let e = r * k; if at >= x && at <= x + r && r > 0.0 { anchor = Some(out + (at - x) / r * e); } let q = (out, e, k); x += r; out += e; q }).collect(); let anchor = anchor.unwrap_or(out / 2.0); let left = (m - anchor).min(w - lo - out).max(lo); (place, out, left, left + anchor - m) };
        // (what is under the pointer stays there, also where the dock cannot move aside for it)
        let mut got = lay(m); if hov > 0.001 && got.3.abs() > 0.5 { let (mut a, mut b) = (x0, x0 + total); for _ in 0..12 { let c = (a + b) / 2.0; got = lay(c); if got.3 > 0.0 { b = c; } else { a = c; } } } let (place, out, near, _) = got;
        let left = if hov > 0.001 { let rest = (w - out) / 2.0; rest + (near - rest) * hov.min(1.0) } else { x0 }; let down = (1.0 - d.shown.val()) * (s + 50.0); let base = h - 10.0 - 8.0 + down;
        for (i, (o, wide, k)) in d.items.iter_mut().zip(place) { let c = left + o + wide / 2.0; if i.x.val().is_nan() { i.x.snap(0.0); } let q = ic * k * i.grow.val().max(0.0); let hop = if i.hop >= 0.0 { let t = (i.hop % HOP) / HOP; (4.0 * t * (1.0 - t)) * s * 0.52 } else { 0.0 }; i.r = rect(c - q / 2.0 + i.x.val(), base - (s - ic) / 2.0 - q - hop, q, q); go |= i.x.tick(dt); if let Kind::Line(_) = i.kind { i.r = rect(c - 0.5, base - s + 6.0, 1.0, s - 12.0); } i.r = e.turn(i.r); }
        d.bar = e.turn(rect(left - p, base - s - 8.0, out + 2.0 * p, s + 16.0)); if let Some(o) = d.over { if let Some(i) = d.items.get(o) { let c = e.back(i.r).cx(); if d.label.val() < 0.02 { d.lx.snap(c); } else if (d.lx.goal() - c).abs() > 0.1 { d.lx.set(c); go = true; } } } go
    }
    pub fn dock_moved(&mut self, x: f32, y: f32) -> bool { if self.on_pops(x, y) { self.dock.over = None; return false; }
        let e = self.dock.side; let (x, y) = e.point(x, y); let h = e.space().1; let bar = e.back(self.dock.bar); let hidden = self.dock.shown.goal() < 0.5; let d = &mut self.dock; let was = d.near; d.near = if hidden { y > h - 3.0 } else { y > bar.y - 20.0 && x > bar.x - 60.0 && x < bar.right() + 60.0 }; if was != d.near { self.dirty = true; }
        let on = !hidden && y >= bar.y - 2.0 - if d.over.is_some() { d.items.iter().map(|i| i.r.h).fold(0.0, f32::max) * 0.45 } else { 0.0 } && x >= bar.x && x < bar.right(); if !on { d.leave(); return false; }
        if d.hover.val() < 0.02 { d.mx.snap(x); } else { d.mx.set(x); } d.hover.set(1.0); let o = d.at(x); if o != d.over { d.over = o; if let Some(i) = o.and_then(|o| d.items.get(o)) { d.said = i.name.clone(); } } d.label.set(o.is_some() as u8 as f32); true
    }
    pub fn dock_down(&mut self, x: f32, y: f32, b: u8) -> bool {
        if !self.dock_moved(x, y) { return false; } let Some(o) = self.dock.over.filter(|o| !matches!(self.dock.items[*o].kind, Kind::Line(_))) else { if b == 1 { let mut a = Acts::default(); let v = self.dock_look(&mut a); let r = if self.dock.side.k == 0 { rect(x, self.dock.bar.y, 0.0, 0.0) } else { self.menu_beside(y) }; self.shell_menu(v, a, r, true); } return true }; let i = &mut self.dock.items[o]; let (id, kind, r, run) = (i.id.clone(), i.kind, i.r, i.run); if b == 0 { i.press.down(); self.grab = Grab::Dock(o, [x, y]); return true; } if b != 1 { return true; }
        let mut a = Acts::default(); let mut v = vec![];
        match kind {
            Kind::App => v = self.dock_items(&id, run, &mut a),
            Kind::Pad => { v.push(item(&t("Open"), a.on(Msg::Panel(P::Pad))).sym("squares-four")); v.push(item(&t("Apps…"), a.on(Msg::Settings("apps".into()))).sym("gear-six")); } Kind::Folder => { v = recent(&self.downloads(), &mut a); if !v.is_empty() { v.push(line()); } v.push(item(&t("Open"), a.on(Msg::OpenFile(self.downloads()))).sym("folder-open")); }
            Kind::Trash => { v.push(item(&t("Open"), a.on(Msg::OpenFile(crate::host::bin().display().to_string()))).sym("trash")); v.push(item(&t("Empty Trash…"), a.on(Msg::Conf("empty_trash".into(), 0.into()))).sym("trash").red().off(!self.trash_full())); }
            Kind::Line(_) => {}
        }
        if self.dock.side.k == 0 { self.shell_menu(v, a, r, false); } else { let r = self.menu_beside(r.y); self.shell_menu(v, a, r, true); } true
    }
    fn menu_beside(&self, y: f32) -> Rect { let b = self.dock.bar; rect(if self.dock.side.k == 1 { b.right() + 6.0 } else { b.x - 6.0 }, y, 0.0, 0.0) }
    /// Beyond the edge of the dock, where it also is hidden.
    pub fn dock_under(&self, x: f32, y: f32) -> bool { let e = self.dock.side; e.point(x, y).1 >= e.back(self.dock.bar).y }
    pub fn downloads(&self) -> String { crate::conf::home().join("Downloads").display().to_string() }
    pub fn dock_drag(&mut self, x: f32, y: f32) {
        let Grab::Dock(o, from) = self.grab else { return }; if self.dock.away.is_none() { let far = (x - from[0]).hypot(y - from[1]); if let Some(i) = self.dock.items.get_mut(o) { i.gel.pull(x - from[0], y - from[1], i.r.w, i.r.h); self.dirty = true; } if far < 26.0 || self.dock.items.get(o).is_none_or(|i| i.kind != Kind::App) { return; } let id = self.dock.items[o].id.clone(); self.dock.items[o].press.set(0.0); self.dock.items[o].gel.free(); self.dock.away = Some((id, [x, y])); self.dock.leave(); }
        let Some((id, at)) = &mut self.dock.away else { return }; *at = [x, y]; let id = id.clone(); let e = self.dock.side; let (x, y) = e.point(x, y); let inside = y > e.back(self.dock.bar).y - 50.0; let mut list = self.conf.dock.clone(); let had = list.iter().position(|a| *a == id);
        if inside { let at = self.dock.items.iter().filter(|i| i.kind == Kind::App && i.id != id && list.contains(&i.id) && e.back(i.r).cx() < x).count(); if had != Some(at) { if let Some(h) = had { list.remove(h); } list.insert(at.min(list.len()), id); } } else if let Some(h) = had { list.remove(h); }
        if list != self.conf.dock { let old: Vec<(String, f32)> = self.dock.items.iter().map(|i| (i.id.clone(), e.back(i.r).cx())).collect(); self.conf.dock = list; self.dock_sync(); self.dock_tick(0.0); for i in &mut self.dock.items { if let Some(o) = old.iter().find(|o| o.0 == i.id) { let d = o.1 - e.back(i.r).cx(); if d.abs() > 0.5 { i.x.snap(i.x.val() + d); i.x.set(0.0); } } } } self.dirty = true;
    }
    pub fn dock_up(&mut self, x: f32, y: f32) {
        let at = self.dock.items.iter().position(|i| i.press.goal() > 0.5); let push = 190.0 * sysanim::soft(); for (n, i) in self.dock.items.iter_mut().enumerate() { if i.press.goal() > 0.5 { i.press.up(); } i.gel.free();
            // (those beside it are pushed aside, and come back)
            if let Some(p) = at { let far = n as f32 - p as f32; if far != 0.0 && far.abs() < 4.0 && self.dock.away.is_none() && !i.x.val().is_nan() { i.x.kick(far.signum() * push / far.abs()); } } } if self.dock.away.take().is_some() { self.conf.save(); self.stale = true; return; } if !self.dock_moved(x, y) { return; } let Some(i) = self.dock.over.and_then(|o| self.dock.items.get(o)) else { return }; let (id, k) = (i.id.clone(), i.kind);
        match k { Kind::App => { let front = self.active().is_some_and(|w| w.app == id); let n: Vec<u32> = self.wins.iter().filter(|w| w.app == id && w.seen()).map(|w| w.id).collect(); if front && n.len() == 1 && !self.mission_on { self.minimize(n[0]); } else if front && n.len() > 1 { self.raise(n[0]); } else { self.open_app(&id); } } Kind::Pad => self.toggle(P::Pad), Kind::Folder => if !std::mem::take(&mut self.fold.shut) { let d = self.downloads(); self.fold_open(d); }, Kind::Trash => self.handle(Msg::OpenFile(crate::host::bin().display().to_string())), _ => {} }
    }
    pub fn dock_drop(&mut self, x: f32, y: f32, what: &str) -> bool {
        if !self.dock_under(x, y) || self.on_pops(x, y) { return false; } let Some(i) = self.dock.at(self.dock.side.point(x, y).0).and_then(|o| self.dock.items.get(o)) else { return false }; let (id, k) = (i.id.clone(), i.kind);
        match k { Kind::App => { if let Some(c) = self.clients.by_app(&id) { self.clients.send(c, &wire::ToApp::Files(what.lines().map(Into::into).collect())); self.open_app(&id); } else if let Some(a) = self.apps.get(&id).cloned() { self.dock.bounce(&id); let l: Vec<String> = what.lines().map(Into::into).collect(); self.clients.launch(&a, &l, &self.conf); } } Kind::Trash => { let mut ok = false; for f in what.lines() { ok |= crate::host::trash(f); } if ok { self.stale = true; } return ok; } Kind::Folder => { let d = std::path::PathBuf::from(self.downloads()); let l: Vec<String> = what.lines().map(String::from).collect(); self.host.job(move || for f in l { crate::desk::into(&f, &d); }); } _ => return false } true
    }
    pub fn dock_draw(&mut self, c: &mut Rec, _hide: bool) {
        let th = self.theme; let d = &self.dock; if d.shown.val() < 0.002 || d.items.is_empty() { return; } let b = d.bar; let l = th.look(Glass::Panel); let e = d.side; let rad = (b.h.min(b.w) * 0.34).round();
        c.glass(b, [rad; 4], l); c.shadow(b, rad, 22.0, 8.0, black(if th.dark { 0.34 } else { 0.18 }), true); c.ring(b.inset(-1.0), rad + 1.0, 1.0, th.hair().fade(0.5)); c.ring(b, rad, 1.0, th.rim());
        let moving = d.hover.moving || d.mx.moving || d.shown.moving;
        for i in &d.items { let keep = c.fluid; c.fluid = moving || i.grow.moving || i.hop >= 0.0 || i.x.moving || i.press.moving || i.gel.0.moving || i.mark.moving; let away = d.away.as_ref().is_some_and(|a| a.0 == i.id); if let Kind::Line(_) = i.kind { c.fill(i.r, 0.5, th.tone(Tone::Text).fade(0.22 * i.grow.val().clamp(0.0, 1.0))); c.fluid = keep; continue; }
            if !away { let r = i.r.zoom(1.0 - 0.11 * i.press.val()); let r = if i.gel.still() { r } else { let q = i.gel.shape(r.w, r.h); rect(r.x + q[0], r.y + q[1], q[2], q[3]) }; let r = if i.hop >= 0.0 { e.turn(squash(e.back(r), (i.hop % HOP) / HOP)) } else { r }; c.with(|c| { c.fade(i.grow.val().clamp(0.0, 1.0)); draw_icon(c, &i.icon, r); if i.press.val() > 0.01 { c.fill(r, r.w * 0.35, black(0.26 * i.press.val().clamp(0.0, 1.0))); } if !i.badge.is_empty() { badge(c, &i.badge, r, th); } }); }
            { let w = i.mark.val(); if w > 0.3 { let k = ((w - 5.0) / 9.0).clamp(0.0, 1.0); let h = 3.0f32.min(w); let v = e.back(b); c.fill(e.turn(rect(e.back(i.r).cx() - w / 2.0, v.bottom() - 4.5 - h / 2.0, w, h)), h / 2.0, th.tone(Tone::Text).fade(0.5 + 0.45 * k)); } } c.fluid = keep; }
        if let Some((id, at)) = &d.away { let s = d.size.val() * 1.12; let r = rect(at[0] - s / 2.0, at[1] - s / 2.0, s, s); let f = c.fluid; c.fluid = true; draw_icon(c, &self.apps.icon(id), r); c.fluid = f; if e.point(at[0], at[1]).1 < e.back(b).y - 50.0 { label(c, &t("Remove"), at[0], r.y - 10.0, 1.0, th, self.w); } }
        else if d.label.val() > 0.01 && !self.fold.pane.shown { if e.k != 0 { let v = e.back(b); let top = d.over.and_then(|o| d.items.get(o)).map_or(v.y, |i| e.back(i.r).y).min(v.y) - 10.0; let p = e.turn(rect(d.lx.val(), top, 0.0, 0.0)); label_beside(c, &d.said, p.x, p.y, e.k == 1, d.label.val(), th); return; } let top = d.over.and_then(|o| d.items.get(o)).map_or(b.y, |i| i.r.y); label(c, &d.said, d.lx.val(), top.min(b.y) - 10.0, d.label.val(), th, self.w); }
    }
}
/// A ball that hops: flat where it touches the ground, long while it flies.
fn squash(r: Rect, t: f32) -> Rect { let near = t.min(1.0 - t) / 0.13; let k = (0.07 * (1.0 - 2.0 * t).abs() - 0.21 * (-near * near).exp()) * sysanim::soft(); let (w, h) = (r.w * (1.0 - k * 0.8), r.h * (1.0 + k)); rect(r.cx() - w / 2.0, r.bottom() - h, w, h) }
pub fn draw_icon(c: &mut Rec, icon: &str, r: Rect) { if let Ok(i) = gfx::assets::fetch(icon, r.w * c.scale * 1.6) { let k = (r.w / i.w as f32).min(r.h / i.h as f32); let q = if (i.w as f32 / i.h as f32 - 1.0).abs() < 0.02 { r } else { r.mid(i.w as f32 * k, i.h as f32 * k) }; c.image(&i, None, q, 0.0, None); } else { c.fill(r, r.w * 0.34, white(0.12)); } }
pub fn badge(c: &mut Rec, s: &str, r: Rect, th: Theme) { let t = gfx::text(s, &Style::new(r.w * 0.21, 600), &Lay::default()); let h = r.w * 0.34; let w = (t.w + h * 0.6).max(h); let b = rect(r.right() - w * 0.72, r.y - h * 0.22, w, h); c.shadow(b, h / 2.0, 4.0, 1.0, black(0.3), true); c.fill(b, h / 2.0, th.tone(Tone::Red)); c.text(&t, b.cx() - t.w / 2.0, b.cy() - t.h / 2.0, white(1.0)); }
/// A word in a small bubble over a point.
pub fn label(c: &mut Rec, s: &str, x: f32, bottom: f32, a: f32, th: Theme, w: f32) {
    let k = a.clamp(0.0, 1.0); let t = gfx::text(s, &Style::new(13.0, 500), &Lay { width: 300.0, align: Align::Start, lines: 1 }); let (bw, bh) = (t.w + 24.0, 28.0); let r = rect((x - bw / 2.0).clamp(6.0, (w - bw - 6.0).max(6.0)), bottom - bh + 4.0 * (1.0 - k), bw, bh); let l = th.look(Glass::Menu); let f = c.fluid; c.fluid = true;
    c.with(|c| { c.fade(k); c.zoom(0.9 + 0.1 * k, r.cx(), r.bottom()); c.glass(r, [10.0; 4], l); c.shadow(r, 10.0, 10.0, 3.0, black(0.28), true); c.ring(r, 10.0, 1.0, th.rim()); c.text(&t, r.x + 12.0, r.cy() - t.h / 2.0, th.tone(Tone::Text)); }); c.fluid = f;
}
/// The same beside a point, for a dock at the side.
fn label_beside(c: &mut Rec, s: &str, x: f32, y: f32, right: bool, a: f32, th: Theme) {
    let k = a.clamp(0.0, 1.0); let t = gfx::text(s, &Style::new(13.0, 500), &Lay { width: 300.0, align: Align::Start, lines: 1 }); let (w, h) = (t.w + 24.0, 28.0); let r = rect(if right { x } else { x - w }, y - h / 2.0, w, h); let l = th.look(Glass::Menu); let f = c.fluid; c.fluid = true;
    c.with(|c| { c.fade(k); c.zoom(0.9 + 0.1 * k, if right { r.x } else { r.right() }, r.cy()); c.glass(r, [10.0; 4], l); c.shadow(r, 10.0, 10.0, 3.0, black(0.28), true); c.ring(r, 10.0, 1.0, th.rim()); c.text(&t, r.x + 12.0, r.cy() - t.h / 2.0, th.tone(Tone::Text)); }); c.fluid = f;
}
#[allow(unused)]
fn own(o: Owner) -> bool { matches!(o, Owner::Own(_)) }
/// The last files that came into a folder.
fn recent(d: &str, a: &mut Acts) -> Vec<ui::Item> { let mut l: Vec<(std::time::SystemTime, String, String)> = std::fs::read_dir(d).into_iter().flatten().flatten().filter_map(|e| { let n = e.file_name().to_str()?.to_string(); if n.starts_with('.') { return None; } Some((e.metadata().ok()?.modified().ok()?, n, e.path().to_str()?.to_string())) }).collect(); l.sort_by(|a, b| b.0.cmp(&a.0)); l.truncate(8); l.into_iter().map(|(_, n, p)| { let m = if n.chars().count() > 38 { format!("{}…{}", n.chars().take(22).collect::<String>(), n.chars().skip(n.chars().count() - 14).collect::<String>()) } else { n }; item(&m, a.on(Msg::OpenFile(p))).sym("file") }).collect() }
#[cfg(test)]
mod tests {
    use crate::{board::Board, conf::Conf};
    fn go(b: &mut Board) { for _ in 0..90 { b.tick(1.0 / 60.0); } }
    fn inside(b: &Board) -> bool { let r = b.dock.bar; let e = b.dock.side; let v = e.back(r); v.x >= 0.0 && v.right() <= e.space().0 && b.dock.items.iter().all(|i| { let i = e.back(i.r); i.x >= v.x && i.right() <= v.right() + 0.01 }) }
    #[test] fn at_the_side() {
        for side in ["left", "right"] { let c = Conf { done: true, dock_side: side.into(), dock_zoom: 1.0, ..Default::default() }; let mut b = Board::new(1366, 768, 1.0, c, true); b.setup = None; b.stale = true; go(&mut b); let r = b.dock.bar; assert!(inside(&b) && r.h > r.w * 3.0 && r.y >= crate::bar::H && if side == "left" { r.x < 20.0 } else { r.right() > b.w - 20.0 }, "{side}: {r:?}"); let a = b.work(); assert!(a.bottom() == b.h && if side == "left" { a.x >= r.right() } else { a.right() <= r.x }, "{side}: {a:?} {r:?}");
            let i = b.dock.items.iter().find(|i| i.id == "music").unwrap().r; assert!(b.dock_moved(i.cx(), i.cy())); go(&mut b); assert!(inside(&b)); let o = b.dock.over.unwrap(); assert_eq!(b.dock.items[o].id, "music"); assert!(b.dock.items[o].r.w > i.w * 1.5 && !b.dock_moved(b.w / 2.0, i.cy())); }
    }
    #[test] fn it_never_leaves_the_screen() {
        let ids: Vec<String> = (0..34).map(|i| format!("app{i}")).collect(); let conf = |n: usize| Conf { done: true, dock: ids[..n].to_vec(), dock_size: 84.0, dock_zoom: 1.0, ..Default::default() };
        for (w, h) in [(1024, 768), (1366, 768), (2560, 1440)] { for n in [0, 6, 14, 34] {
            let mut b = Board::new(w, h, 1.0, conf(n), true); b.setup = None; b.stale = true; go(&mut b); assert!(inside(&b), "{w} {n}: {:?}", b.dock.bar); let small = b.dock.size.goal(); if n == 0 || w == 2560 && n == 6 { assert_eq!(small, 84.0); } if w == 1024 && n == 14 { assert!(small < 60.0); }
            // under the pointer too, wherever it is
            for k in 0..=12 { let r = b.dock.bar; let x = r.x + 1.0 + (r.w - 2.0) * k as f32 / 12.0; let y = r.cy(); b.dock_moved(x, y); go(&mut b); assert!(inside(&b), "{w} {n} at {x}: {:?}", b.dock.bar);
                // the one that is pointed at is the largest, or beside it
                b.dock_moved(x, y); if let Some(o) = b.dock.at(x) { let big = b.dock.items.iter().map(|i| i.r.w).fold(0.0, f32::max); assert!(b.dock.items[o].r.w > big * 0.84 && big > small, "{w} {n} at {x}: {} of {big}", b.dock.items[o].r.w); } }
            b.dock.leave(); go(&mut b); b.conf.dock.truncate(2); b.stale = true; b.dock_sync(); go(&mut b); assert_eq!(b.dock.size.goal(), 84.0, "it grows back"); } }
    }
}

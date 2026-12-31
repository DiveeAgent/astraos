//! All apps at once; all windows at once; from one app to the next.
use crate::board::*;
use crate::lang::t;
use crate::pane::{Acts, Pane};
use gfx::{black, rect, white, Lay, Rec, Rect, Style};
use sysanim::{Anim, Motion, Spring};
use ui::*; use ui::kit::pane::nothing;

#[derive(Clone, Debug, PartialEq)]
pub enum A { Find(String), Cat(String), First }
pub struct Pad { pub pane: Pane, pub find: String, pub cat: String }
impl Pad { pub fn new(t: Theme) -> Pad { Pad { pane: Pane::new(t).grow(1.14, 0.5, 0.45).spring(Spring::new(0.46, 0.8)), find: String::new(), cat: String::new() } } pub fn tick(&mut self, dt: f32) -> bool { self.pane.tick(dt) } }
pub fn category(c: &str) -> String { match c { "work" => "Productivity", "create" => "Creativity", "media" => "Entertainment", "internet" => "Internet", "games" => "Games", "develop" => "Development", "learn" => "Education", "system" => "System", _ => "Utilities" }.into() }

impl Board {
    pub fn pad_do(&mut self, a: A) { match a { A::Find(s) => self.pad.find = s, A::Cat(c) => self.pad.cat = if self.pad.cat == c { String::new() } else { c }, A::First => { if let Some(a) = self.pad_apps().first().map(|a| a.id.clone()) { self.open_app(&a); } } } }
    fn pad_apps(&self) -> Vec<&crate::apps::App> { let mut v: Vec<(i32, &crate::apps::App)> = self.apps.all.iter().filter(|a| !a.hidden && (self.pad.cat.is_empty() || a.cat == self.pad.cat)).filter_map(|a| if self.pad.find.is_empty() { Some((0, a)) } else { crate::spot::score(&self.pad.find, &a.name).or_else(|| crate::spot::score(&self.pad.find, &a.words).map(|s| s - 300)).map(|s| (-s, a)) }).collect(); v.sort_by_key(|x| x.0); v.into_iter().map(|x| x.1).collect() }
    pub fn pad_key(&mut self, k: &Key) { if matches!(k.name.as_str(), "enter" | "return") { self.pad_do(A::First); } else { self.pad.pane.ui.key(k); } self.stale = true; }
    pub fn pad_view(&mut self) {
        let mut a = Acts::default(); let mut cats: Vec<String> = vec![]; for x in &self.apps.all { if !x.hidden && !cats.contains(&x.cat) { cats.push(x.cat.clone()); } } cats.sort(); let light = !self.theme.dark; let w = |x: f32| if light { Col::from(Tone::Text) } else { white(x).into() };
        let mut f = field(self.pad.find.clone(), t("Search"), a.text(|s| Msg::Pad(A::Find(s)))).fill_w().focus().key("q"); if let Kind::Field { bare, size, .. } = &mut f.kind { *bare = true; *size = 15.0; } let find = row().gap(9.0).w(300.0).h(40.0).pad2(15.0, 0.0).round(20.0).glass(Glass::Panel).border(1.0, Tone::Line).add(symbol("magnifying-glass.bold", 16.0).col(Tone::Text2)).add(f);
        let mut p = row().gap(8.0); for c in &cats { let on = self.pad.cat == *c; p = p.add(text(t(&category(c)), 13.0).weight(600).col(if on { Col::from(Tone::OnAccent) } else { w(0.92) }).pad2(15.0, 7.0).round(16.0).bg(if on { Col::from(Tone::Accent) } else { white(if light { 0.5 } else { 0.13 }).into() }).press(0.92).light().tap(a.on(Msg::Pad(A::Cat(c.clone())))).key(("c", c))); }
        let z = (self.h * 0.105).clamp(72.0, 116.0); let list = self.pad_apps(); let none = list.is_empty(); let mut g = grid(z * 1.62).fill_w().gap(z * 0.28); for (i, x) in list.iter().enumerate() { let pin = self.conf.dock.contains(&x.id); let mut m = vec![item(&t("Open"), a.on(Msg::Open(x.id.clone()))).sym("arrow-square-out"), item(&t(if pin { "Remove from Dock" } else { "Keep in Dock" }), a.on(Msg::Pin(x.id.clone(), !pin))).sym("push-pin"), item(&t("Add to Desktop"), a.on(Msg::Conf("desk_app".into(), x.id.clone().into()))).sym("desktop")]; if !x.system { m.push(line()); m.push(item(&t("Uninstall…"), a.on(Msg::Conf("remove_app".into(), x.id.clone().into()))).sym("trash").red()); }
            g = g.add(column().gap(9.0).align(Side::Center).fill_w().pad2(4.0, 8.0).press(0.9).tap(a.on(Msg::Open(x.id.clone()))).ctx(m).key(("a", &x.id)).enter(Trans::Zoom).exit(Trans::Zoom).wait(0.006 * i.min(40) as f32).add(app_icon(&x.icon, z)).add(text(x.name.clone(), 13.5).weight(500).col(w(0.97)).lines(1).center())); }
        let top = crate::bar::H; let [l, r, dock] = self.dock.gaps(&self.conf); let mut c = column().gap(20.0).align(Side::Center).fill().pad4(l, top + 26.0, r, dock + 6.0).add(find).add(p); c = c.add(if none { nothing("magnifying-glass", &t("No apps found"), &t("Try a different search.")) } else { scroll(column().fill_w().align(Side::Fill).pad2(self.w * 0.10, 6.0).add(g)).fill() }); let r = rect(0.0, 0.0, self.w, self.h); self.pad.pane.view(r, |o| { *o = a; c });
    }
    /// The wallpaper, out of focus: the ground of all that covers everything.
    pub fn soft(&self, c: &mut Rec, a: f32, dark: f32) { let r = rect(0.0, 0.0, self.w, self.h); c.with(|c| { c.fade(a.clamp(0.0, 1.0)); c.image(&self.wall_soft, None, r, 0.0, None); c.fill(r, 0.0, black(dark)); }); }
    /// The same, as bright or dark as everything else: what is written on it has the colour of text.
    pub fn ground(&self, c: &mut Rec, a: f32, dark: f32) { if self.theme.dark { return self.soft(c, a, dark); } let r = rect(0.0, 0.0, self.w, self.h); c.with(|c| { c.fade(a.clamp(0.0, 1.0)); c.image(&self.wall_soft, None, r, 0.0, None); c.fill(r, 0.0, white(0.42)); }); }
    pub fn pad_draw(&mut self, c: &mut Rec) { let a = self.pad.pane.open.val(); if a < 0.003 { return; } self.ground(c, a, 0.18); self.pad.pane.draw(c);
        // (what goes away under the dock fades instead of being cut)
        let end = self.h - self.dock.gaps(&self.conf)[2] - 6.0; for i in 0..32 { let t = (i as f32 + 0.5) / 32.0; c.with(|c| { c.clip(rect(0.0, end - 32.0 + i as f32, self.w, 1.0)); self.ground(c, a * t * t * (3.0 - 2.0 * t), 0.18); }); }
    }

    // ---- all windows
    /// Where each window goes when all are shown.
    pub fn mission_slots(&self) -> Vec<(u32, Rect)> {
        if self.mission.val() < 0.001 && !self.mission_on { return vec![]; } let one = self.mission_app.as_ref(); let top = crate::bar::H + if one.is_some() { 24.0 } else { 118.0 }; let [l, r, d] = self.dock.gaps(&self.conf); let wide = self.w - l - r; let area = rect(l + wide * 0.04, top, wide * 0.92, self.h - top - d - 40.0); let mut out = vec![];
        for s in 0..self.spaces { let mut v: Vec<(u32, Rect)> = self.wins.iter().filter(|w| w.seen() && w.space == s && one.is_none_or(|o| *o == w.app)).map(|w| (w.id, w.r)).collect(); if v.is_empty() { continue; } v.sort_by(|a, b| a.0.cmp(&b.0)); let n = v.len(); let gap = 34.0; let mut best = (0.0f32, 1);
            for rows in 1..=n.min(5) { let per = n.div_ceil(rows); let mut k = f32::MAX; let mut tall = 0.0; for r in v.chunks(per) { let h = r.iter().map(|w| w.1.h).fold(0.0, f32::max); let w: f32 = r.iter().map(|w| w.1.w).sum(); k = k.min((area.w - gap * (r.len() - 1) as f32) / w); tall += h; } k = k.min((area.h - (gap + 18.0) * (v.chunks(per).len()) as f32) / tall).min(0.86); if k > best.0 { best = (k, per); } }
            let (k, per) = best; let k = k.max(0.05); let hs: Vec<f32> = v.chunks(per).map(|r| r.iter().map(|w| w.1.h).fold(0.0, f32::max) * k).collect(); let total: f32 = hs.iter().sum::<f32>() + (gap + 18.0) * (hs.len() - 1) as f32; let mut y = area.y + (area.h - total) / 2.0; for (r, h) in v.chunks(per).zip(hs) { let mut r: Vec<_> = r.to_vec(); r.sort_by(|a, b| a.1.cx().total_cmp(&b.1.cx())); let w: f32 = r.iter().map(|w| w.1.w * k).sum::<f32>() + gap * (r.len() - 1) as f32; let mut x = area.cx() - w / 2.0; for (id, q) in r { out.push((id, rect(x, y + (h - q.h * k) / 2.0, q.w * k, q.h * k))); x += q.w * k + gap; } y += h + gap + 18.0; } } out
    }
    fn strip(&self) -> Vec<Rect> { if self.mission_app.is_some() { return vec![]; } let h = 76.0; let w = h * self.w / self.h; let n = self.spaces as usize + (self.spaces < 6) as usize; let total = n as f32 * (w + 16.0) - 16.0; (0..n).map(|i| rect((self.w - total) / 2.0 + i as f32 * (w + 16.0), crate::bar::H + 12.0, w, h)).collect() }
    /// The sign that takes a desktop away, in the corner of its picture.
    fn strip_x(r: &Rect) -> Rect { rect(r.x - 7.0, r.y - 7.0, 22.0, 22.0) }
    pub fn mission_click(&mut self, x: f32, y: f32) {
        if self.spaces > 1 { if let Some(i) = self.strip().iter().take(self.spaces as usize).position(|r| Board::strip_x(r).has(x, y)) { self.drop_space(i as i32); return; } }
        for (i, r) in self.strip().into_iter().enumerate() { if r.inset(-4.0).has(x, y) { if i as i32 == self.spaces { self.spaces += 1; } let i = i as i32; self.go_space(i); self.set_mission(false); return; } } let me: Vec<u32> = self.wins.iter().filter(|w| w.space == self.space).map(|w| w.id).collect(); let hit = self.mission_slots().into_iter().find(|s| me.contains(&s.0) && s.1.has(x, y)); self.set_mission(false); if let Some(h) = hit { self.raise(h.0); }
    }
    pub fn mission_draw(&mut self, c: &mut Rec) {
        let m = self.mission.val(); if m < 0.004 { return; } let k = m.clamp(0.0, 1.0); let th = self.theme; let f = c.fluid; c.fluid = self.mission.moving; let [mx, my] = self.mouse;
        c.with(|c| { c.fade(k); c.shift(0.0, -(1.0 - m) * 130.0); let strip = self.strip(); for (i, r) in strip.iter().enumerate() { let here = i as i32 == self.space; let hot = r.has(mx, my); let r = r.zoom(if hot { 1.04 } else { 1.0 }); if i as i32 == self.spaces { let ink = th.tone(Tone::Text); c.fill(r, 12.0, if th.dark { white(if hot { 0.22 } else { 0.12 }) } else { white(if hot { 0.7 } else { 0.45 }) }); c.ring(r, 12.0, 1.0, ink.fade(0.18)); c.symbol("plus.bold", r.mid(22.0, 22.0), ink.fade(0.9)); continue; } c.shadow(r, 12.0, 12.0, 5.0, black(0.4), true); c.image(&self.wall_soft, None, r, 12.0, None); let q = r.w / self.w; for w in self.wins.iter().filter(|w| w.space == i as i32 && w.seen()) { if let Some(img) = &w.img { let b = w.now(); c.image(img, Some(w.src()), rect(r.x + b.x * q, r.y + b.y * q, b.w * q, b.h * q), 3.0, None); } } c.ring(r.inset(if here { -3.0 } else { 0.0 }), if here { 15.0 } else { 12.0 }, if here { 2.5 } else { 1.0 }, if here { th.accent } else { white(0.25) }); if self.spaces > 1 && (hot || Board::strip_x(&strip[i]).has(mx, my)) { let q = Board::strip_x(&strip[i]); c.fill(q, 11.0, gfx::hex(0x2a2a2e)); c.ring(q, 11.0, 1.0, white(0.3)); c.symbol("x.bold", q.mid(11.0, 11.0), white(0.95)); } } });
        let mine: Vec<u32> = self.wins.iter().filter(|w| w.space == self.space).map(|w| w.id).collect(); for (id, r) in self.mission_slots() { if !mine.contains(&id) { continue; } let Some(w) = self.wins.iter().find(|w| w.id == id) else { continue }; let hot = r.has(mx, my) && self.mission_on; if hot { c.ring(r.inset(-4.0), 20.0, 3.0, th.accent.fade(k)); } let s = 30.0; let i = rect(r.cx() - s / 2.0, r.bottom() - s * 0.4, s, s); c.with(|c| { c.fade((k * 2.0 - 1.0).max(0.0)); crate::dock::draw_icon(c, &self.apps.icon(&w.app), i); let t = gfx::text(&w.title, &Style::new(12.5, 600), &Lay { width: r.w.max(80.0), align: gfx::Align::Center, lines: 1 }); c.text(&t, r.cx() - r.w.max(80.0) / 2.0, i.bottom() + 3.0, th.tone(Tone::Text)); }); } c.fluid = f;
    }

    // ---- from app to app
    pub fn switcher_step(&mut self, back: bool) {
        if !self.switcher.on { let mut v: Vec<String> = vec![]; for w in self.wins.iter().rev().filter(|w| w.ready && !w.dying) { if !v.contains(&w.app) { v.push(w.app.clone()); } } if v.is_empty() { return; } self.switcher.apps = v; self.switcher.at = 0; self.switcher.on = true; self.switcher.a.set_with(1.0, Spring::new(0.3, 0.72)); self.switcher.first = true; }
        let n = self.switcher.apps.len() as i32; self.switcher.at = (self.switcher.at as i32 + if back { -1 } else { 1 }).rem_euclid(n) as usize; self.dirty = true;
    }
    pub fn switcher_end(&mut self) { if !self.switcher.on { return; } self.switcher.on = false; self.switcher.a.set_with(0.0, Spring::new(0.22, 1.0)); if let Some(a) = self.switcher.apps.get(self.switcher.at).cloned() { self.open_app(&a); } }
    pub fn switcher_draw(&mut self, c: &mut Rec) {
        let a = self.switcher.a.val(); if a < 0.004 { return; } let th = self.theme; let n = self.switcher.apps.len() as f32; let z = ((self.w - 160.0) / n - 16.0).min(92.0); let w = n * (z + 16.0) + 20.0; let r = rect((self.w - w) / 2.0, self.h / 2.0 - (z + 70.0) / 2.0, w, z + 70.0); let sel = rect(r.x + 10.0 + self.switcher.at as f32 * (z + 16.0), r.y + 12.0, z + 16.0, z + 16.0); if self.switcher.first { self.switcher.m.jump(sel.arr()); self.switcher.first = false; } else { self.switcher.m.go(sel.arr()); }
        let f = c.fluid; c.fluid = true; let s = &self.switcher; c.with(|c| { c.fade(a.clamp(0.0, 1.0)); c.zoom(0.86 + 0.14 * a, r.cx(), r.cy()); c.glass(r, [32.0; 4], th.look(Glass::Panel)); c.shadow(r, 32.0, 44.0, 18.0, black(0.42), true); c.ring(r, 32.0, 1.0, th.rim()); c.fill(Rect::from(s.m.x), 24.0, th.tone(Tone::Text).fade(0.16)); for (i, x) in s.apps.iter().enumerate() { crate::dock::draw_icon(c, &self.apps.icon(x), rect(r.x + 18.0 + i as f32 * (z + 16.0), r.y + 20.0, z, z)); } if let Some(x) = s.apps.get(s.at) { let t = gfx::text(&self.apps.name(x), &Style::new(14.0, 600), &Lay::default()); c.text(&t, (Rect::from(s.m.x).cx() - t.w / 2.0).clamp(r.x + 12.0, r.right() - t.w - 12.0), r.bottom() - 32.0, th.tone(Tone::Text)); } }); c.fluid = f;
    }
}
pub struct Switcher { apps: Vec<String>, at: usize, on: bool, first: bool, a: Anim, m: Motion<4> }
impl Default for Switcher { fn default() -> Self { Switcher { apps: vec![], at: 0, on: false, first: false, a: Anim::at(0.0).with(Spring::SNAPPY), m: Motion::new([0.0; 4]).with(Spring::new(0.24, 0.8)) } } }
impl Switcher { pub fn on(&self) -> bool { self.on } pub fn cancel(&mut self) { self.on = false; self.a.set_with(0.0, Spring::new(0.22, 1.0)); } pub fn tick(&mut self, dt: f32) -> bool { self.a.tick(dt) | self.m.tick(dt) } }

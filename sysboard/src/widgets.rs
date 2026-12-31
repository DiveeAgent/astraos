//! Small windows onto the day, on the desktop and among the notices.
use crate::board::*;
use crate::lang::{self, t, Time};
use crate::pane::{Acts, Pane};
use crate::sky::{self, Sky};
use gfx::{black, rect, white};
use ui::*; use ui::kit::pane::{icon_button};

pub struct Widgets { pub pane: Pane, /// one is taken by hand: which, where in it, where the pointer was, and where it is now
    held: Option<(String, [f32; 2], [f32; 2], Option<[f32; 2]>)> }
impl Widgets { pub fn new(t: Theme) -> Widgets { let mut p = Pane::new(t); p.show(true); Widgets { pane: p, held: None } } }
const Z: f32 = 164.0;

pub fn weather(s: &Sky, wide: bool) -> View {
    let (a, b) = if s.known { sky::colors(s.code, s.day) } else { (gfx::hex(0x44506a), gfx::hex(0x6f7f99)) }; let w = |x: f32| white(x);
    let top = row().align(Side::Start).fill_w().add(column().gap(0.0).add(text(if s.city.is_empty() { t("Weather") } else { s.city.clone() }, 14.0).weight(600).col(w(1.0)).lines(1)).add(text(if s.known { format!("{}°", s.temp) } else { "–".into() }, 40.0).weight(400).col(w(1.0)).lead(1.1).track(-0.02))).add(gap()).add(column().gap(1.0).align(Side::End).add(sky::icon(s.code, s.day, 28.0)).add(text(if s.known { sky::word(s.code) } else { t("Not available yet") }, 12.0).weight(500).col(w(0.95)).lines(1)).add_if(s.known, || text(format!("{}° / {}°", s.hi, s.lo), 12.0).col(w(0.8))));
    let mut c = column().gap(8.0).align(Side::Fill).spread(Spread::Between).pad2(17.0, 14.0).round(26.0).bg(Fill::Down(a.into(), b.into())).border(1.0, Fill::Down(white(0.35).into(), white(0.08).into())).add(top);
    if wide { c = c.add(row().spread(Spread::Between).fill_w().kids(s.hours.iter().take(6).map(|(h, d, k, day)| column().gap(3.0).align(Side::Center).add(text(sky::hour(*h), 11.0).weight(500).col(w(0.75))).add(sky::icon(*k, *day, 19.0)).add(text(format!("{d}°"), 12.0).weight(600).col(w(1.0)))))); } c
}
/// A month of days, the present one in the colour of the system.
pub fn month(tm: &Time, off: i32, a: &mut Acts) -> View {
    let m = tm.mon as i32 + off; let (y, mon) = (tm.y + m.div_euclid(12), m.rem_euclid(12) as usize); let first = (lang::weekday(y, mon, 1) + 6) % 7; let n = lang::month_len(y, mon);
    let mut g = columns(7).gap(1.0).fill_w().key(("m", y, mon)).enter(if off >= 0 { Trans::Right } else { Trans::Left }).exit(Trans::Fade); for d in [1, 2, 3, 4, 5, 6, 0] { g = g.add(text(lang::letter_day(d), 11.0).weight(600).col(Tone::Text3).center().fill_w()); } for i in 0..first { g = g.add(space(1.0).key(("p", i))); }
    for d in 1..=n { let now = off == 0 && d == tm.day; let mut v = pile().h(27.0).fill_w().key(("d", d)); if now { v = v.add(pile().size(27.0, 27.0).round(13.5).bg(Tone::Accent)); } g = g.add(v.add(text(d.to_string(), 12.5).weight(if now { 700 } else { 500 }).col(if now { Tone::OnAccent } else if (first as u32 + d - 1) % 7 > 4 { Tone::Text2 } else { Tone::Text }).center())); }
    column().gap(8.0).align(Side::Fill).add(row().fill_w().add(text(format!("{} {y}", lang::cap(lang::month(mon))), 14.5).weight(600)).add(gap()).add(icon_button("caret-left.bold", a.on(Msg::Cal(-1))).size(26.0, 26.0)).add(icon_button("caret-right.bold", a.on(Msg::Cal(1))).size(26.0, 26.0))).add(g)
}
/// The day as it was designed: its name in red, the number, what is to come
/// and a button for something new.
fn small_day(tm: &Time, g: &crate::agenda::Agenda, dark: bool, open: u32, add: u32) -> View {
    let (a, b, ink, low) = if dark { (gfx::hex(0x212121), gfx::hex(0x101010), white(1.0), gfx::hex(0xcfcfcf)) } else { (white(1.0), gfx::hex(0xededf0), gfx::hex(0x111111), gfx::hex(0x5c5c60)) }; let v = g.today(tm);
    let foot = match v.first() { None => text(t("No Events"), 14.0).weight(400).col(low).lines(2).fill_w(), Some(e) => column().gap(0.0).fill_w().add(text(e.title.clone(), 13.5).weight(500).col(ink).lines(1)).add(text(if e.all { t("All day") } else if v.len() > 1 { format!("{:02}:{:02}  +{}", e.h, e.m, v.len() - 1) } else { format!("{:02}:{:02}", e.h, e.m) }, 12.0).weight(400).col(low).lines(1)) };
    let plus = canvas(33.0, 33.0, vec![Draw::Line(vec![[9.2, 16.5], [23.8, 16.5]], 2.7, Fill::One(gfx::hex(0x1a0505).into())), Draw::Line(vec![[16.5, 9.2], [16.5, 23.8]], 2.7, Fill::One(gfx::hex(0x1a0505).into()))]).size(33.0, 33.0).round(16.5).bg(gfx::hex(0xff0000)).press(0.86).tap(add).key("plus");
    column().gap(0.0).align(Side::Fill).spread(Spread::Between).size(Z, Z).pad4(12.5, 11.0, 12.5, 10.5).round(28.0).bg(Fill::Down(a.into(), b.into())).border(1.0, Fill::Down(white(if dark { 0.12 } else { 0.9 }).into(), white(0.04).into())).press(0.97).tap(open)
        .add(column().gap(0.0).align(Side::Start).add(text(lang::cap(lang::day(tm.wday)), 15.5).weight(500).col(gfx::hex(0xd21212)).lead(1.35).lines(1)).add(text(tm.day.to_string(), 50.0).weight(500).col(ink).lead(0.92).track(-0.01)))
        .add(row().gap(8.0).fill_w().align(Side::Center).add(foot).add(plus))
}
/// The weather in the same measure.
fn small_weather(s: &Sky, open: u32) -> View {
    let (a, b) = if s.known { sky::colors(s.code, s.day) } else { (gfx::hex(0x44506a), gfx::hex(0x6f7f99)) }; let w = |x: f32| white(x);
    column().gap(0.0).align(Side::Fill).spread(Spread::Between).size(Z, Z).pad4(12.5, 11.0, 12.5, 12.0).round(28.0).bg(Fill::Down(a.into(), b.into())).border(1.0, Fill::Down(w(0.2).into(), w(0.05).into())).press(0.97).tap(open)
        .add(row().fill_w().align(Side::Start).add(column().gap(0.0).align(Side::Start).fill_w().add(text(if s.city.is_empty() { t("Weather") } else { s.city.clone() }, 15.5).weight(500).col(w(1.0)).lead(1.35).lines(1)).add(text(if s.known { format!("{}°", s.temp) } else { "–".into() }, 50.0).weight(500).col(w(1.0)).lead(0.92).track(-0.01))).add(sky::icon(s.code, s.day, 24.0)))
        .add(column().gap(0.0).align(Side::Start).add(text(if s.known { sky::word(s.code) } else { t("Not available yet") }, 14.5).weight(400).col(w(0.78)).lines(1)).add_if(s.known, || text(format!("{}° / {}°", s.lo, s.hi), 14.5).weight(400).col(w(0.78))))
}
fn key_of(w: &str) -> u64 { column().key(("w", w)).m.key }
fn fit(p: [f32; 2], z: [f32; 2], a: gfx::Rect) -> [f32; 2] { [p[0].min(a.right() - z[0]).max(a.x), p[1].min(a.bottom() - z[1]).max(a.y)] }
fn clock(tm: &Time) -> View {
    let c = Z / 2.0; let mut o = vec![Draw::Rect([12.0, 12.0, Z - 24.0, Z - 24.0], c - 12.0, Fill::One(Tone::Window.into()))]; for i in 0..12 { let a = i as f32 * std::f32::consts::TAU / 12.0; let (s, k) = a.sin_cos(); let big = i % 3 == 0; o.push(Draw::Line(vec![[c + s * 52.0, c - k * 52.0], [c + s * (62.0 - 0.0), c - k * 62.0]], if big { 3.0 } else { 1.6 }, Fill::One(if big { Tone::Text.into() } else { Tone::Text3.into() }))); }
    let hand = |a: f32, l: f32, w: f32, f: Fill| Draw::Line(vec![[c, c], [c + a.sin() * l, c - a.cos() * l]], w, f); let m = tm.m as f32 / 60.0 * std::f32::consts::TAU; let h = ((tm.h % 12) as f32 + tm.m as f32 / 60.0) / 12.0 * std::f32::consts::TAU; o.push(hand(h, 32.0, 5.0, Fill::One(Tone::Text.into()))); o.push(hand(m, 50.0, 3.5, Fill::One(Tone::Text.into()))); o.push(Draw::Rect([c - 5.0, c - 5.0, 10.0, 10.0], 5.0, Fill::One(Tone::Accent.into()))); canvas(Z, Z, o).size(Z, Z).round(26.0).glass(Glass::Panel).border(1.0, Tone::Line)
}
fn power(s: &crate::host::Sys) -> View { let v = s.battery.unwrap_or(1.0); let mut c = row().gap(16.0).spread(Spread::Center).size(Z, Z).round(26.0).glass(Glass::Panel).border(1.0, Tone::Line); let one = |sym: &str, v: f32, z: f32| column().gap(7.0).align(Side::Center).add(pile().size(z, z).add(ring(Some(v), z).col(if v < 0.2 { Tone::Red } else { Tone::Green })).add(symbol(sym, z * 0.38))).add(text(format!("{:.0}%", v * 100.0), 13.0).weight(600)); let d = s.devs.iter().find(|d| d.on && d.battery.is_some()); c = c.add(one(if s.charging { "lightning.fill" } else { "laptop" }, v, if d.is_some() { 56.0 } else { 84.0 })); if let Some(d) = d { c = c.add(one("headphones", d.battery.unwrap() as f32 / 100.0, 56.0)); } c }

impl Board {
    pub fn widgets_view(&mut self) {
        let tm = self.time; let mut v = vec![]; let mut loose: Vec<View> = vec![]; let s = sky::now(); let gaps = self.dock.gaps(&self.conf); let hand = self.widgets.held.as_ref().and_then(|h| Some((h.0.clone(), h.3?))); let mut a = Acts::default();
        for w in self.conf.widgets.clone() { let x = match w.as_str() { "weather" => weather(&s, true).size(Z * 2.0 + 14.0, Z).press(0.97).tap(a.on(Msg::Open("weather".into()))), "weather-small" => small_weather(&s, a.on(Msg::Open("weather".into()))), "calendar" => small_day(&tm, &self.agenda, self.theme.dark, a.on(Msg::Open("calendar".into())), a.on(Msg::Start("calendar".into(), "new".into()))), "month" => month(&tm, 0, &mut a).pad(16.0).w(Z * 2.0 + 14.0).round(26.0).glass(Glass::Panel).border(1.0, Tone::Line), "clock" => clock(&tm).press(0.97).tap(a.on(Msg::Open("clock".into()))), "battery" => power(&self.host.sys), _ => continue }.shadow(26.0, 10.0, black(0.25)).key(("w", &w)).trans(Trans::Zoom);
            let pair = [("weather-small", "weather"), ("calendar", "month")].into_iter().find(|p| p.0 == w || p.1 == w); let mut m = vec![]; if let Some((s, l)) = pair { for (id, n) in [(s, "Small"), (l, "Large")] { let on = id == w; m.push(item(&t(n), if on { 0 } else { let l: Vec<String> = self.conf.widgets.iter().filter(|x| *x != id).map(|x| if *x == w { id.to_string() } else { x.clone() }).collect(); a.on(Msg::Conf("widgets".into(), serde_json::json!(l))) }).on(on)); } m.push(line()); }
            m.push(item(&t("Edit Widgets…"), a.on(Msg::Settings("widgets".into()))).sym("squares-four")); m.push(item(&t("Remove"), a.on(Msg::Conf("widgets".into(), serde_json::json!(self.conf.widgets.iter().filter(|x| **x != w).collect::<Vec<_>>())))).sym("trash")); let x = x.ctx(m);
            let at = hand.as_ref().filter(|h| h.0 == w).map(|h| h.1).or_else(|| self.conf.widget_at.get(&w).map(|p| self.widget_fit(&w, [p[0] + gaps[0], p[1]]))); match at { Some(p) => loose.push(x.at(0.0, 0.0).shift(p[0], p[1])), None => v.push(x) } }
        if let Some(i) = hand.as_ref().and_then(|h| self.conf.widgets.iter().filter(|w| self.conf.widget_at.contains_key(*w)).position(|w| *w == h.0)) { if i < loose.len() { let x = loose.remove(i); loose.push(x); } }
        // in columns, from the left, below each other
        let [l, _, d] = gaps; let h = self.h - crate::bar::H - d - 20.0; let mut cols: Vec<View> = vec![]; let mut c = column().gap(14.0); let mut r: Option<View> = None; let mut used = 0.0; let broad = |x: &View| matches!(x.m.w, Some(Len::Px(w)) if w > Z + 1.0); let pairs = v.iter().any(broad); for x in v { let wide = broad(&x) || !pairs; let tall = if x.m.h.is_none() { 290.0 } else { Z }; if wide { if let Some(q) = r.take() { c = c.add(q); used += Z + 14.0; } if used + tall > h { cols.push(std::mem::replace(&mut c, column().gap(14.0))); used = 0.0; } c = c.add(x); used += tall + 14.0; } else if let Some(q) = r.take() { c = c.add(q.add(x)); used += Z + 14.0; } else { if used + Z > h { cols.push(std::mem::replace(&mut c, column().gap(14.0))); used = 0.0; } r = Some(row().gap(14.0).add(x)); } } if let Some(q) = r { c = c.add(q); } cols.push(c);
        let v = row().gap(14.0).align(Side::Start).kids(cols).pad4(22.0 + l, 18.0, 0.0, 0.0); let r = rect(0.0, crate::bar::H, self.w, self.h - crate::bar::H); self.widgets.pane.view(r, |o| { *o = a; pile().fill().add(column().fill().add(v)).kids(loose) });
    }
    /// Where it is on the screen, below the bar.
    fn widget_rect(&self, w: &str) -> Option<gfx::Rect> { let r = self.widgets.pane.ui.rect_of(key_of(w))?; let l = self.dock.gaps(&self.conf)[0]; Some(match self.conf.widget_at.get(w) { Some(p) => { let p = fit([p[0] + l, p[1]], [r.w, r.h], self.widget_room()); rect(p[0], p[1], r.w, r.h) } None => r }) }
    fn widget_room(&self) -> gfx::Rect { let [l, r, d] = self.dock.gaps(&self.conf); rect(l + 4.0, 4.0, self.w - l - r - 8.0, self.h - crate::bar::H - d - 8.0) }
    fn widget_fit(&self, w: &str, p: [f32; 2]) -> [f32; 2] { let z = self.widgets.pane.ui.rect_of(key_of(w)).map_or([Z, Z], |r| [r.w, r.h]); fit(p, z, self.widget_room()) }
    /// The pointer is pressed on one of them: it may be a tap, or the start of a move.
    pub fn widget_down(&mut self, x: f32, y: f32) { let y = y - crate::bar::H; self.widgets.held = self.conf.widgets.iter().rev().find_map(|w| self.widget_rect(w).filter(|r| r.has(x, y)).map(|r| (w.clone(), [x - r.x, y - r.y], [x, y], None))); }
    /// true: it is being moved
    pub fn widget_drag(&mut self, x: f32, y: f32) -> bool {
        let y = y - crate::bar::H; let Some((w, by, from, at)) = self.widgets.held.clone() else { return false }; if at.is_none() { if (x - from[0]).hypot(y - from[1]) < 7.0 { return false; }
            // (the others stay where they are)
            self.widgets.pane.ui.cancel(); let l = self.dock.gaps(&self.conf)[0]; for w in self.conf.widgets.clone() { if let Some(r) = self.widget_rect(&w) { self.conf.widget_at.entry(w).or_insert([r.x - l, r.y]); } } }
        let p = self.widget_fit(&w, [x - by[0], y - by[1]]); if let Some(h) = &mut self.widgets.held { h.3 = Some(p); } self.stale = true; true
    }
    /// It is let go: beside another one, or at the edge, it finds the same line.
    pub fn widget_up(&mut self) -> bool {
        let Some((w, _, _, Some(p))) = self.widgets.held.take() else { return false }; let me = self.widget_rect(&w).unwrap_or(rect(0.0, 0.0, Z, Z)); let room = self.widget_room(); let l = self.dock.gaps(&self.conf)[0];
        let (mut xs, mut ys) = (vec![l + 22.0, room.right() - 14.0 - me.w], vec![18.0, room.bottom() - 10.0 - me.h]); for o in self.conf.widgets.iter().filter(|o| **o != w) { if let Some(r) = self.widget_rect(o) { xs.extend([r.x, r.right() - me.w, r.right() + 14.0, r.x - 14.0 - me.w]); ys.extend([r.y, r.bottom() - me.h, r.bottom() + 14.0, r.y - 14.0 - me.h]); } }
        let near = |v: f32, l: &[f32]| l.iter().copied().filter(|x| (x - v).abs() < 12.0).min_by(|a, b| (a - v).abs().total_cmp(&(b - v).abs())).unwrap_or(v).round(); let to = [near(p[0], &xs), near(p[1], &ys)];
        self.conf.widget_at.insert(w, [to[0] - l, to[1]]); self.conf.save(); self.stale = true; true
    }
}
#[cfg(test)]
#[test] fn moved_by_hand() {
    let c = crate::conf::Conf { done: true, widgets: vec!["clock".into(), "calendar".into()], ..Default::default() }; let mut b = Board::new(1366, 768, 1.0, c, true); b.setup = None; b.stale = true; let go = |b: &mut Board| for _ in 0..60 { b.tick(1.0 / 60.0); }; go(&mut b); let y0 = crate::bar::H; let (k, c) = (b.widget_rect("clock").unwrap(), b.widget_rect("calendar").unwrap()); assert_eq!((k.w, c.w), (Z, Z));
    // a small step is no move; a larger one is, and the other one stays
    b.widget_down(k.cx(), k.cy() + y0); assert!(!b.widget_drag(k.cx() + 3.0, k.cy() + y0) && b.widget_drag(k.cx() + 500.0, k.cy() + y0 + 200.0)); assert!(b.widget_up()); go(&mut b); let n = b.widget_rect("clock").unwrap(); assert!((n.x - k.x - 500.0).abs() < 13.0 && (n.y - k.y - 200.0).abs() < 13.0, "{n:?}"); assert_eq!(b.widget_rect("calendar").unwrap(), c);
    // never outside, and beside another one in line with it
    b.widget_down(n.cx(), n.cy() + y0); b.widget_drag(5000.0, 5000.0); b.widget_up(); let n = b.widget_rect("clock").unwrap(); assert!(n.right() <= b.w && n.bottom() <= b.h - y0 - b.dock.gaps(&b.conf)[2]); b.widget_down(n.cx(), n.cy() + y0); b.widget_drag(c.right() + 20.0 + Z / 2.0, c.cy() + y0 + 6.0); b.widget_up(); let n = b.widget_rect("clock").unwrap(); assert_eq!([n.x, n.y], [c.right() + 14.0, c.y]); assert!(!b.widget_up());
}

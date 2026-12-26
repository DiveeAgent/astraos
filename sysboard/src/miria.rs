//! Miria: the circle with waves at the top right, and the talk below it.
use crate::board::*;
use crate::lang::{t, tf};
use crate::pane::{Acts, Pane};
use gfx::{black, hex, rect, white, Color, Paint, Path, Rec, Rect, Xf};
use serde_json::Value;
use std::f32::consts::TAU;
use sysanim::{Anim, Spring};
use ui::*;

#[derive(Clone, Debug, PartialEq)]
pub enum M { Text(String), Go, Say(String), Mic, Clear, Close, /// fetch a language pack
    Pack(String) }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum St { Idle, Hears, Thinks, Speaks }
#[derive(Clone, Debug, PartialEq)]
pub struct Turn { pub me: bool, pub text: String, pub links: Vec<(String, String)>, /// a language pack that can be fetched here
    pub pack: String }
pub struct Miria { /// the language they are talking in; nothing while it is that of the system
    pub tongue: String, /// what was said about missing voices, once for each language
    told: Vec<String>, /// how far the packs are that were offered, as it was last drawn
    far: i32, /// an answer that is read aloud as soon as its voice is here
    waits: Option<(String, String)>, pub pane: Pane, pub keys: bool, pub st: St, pub text: String, pub turns: Vec<Turn>, level: Anim, pub loud: f32, busy: Anim, born: f64, pub wrote: usize, pub heard: std::sync::Arc<std::sync::Mutex<crate::brain::Shared>> }
pub const HUES: [u32; 5] = [0xff2d9b, 0xa03cff, 0x3f7bff, 0x2fe0d0, 0xff9d3c];

impl Miria { pub fn new(th: Theme) -> Miria { Miria { tongue: String::new(), told: vec![], far: 0, waits: None, pane: Pane::new(th).grow(0.7, 0.88, 0.05).spring(Spring::new(0.44, 0.66)), keys: false, st: St::Idle, text: String::new(), turns: vec![], level: Anim::at(0.0).with(Spring::new(0.14, 0.9)), loud: 0.0, busy: Anim::at(0.0).with(Spring::SMOOTH), born: 0.0, wrote: 0, heard: Default::default() } }
    pub fn tick(&mut self, dt: f32, now: f64) -> bool { if self.pane.shown && self.born == 0.0 { self.born = now; } let t = now as f32; let go = match self.st { St::Hears => 0.18 + self.loud, St::Speaks => 0.35 + 0.3 * ((t * 7.0).sin() * (t * 3.1).sin()).abs(), St::Thinks => 0.12, St::Idle => 0.05 }; self.level.set(go.min(1.0)); self.busy.set((self.st == St::Thinks) as u8 as f32); let a = self.pane.tick(dt); self.level.tick(dt) | self.busy.tick(dt) | a | self.pane.there() }
}
/// The small sign in the bar.
pub fn glyph(c: &mut Rec, r: Rect, t: f32, on: bool) { let s = |a: f32| -> Vec<(f32, Color)> { let mut v: Vec<(f32, Color)> = HUES.iter().enumerate().map(|(i, h)| (i as f32 / HUES.len() as f32, hex(*h).fade(a))).collect(); v.push((1.0, hex(HUES[0]).fade(a))); v }; let turn = if on { t * 0.4 } else { 0.0 }; c.fill(r, r.w / 2.0, Paint::Conic((0.5, 0.5), turn, s(1.0))); let q = r.inset(r.w * 0.19); c.fill(q, q.w / 2.0, black(0.28)); let mut p = Path::new(); let (x, y, w) = (q.x, q.cy(), q.w); p.go(x + w * 0.18, y); for i in 1..=8 { let k = i as f32 / 8.0; p.line(x + w * (0.18 + 0.64 * k), y + (k * TAU * 1.0).sin() * w * 0.17); } c.stroke(&p, r.w * 0.09, white(0.95)); }
/// The circle as drawing orders, for views.
pub fn orb(cx: f32, cy: f32, r: f32, t: f32, lv: f32) -> Vec<Draw> {
    let mut o = vec![]; let mut s: Vec<(f32, Col)> = HUES.iter().enumerate().map(|(i, h)| (i as f32 / HUES.len() as f32, hex(*h).into())).collect(); s.push((1.0, hex(HUES[0]).into())); o.push(Draw::Rect([cx - r, cy - r, 2.0 * r, 2.0 * r], r, Fill::Conic([0.5, 0.5, t * 0.35], s))); let q = r * 0.93; o.push(Draw::Rect([cx - q, cy - q, 2.0 * q, 2.0 * q], q, Fill::Radial([0.5, 0.42, 0.62], vec![(0.0, hex(0x2a0f3f).fade(0.72).into()), (0.72, hex(0x160a2b).fade(0.55).into()), (1.0, hex(0x160a2b).fade(0.0).into())])));
    for (k, h) in [(0, 0xff4fb0u32), (1, 0x5fa8ff), (2, 0x6ff5e0), (3, 0xffffff)] { let mut p = vec![]; let n = 28; for i in 0..=n { let u = i as f32 / n as f32; let e = (u * std::f32::consts::PI).sin().powi(2); let x = cx - r * 0.78 + u * r * 1.56; p.push([x, cy + e * r * (0.10 + 0.62 * lv) * ((u * TAU * (1.0 + 0.22 * k as f32)) + t * (2.4 + 0.7 * k as f32) + k as f32 * 1.3).sin()]); } o.push(Draw::Line(p, r * if k == 3 { 0.055 } else { 0.085 }, Fill::One(hex(h).fade(if k == 3 { 0.95 } else { 0.72 }).into()))); }
    o.push(Draw::Rect([cx - r * 0.62, cy - r * 0.9, r * 1.24, r * 0.66], r * 0.33, Fill::Down(white(0.34).into(), white(0.0).into()))); o
}
/// The same, large and alive, straight onto the screen.
fn draw_orb(c: &mut Rec, cx: f32, cy: f32, r: f32, t: f32, lv: f32, busy: f32) {
    let glow = r * (1.5 + 0.5 * lv); c.fill(rect(cx - glow, cy - glow, glow * 2.0, glow * 2.0), glow, Paint::Radial((0.5, 0.5), 0.5, vec![(0.0, hex(HUES[1]).fade(0.5)), (0.6, hex(HUES[0]).fade(0.16)), (1.0, hex(HUES[0]).fade(0.0))]));
    let b = rect(cx - r, cy - r, 2.0 * r, 2.0 * r); let mut s: Vec<(f32, Color)> = HUES.iter().enumerate().map(|(i, h)| (i as f32 / HUES.len() as f32, hex(*h))).collect(); s.push((1.0, hex(HUES[0]))); c.fill(b, r, Paint::Conic((0.5, 0.5), t * (0.3 + 1.1 * busy), s)); let q = b.inset(r * 0.07); c.fill(q, q.w / 2.0, Paint::Radial((0.5, 0.44), 0.56, vec![(0.0, hex(0x240c38).fade(0.86)), (0.7, hex(0x170a2c).fade(0.66)), (1.0, hex(0x170a2c).fade(0.0))]));
    for (k, h) in [(0, 0xff4fb0u32), (1, 0x8a6bff), (2, 0x4fa3ff), (3, 0x6ff5e0), (4, 0xffffff)] { let mut p = Path::new(); let n = 36; for i in 0..=n { let u = i as f32 / n as f32; let e = (u * std::f32::consts::PI).sin().powi(2); let x = cx - r * 0.82 + u * r * 1.64; let y = cy + e * r * (0.07 + 0.66 * lv) * (1.0 - 0.12 * k as f32) * ((u * TAU * (0.9 + 0.24 * k as f32)) + t * (2.2 + 0.8 * k as f32) + k as f32 * 1.7).sin(); if i == 0 { p.go(x, y); } else { p.line(x, y); } } c.stroke(&p, r * if k == 4 { 0.05 } else { 0.075 }, hex(h).fade(if k == 4 { 0.96 } else { 0.7 })); }
    c.fill(rect(cx - r * 0.6, cy - r * 0.92, r * 1.2, r * 0.6), r * 0.3, Paint::down(white(0.32), white(0.0))); c.ring(b, r, 1.0, white(0.3)); let _ = Xf::ONE;
}
const W: f32 = 372.0;
/// Below what she says about a missing voice: the way to get it, how far it is, or that it is here.
fn fetch(p: &str, a: &mut Acts) -> View {
    let mb = |b: u64| format!("{} MB", (b as f64 / 1e6).round()); let small = |s: String| text(s, 12.5).col(Tone::Text2).lines(1); let r = row().gap(9.0).fill_w().h(32.0).key("pack");
    let button = |s: &str, a: &mut Acts| kit::pane::button_with("download-simple.bold", &t(s), kit::Look::Main, a.on(Msg::Miria(M::Pack(p.into())))); if crate::models::there(p) { return r.add(symbol("check-circle.fill", 18.0).col(Tone::Green)).add(small(t("Installed"))); }
    match crate::models::at(p) { Some(k) if k >= 0.0 => r.add(ring(Some(k), 18.0)).add(small(if k >= 0.99 { t("Checking…") } else { format!("{}%", (k * 100.0) as i32) })), Some(k) if k < -1.5 => r.add(button("Try again", a)).add(small(t("Not enough room"))), Some(_) => r.add(button("Try again", a)).add(small(t("Not delivered"))), None => r.add(button("Download", a)).add(small(mb(crate::models::size(p)))) }
}
impl Board {
    pub fn miria_open(&mut self, on: bool) { if on && !self.conf.miria { return; } if on { self.control.show(false); self.petal.pane.show(false); self.notes.pane.show(false); self.spot.hide(); self.menu.close(); self.bar.open = None; } self.miria.pane.show(on); self.miria.keys = on; self.miria.born = self.now; if on { if self.miria.turns.is_empty() && self.conf.miria_voice { self.miria_do(M::Mic); } } else { self.brain_stop(); self.miria.st = St::Idle; } self.stale = true; }
    pub fn miria_do(&mut self, m: M) {
        match m { M::Text(s) => { if !s.is_empty() && self.miria.st == St::Hears { self.brain_stop(); self.miria.st = St::Idle; } self.miria.text = s; } M::Go => { let s = std::mem::take(&mut self.miria.text); if !s.trim().is_empty() { self.miria_say(s.trim().to_string()); } } M::Say(s) => self.miria_say(s), M::Clear => { self.miria.turns.clear(); self.miria.tongue.clear(); self.miria.told.clear(); self.miria.waits = None; } M::Close => self.miria_open(false), M::Pack(p) => crate::models::get(&p), M::Mic => { if self.miria.st == St::Hears { self.brain_heard(); } else { self.miria.st = St::Hears; self.miria.loud = 0.0; if self.conf.sound_ui { crate::sound::play("listen"); } self.brain_listen(); } } } self.stale = true;
    }
    /// A mind comes with an ear, and with voices if she is to speak.
    pub fn miria_get(&mut self, id: &str) { crate::models::get(id); if crate::models::ALL.iter().any(|m| m.id == id) { crate::models::get("ear"); if self.conf.miria_voice { crate::models::voices(&self.conf.lang); } } }
    /// The language they are talking in.
    pub fn miria_tongue(&self) -> String { if self.miria.tongue.is_empty() { self.conf.lang.clone() } else { self.miria.tongue.clone() } }
    fn miria_say(&mut self, s: String) { let now = self.miria_tongue(); let l = crate::talk::guess(&s, &now).map_or(now, String::from); self.miria_said(s, l); }
    fn miria_said(&mut self, s: String, l: String) { self.miria.tongue = l; self.miria.waits = None; self.miria_turn(true, s.clone(), vec![], ""); self.miria.st = St::Thinks; self.brain_ask(s); }
    fn miria_turn(&mut self, me: bool, text: String, links: Vec<(String, String)>, pack: &str) { self.miria.turns.push(Turn { me, text, links, pack: pack.into() }); if self.miria.turns.len() > 30 { self.miria.turns.remove(0); } self.stale = true; }
    /// Her answer, in the voice of its language. Where that is not on this
    /// computer she says so in English, and it can be fetched right there.
    pub fn miria_tell(&mut self, s: String, links: Vec<(String, String)>) {
        self.miria_turn(false, s.clone(), links, ""); self.miria.st = St::Idle; if s.is_empty() || !self.conf.miria_voice { return; }
        let now = self.miria_tongue(); let l = crate::talk::guess(&s, &now).map_or(now, String::from); if crate::models::voice(&l).is_some() { return self.brain_speak(&s, &l); }
        // (who has fetched nothing of her and writes in the language of the system is left in peace)
        if l == self.conf.lang && !crate::models::mouth().is_file() && !self.host.demo { return; }
        let (Some(name), false) = (crate::talk::name(&l), self.miria.told.contains(&l)) else { return }; self.miria.told.push(l.clone());
        let (say, pack) = match crate::models::pack(&l) { Some(p) if crate::models::at(&p).is_some_and(|a| a >= 0.0) => (format!("The {name} language pack is still downloading."), p), Some(p) => (format!("To keep talking in {name}, download the {name} language pack."), p), None => (format!("I can write in {name}, but there is no {name} voice yet."), String::new()) };
        if !pack.is_empty() { self.miria.waits = Some((l, s)); } self.miria_turn(false, say.clone(), vec![], if pack.is_empty() { "-" } else { &pack }); self.brain_speak(&say, "en");
    }
    /// A voice that was missing has come: now the answer is read with it.
    pub fn miria_voices(&mut self) {
        if self.miria.told.is_empty() { return; } let far = self.miria.turns.iter().filter(|x| x.pack.len() > 1).map(|x| crate::models::at(&x.pack).map_or(-5, |k| (k * 100.0) as i32)).sum(); if far != self.miria.far { self.miria.far = far; self.stale = true; }
        let Some((l, _)) = &self.miria.waits else { return }; if self.miria.st != St::Idle || crate::models::pack(l).is_none_or(|p| crate::models::at(&p).is_some()) || crate::models::voice(l).is_none() { return; } let (l, s) = self.miria.waits.take().unwrap(); self.stale = true; if self.miria.pane.shown { self.brain_speak(&s, &l); } }
    pub fn miria_answer(&mut self, r: Result<Value, String>) { match r { Ok(v) => { if let Some(h) = v["heard"].as_str() { let h = h.trim().to_string(); if h.is_empty() { self.miria.st = St::Idle; } else if let Some(l) = v["lang"].as_str() { self.miria_said(h, l.into()); } else { self.miria_say(h); } self.stale = true; return; } let l = v["links"].as_array().map(|a| a.iter().map(|l| (l["title"].as_str().unwrap_or("").into(), l["url"].as_str().unwrap_or("").into())).collect()).unwrap_or_default(); self.miria_tell(v["text"].as_str().unwrap_or("").into(), l); } Err(e) => self.miria_tell(e, vec![]) } }
    pub fn miria_view(&mut self) {
        let m = &self.miria; let mut a = Acts::default(); let mut f = field(m.text.clone(), t(if m.st == St::Hears { "I'm listening…" } else { "Ask Miria" }), a.text(|s| Msg::Miria(M::Text(s)))).fill_w().focus().key("q"); let go = a.on(Msg::Miria(M::Go)); if let Kind::Field { bare, done, .. } = &mut f.kind { *bare = true; *done = go; } let mic = a.on(Msg::Miria(M::Mic));
        let bar = row().gap(6.0).h(44.0).fill_w().pad4(17.0, 0.0, 6.0, 0.0).round(22.0).bg(Tone::Field).border(1.0, Tone::Line).key("bar").add(f).add(pile().size(32.0, 32.0).round(16.0).bg(if m.st == St::Hears { Col::from(Tone::Accent) } else { Tone::Press.into() }).press(0.86).tap(if m.text.is_empty() { mic } else { go }).add(symbol(if !m.text.is_empty() { "arrow-up.bold" } else if m.st == St::Hears { "stop.fill" } else { "microphone.fill" }, 16.0).col(if m.st == St::Hears { Tone::OnAccent } else { Tone::Text })));
        let mut talk = column().gap(9.0).align(Side::Fill).fill_w(); if m.turns.is_empty() { let s = |x: &str, i: &str, a: &mut Acts| { let q = t(x); row().gap(9.0).pad2(13.0, 9.0).fill_w().round(16.0).bg(Tone::Field).press(0.97).light().tap(a.on(Msg::Miria(M::Say(q.clone())))).key(("s", x)).add(symbol(i, 17.0).col(Tone::Accent)).add(text(q, 13.0).weight(500)) }; talk = talk.add(text(t("How can I help?"), 19.0).weight(600).center().fill_w()).add(space(2.0)).add(s("What's the weather like today?", "cloud-sun.fill", &mut a)).add(s("Turn on dark mode", "moon.fill", &mut a)).add(s("Open Notes", "note.fill", &mut a)); }
        for (i, x) in m.turns.iter().enumerate() { let mut b = column().gap(8.0).pad2(14.0, 10.0).round(19.0).max_w(290.0).key(("t", i)).enter(if x.me { Trans::Pop } else { Trans::Up }); b = b.bg(if x.me { Tone::Accent } else { Tone::Field }).add(text(x.text.clone(), 13.5).col(if x.me { Tone::OnAccent } else { Tone::Text }).lead(1.42)); for (n, u) in &x.links { b = b.add(row().gap(8.0).pad2(10.0, 7.0).fill_w().round(12.0).bg(Tone::Press).press(0.97).tap(a.on(Msg::Url(u.clone()))).add(symbol("globe", 15.0).col(Tone::Accent)).add(text(n.clone(), 12.5).weight(500).lines(1))); } if x.pack.len() > 1 { b = b.w(290.0).align(Side::Fill).add(fetch(&x.pack, &mut a)); } let mut r = row().fill_w().key(("r", i)); if x.me { r = r.add(gap()).add(b); } else { r = r.add(b).add(gap()); } talk = talk.add(r); }
        let (said, looks) = if m.st == St::Thinks { let g = m.heard.lock().unwrap(); (g.said.clone(), !g.looks.is_empty()) } else { (String::new(), false) }; if !said.is_empty() { talk = talk.add(row().fill_w().key(("r", m.turns.len())).add(column().gap(8.0).pad2(14.0, 10.0).round(19.0).max_w(290.0).key(("t", m.turns.len())).enter(Trans::Up).bg(Tone::Field).add(text(said, 13.5).col(Tone::Text).lead(1.42))).add(gap())); }
        else if m.st == St::Thinks { talk = talk.add(row().fill_w().key("dr").add(row().gap(5.0).pad2(16.0, 14.0).round(19.0).bg(Tone::Field).key("dots").trans(Trans::Pop).kids((0..3).map(|i| pile().size(7.0, 7.0).round(3.5).bg(Tone::Text2).key(("d", i)))).add_if(looks, || text(t("Searching the web…"), 12.5).col(Tone::Text2))).add(gap())); }
        let mut sc = scroll(talk).fill_w().hug_h().max_h((self.h * 0.5).max(180.0)); if let Kind::Scroll { end, .. } = &mut sc.kind { *end = true; } let v = column().gap(14.0).align(Side::Fill).w(W).pad4(16.0, 98.0, 16.0, 16.0).round(32.0).glass(Glass::Panel).border(1.0, Tone::Line).shadow(50.0, 18.0, black(0.42)).add(sc).add(bar); let h = self.measure(&v, W); let r = rect(self.w - W - 10.0, crate::bar::H + 8.0, W, h); self.miria.pane.view(r, |o| { *o = a; v }); let _ = tf;
    }
    pub fn miria_draw(&mut self, c: &mut Rec) { self.miria.pane.draw(c); let o = self.miria.pane.open.val(); if o < 0.004 { return; } let r = self.miria.pane.r; let k = o.clamp(0.0, 1.2); let f = c.fluid; c.fluid = true; let (cx, cy) = (r.cx() + (1.0 - k) * r.w * 0.36, r.y + 56.0 * k); let (lv, b) = (self.miria.level.val(), self.miria.busy.val()); c.with(|c| { c.fade(k.min(1.0)); draw_orb(c, cx, cy, 33.0 * k * (1.0 + 0.08 * lv), self.now as f32, lv, b); }); c.fluid = f; }
}

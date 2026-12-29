//! With which keyboard one writes: several may be chosen, Alt+Shift goes from
//! one to the next, and a sign in the bar says which it is. Those of Korean,
//! Japanese and Chinese hand their keys to a writer (writer.rs) first: what it
//! has not decided yet stands marked where one writes, and what it could be in
//! a list beside it.
use crate::board::*;
use crate::lang::t;
use crate::pane::Acts;
use crate::places;
use crate::win::Owner;
use crate::writer::{Ask, Korean, Say, Writer};
use gfx::{black, rect, Lay, Rec, Rect, Style};
use std::io::{BufRead, BufReader, Write};
use sysanim::{Anim, Spring};
use ui::*;

/// Where one writes in a program that draws itself.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Spot { /// nobody writes there now; it does not say
    #[default] No, Unknown, /// left, top and height in its window
    At([f32; 3]) }
/// The other process.
struct Far { p: std::process::Child, out: BufReader<std::process::ChildStdout>, ready: bool }
impl Far {
    fn new(who: &str) -> Option<Far> { let me = if cfg!(target_os = "linux") { "/proc/self/exe".into() } else { std::env::current_exe().ok()? }; use std::process::*; let mut p = Command::new(me).args(["--write", who]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?; let out = BufReader::new(p.stdout.take()?); Some(Far { p, out, ready: false }) }
    fn line(&mut self, ms: i32) -> Option<String> { use std::os::fd::AsRawFd; if self.out.buffer().is_empty() { let mut f = libc::pollfd { fd: self.out.get_ref().as_raw_fd(), events: libc::POLLIN, revents: 0 }; if unsafe { libc::poll(&mut f, 1, ms) } <= 0 { return None; } } let mut l = String::new(); (self.out.read_line(&mut l).ok()? > 0).then_some(l) }
    fn ask(&mut self, a: &Ask) -> Option<Say> { if !self.ready { self.line(1200)?; self.ready = true; } let i = self.p.stdin.as_mut()?; writeln!(i, "{}", serde_json::to_string(a).ok()?).ok()?; i.flush().ok()?; serde_json::from_str(&self.line(900)?).ok() }
}
impl Drop for Far { fn drop(&mut self) { let _ = self.p.kill(); let _ = self.p.wait(); } }

#[derive(Default)]
pub struct Pen { who: &'static str, near: Option<Korean>, far: Option<Far>, fell: u8, /// the keys are Latin letters for a while
    pub plain: bool, say: Say, /// what is begun can be seen where one writes; where that is, and where the list hangs
    seen: bool, place: (u32, u32), hang: Option<[f32; 3]>, r: Rect, cells: Vec<Rect>, a: Option<Anim>, /// Alt and Shift, or Shift alone, are held and nothing else was pressed
    both: bool, lone: Option<f64>, /// told in the middle of the screen: which keyboard it is now
    told: (String, String, f32), pub way: Spot, /// the screen is locked, and this keyboard comes back afterwards
    locked: bool, before: String }
impl Pen {
    /// Programs are to say where one writes.
    pub fn on(&self) -> bool { !self.who.is_empty() && !self.plain && self.fell < 3 }
    fn busy(&self) -> bool { !self.say.pre.is_empty() || !self.say.list.is_empty() }
    /// Another key or a button was pressed: what was held was for that.
    pub fn other(&mut self) { self.both = false; self.lone = None; }
    pub fn has(&self, x: f32, y: f32) -> bool { self.busy() && self.r.has(x, y) }
    fn ask(&mut self, a: &Ask) -> Say {
        if let Some(k) = &mut self.near { return k.ask(a); } if self.far.is_none() { self.far = Far::new(self.who); }
        match self.far.as_mut().and_then(|f| f.ask(a)) { Some(s) => s, None => { self.far = None; self.fell += 1; crate::log(&format!("nobody writes {} ({})", self.who, self.fell)); Say::default() } }
    }
}

impl Board {
    /// The keyboard is another one.
    pub fn pen_look(&mut self) {
        self.pen_stop(); let w = places::writer(&self.conf.keys); if w == self.pen.who { self.stale = true; return; } let p = &mut self.pen; (p.who, p.plain, p.fell, p.far) = (w, false, 0, None); p.near = (w == "ko").then(Korean::default); if !w.is_empty() && w != "ko" && cfg!(target_os = "linux") { p.far = Far::new(w); } self.stale = true;
    }
    fn pen_told(&mut self) { let k = self.conf.keys.clone(); let (n, s) = if self.pen.plain { (t("Latin letters"), "A".to_string()) } else { (places::keys_name(&k).to_string(), places::sign(&k).to_string()) }; self.pen.told = (n, s, 1.3); self.dirty = true; self.stale = true; }
    pub fn pen_next(&mut self) { let v = self.conf.boards(); if v.len() < 2 { return; } let i = v.iter().position(|k| *k == self.conf.keys).unwrap_or(0); self.pen_take(v[(i + 1) % v.len()].clone()); }
    pub fn pen_take(&mut self, k: String) { self.conf.keys = k; self.pen.plain = false; self.apply("keys"); self.pen_told(); }
    pub fn pen_plain(&mut self) { if self.pen.who.is_empty() { return; } self.pen_stop(); self.pen.plain = !self.pen.plain; self.pen_told(); }
    /// The sign in the bar, if there is something to say.
    pub fn pen_sign(&self) -> Option<String> { (self.conf.layouts.len() > 1 || !self.pen.who.is_empty()).then(|| if self.pen.plain { "A".into() } else { places::sign(&self.conf.keys).into() }) }
    pub fn pen_menu(&self, a: &mut Acts) -> Vec<Item> { let mut v: Vec<Item> = self.conf.boards().into_iter().map(|k| { let on = k == self.conf.keys; item(places::keys_name(&k), a.on(Msg::Keys(k.clone()))).on(on) }).collect(); if !self.pen.who.is_empty() { v.push(line()); v.push(item(&t("Latin letters"), a.on(Msg::Keys("plain".into()))).on(self.pen.plain)); } v.push(line()); v.push(item(&t("Keyboard settings…"), a.on(Msg::Settings("keyboard".into())))); v }
    /// Alt and Shift together: the next keyboard. Shift alone: Latin letters, where Chinese is written.
    pub fn pen_mods(&mut self, k: &Key, down: bool) {
        if !matches!(k.name.as_str(), "shift" | "alt") { if down { self.pen.other(); } return; } if k.repeat { return; } let many = self.conf.boards().len() > 1; let zh = matches!(self.pen.who, "zh" | "tw"); let n = self.now; let p = &mut self.pen;
        if down { p.both = many && !k.ctrl && !self.mods[2] && (k.name == "shift" && k.alt || k.name == "alt" && k.shift); p.lone = (zh && k.name == "shift" && !k.alt && !k.cmd).then_some(n); }
        else if std::mem::take(&mut p.both) { p.lone = None; self.pen_next(); } else if p.lone.take().is_some_and(|t| n - t < 0.4) { self.pen_plain(); }
    }
    /// The surface of ours in which one writes, and where it lies.
    fn pen_ui(&mut self) -> Option<(&mut Ui, [f32; 2], (u32, u32))> {
        if self.off.pane.shown || self.lock.on || self.shot.on() || self.menu.any() || self.switcher.on() { return None; } let of = |p: &'static str, x: &mut crate::pane::Pane| (p.len() as u32 | 1 << 30, x.ui.focus);
        macro_rules! pane { ($n:literal, $p:expr) => {{ let p = $p; let w = of($n, p); let o = [p.r.x, p.r.y]; return Some((&mut p.ui, o, w)); }} }
        if self.setup.is_some() { pane!("setup", &mut self.setup.as_mut()?.pane) } if self.spot.pane.shown { pane!("spot", &mut self.spot.pane) } if self.pad.pane.shown { pane!("pad", &mut self.pad.pane) } if self.mission_on { return None; }
        if self.notes.writes().is_some() { pane!("answer", &mut self.notes.writes()?.pane) } if self.miria.pane.shown && self.miria.pane.ui.focus != 0 && self.miria.keys { pane!("miriam", &mut self.miria.pane) } if self.petal.pane.shown && self.petal.pane.ui.writes() { pane!("petal.x", &mut self.petal.pane) } if self.control.shown && self.control.ui.writes() { pane!("control.", &mut self.control) } if self.desk.writes() { pane!("thedesk..", &mut self.desk.pane) }
        if self.desk.on { return None; } let i = self.top()?; let w = &mut self.wins[i]; if matches!(w.owner, Owner::Way(_)) { return None; } let r = w.now(); let k = (w.id, w.ui.focus); Some((&mut w.ui, [r.x, r.y], k))
    }
    /// What the writer says is written. Whether the key was for it.
    fn pen_write(&mut self, s: Say, program: bool) -> bool {
        let was = !self.pen.say.pre.is_empty() && self.pen.seen; let took = s.took; let n = self.now;
        if program { match self.pen.way { Spot::At(_) => { self.pen.seen = true; if was || !s.text.is_empty() || !s.pre.is_empty() { self.ways.push(WayOut::Pen(s.text.clone(), s.pre.clone())); } } _ => { self.pen.seen = false; if !s.text.is_empty() { self.puts.retain(|p| !matches!(p.1, WayOut::Back)); self.ways.push(WayOut::Say(s.text.clone())); self.puts.push((n + 2.0, WayOut::Back)); } } } }
        else if let Some((ui, _, _)) = self.pen_ui() { let see = ui.composes() == Some(true); if see { if was || !s.text.is_empty() || !s.pre.is_empty() { ui.compose(&s.text, &s.pre); if s.pre.is_empty() { ui.composed(); } } } else if !s.text.is_empty() { ui.paste(&s.text); } self.pen.seen = see; }
        // (what is pasted into a program may arrive after the key that ended it)
        let late = program && !matches!(self.pen.way, Spot::At(_)) && !s.text.is_empty(); if s.pre.is_empty() && s.list.is_empty() { self.pen.hang = None; } self.pen.say = Say { text: String::new(), ..s }; self.dirty = true; self.stale = true; took || late
    }
    /// A key, before anybody else gets it. `program`: for one that draws itself.
    pub fn pen_key(&mut self, k: &Key, program: bool) -> bool {
        if matches!(k.name.as_str(), "hangul" | "zenkaku_hankaku" | "eisu_toggle" | "hiragana_katakana") && !self.pen.who.is_empty() { self.pen_plain(); return true; }
        if !self.pen.on() || matches!(k.name.as_str(), "shift" | "ctrl" | "alt" | "super" | "altgr" | "capslock" | "numlock" | "") { return false; }
        if k.ctrl || k.alt || k.cmd || self.mods[2] { self.pen_stop(); return false; }
        let place = if program { if self.pen.way == Spot::No { return false; } (self.active().map_or(0, |w| w.id), 0) } else { let Some((ui, _, p)) = self.pen_ui() else { return false }; if ui.composes().is_none() { return false; } p };
        if self.pen.busy() && place != self.pen.place { self.pen_drop(); } self.pen.place = place; let whole = program && !matches!(self.pen.way, Spot::At(_)); if let Some(n) = &mut self.pen.near { n.whole = whole; }
        let s = self.pen.ask(&Ask { k: k.name.clone(), t: k.text.clone(), shift: k.shift, ..Default::default() }); if s == Say::default() && !self.pen.busy() { return false; } self.pen_write(s, program)
    }
    fn pen_program(&self) -> bool { self.key_for_way().is_some() }
    pub fn pen_pick(&mut self, x: f32, y: f32) { let Some(i) = self.pen.cells.iter().position(|r| r.has(x, y)) else { return }; let s = self.pen.ask(&Ask { pick: Some(i), ..Default::default() }); let p = self.pen_program(); self.pen_write(s, p); }
    /// What is begun is written as it stands.
    pub fn pen_stop(&mut self) { if !self.pen.busy() { return; } let s = self.pen.ask(&Ask { stop: true, ..Default::default() }); let p = self.pen_program(); self.pen_write(Say { pre: String::new(), list: vec![], ..s }, p); }
    /// One writes somewhere else already: what stood there stays.
    fn pen_drop(&mut self) { let id = self.pen.place.0; self.pen.ask(&Ask { stop: true, ..Default::default() }); if let Some(w) = self.win(id) { w.ui.composed(); } self.pen.say = Say::default(); self.pen.hang = None; self.dirty = true; }
    /// A password is mostly written with Latin letters: the lock begins with those, and gives back what was there.
    fn pen_lock(&mut self) {
        if self.lock.on == self.pen.locked { return; } self.pen.locked = self.lock.on; let to = if self.lock.on { if places::alone(&self.conf.keys) { return; } self.pen.before = self.conf.keys.clone(); self.conf.boards().into_iter().find(|k| places::alone(k)) } else { Some(std::mem::take(&mut self.pen.before)).filter(|k| !k.is_empty()) };
        if let Some(k) = to { self.conf.keys = k; self.pen_look(); }
    }
    pub fn pen_tick(&mut self, dt: f32) -> bool {
        self.pen_lock();
        if self.pen.busy() { let now = if self.pen_program() { (self.active().map_or(0, |w| w.id), 0) } else { self.pen_ui().map_or((0, 0), |p| p.2) }; if now != self.pen.place { self.pen_drop(); } }
        let on = self.pen.told.2 > 0.0; if on { self.pen.told.2 -= dt; ui::later(self.pen.told.2.max(0.0)); } let a = self.pen.a.get_or_insert_with(|| Anim::at(0.0).with(Spring::new(0.3, 0.8))); a.set(on as u8 as f32); a.tick(dt)
    }
    pub fn pen_draw(&mut self, c: &mut Rec) {
        let th = self.theme; let a = self.pen.a.as_ref().map_or(0.0, |a| a.val());
        if a > 0.004 { let (n, s, _) = &self.pen.told; let m = gfx::text(n, &Style::new(15.0, 600), &Lay::default()); let q = gfx::text(s, &Style::new(17.0, 700), &Lay::default()); let b = (q.w + 20.0).max(44.0); let w = b + m.w + 40.0; let r = rect(((self.w - w) / 2.0).round(), (self.h * 0.72 + 16.0 * (1.0 - a)).round(), w, 58.0); let f = c.fluid; c.fluid = true;
            c.with(|c| { c.fade(a.clamp(0.0, 1.0)); c.glass(r, [20.0; 4], th.look(Glass::Panel)); c.shadow(r, 20.0, 30.0, 12.0, black(0.4), true); c.ring(r, 20.0, 1.0, th.rim()); let k = rect(r.x + 11.0, r.y + 11.0, b, 36.0); c.fill(k, 11.0, gfx::Paint::One(th.tone(Tone::Accent))); c.text(&q, k.cx() - q.w / 2.0, k.cy() - q.h / 2.0, th.accent.ink()); c.text(&m, k.right() + 13.0, r.cy() - m.h / 2.0, th.tone(Tone::Text)); }); c.fluid = f; }
        self.pen.cells.clear(); if !self.pen.busy() || self.pen.say.list.is_empty() && self.pen.seen { return; }
        // where it hangs: under the first of the signs that are begun
        let at = if self.pen_program() { let sp = self.pen.way; self.active().map(|w| { let r = w.now(); match sp { Spot::At([x, y, h]) => [r.x + x, r.y + w.top() + y, h], _ => [r.cx() - 90.0, r.bottom() - 90.0, 20.0] } }) } else { self.pen_ui().and_then(|(ui, o, _)| ui.pen.map(|p| [o[0] + p[0], o[1] + p[1], p[2]])) };
        let Some(at) = at else { return }; let at = match self.pen.hang { Some(h) if (h[1] - at[1]).abs() < 6.0 && at[0] > h[0] - 4.0 => h, _ => { self.pen.hang = Some(at); at } };
        let s = &self.pen.say; let st = |z: f32, w: u16| Style::new(z, w); let pre = (!self.pen.seen && !s.pre.is_empty()).then(|| gfx::text(&s.pre, &st(16.0, 600), &Lay::default())); let num = self.pen.who != "ja" || s.on.is_some(); let l: Vec<_> = s.list.iter().map(|x| gfx::text(x, &st(16.0, 500), &Lay { width: 360.0, lines: 1, ..Default::default() })).collect();
        const ROW: f32 = 30.0; let w = l.iter().chain(&pre).map(|m| m.w).fold(56.0, f32::max) + if num { 46.0 } else { 28.0 } + 12.0; let more = s.more[0] || s.more[1]; let h = 12.0 + ROW * (l.len() + pre.is_some() as usize) as f32 + if more { 16.0 } else { 0.0 }; let y = if at[1] + at[2] + 8.0 + h > self.h - 6.0 { at[1] - 8.0 - h } else { at[1] + at[2] + 8.0 };
        let r = rect((at[0] - 16.0).clamp(6.0, (self.w - w - 6.0).max(6.0)).round(), y.max(crate::bar::H + 2.0).round(), w, h); self.pen.r = r; let mut cells = vec![]; let on = s.on; let more = s.more;
        c.with(|c| { c.glass(r, [14.0; 4], th.look(Glass::Menu)); c.shadow(r, 14.0, 26.0, 10.0, black(0.36), true); c.ring(r, 14.0, 1.0, th.rim()); let mut y = r.y + 6.0; let ink = th.tone(Tone::Text);
            if let Some(m) = &pre { c.text(m, r.x + 16.0, y + (ROW - m.h) / 2.0, ink); y += ROW; if !l.is_empty() { c.fill(rect(r.x + 12.0, y - 1.0, r.w - 24.0, 1.0), 0.0, th.tone(Tone::Line)); } }
            for (i, m) in l.iter().enumerate() { let q = rect(r.x + 6.0, y, r.w - 12.0, ROW); let hot = on == Some(i); if hot { c.fill(q, 9.0, gfx::Paint::One(th.tone(Tone::Accent))); } let col = if hot { th.accent.ink() } else { ink }; if num { let k = gfx::text(&(i + 1).to_string(), &st(11.5, 600), &Lay::default()); c.text(&k, q.x + 10.0, q.cy() - k.h / 2.0, col.fade(0.6)); } c.text(m, q.x + if num { 28.0 } else { 10.0 }, q.cy() - m.h / 2.0, col); cells.push(q); y += ROW; }
            if more[0] || more[1] { for (k, sy, x) in [(more[0], "caret-up.fill", r.cx() - 14.0), (more[1], "caret-down.fill", r.cx() + 2.0)] { c.symbol(sy, rect(x, y + 1.0, 12.0, 12.0), ink.fade(if k { 0.7 } else { 0.2 })); } } });
        self.pen.cells = cells;
    }
}

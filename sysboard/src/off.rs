//! What the power button asks: sleep, restart, shut down, or log out? It covers all
//! else, also the locked screen and the first meeting.
use crate::board::*;
use crate::lang::t;
use crate::pane::{Acts, Pane};
use gfx::{black, hex, rect, white, Color, Rec};
use sysanim::Spring;
use ui::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum O { Shut, Pick(usize), Go(usize) }
/// Its words, sign, colour, and what is done.
const ALL: [(&str, &str, u32, &str); 4] = [("Sleep", "moon.fill", 0x5e5ce6, "sleep"), ("Restart", "arrow-clockwise.bold", 0x30b45a, "restart"), ("Shut Down", "power.bold", 0xff453a, "off"), ("Log Out", "sign-out.bold", 0x0a84ff, "logout")];
pub struct Off { pub pane: Pane, /// the one the keys are on
    pick: Option<usize> }
impl Off { pub fn new(t: Theme) -> Off { Off { pane: Pane::new(t).grow(1.12, 0.5, 0.5).spring(Spring::new(0.42, 0.86)), pick: None } } }
impl Board {
    pub fn off_open(&mut self, on: bool) { if on == self.off.pane.shown || on && self.power.is_some() { return; } if on { self.close_panels(); if self.miria.pane.shown { self.miria_open(false); } if self.shot.on() { self.shot_do(crate::shot::C::Close); } self.saver_end(); self.off.pick = None; } self.off.pane.show(on); self.stale = true; }
    /// Nobody can log out who is not in: over the lock and in the first meeting there are three.
    fn off_n(&self) -> usize { if self.free() { ALL.len() } else { ALL.len() - 1 } }
    pub fn off_do(&mut self, o: O) { match o { O::Shut => self.off_open(false), O::Pick(i) => { self.off.pick = Some(i); self.stale = true; } O::Go(i) => { self.off_open(false); self.set_power(ALL[i].3); } } }
    pub fn off_key(&mut self, k: &Key) {
        if k.repeat && k.name == "power" { return; } let n = self.off_n(); let at = self.off.pick; match k.name.as_str() { "escape" | "power" => self.off_open(false), "right" | "down" | "tab" if !k.shift => self.off_do(O::Pick(at.map_or(0, |i| (i + 1) % n))), "left" | "up" | "tab" => self.off_do(O::Pick(at.map_or(n - 1, |i| (i + n - 1) % n))), "enter" | "return" | "space" | " " => if let Some(i) = at { self.off_do(O::Go(i)); }, _ => {} }
    }
    pub fn off_view(&mut self) {
        let (w, h) = (self.w, self.h); let on = self.off.pane.shown; let mut a = Acts::default(); let shut = a.on(Msg::Off(O::Shut)); let k = (w / 900.0).clamp(0.6, 1.0); let mut l = row().gap(44.0 * k).align(Side::Start).key("all");
        for (i, (n, s, c, _)) in ALL.iter().enumerate().take(self.off_n()) {
            let c: Color = hex(*c); let go = a.on(Msg::Off(O::Go(i))); let here = self.off.pick == Some(i); let d = 104.0 * k;
            l = l.add(column().gap(14.0).align(Side::Center).min_w(128.0 * k).key(("o", i)).wait(i as f32 * 0.03).enter(Trans::Zoom).add(pile().size(d, d).round(d / 2.0).bg(Fill::Down(c.lighter(0.14).into(), c.darker(0.05).into())).border(if here { 4.0 } else { 1.0 }, white(if here { 0.95 } else { 0.22 })).shadow(34.0, 12.0, black(0.34)).press(0.88).light().tap(go).add(symbol(*s, 44.0 * k).col(white(1.0)))).add(text(t(n), 16.0).weight(600).col(white(0.96)).center()));
        }
        let v = pile().fill().bg(black(0.001)).tap(shut).add(column().gap(46.0).align(Side::Center).add(l).add(row().gap(8.0).pad2(24.0, 12.0).round(24.0).glass(Glass::Thin).border(1.0, white(0.16)).press(0.93).light().tap(shut).key("no").add(text(t("Cancel"), 15.0).weight(600).col(white(0.96)))).add(text(if on { t("Restarting, shutting down and logging out close the open apps.") } else { String::new() }, 13.0).col(white(0.62)).key("say")));
        self.off.pane.view(rect(0.0, 0.0, w, h), |o| { *o = a; v });
    }
    /// All that is there steps back, soft and dark, and the choice stands before it.
    pub fn off_draw(&mut self, c: &mut Rec) {
        if !self.off.pane.there() { return; } let k = self.off.pane.open.val().clamp(0.0, 1.0); let full = rect(0.0, 0.0, self.w, self.h); let keep = c.fluid; c.fluid = keep || self.off.pane.open.moving;
        c.with(|c| { c.fade(k); c.glass(full, [0.0; 4], Theme { dark: true, ..self.theme }.look(Glass::Panel)); c.fill(full, 0.0, black(0.42)); }); c.fluid = keep; self.off.pane.draw(c);
    }
}
#[cfg(test)]
mod tests {
    use crate::{board::{Board, In}, conf::Conf, script::key};
    fn go(b: &mut Board, s: f32) { for _ in 0..(s * 60.0) as usize { b.tick(1.0 / 60.0); } }
    fn press(b: &mut Board, k: &str) { b.input(In::Key(key(k), true)); b.input(In::Key(key(k), false)); go(b, 0.7); }
    #[test] fn the_button_asks() {
        let mut b = Board::new(1440, 900, 1.0, Conf { done: true, ..Default::default() }, true); b.setup = None; go(&mut b, 0.5);
        press(&mut b, "power"); assert!(b.off.pane.shown); press(&mut b, "power"); assert!(!b.off.pane.shown, "pressed again: never mind"); press(&mut b, "power"); press(&mut b, "escape"); assert!(!b.off.pane.shown && b.power.is_none());
        // a touch beside it does nothing but close it; one on a sign does what it says
        press(&mut b, "power"); b.input(In::Move(40.0, 700.0)); b.input(In::Button(0, true)); b.input(In::Button(0, false)); go(&mut b, 0.7); assert!(!b.off.pane.shown && b.power.is_none());
        // the same over the locked screen, with keys only
        b.lock_now(); go(&mut b, 1.0); press(&mut b, "power"); assert!(b.off.pane.shown && b.lock.on); press(&mut b, "right"); press(&mut b, "right"); press(&mut b, "enter"); assert_eq!(b.power.map(|p| p.0), Some("restart"));
        let mut b = Board::new(1440, 900, 1.0, Conf { done: true, ..Default::default() }, true); b.setup = None; go(&mut b, 0.5); press(&mut b, "power"); b.input(In::Move(720.0 + 86.0, 400.0)); b.input(In::Button(0, true)); b.input(In::Button(0, false)); go(&mut b, 0.7); assert_eq!(b.power.map(|p| p.0), Some("off"));
    }
}

//! Writing with the voice, wherever one writes: Super+Shift+D begins and ends.
//! One listens, writes down what was said when there is a pause, and listens on.
use crate::board::*;
use crate::lang::t;
use crate::spot::plain;
use gfx::{black, hex, rect, white, Rec, Rect};
use sysanim::{Anim, Spring};
use ui::*;

pub struct Dictate { pub on: bool, a: Anim, loud: Anim, writes: bool, time: f32, wave: [f32; 21], r: Rect }
impl Dictate { pub fn new() -> Dictate { Dictate { on: false, a: Anim::at(0.0).with(Spring::new(0.4, 0.72)), loud: Anim::at(0.0).with(Spring::new(0.16, 0.9)), writes: false, time: 0.0, wave: [0.0; 21], r: rect(0.0, 0.0, 0.0, 0.0) } }
    pub fn has(&self, x: f32, y: f32) -> bool { self.on && self.r.has(x, y) } }
/// Words that are not written but done.
fn act(s: &str) -> Option<&'static str> { let p = plain(s.trim().trim_end_matches(['.', '!', ','])); Some(match p.as_str() { "a capo" | "nuova riga" | "new line" | "neue zeile" | "a la ligne" | "nouvelle ligne" | "nueva linea" | "nova linha" => "\n", "nuovo paragrafo" | "new paragraph" | "neuer absatz" | "nouveau paragraphe" | "nuevo parrafo" | "novo paragrafo" => "\n\n", _ => return None }) }
impl Board {
    pub fn dictate(&mut self, on: bool) {
        if on == self.dict.on || on && (!self.conf.dictation || !self.free()) { return; }
        if on && !self.host.demo && !crate::models::ear().exists() { self.notify_own("microphone.fill", &t("Dictation"), &t("Speech recognition requires an additional download, available in Settings > Miria.")); return; }
        if on { self.close_panels(); if self.miria.pane.shown { self.miria_open(false); } } else { self.brain_stop(); }
        self.dict.on = on; self.dict.writes = false; self.dict.a.set(on as u8 as f32); if self.conf.sound_ui { crate::sound::play(if on { "listen" } else { "done" }); } if on { self.brain_listen(); } self.stale = true;
    }
    /// What was heard. Nothing for a while: it is over.
    pub fn dictated(&mut self, r: Result<serde_json::Value, String>) {
        self.dict.writes = false; match r { Ok(v) => { let s = v["heard"].as_str().unwrap_or("").trim().to_string(); if s.is_empty() { return self.dictate(false); } match act(&s) { Some(x) => self.put(x), None => self.put(&(s + " ")) } self.brain_listen(); } Err(e) => { self.dictate(false); if !e.is_empty() { self.notify_own("microphone-slash.fill", &t("Dictation"), &e); } } } self.stale = true;
    }
    pub fn dict_tick(&mut self, dt: f32) -> bool {
        let d = &mut self.dict; if !d.on && !d.a.moving && d.a.val() < 0.004 { return false; } d.time += dt; let (loud, still) = if self.host.demo { (0.3 + 0.3 * (self.now as f32 * 5.0).sin().abs(), false) } else { let g = self.miria.heard.lock().unwrap(); (g.loud, g.stop) }; d.writes = still; d.loud.set(if d.on && !still { loud } else { 0.0 }); d.loud.tick(dt); d.a.tick(dt);
        let (l, t) = (d.loud.val().max(0.0), d.time); for (i, v) in d.wave.iter_mut().enumerate() { let u = (i as f32 - 10.0) / 10.0; let w = (1.0 - u * u).max(0.0); *v = 0.08 + w * (0.10 + 0.9 * l) * (0.55 + 0.45 * (t * 7.0 + i as f32 * 1.1).sin()) * (0.6 + 0.4 * (t * 4.3 - i as f32 * 0.7).sin()).abs(); } true
    }
    pub fn dict_draw(&mut self, c: &mut Rec) {
        let a = self.dict.a.val(); if a < 0.004 { return; } let th = self.theme; let s = t(if self.dict.writes { "Writing…" } else { "Speak now" }); let m = gfx::text(&s, &gfx::Style::new(13.0, 600), &Default::default()); let w = 134.0 + m.w + 20.0; let r = rect(((self.w - w) / 2.0).round(), self.h - 150.0 + 60.0 * (1.0 - a), w, 46.0); self.dict.r = r; let f = c.fluid; c.fluid = true;
        c.with(|c| { c.fade(a.clamp(0.0, 1.0)); c.glass(r, [23.0; 4], th.look(Glass::Panel)); c.shadow(r, 23.0, 30.0, 12.0, black(0.4), true); c.ring(r, 23.0, 1.0, th.rim());
            let q = rect(r.x + 7.0, r.y + 7.0, 32.0, 32.0); c.fill(q, 16.0, gfx::Paint::down(hex(0xff5d7d), hex(0xff2d55))); c.symbol("microphone.fill", q.inset(7.0), white(1.0));
            for (i, v) in self.dict.wave.iter().enumerate() { let h = (v * 26.0).clamp(3.0, 28.0); let b = rect(r.x + 50.0 + i as f32 * 3.6, r.cy() - h / 2.0, 2.2, h); c.fill(b, 1.1, gfx::Paint::One(th.tone(Tone::Accent))); }
            c.text(&m, r.x + 134.0, r.cy() - m.h / 2.0, th.tone(Tone::Text)); });
        c.fluid = f;
    }
}
#[cfg(test)]
mod tests { #[test] fn done_not_written() { assert_eq!(super::act("A capo."), Some("\n")); assert_eq!(super::act("A capo del mondo"), None); } }

//! Which colour is that? A glass over the screen, dot by dot.
use crate::board::Board;
use crate::lang::t;
use gfx::{black, rect, white, Color, Image, Rec, Style};
use std::sync::Arc;

/// Who waits for the colour.
pub enum For { Us, App(u32, u32), Portal(u32) }
pub struct Pick { pub on: Option<Arc<Image>>, pub wait: Option<u8>, who: For }
impl Pick { pub fn busy(&self) -> bool { self.on.is_some() || self.wait.is_some() } pub fn new() -> Pick { Pick { on: None, wait: None, who: For::Us } } }
impl Board {
    pub fn pick_start(&mut self, who: For) { self.pick_end(None); self.close_panels(); self.shot.pick.who = who; self.shot.pick.wait = Some(2); self.dirty = true; self.stale = true; }
    /// First a picture without our tools, then that one stays while one looks for the dot.
    pub fn pick_look(&mut self) { match self.shot.pick.wait { Some(0) => { self.shot.pick.wait = None; let s = &self.screen; self.shot.pick.on = Some(Image::from(s.w, s.h, s.px().to_vec())); s.lean(); self.dirty = true; } Some(n) => { self.shot.pick.wait = Some(n - 1); self.dirty = true; } None => {} } }
    fn pick_at(&self) -> Option<(Arc<Image>, i32, i32)> { let i = self.shot.pick.on.clone()?; let f = |v: f32, n: i32| ((v * self.scale) as i32).clamp(0, n - 1); let (x, y) = (f(self.mouse[0], i.w), f(self.mouse[1], i.h)); Some((i, x, y)) }
    pub fn pick_take(&mut self) { if let Some((i, x, y)) = self.pick_at() { let c = i.px()[(y * i.w + x) as usize] & 0xffffff; self.pick_end(Some(c)); } }
    pub fn pick_end(&mut self, c: Option<u32>) {
        if self.shot.pick.on.take().is_none() && self.shot.pick.wait.take().is_none() { return; } self.dirty = true; self.stale = true; let w = std::mem::replace(&mut self.shot.pick.who, For::Us); let hex = c.map(|c| format!("#{c:06x}"));
        match w { For::App(a, id) => self.clients.send(a, &wire::ToApp::Answer { id, ok: true, with: hex.map_or(serde_json::Value::Null, Into::into) }), For::Portal(id) => match c { Some(c) => { let f = |n: u32| bus::V::D((c >> n & 255) as f64 / 255.0); crate::portal::done(id, 0, vec![("color", bus::V::R(vec![f(16), f(8), f(0)]))]) } None => crate::portal::done(id, 1, vec![]) }, For::Us => if let Some(h) = hex { let h = h.to_uppercase(); self.copy(h.clone()); self.notify_own("eyedropper.fill", &h, &t("The colour was copied")); } }
    }
    pub fn pick_draw(&mut self, c: &mut Rec) {
        let Some((i, px, py)) = self.pick_at() else { return }; let full = rect(0.0, 0.0, self.w, self.h); c.image(&i, None, full, 0.0, None); let (n, d) = (15, 9.0f32); let z = n as f32 * d; let [mx, my] = self.mouse;
        // (away from the edges of the screen, so that one always sees it)
        let q = rect(if mx + z + 34.0 > self.w { mx - z - 22.0 } else { mx + 22.0 }, if my + z + 64.0 > self.h { my - z - 52.0 } else { my + 22.0 }, z, z + 32.0); let of = |x: i32, y: i32| if x < 0 || y < 0 || x >= i.w || y >= i.h { black(1.0) } else { let p = i.px()[(y * i.w + x) as usize]; Color([(p >> 16 & 255) as f32 / 255.0, (p >> 8 & 255) as f32 / 255.0, (p & 255) as f32 / 255.0, 1.0]) };
        let f = c.fluid; c.fluid = true; c.shadow(q, 18.0, 30.0, 10.0, black(0.45), true);
        // (one picture with round corners: the dots in the first row and the last are cut by them)
        let k = self.scale; let (w, h) = ((q.w * k).round() as i32, (q.h * k).round() as i32); let step = d * k; let (gx, gy) = (px - n / 2, py - n / 2);
        let dots = (0..w * h).map(|o| { let (a, b) = ((((o % w) as f32 + 0.5) / step) as i32, (((o / w) as f32 + 0.5) / step) as i32); if b >= n { return 0xff1c1b22; } let (x, y) = (gx + a.min(n - 1), gy + b); if x < 0 || y < 0 || x >= i.w || y >= i.h { 0xff000000 } else { i.px()[(y * i.w + x) as usize] | 0xff000000 } }).collect(); c.image(&Image::from(w, h, dots), None, q, 18.0, None);
        let me = of(px, py); let m = rect(q.x + (n / 2) as f32 * d, q.y + (n / 2) as f32 * d, d, d); c.ring(m.inset(-1.0), 2.5, 2.0, black(0.75)); c.ring(m, 2.0, 1.5, white(1.0)); c.ring(q, 18.0, 1.0, white(0.35));
        let u = |v: f32| (v * 255.0).round() as u32; let s = format!("#{:02X}{:02X}{:02X}", u(me.0[0]), u(me.0[1]), u(me.0[2])); let w = gfx::text(&s, &Style { mono: true, ..Style::new(13.0, 600) }, &Default::default()); let y = q.y + z + 16.0; let x = q.cx() - (w.w + 22.0) / 2.0; c.fill(rect(x, y - 7.0, 14.0, 14.0), 5.0, me); c.ring(rect(x, y - 7.0, 14.0, 14.0), 5.0, 1.0, white(0.4)); c.text(&w, x + 22.0, y - w.h / 2.0, white(1.0)); c.fluid = f;
    }
}

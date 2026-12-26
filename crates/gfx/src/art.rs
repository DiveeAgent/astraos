//! Pictures that are described instead of stored: grounds of soft light and
//! waves, painted in the size of the screen. They are always sharp, and a little
//! noise keeps the long gradients without steps.
//!
//! One thing a line; places from 0 to 1, across and down:
//!     ground COLOR COLOR                 from the top to the bottom
//!     glow X Y RADIUS COLOR STRENGTH     a light, x and radius in heights
//!     wave Y HEIGHT LENGTH PHASE SOFT FALL COLOR COLOR SHADOW
//!                                        all below a line that swings; from its
//!                                        crest on, one colour turns into the other
use crate::geom::Color;
use crate::image::Image;
use std::sync::Arc;

type C = [f32; 3];
#[derive(Clone)]
enum Part { Glow([f32; 3], C, f32), Wave { y: f32, h: f32, len: f32, at: f32, soft: f32, fall: f32, a: C, b: C, dark: f32 } }
#[derive(Clone)]
pub struct Art { ground: [C; 2], parts: Vec<Part> }

fn mix(a: C, b: C, t: f32) -> C { [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t) }
fn step(a: f32, b: f32, v: f32) -> f32 { let t = ((v - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
impl Art {
    /// The part of the text for the dark or the light picture.
    pub fn read(text: &str, dark: bool) -> Option<Art> {
        let mut on = false; let mut a = Art { ground: [[0.0; 3]; 2], parts: vec![] }; let mut any = false; let col = |s: &str| Color::parse(s).map(|c| [c.0[0], c.0[1], c.0[2]]);
        for l in text.lines().map(str::trim) {
            if l == "dark" || l == "light" { on = (l == "dark") == dark; continue; } if !on || l.is_empty() || l.starts_with("//") { continue; } let w: Vec<&str> = l.split_whitespace().collect(); let n = |i: usize| w.get(i).and_then(|v| v.parse::<f32>().ok());
            match w[0] { "ground" => { a.ground = [col(w.get(1)?)?, col(w.get(2)?)?]; any = true; } "glow" => a.parts.push(Part::Glow([n(1)?, n(2)?, n(3)?], col(w.get(4)?)?, n(5)?)), "wave" => a.parts.push(Part::Wave { y: n(1)?, h: n(2)?, len: n(3)?, at: n(4)?, soft: n(5)?, fall: n(6)?, a: col(w.get(7)?)?, b: col(w.get(8)?)?, dark: n(9)? }), _ => return None }
        } any.then_some(a)
    }
    /// The same, `t` seconds later: the lights wander, the waves roll.
    pub fn later(&self, t: f32) -> Art {
        let mut o = self.clone(); for (i, p) in o.parts.iter_mut().enumerate() { let k = i as f32 * 1.7; match p { Part::Glow(g, _, _) => { g[0] += 0.16 * ((t * 0.071 + k).sin() - k.sin()); g[1] += 0.10 * ((t * 0.053 + k * 1.3).sin() - (k * 1.3).sin()); } Part::Wave { at, y, .. } => { *at += t * (0.008 + 0.0026 * (i % 4) as f32) * if i % 2 == 0 { 1.0 } else { -1.0 }; *y += 0.012 * ((t * 0.11 + k).sin() - k.sin()); } } } o
    }
    pub fn paint(&self, w: i32, h: i32) -> Arc<Image> { self.paint_with(w, h, false) }
    /// `now`: a picture that is shown at once, made by the threads that draw everything else.
    pub fn paint_with(&self, w: i32, h: i32, now: bool) -> Arc<Image> {
        let (w, h) = (w.max(8) as usize, h.max(8) as usize); let mut px = vec![0u32; w * h]; let n = std::thread::available_parallelism().map_or(4, |n| n.get()).min(8); let rows = h.div_ceil(n);
        // (where every wave runs, column by column)
        let tau = std::f32::consts::TAU; let lines: Vec<Vec<(f32, f32)>> = self.parts.iter().map(|p| match p { Part::Wave { y, h: up, len, at, .. } => { let f = |x: f32| y + up * ((x / len + at) * tau).sin() + up * 0.38 * ((x / len * 0.43 + at * 1.7) * tau).cos(); (0..w).map(|x| { let x = x as f32 / h as f32; let d = (f(x + 0.002) - f(x)) / 0.002; (f(x), 1.0 / (1.0 + d * d).sqrt()) }).collect() } _ => vec![] }).collect();
        let part = |k: usize, part: &mut [u32]| for (j, row) in part.chunks_mut(w).enumerate() {
            let yi = k * rows + j; let y = (yi as f32 + 0.5) / h as f32; let base = mix(self.ground[0], self.ground[1], step(-0.1, 1.1, y));
            for (xi, o) in row.iter_mut().enumerate() {
                let x = (xi as f32 + 0.5) / h as f32; let mut c = base;
                for (p, l) in self.parts.iter().zip(&lines) { match p {
                    Part::Glow([gx, gy, r], col, a) => { let d = ((x - gx) * (x - gx) + (y - gy) * (y - gy)) / (r * r); if d < 6.0 { c = mix(c, *col, a * (-d).exp()); } }
                    Part::Wave { soft, fall, a, b, dark, .. } => {
                        // (measured across the line, so that steep parts are as soft as flat ones)
                        let (f, q) = l[xi]; let d = (y - f) * q; if d < -soft { if d > -0.30 && *dark > 0.0 { let k = 1.0 - dark * (d / 0.075).exp(); c = c.map(|v| v * k); } continue; }
                        let deep = 1.0 - (-(d.max(0.0)) / fall).exp(); let mut s = mix(*a, *b, deep); let rim = (-(d.max(0.0)) / 0.012).exp() * 0.10; s = mix(s, [1.0; 3], rim); let t = step(-soft, *soft, d); let k = 1.0 - dark * (1.0 - t); c = mix(c.map(|v| v * k), s, t); }
                } }
                // two hats of noise, each a step of the screen high
                let mut z = (xi as u32).wrapping_mul(0x9E37_79B1) ^ (yi as u32).wrapping_mul(0x85EB_CA77); z ^= z >> 15; z = z.wrapping_mul(0x2C1B_3C6D); z ^= z >> 12; z = z.wrapping_mul(0x297A_2D39); z ^= z >> 15; let u = ((z & 0xffff) as f32 + (z >> 16) as f32) / 65536.0 - 1.0;
                let q = |v: f32| (v * 255.0 + 0.5 + u).clamp(0.0, 255.0) as u32; *o = 0xff00_0000 | q(c[0]) << 16 | q(c[1]) << 8 | q(c[2]);
            } }; let parts: Vec<std::sync::Mutex<&mut [u32]>> = px.chunks_mut(rows * w).map(std::sync::Mutex::new).collect(); let one = |k: usize| part(k, &mut parts[k].lock().unwrap());
        if now { crate::pool::pool().run(parts.len(), &one); } else { std::thread::scope(|s| for k in 0..parts.len() { let one = &one; s.spawn(move || one(k)); }); } drop(parts); Image::from(w as i32, h as i32, px)
    }
}
/// The description of a wallpaper, if it has one.
pub fn find(name: &str, dark: bool) -> Option<Art> { Art::read(&std::fs::read_to_string(crate::assets::dir().join(format!("wallpapers/{name}.art"))).ok()?, dark) }
/// "NAME_dark.png" that is not there may be described in "NAME.art".
pub fn load(p: &std::path::Path, most: i32) -> Option<Arc<Image>> { let s = p.file_stem()?.to_str()?; let (n, k) = s.rsplit_once('_')?; let t = std::fs::read_to_string(p.with_file_name(format!("{n}.art"))).ok()?; let w = most.clamp(64, 3840); Some(Art::read(&t, k == "dark")?.paint(w, w * 10 / 16)) }

#[cfg(test)]
mod tests { use super::*;
    const T: &str = "dark\nground #000010 #102040\nglow 0.4 0.2 0.3 #ff0084 0.5\nwave 0.6 0.05 1.2 0.1 0.002 0.3 #2040ff #000020 0.3\nlight\nground #ffffff #eeeeff\n";
    #[test] fn it_is_painted() { let d = Art::read(T, true).unwrap().paint(320, 200); assert_eq!((d.w, d.h), (320, 200)); let at = |x: i32, y: i32| d.px()[(y * 320 + x) as usize]; assert!(at(80, 40) >> 16 & 255 > 90); assert!(at(160, 199) & 255 > 20); let l = Art::read(T, false).unwrap().paint(320, 200); assert!(l.px()[0] & 255 > 250); assert!(Art::read("nothing", true).is_none()); }
}

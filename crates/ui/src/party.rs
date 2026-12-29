//! What rises, rains and bursts over a window for a moment; the dust under which
//! a word hides; the dots of somebody who is writing. Everything follows from the
//! time since it began: nothing has to be remembered from one picture to the next.
use crate::draw::Cx;
use gfx::{black, hex, rect, text::{text, Lay, Style}, Color, Paint};
use std::f32::consts::{PI, TAU};

const COATS: [u32; 7] = [0xff3b5c, 0xffb300, 0x34c759, 0x2f8cff, 0xa55bff, 0xff6ac1, 0x18c5d9];
/// Always the same number for the same thing, from 0 to 1.
fn r(seed: u32, i: usize, k: u32) -> f32 { let mut h = seed ^ (i as u32).wrapping_mul(0x9e37_79b9) ^ k.wrapping_mul(0x85eb_ca6b); h ^= h >> 15; h = h.wrapping_mul(0x2c1b_3c6d); h ^= h >> 12; h = h.wrapping_mul(0x297a_2d39); h ^= h >> 15; (h & 0xff_ffff) as f32 / 16_777_216.0 }
fn mid(seed: u32, i: usize, k: u32, a: f32, b: f32) -> f32 { a + (b - a) * r(seed, i, k) }
fn ease(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
fn coat(seed: u32, i: usize) -> Color { hex(COATS[(r(seed, i, 99) * 7.0) as usize % 7]) }
pub const ALL: [&str; 6] = ["balloons", "confetti", "fireworks", "hearts", "snow", "echo"];
/// How long it goes on.
pub fn secs(what: &str) -> f32 { match what { "balloons" => 6.4, "confetti" => 5.2, "fireworks" => 6.2, "hearts" => 5.4, "snow" => 8.0, "echo" => 4.2, _ => 0.0 } }

pub fn draw(what: &str, seed: u32, t: f32, words: &str, [w, h]: [f32; 2], c: &mut Cx) {
    if t < 0.0 || t > secs(what) || w < 1.0 || h < 1.0 { return; } let many = |n: f32, most: usize| ((n * (w * h / 640_000.0).sqrt().clamp(0.5, 1.6)) as usize).min(most);
    match what {
        "balloons" => for i in 0..many(17.0, 28) {
            let at = t - r(seed, i, 1) * 2.0; if at < 0.0 { continue; } let z = mid(seed, i, 2, 78.0, 138.0); let way = mid(seed, i, 3, 3.1, 4.2); let k = at / way; if k > 1.0 { continue; }
            // (they start slowly and get faster, and swing in the wind)
            let y = h + z * 0.7 - (k * 0.62 + k * k * 0.38) * (h + z * 1.7); let x = r(seed, i, 4) * w + (at * mid(seed, i, 5, 1.1, 1.9) + i as f32).sin() * mid(seed, i, 6, 10.0, 26.0); let q = coat(seed, i); let b = rect(x - z / 2.0, y - z / 2.0, z, z);
            c.rec.symbol("balloon.fill", b, Paint::Radial((0.38, 0.26), 0.9, vec![(0.0, q.mix(gfx::white(1.0), 0.62)), (0.34, q), (1.0, q.mix(black(1.0), 0.28))]));
        },
        "confetti" => for i in 0..many(150.0, 230) {
            // shot out of both lower corners, then they float down
            let left = i % 2 == 0; let at = t - r(seed, i, 1) * 0.5 - if i % 5 == 0 { 0.7 } else { 0.0 }; if at < 0.0 { continue; } let a = mid(seed, i, 2, 0.95, 1.42); let v = mid(seed, i, 3, 1.5, 3.4) * h; let drag = 2.3; let gone = (1.0 - (-drag * at).exp()) / drag; let g = mid(seed, i, 4, 190.0, 290.0);
            let x = if left { -8.0 } else { w + 8.0 } + if left { 1.0 } else { -1.0 } * a.cos() * v * 1.7 * gone * (w / h).min(1.6) + (at * mid(seed, i, 5, 2.0, 4.0) + i as f32).sin() * 13.0; let y = h + 8.0 - a.sin() * v * gone + g * (at - gone); if y > h + 20.0 { continue; }
            let turn = at * mid(seed, i, 6, 5.0, 12.0) + i as f32; let (pw, ph) = (mid(seed, i, 7, 6.0, 10.0), mid(seed, i, 8, 8.0, 15.0)); let (pw, ph) = (pw * turn.cos().abs().max(0.14), ph * (0.45 + 0.55 * (turn * 0.7).sin().abs())); let q = coat(seed, i); let q = if turn.cos() < 0.0 { q.mix(black(1.0), 0.18) } else { q };
            c.rec.fill(rect(x - pw / 2.0, y - ph / 2.0, pw, ph), if i % 4 == 0 { 9.0 } else { 1.5 }, q.fade(ease((secs(what) - t) / 0.8)));
        },
        "fireworks" => {
            c.rec.fill(rect(0.0, 0.0, w, h), 0.0, black(0.55 * ease(t / 0.4) * ease((secs(what) - t) / 0.9)));
            for b in 0..8 { let from = b as f32 * 0.55 + r(seed, b, 1) * 0.22; let at = t - from; if at < 0.0 { continue; } let (x, y) = (mid(seed, b, 2, 0.16, 0.84) * w, mid(seed, b, 3, 0.14, 0.5) * h); let up = 0.62; let q = coat(seed, b);
                if at < up { let k = 1.0 - (1.0 - at / up).powi(2); let yy = h + 10.0 + (y - h - 10.0) * k; for s in 0..6 { let d = s as f32 * 7.0; c.rec.fill(rect(x - 1.3, yy + d, 2.6, 6.0), 1.3, q.mix(gfx::white(1.0), 0.6).fade((1.0 - s as f32 / 6.0) * (1.0 - k * 0.6))); } continue; }
                let at = at - up; let life = 1.75; if at > life { continue; } let far = mid(seed, b, 4, 0.19, 0.3) * w.min(h) * 1.25; let k = 1.0 - (-3.2 * at).exp(); let fade = 1.0 - (at / life).powi(2);
                if at < 0.18 { let z = 90.0 * (1.0 + at * 5.0); c.rec.fill(rect(x - z / 2.0, y - z / 2.0, z, z), z / 2.0, Paint::Radial((0.5, 0.5), 0.5, vec![(0.0, gfx::white(0.75 * (1.0 - at / 0.18))), (1.0, gfx::white(0.0))])); }
                for i in 0..44 { let ring = if i % 3 == 0 { 0.58 } else { 1.0 }; let a = i as f32 / 44.0 * TAU + r(seed, b * 50 + i, 5) * 0.16; let d = far * ring * mid(seed, b * 50 + i, 6, 0.86, 1.05); let tw = if at > 0.8 { 0.35 + 0.65 * ((at * 26.0 + i as f32 * 2.1).sin() * 0.5 + 0.5) } else { 1.0 };
                    for s in 0..3 { let k = (k - s as f32 * 0.045).max(0.0); let z = 3.8 - s as f32 * 0.9 - at * 0.9; let (px, py) = (x + a.cos() * d * k, y + a.sin() * d * k + 46.0 * at * at); if z > 0.4 { c.rec.fill(rect(px - z / 2.0, py - z / 2.0, z, z), z / 2.0, if ring < 1.0 { q.mix(gfx::white(1.0), 0.7) } else { q.mix(gfx::white(1.0), 0.18) }.fade(fade * tw * (1.0 - s as f32 * 0.3))); } } } }
        }
        "hearts" => {
            for i in 0..many(30.0, 46) { let at = t - r(seed, i, 1) * 2.4; if at < 0.0 { continue; } let k = at / mid(seed, i, 2, 2.0, 2.9); if k > 1.0 { continue; } let z = mid(seed, i, 3, 20.0, 58.0) * ease(at / 0.3) * (1.0 + 0.08 * (at * 9.0).sin()); let x = r(seed, i, 4) * w + (at * 2.2 + i as f32).sin() * 18.0; let y = h + 30.0 - k * h * mid(seed, i, 5, 0.75, 1.15); let q = hex([0xff2d55, 0xff5e7d, 0xff8fb0, 0xe8174a][i % 4]);
                c.rec.symbol("heart.fill", rect(x - z / 2.0, y - z / 2.0, z, z), Paint::down(q.mix(gfx::white(1.0), 0.25), q).fade(ease((1.0 - k) * 3.0))); }
            // the large one beats twice, and bursts
            let b = t / 2.7; if b < 1.0 { let beat = |x: f32| (-((x) * 9.0).powi(2)).exp(); let z = w.min(h) * 0.4 * (ease(t / 0.35) + 0.16 * beat(t - 0.9) + 0.2 * beat(t - 1.25) + 0.16 * beat(t - 1.9) + 0.9 * ease((b - 0.82) / 0.18)); let q = hex(0xff2d55); c.rec.symbol("heart.fill", rect((w - z) / 2.0, (h - z) / 2.0, z, z), Paint::Radial((0.35, 0.25), 0.95, vec![(0.0, hex(0xff9db4)), (0.45, q), (1.0, hex(0xc4103a))]).fade(1.0 - ease((b - 0.82) / 0.18))); }
        }
        "snow" => for i in 0..many(110.0, 180) { let way = mid(seed, i, 1, 4.0, 7.5); let at = t - r(seed, i, 2) * 3.4; if at < 0.0 { continue; } let k = at / way; if k > 1.0 { continue; } let z = mid(seed, i, 3, 3.0, 9.0); let x = r(seed, i, 4) * w + (at * mid(seed, i, 5, 0.6, 1.5) + i as f32).sin() * 26.0; let y = -12.0 + k * (h + 24.0); let q = if c.t.dark { gfx::white(0.92) } else { hex(0x8fc4ff) }.fade(ease((secs(what) - t) / 1.2)); if i % 6 == 0 { let z = z * 2.4; c.rec.symbol("snowflake", rect(x - z / 2.0, y - z / 2.0, z, z), q); } else { c.rec.fill(rect(x - z / 2.0, y - z / 2.0, z, z), z / 2.0, q); } },
        // the words again and again, over all of the window
        "echo" => { let l = text(words, &Style::new(17.0, 600), &Lay { width: 260.0, lines: 2, ..Default::default() }); let (bw, bh) = (l.w + 26.0, l.h + 16.0); let a = c.t.accent; for i in 0..many(38.0, 54) { let at = t - r(seed, i, 1) * 1.8; if at < 0.0 { continue; } let k = at / 2.3; if k > 1.0 { continue; } let z = mid(seed, i, 2, 0.55, 1.35) * (0.5 + 0.5 * ease(at / 0.25)); let (x, y) = (r(seed, i, 3) * w, h + bh - k * (h * mid(seed, i, 4, 0.8, 1.25) + bh * 2.0)); c.rec.with(|r| { r.shift(x - bw * z / 2.0, y - bh * z / 2.0); r.zoom(z, 0.0, 0.0); r.fade(ease((1.0 - k) * 2.4)); r.fill(rect(0.0, 0.0, bw, bh), bh.min(36.0) / 2.0, a); r.text(&l, 13.0, 8.0, a.ink()); }); } }
        _ => {}
    }
}
/// The dust: it glitters as long as it hides something, and is blown away. `k`: how far it is gone.
pub fn ink(seed: u32, now: f32, k: f32, [w, h]: [f32; 2], q: Color, c: &mut Cx) {
    let n = ((w * h / 30.0) as usize).clamp(40, 460); let a = 1.0 - ease(k * 1.15); if a < 0.01 { return; } let (cx, cy) = (w / 2.0, h / 2.0);
    for i in 0..n { let turn = now * mid(seed, i, 1, 0.5, 1.6) + r(seed, i, 2) * TAU; let (x, y) = (r(seed, i, 3) * w + turn.cos() * 4.0, r(seed, i, 4) * h + (turn * 1.3).sin() * 3.0); let s = (turn * 1.7 + i as f32).sin() * 0.5 + 0.5; let z = mid(seed, i, 5, 1.1, 2.5) * (0.7 + 0.5 * s); let (dx, dy) = ((x - cx) / w.max(1.0), (y - cy) / h.max(1.0)); let push = k * k * mid(seed, i, 6, 30.0, 95.0); c.rec.fill(rect(x + dx * push * 2.0 - z / 2.0, y + dy * push - k * 14.0 - z / 2.0, z, z), z / 2.0, q.fade(a * (0.25 + 0.75 * s))); }
}
/// Three dots, one after the other.
pub fn dots(now: f32, [w, h]: [f32; 2], q: Color, c: &mut Cx) { let z = (h * 0.72).min(w / 4.4); let gap = (w - z * 3.0) / 2.0; for i in 0..3 { let t = (now * 1.25 - i as f32 * 0.16).rem_euclid(1.0); let k = if t < 0.5 { (t * 2.0 * PI).sin().max(0.0) } else { 0.0 }; let s = z * (0.84 + 0.16 * k); c.rec.fill(rect(i as f32 * (z + gap) + (z - s) / 2.0, (h - s) / 2.0 - k * h * 0.17, s, s), s / 2.0, q.fade(0.42 + 0.58 * k)); } }

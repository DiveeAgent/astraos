//! HDR: more light and more colours than an ordinary screen has. What a screen
//! says about itself (EDID), what it is told, and the light of the pointer.
//! The picture of the desktop is changed by the card, see `gfx::gl::light`.
use serde_json::{json, Value};

/// How bright the white of windows is on such a screen, in candelas on each square metre: 203 is what films mean by white.
pub const WHITE: f32 = 203.0;
pub fn white(v: f32) -> f32 { if v.is_finite() { v.clamp(80.0, 480.0) } else { WHITE } }
/// The light a screen says it has: at most, over all of it, at least.
#[derive(Clone, Copy, PartialEq, Debug)] pub struct Lamp { pub most: f32, pub mean: f32, pub least: f32 }
/// What the EDID says; none: there is no HDR, or not in the way that is understood here (the PQ curve).
pub fn lamp(e: &[u8]) -> Option<Lamp> {
    if e.len() < 128 || e[..8] != [0, 255, 255, 255, 255, 255, 255, 0] { return None; } let mut got = None;
    for b in e[128..].chunks_exact(128) { match b[0] {
        2 => { let end = (b[2] as usize).clamp(4, 127); blocks(&b[4..if b[2] == 0 { 4 } else { end }], &mut got); }
        // (DisplayID, with the same blocks inside of one of its own)
        0x70 => { let end = (5 + b[2] as usize).min(127); let mut i = 5; while i + 3 <= end { let n = b[i + 2] as usize; if i + 3 + n > end || (b[i], n) == (0, 0) { break; } if b[i] == 0x81 { blocks(&b[i + 3..i + 3 + n], &mut got); } i += 3 + n; } } _ => {} } } got
}
fn blocks(b: &[u8], got: &mut Option<Lamp>) {
    let mut i = 0; while i < b.len() { let n = (b[i] & 31) as usize; let Some(d) = b.get(i + 1..i + 1 + n) else { return }; if b[i] >> 5 == 7 && n >= 3 && d[0] == 6 && d[1] & 4 != 0 {
        let light = |k: usize| d.get(k).filter(|v| **v > 0).map(|v| 50.0 * 2f32.powf(*v as f32 / 32.0)); let most = light(3).unwrap_or(400.0); *got = Some(Lamp { most, mean: light(4).unwrap_or(most).min(most), least: d.get(5).map_or(0.05, |v| most * (*v as f32 / 255.0).powi(2) / 100.0) }); } i += 1 + n; }
}
/// The word about the picture that goes to the screen (`struct hdr_output_metadata`): the PQ curve, the colours of BT.2020, and the light that the screen has itself.
pub fn word(l: &Lamp) -> [u8; 32] {
    let mut o = [0u8; 32]; o[4] = 2; let mut i = 6; let mut two = |v: f32| { o[i..i + 2].copy_from_slice(&(v.round().clamp(0.0, 65535.0) as u16).to_ne_bytes()); i += 2; };
    for p in [0.708, 0.292, 0.170, 0.797, 0.131, 0.046, 0.3127, 0.3290] { two(p * 50000.0); } for v in [l.most, l.least * 10000.0, l.most, l.mean] { two(v); } o
}
/// One dot of the pointer, which the screen lays over the picture by itself.
pub fn up(p: u32, white: f32) -> u32 {
    let a = p >> 24; if a == 0 { return 0; } let c = |s: u32| ((p >> s & 255) as f32 / a as f32).min(1.0).powf(2.2) * white / 10000.0; let (r, g, b) = (c(16), c(8), c(0));
    let pq = |y: f32| { let q = y.clamp(0.0, 1.0).powf(0.159_301_76); ((0.835_937_5 + 18.851_562 * q) / (1.0 + 18.6875 * q)).powf(78.843_75) }; let z = |y: f32| (pq(y) * a as f32).round() as u32;
    a << 24 | z(0.627404 * r + 0.329283 * g + 0.043313 * b) << 16 | z(0.069097 * r + 0.919540 * g + 0.011362 * b) << 8 | z(0.016391 * r + 0.088013 * g + 0.895595 * b)
}
/// The screen shows HDR now: programs that are started are told.
pub static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn on() -> bool { ON.load(std::sync::atomic::Ordering::Relaxed) }
/// For tests: a screen without HDR is treated as if it had it (everything looks pale there then).
pub fn feigned() -> bool { static F: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *F.get_or_init(|| std::env::var_os("ASTRA_HDR").is_some_and(|v| v == "show") || std::fs::read_to_string("/proc/cmdline").unwrap_or_default().split_whitespace().any(|w| w == "astra.hdr=show")) }

impl crate::board::Board {
    /// For the settings: is there such a screen, is it used, how bright is it at most, and does the card draw at all?
    pub fn hdr_look(&self) -> Value { json!({ "can": self.lamp.is_some(), "on": self.hdr && self.lamp.is_some(), "most": self.lamp.map(|l| l.most.round()), "card": gfx::gl::on() }) }
}

#[cfg(test)]
mod tests { use super::*;
    #[test] fn what_a_screen_says() {
        let mut e = vec![0u8; 256]; e[..8].copy_from_slice(&[0, 255, 255, 255, 255, 255, 255, 0]); assert_eq!(lamp(&e), None); let c = &mut e[128..]; c[0] = 2; c[1] = 3;
        // (a list of modes first, then colours, then HDR: 1000 candelas, 400 over all of it)
        let b = [0x42, 0x10, 0x1f, 0xe3, 5, 0xc0, 0, 0xe6, 6, 0x0d, 1, 138, 96, 20]; c[4..4 + b.len()].copy_from_slice(&b); c[2] = 4 + b.len() as u8; let l = lamp(&e).unwrap(); assert!((l.most - 993.5).abs() < 2.0 && (l.mean - 400.0).abs() < 1.0 && l.least < 0.07, "{l:?}");
        // without the PQ curve, cut off, or nonsense: none
        e[128 + 13] = 1; assert_eq!(lamp(&e), None); e[128 + 13] = 4; e[130] = 12; assert_eq!(lamp(&e), None); for n in [0, 7, 128, 200] { assert_eq!(lamp(&e[..n]), None); } for k in 0..=255u8 { let mut x = vec![k; 384]; x[..8].copy_from_slice(&[0, 255, 255, 255, 255, 255, 255, 0]); x[128] = 2; x[256] = 0x70; lamp(&x); }
        // inside of DisplayID
        let mut e = vec![0u8; 256]; e[..8].copy_from_slice(&[0, 255, 255, 255, 255, 255, 255, 0]); let d = [0x70, 0x13, 20, 0, 0, 0x81, 0, 5, 0xe4, 6, 4, 1, 96]; e[128..128 + d.len()].copy_from_slice(&d); assert_eq!(lamp(&e).map(|l| l.most), Some(400.0));
        let w = word(&l); assert_eq!((w[4], w[5], u16::from_ne_bytes([w[6], w[7]]), u16::from_ne_bytes([w[22], w[23]])), (2, 0, 35400, l.most.round() as u16)); assert_eq!(&w[30..], [0, 0]);
    }
    #[test] fn the_pointer_shines_like_the_rest() { assert_eq!(up(0, WHITE), 0); assert_eq!(up(0xffffffff, WHITE), 0xff949494); let r = up(0xffff0000, WHITE); assert_eq!((r >> 16 & 255, r >> 8 & 255, r & 255), (136, 83, 56)); assert_eq!(up(0x80808080, WHITE) >> 24, 0x80); assert!(up(0x80808080, WHITE) & 255 < 0x4c); }
}

//! How the colours of a screen are: stronger or weaker, contrast, gamma, warmth,
//! and what the cable carries (steps of a colour, whole or television range).
//! The card does all of it on the way to the screen: it costs nothing, and
//! everything is changed alike. What a driver does not know is not offered.
use super::*;
use crate::conf::Tint;

/// What the driver has for it: numbers of its words (0: it does not know this one).
#[derive(Clone, Debug, Default, PartialEq)] pub struct Knobs { ctm: u32, lut: u32, steps: usize, range: Option<(u32, [Option<u64>; 3])>, bits: Option<(u32, u64, u64)> }
#[repr(C)] struct ObjProps { props: u64, vals: u64, n: u32, id: u32, ty: u32, pad: u32 }
#[repr(C)] struct ObjSet { val: u64, prop: u32, id: u32, ty: u32, pad: u32 }
const CRTC: u32 = 0xcccccccc; const CONN: u32 = 0xc0c0c0c0;
fn props(fd: i32, id: u32, ty: u32) -> Vec<(String, Prop, u64)> {
    let mut o = ObjProps { props: 0, vals: 0, n: 0, id, ty, pad: 0 }; if !ctl(fd, 0xb9, &mut o) || o.n == 0 || o.n > 512 { return vec![]; } let (mut p, mut v) = (vec![0u32; o.n as usize], vec![0u64; o.n as usize]); o.props = p.as_mut_ptr() as u64; o.vals = v.as_mut_ptr() as u64; if !ctl(fd, 0xb9, &mut o) { return vec![]; }
    p.iter().zip(v).take(o.n as usize).filter_map(|(q, v)| { let mut x: Prop = unsafe { std::mem::zeroed() }; x.id = *q; ctl(fd, 0xaa, &mut x).then(|| (x.name.iter().take_while(|c| **c != 0).map(|c| *c as char).collect(), x, v)) }).collect()
}
impl Knobs {
    pub fn of(p: &Plug) -> Knobs {
        let mut k = Knobs::default(); for (n, x, v) in props(p.fd, p.crtc, CRTC) { match n.as_str() { "CTM" => k.ctm = x.id, "GAMMA_LUT" => k.lut = x.id, "GAMMA_LUT_SIZE" => k.steps = v as usize, _ => {} } } if !(16..=8192).contains(&k.steps) { k.lut = 0; }
        for (n, x, _) in props(p.fd, p.conn, CONN) { match n.as_str() {
            "max bpc" if x.nv >= 2 => { let mut l = vec![0u64; x.nv as usize]; let mut y: Prop = unsafe { std::mem::zeroed() }; y.id = x.id; y.nv = x.nv; y.vals = l.as_mut_ptr() as u64; if ctl(p.fd, 0xaa, &mut y) { k.bits = Some((x.id, l[0], l[1])); } }
            "Broadcast RGB" if x.ne > 0 => { let mut l = vec![0u8; x.ne as usize * 40]; let mut y: Prop = unsafe { std::mem::zeroed() }; y.id = x.id; y.ne = x.ne; y.enums = l.as_mut_ptr() as u64; if ctl(p.fd, 0xaa, &mut y) { let of = |w: &[u8]| l.chunks_exact(40).find(|e| e[8..].starts_with(w)).map(|e| u64::from_ne_bytes(e[..8].try_into().unwrap())); k.range = Some((x.id, [of(b"Automatic"), of(b"Full"), of(b"Limited")])); } } _ => {} } } k
    }
    pub fn say(&self) -> serde_json::Value { serde_json::json!({ "colour": self.ctm != 0, "curve": self.lut != 0, "range": self.range.is_some_and(|r| r.1[1].is_some() && r.1[2].is_some()), "bits": self.bits.map(|b| [8u64, 10, 12].into_iter().filter(|n| (b.1..=b.2).contains(n)).collect::<Vec<_>>()).unwrap_or_default() }) }
    /// `old`: what it was told last. In HDR the numbers mean light, and only the strength of colours is changed.
    pub fn apply(&self, p: &Plug, t: &Tint, old: Option<&Tint>, hdr: bool) {
        let t = &t.sane(); let was = old.map(|o| o.sane()); let was = was.as_ref(); let set = |prop: u32, ty: u32, val: u64| { let id = if ty == CRTC { p.crtc } else { p.conn }; let mut s = ObjSet { val, prop, id, ty, pad: 0 }; ctl(p.fd, 0xba, &mut s) };
        let blob = |b: &[u8]| -> u32 { let at = b.as_ptr() as u64; let mut c = [at as u32, (at >> 32) as u32, b.len() as u32, 0]; if ctl(p.fd, 0xbd, &mut c) { c[3] } else { 0 } }; let free = |mut id: u32| { if id != 0 { ctl(p.fd, 0xbe, &mut id); } };
        let new = |f: fn(&Tint) -> f32| was.is_none_or(|w| f(w) != f(t)); let plain = Tint::default().sane();
        if self.ctm != 0 && (new(|t| t.colour) || new(|t| t.warm)) && !(was.is_none() && t.colour == plain.colour && t.warm == plain.warm) { let m = if hdr { matrix(t.colour, 0.0) } else { matrix(t.colour, t.warm) }; let b: Vec<u8> = m.iter().flat_map(|v| (((v.abs() as f64 * 4294967296.0).round() as u64) | if *v < 0.0 { 1 << 63 } else { 0 }).to_ne_bytes()).collect(); let id = if t.colour == 1.0 && t.warm == 0.0 { 0 } else { blob(&b) }; if !set(self.ctm, CRTC, id as u64) { crate::log(&format!("colours: the driver does not take them: {}", std::io::Error::last_os_error())); } free(id); }
        if self.lut != 0 && (new(|t| t.contrast) || new(|t| t.gamma)) && !(was.is_none() && t.contrast == 1.0 && t.gamma == 1.0) { let id = if hdr || t.contrast == 1.0 && t.gamma == 1.0 { 0 } else { let n = self.steps; let b: Vec<u8> = (0..n).flat_map(|i| { let v = (curve(i as f32 / (n - 1) as f32, t.contrast, t.gamma) * 65535.0).round() as u16; [v, v, v, 0].into_iter().flat_map(|x| x.to_ne_bytes()).collect::<Vec<_>>() }).collect(); blob(&b) }; if !set(self.lut, CRTC, id as u64) { crate::log(&format!("curve: the driver does not take it: {}", std::io::Error::last_os_error())); } free(id); }
        if let Some((id, l)) = self.range { if was.map_or(!t.range.is_empty(), |w| w.range != t.range) { if let Some(v) = l[match t.range.as_str() { "full" => 1, "limited" => 2, _ => 0 }] { set(id, CONN, v); } } }
        if let Some((id, lo, hi)) = self.bits { if was.map_or(t.bits != 0, |w| w.bits != t.bits) { set(id, CONN, if t.bits == 0 { if hdr { hi.min(12) } else { 8.clamp(lo, hi) } } else { (t.bits as u64).clamp(lo, hi) }); } }
    }
}
/// Rows for red, green, blue. More colour: away from the grey that is as bright; warm: less blue, and a little less green.
fn matrix(colour: f32, warm: f32) -> [f32; 9] {
    let g = [0.2126, 0.7152, 0.0722]; let w = if warm >= 0.0 { [1.0, 1.0 - 0.14 * warm, 1.0 - 0.42 * warm] } else { [1.0 + 0.26 * warm, 1.0 + 0.10 * warm, 1.0] }; let mut m = [0.0; 9]; for r in 0..3 { for c in 0..3 { m[r * 3 + c] = w[r] * (g[c] * (1.0 - colour) + if r == c { colour } else { 0.0 }); } } m
}
fn curve(x: f32, contrast: f32, gamma: f32) -> f32 { let v = x.powf(1.0 / gamma); ((v - 0.5) * contrast + 0.5).clamp(0.0, 1.0) }

#[cfg(test)]
mod tests { use super::*;
    #[test] fn grey_stays_grey() { for k in [0.0, 0.5, 1.0, 1.8] { let m = matrix(k, 0.0); for r in 0..3 { assert!((m[r * 3] + m[r * 3 + 1] + m[r * 3 + 2] - 1.0).abs() < 1e-5); } } assert_eq!(matrix(1.0, 0.0), [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]); let m = matrix(1.0, 1.0); assert!(m[8] < m[4] && m[4] < m[0]); let m = matrix(1.0, -1.0); assert!(m[0] < m[4] && m[8] == 1.0); }
    #[test] fn the_curve() { for i in 0..=10 { let x = i as f32 / 10.0; assert!((curve(x, 1.0, 1.0) - x).abs() < 1e-5); } assert!(curve(0.5, 1.0, 1.2) > 0.5); assert!((curve(0.5, 1.4, 1.0) - 0.5).abs() < 1e-5 && curve(0.9, 1.4, 1.0) > 0.99 && curve(0.1, 1.4, 1.0) < 0.01); }
}

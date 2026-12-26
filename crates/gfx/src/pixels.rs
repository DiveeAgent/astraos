//! Rows of pixels. Four bytes each (blue, green, red, alpha; the colour is
//! already multiplied by alpha), as the screens want them.
//!
//! The loops are written so that the compiler turns them into vector code;
//! on x86 they exist twice, for every processor and for those with AVX2.

#[inline(always)]
pub fn mul(c: u32, a: u32) -> u32 {
    let rb = (c & 0x00ff00ff).wrapping_mul(a).wrapping_add(0x00800080);
    let rb = (rb.wrapping_add((rb >> 8) & 0x00ff00ff) >> 8) & 0x00ff00ff;
    let ag = ((c >> 8) & 0x00ff00ff).wrapping_mul(a).wrapping_add(0x00800080);
    let ag = ag.wrapping_add((ag >> 8) & 0x00ff00ff) & 0xff00ff00;
    rb | ag
}
#[inline(always)]
pub fn over(d: u32, s: u32) -> u32 { s.wrapping_add(mul(d, 255 - (s >> 24))) }
#[inline(always)]
pub fn lerp(a: u32, b: u32, t: u32) -> u32 { mul(a, 255 - t).wrapping_add(mul(b, t)) }

/// Light letters on a dark ground look thinner than dark ones on white. How
/// much more of the half covered pixels is drawn in this colour (of 256).
#[inline(always)]
pub fn lift(c: u32) -> u32 { let a = c >> 24; if a == 0 { return 0; } let y = ((c >> 16 & 255) * 77 + (c >> 8 & 255) * 150 + (c & 255) * 29) >> 8; LIFT * y / a }
/// (for pure white)
pub const LIFT: u32 = 108;
#[inline(always)]
pub fn fuller(m: u32, k: u32) -> u32 { m + (m * (255 - m) * k + 32640) / 65280 }

#[cfg(target_arch = "x86_64")]
pub fn avx2() -> bool {
    use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
    static HAS: AtomicU8 = AtomicU8::new(2);
    match HAS.load(Relaxed) { 2 => { let h = is_x86_feature_detected!("avx2"); HAS.store(h as u8, Relaxed); h } h => h == 1 }
}
macro_rules! wide { ($($(#[$m:meta])* pub fn $n:ident($($a:ident: $t:ty),*) $b:block)*) => { $(
    $(#[$m])* pub fn $n($($a: $t),*) {
        #[inline(always)] fn body($($a: $t),*) $b
        #[cfg(target_arch = "x86_64")] { #[target_feature(enable = "avx2")] unsafe fn w($($a: $t),*) { body($($a),*) } if avx2() { return unsafe { w($($a),*) }; } }
        body($($a),*)
    } )* } }
pub(crate) use wide;

wide! {
    /// One colour over a row.
    pub fn over_one(d: &mut [u32], s: u32) { let ia = 255 - (s >> 24); for p in d { *p = s.wrapping_add(mul(*p, ia)); } }
    /// One colour through a mask.
    pub fn over_mask(d: &mut [u32], m: &[u8], s: u32) { for (p, m) in d.iter_mut().zip(m) { let c = mul(s, *m as u32); *p = over(*p, c); } }
    /// The same for letters: `k` is their `lift`.
    pub fn over_ink(d: &mut [u32], m: &[u8], s: u32, k: u32) { for (p, m) in d.iter_mut().zip(m) { let c = mul(s, fuller(*m as u32, k)); *p = over(*p, c); } }
    pub fn over_row(d: &mut [u32], s: &[u32]) { for (p, s) in d.iter_mut().zip(s) { *p = over(*p, *s); } }
    pub fn over_row_a(d: &mut [u32], s: &[u32], a: u32) { for (p, s) in d.iter_mut().zip(s) { *p = over(*p, mul(*s, a)); } }
    /// Where nothing shines through, the pixel is only replaced.
    pub fn mix_row(d: &mut [u32], s: &[u32], a: u32) { for (p, s) in d.iter_mut().zip(s) { *p = lerp(*p, *s, a); } }
}

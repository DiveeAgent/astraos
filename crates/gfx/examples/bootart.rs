//! The picture of the start, for the boot loader and for the kernel:
//! `bootart OUT-FOLDER [width]` writes start.png and start.splash
//! (what is in the second: kernel/src/drivers/splash.rs of FreeTNU).
use gfx::*;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let out = std::path::Path::new(&a[0]); let w: f32 = a.get(1).and_then(|t| t.parse().ok()).unwrap_or(260.0);
    let logo = assets::picture("logo_white").expect("logo_white"); let h = (w * logo.h as f32 / logo.w as f32).round(); let (bar, thick, gap) = (w * 0.86, 5u16, h / 2.0 + 74.0);
    let big = Image::new(w as i32 * 4, h as i32 * 4); let mut c = Rec::new(big.w, big.h, 4.0); c.fill(rect(0.0, 0.0, w, h), 0.0, hex(0)); c.image(&logo, None, rect(0.0, 0.0, w, h), 0.0, None); Renderer::default().draw(&c.list, &big, &[], true);
    // (each dot the middle of sixteen: the finest edges there are)
    let (w, h) = (w as i32, h as i32); let px: Vec<u32> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| { let mut s = [0u32; 3]; for j in 0..4 { for i in 0..4 { let p = big.px()[((y * 4 + j) * big.w + x * 4 + i) as usize]; s[0] += p >> 16 & 255; s[1] += p >> 8 & 255; s[2] += p & 255; } } 255 << 24 | (s[0] + 8) / 16 << 16 | (s[1] + 8) / 16 << 8 | (s[2] + 8) / 16 }).collect();
    let i = Image::from(w, h, px); std::fs::create_dir_all(out).unwrap(); std::fs::write(out.join("start.png"), i.png()).unwrap();
    let mut o = b"TNUSPL1\n".to_vec(); for n in [w as u16, h as u16, gap as u16, bar as u16, thick] { o.extend(n.to_le_bytes()); } o.extend([0x2e, 0x2e, 0x32, 0xff, 0xff, 0xff, 0, 0]); for p in i.px() { o.extend([(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]); }
    std::fs::write(out.join("start.splash"), o).unwrap();
}

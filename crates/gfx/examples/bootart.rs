//! The picture of the start, for the boot loader and for the kernel:
//! `bootart OUT-FOLDER [width]` writes start.png and start.splash
//! (what is in the second: crates/init/src/splash.rs), and `art`,
//! with which startup/startup.c draws the choice of the system.
use gfx::*;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let out = std::path::Path::new(&a[0]); let w: f32 = a.get(1).and_then(|t| t.parse().ok()).unwrap_or(260.0);
    let logo = assets::picture("logo_white").expect("logo_white"); let h = (w * logo.h as f32 / logo.w as f32).round(); let (bar, thick, gap) = (w * 0.86, 5u16, h / 2.0 + 74.0);
    let big = Image::new(w as i32 * 4, h as i32 * 4); let mut c = Rec::new(big.w, big.h, 4.0); c.fill(rect(0.0, 0.0, w, h), 0.0, hex(0)); c.image(&logo, None, rect(0.0, 0.0, w, h), 0.0, None); Renderer::default().draw(&c.list, &big, &[], true);
    // (each dot the middle of sixteen: the finest edges there are)
    let (w, h) = (w as i32, h as i32); let px: Vec<u32> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| { let mut s = [0u32; 3]; for j in 0..4 { for i in 0..4 { let p = big.px()[((y * 4 + j) * big.w + x * 4 + i) as usize]; s[0] += p >> 16 & 255; s[1] += p >> 8 & 255; s[2] += p & 255; } } 255 << 24 | (s[0] + 8) / 16 << 16 | (s[1] + 8) / 16 << 8 | (s[2] + 8) / 16 }).collect();
    let i = Image::from(w, h, px); std::fs::create_dir_all(out).unwrap(); std::fs::write(out.join("start.png"), i.png()).unwrap();
    let mut o = b"TNUSPL1\n".to_vec(); for n in [w as u16, h as u16, gap as u16, bar as u16, thick] { o.extend(n.to_le_bytes()); } o.extend([0x2e, 0x2e, 0x32, 0xff, 0xff, 0xff, 0, 0]); for p in i.px() { o.extend([(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]); }
    std::fs::write(out.join("start.splash"), o).unwrap(); std::fs::write(out.join("art"), art(&logo)).unwrap();
}

/// The letters of Europe, and of the others those that are needed: what is said
/// at the start is in crates/init/src/early.rs.
fn letters() -> Vec<u32> { let mut v: Vec<u32> = (0x20..0x7f).chain(0xa1..0x180).chain(0x401..0x460).chain([0x490, 0x491, 0x2019, 0x2026]).collect(); v.extend(include_str!("../../init/src/early.rs").chars().map(|c| c as u32).filter(|c| *c >= 0x3000)); v.sort(); v.dedup(); v }
/// Tiles, icons and letters, each at the size of small and of fine screens.
fn art(logo: &std::sync::Arc<Image>) -> Vec<u8> {
    let (mut head, mut data): (Vec<[u8; 20]>, Vec<u8>) = (vec![], vec![]);
    for k in [1u32, 2] {
        let mut add = |kind: u32, which: u32, w: i32, h: i32, x: i32, y: i32, adv: f32, d: Vec<u8>| { let mut e = [0u8; 20]; e[..4].copy_from_slice(&(k << 24 | kind << 16 | which).to_le_bytes()); for (i, v) in [w as u16, h as u16, x as i16 as u16, y as i16 as u16, (adv * 16.0).round() as u16].into_iter().enumerate() { e[4 + i * 2..6 + i * 2].copy_from_slice(&v.to_le_bytes()); } e[16..].copy_from_slice(&(data.len() as u32).to_le_bytes()); data.extend(d); while data.len() % 4 != 0 { data.push(0); } head.push(e); };
        let s = k as f32; let picture = |w: f32, h: f32, f: &dyn Fn(&mut Rec)| { let i = Image::new((w * s) as i32, (h * s) as i32); let mut c = Rec::new(i.w, i.h, s); f(&mut c); Renderer::default().draw(&c.list, &i, &[], true); i };
        let raw = |i: &Image| i.px().iter().flat_map(|p| p.to_le_bytes()).collect::<Vec<u8>>(); 
        for on in [false, true] { let i = picture(136.0, 136.0, &|c| { c.fill(rect(2.0, 2.0, 132.0, 132.0), 30.0, white(if on { 0.17 } else { 0.07 })); if on { c.ring(rect(2.0, 2.0, 132.0, 132.0), 30.0, 2.0, white(0.92)); } }); add(0, on as u32, i.w, i.h, 0, 0, 0.0, raw(&i)); }
        let (w, h) = (88.0, (88.0 * logo.h as f32 / logo.w as f32).round()); let i = picture(w, h, &|c| c.image(logo, None, rect(0.0, 0.0, w, h), 0.0, None)); add(0, 2, i.w, i.h, 0, 0, 0.0, raw(&i));
        for (n, name) in [(3, "windows-logo.fill"), (4, "linux-logo.fill"), (5, "hard-drive.fill")] { let i = picture(60.0, 60.0, &|c| c.symbol(name, rect(0.0, 0.0, 60.0, 60.0), white(0.95))); add(0, n, i.w, i.h, 0, 0, 0.0, raw(&i)); }
        let _l = Letters::round(false); for ch in letters() { let Some(c) = char::from_u32(ch) else { continue }; if !text::known(&c.to_string()) { continue; } let t = text(&c.to_string(), &Style::new(16.0, 500), &Lay::default());
            let (bw, bh) = (t.w.ceil() + 12.0, 26.0); let i = picture(bw, bh, &|r| r.text(&t, 6.0, 0.0, white(1.0))); let px = i.px(); let on = |x: i32, y: i32| px[(y * i.w + x) as usize] >> 24;
            let xs: Vec<i32> = (0..i.w).filter(|x| (0..i.h).any(|y| on(*x, y) > 0)).collect(); let ys: Vec<i32> = (0..i.h).filter(|y| (0..i.w).any(|x| on(x, *y) > 0)).collect();
            let (x0, x1, y0, y1) = match (xs.first(), xs.last(), ys.first(), ys.last()) { (Some(a), Some(b), Some(c), Some(d)) => (*a, *b + 1, *c, *d + 1), _ => (0, 0, 0, 0) }; let d = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).map(|(x, y)| on(x, y) as u8).collect();
            add(1, ch, x1 - x0, y1 - y0, x0 - (6.0 * s) as i32, y0, if c == ' ' { 16.0 * 0.28 * s } else { t.w * s }, d); }
    }
    let mut o = b"ASTART1\n".to_vec(); o.extend((head.len() as u32).to_le_bytes()); let at = (o.len() + head.len() * 20) as u32; for mut e in head { let d = u32::from_le_bytes(e[16..].try_into().unwrap()) + at; e[16..].copy_from_slice(&d.to_le_bytes()); o.extend(e); } o.extend(data); o
}

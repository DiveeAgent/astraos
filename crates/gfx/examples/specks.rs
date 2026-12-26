//! While things grow and shrink, letters and signs are read from a page where
//! many lie side by side. Is something of a neighbour seen beside them? What
//! the processor draws, pixel by pixel, says where there is nothing.
//! (On a Mac: the card is asked there.)
use gfx::*;
fn main() {
    #[cfg(target_os = "macos")] println!("{}", gfx::gl::try_here().expect("a card")); let (w, h) = (900, 700); let (mut most, mut all, mut bright) = (0, 0, 0); let out = std::env::args().nth(1);
    let words = ["Files", "Wallpaper", "Il mio telefono", "Settings", "Photos of today", "gjpqy ÄÖÜ §", "Sospendi", "#@&%"]; let signs = ["house", "gear-six.fill", "wifi-high.bold", "bell.fill", "trash", "moon.fill", "lock-simple.fill", "flower-lotus"];
    for round in 0..60 {
        let z = 0.72 + round as f32 * 0.0093; let draw = |mut c: Rec| { c.fluid = true; c.fill(rect(0.0, 0.0, 450.0, 350.0), 0.0, hex(0x000000)); c.with(|c| { c.shift(round as f32 * 0.137, round as f32 * 0.211); c.zoom(z, 225.0, 175.0); for (i, t) in words.iter().enumerate() { let y = 12.0 + i as f32 * 40.0; let x = text(t, &Style::new(11.0 + i as f32 * 1.5, 500), &Lay::default()); c.text(&x, 60.0, y, hex(0xffffff)); c.symbol(signs[i], rect(20.0, y, 18.0, 18.0), hex(0xffffff)); } }); c };
        let img = Image::new(w, h); let c = draw(Rec::fast(w, h, 2.0)); Renderer::fast().draw(&c.list, &img, &[], false); gfx::gl::done(true); let p = img.px();
        let own = Image::new(w, h); let c = draw(Rec::new(w, h, 2.0)); Renderer::default().draw(&c.list, &own, &[], false); let q = own.px(); let at = |x: i32, y: i32| q[(y.clamp(0, h - 1) * w + x.clamp(0, w - 1)) as usize] & 255;
        let mut n = 0; for y in 6..h - 6 { for x in 6..w - 6 { let v = p[(y * w + x) as usize] & 255; if v < 6 || (-2..=2).any(|a| (-2..=2).any(|b| at(x + a, y + b) > 0)) { continue; } n += 1; bright = bright.max(v); if std::env::var_os("WHERE").is_some() { println!("{round} {x} {y} {v}"); } } }
        most = most.max(n); all += n; if round == 20 { if let Some(o) = &out { std::fs::write(o, img.png()).unwrap(); } }
    }
    println!("60 pictures: {all} specks, at most {most} in one, the brightest {bright} of 255"); if all > 0 { std::process::exit(1); }
}

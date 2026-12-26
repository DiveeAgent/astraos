// A first look: is everything where it should be, and how long does it take?
use gfx::*;
fn main() {
    let (w, h, k) = (1440, 900, 1.0f32); let out = std::env::args().nth(1).unwrap_or("look.png".into());
    let wall = gfx::assets::picture("wallpapers/nebula_dark.png").unwrap().cover(w, h); let screen = Image::new(w, h); let mut r = Renderer::default();
    let st = |s, w| Style::new(s, w); let glass = Look { blur: 30.0, sat: 1.6, gain: 1.0, tint: black(0.35) };
    let list = |x: f32| {
        let mut c = Rec::new(w, h, k);
        c.image(&wall, None, rect(0.0, 0.0, 1440.0, 900.0), 0.0, None);
        // window
        let win = rect(200.0 + x, 110.0, 760.0, 520.0);
        c.shadow(win, 26.0, 28.0, 18.0, black(0.45), true); c.shadow(win, 26.0, 3.0, 1.0, black(0.3), true);
        c.glass(win, [26.0; 4], Look { tint: hex(0x1b1a20).with_a(0.72), ..glass });
        c.fill4(rect(win.x + 220.0, win.y, 540.0, 520.0), [0.0, 26.0, 26.0, 0.0], hex(0x17161b));
        c.ring(win, 26.0, 1.0, Paint::down(white(0.28), white(0.08)));
        for (i, q) in [0xff5f57u32, 0xfebc2e, 0x28c840].iter().enumerate() { c.fill(rect(win.x + 20.0 + 22.0 * i as f32, win.y + 20.0, 13.0, 13.0), 6.5, hex(*q)); }
        for (i, (s, n)) in [("wifi-high", "Wi-Fi"), ("bluetooth", "Bluetooth"), ("speaker-high.fill", "Suono"), ("paint-brush.fill", "Aspetto"), ("moon.fill", "Focus"), ("battery-high.fill", "Batteria")].iter().enumerate() {
            let y = win.y + 56.0 + 38.0 * i as f32; if i == 1 { c.fill(rect(win.x + 10.0, y, 200.0, 34.0), 10.0, hex(0xff0084)); }
            c.fill(rect(win.x + 20.0, y + 6.0, 22.0, 22.0), 7.0, Paint::down(Color::hsv(i as f32 / 6.0, 0.7, 1.0), Color::hsv(i as f32 / 6.0 + 0.03, 0.8, 0.85))); c.symbol(s, rect(win.x + 23.0, y + 9.0, 16.0, 16.0), white(1.0));
            let t = text(n, &st(13.5, 500), &Lay::default()); c.text(&t, win.x + 52.0, y + 17.0 - t.h / 2.0, white(0.95));
        }
        let t = text("Buongiorno, Astra ✨", &st(30.0, 700), &Lay::default()); c.text(&t, win.x + 250.0, win.y + 50.0, white(1.0));
        let t = text("Il sistema è vicino a te: semplice, veloce e quasi giocoso. Ogni cosa che tocchi risponde con una molla, non con una durata. 😀 🎉 ❤️ 👩🏽‍💻 🇮🇹 🌈", &st(14.0, 400), &Lay { width: 470.0, ..Default::default() }); c.text(&t, win.x + 250.0, win.y + 100.0, white(0.75));
        let t = text("fn main() { println!(\"ciao\"); } // 0O 1lI", &Style { mono: true, ..st(13.0, 400) }, &Lay::default()); c.text(&t, win.x + 250.0, win.y + 180.0, hex(0x9ad8ff));
        for (i, n) in ["heart.fill", "star", "gear-six.fill", "cloud-sun.fill", "microphone.fill", "trash", "magnifying-glass.bold", "airplane-tilt.fill"].iter().enumerate() { c.symbol(n, rect(win.x + 250.0 + 44.0 * i as f32, win.y + 230.0, 30.0, 30.0), white(0.9)); }
        c.fill(rect(win.x + 250.0, win.y + 290.0, 130.0, 38.0), 12.0, Paint::down(hex(0xff2a98), hex(0xf0007c))); let t = text("Continua", &st(14.0, 600), &Lay::default()); c.text(&t, win.x + 315.0 - t.w / 2.0, win.y + 309.0 - t.h / 2.0, white(1.0));
        c.fill(rect(win.x + 400.0, win.y + 292.0, 60.0, 34.0), 17.0, hex(0x34c759)); c.shadow(rect(win.x + 429.0, win.y + 295.0, 28.0, 28.0), 14.0, 3.0, 1.0, black(0.4), false); c.fill(rect(win.x + 429.0, win.y + 295.0, 28.0, 28.0), 14.0, white(1.0));
        c.stroke(Path::new().arc(win.x + 540.0, win.y + 309.0, 18.0, -1.57, 2.4), 6.0, hex(0xff9f0a));
        // dock
        let d = rect(330.0, 806.0, 780.0, 78.0); c.shadow(d, 26.0, 20.0, 8.0, black(0.35), true); c.glass(d, [26.0; 4], Look { tint: white(0.14), ..glass }); c.ring(d, 26.0, 1.0, Paint::down(white(0.45), white(0.12)));
        for (i, n) in ["launchpad", "filemanager", "browser", "email", "photos", "music", "calendar", "notes", "weather", "market", "settings"].iter().enumerate() { if let Some(p) = gfx::assets::picture(n) { c.image(&p, None, rect(d.x + 12.0 + 69.0 * i as f32, d.y + 8.0, 62.0, 62.0), 0.0, None); } }
        // bar
        c.glass(rect(0.0, 0.0, 1440.0, 30.0), [0.0; 4], Look { tint: black(0.25), ..glass }); let t = text("Impostazioni", &st(13.0, 600), &Lay::default()); c.text(&t, 44.0, 15.0 - t.h / 2.0, white(1.0));
        let t = text("Mar 25 dic  09:41", &st(13.0, 500), &Lay::default()); c.text(&t, 1420.0 - t.w, 15.0 - t.h / 2.0, white(1.0));
        c.list
    };
    for x in [0.0, 6.0, 12.0, 18.0, 18.0] { let t = std::time::Instant::now(); let l = list(x); let a = t.elapsed(); let t = std::time::Instant::now(); r.draw(&l, &screen, &[], false); println!("x {x}: list {:?} ({} items), draw {:?}, {} pixels", a, l.items.len(), t.elapsed(), r.drawn); }
    std::fs::write(out, screen.png()).unwrap();
}

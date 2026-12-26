use gfx::{Image, Rec, Renderer, hex, rect}; use ui::*;
fn view(on: bool) -> View {
    let side: Vec<View> = [("wifi-high.fill", "Wi-Fi", 0x0a84ffu32), ("bluetooth", "Bluetooth", 0x0a84ff), ("speaker-high.fill", "Suono", 0xff2d78), ("bell.fill", "Notifiche", 0xff453a), ("paint-brush.fill", "Aspetto", 0x5e5ce6), ("battery-high.fill", "Batteria", 0x32d74b)].iter().enumerate().map(|(i, (s, n, c))| side_item(tile(s, hex(*c), 22.0), n, i == if on { 4 } else { 1 }, 1)).collect();
    let main = column().gap(0.0).align(Side::Fill).fill().add(header("Aspetto", vec![tools(vec![icon_button("list", 1), icon_button("squares-four", 1)]), icon_button("magnifying-glass", 1)])).add(scroll(column().gap(14.0).align(Side::Fill).pad4(20.0, 4.0, 20.0, 20.0)
        .add(section("CONTROLLI")).add(group(vec![
            setting(Some(tile("moon.fill", hex(0x5e5ce6), 28.0)), "Modalità scura", "Segue l'ora del giorno, dal tramonto all'alba", toggle(on, 2)), setting(None, "Luminosità", "", slider(0.6, 3).w(180.0)), setting(None, "Densità", "", segment(&["Piccola", "Media", "Grande"], if on { 2 } else { 1 }, 4)), setting(None, "Lingua", "", picker("Italiano", vec![item("a", 1)]))]))
        .add(row().add(button("Continua", ui::kit::Look::Main, 1)).add(button("Annulla", ui::kit::Look::Soft, 1)).add(button("Elimina", ui::kit::Look::Red, 1)).add(button_with("plus", "Nuovo", ui::kit::Look::Tint, 1)).add(gap()).add(View::new(Kind::Check { on, round: false, act: 1 })).add(ring(Some(0.7), 28.0)).add(ring(None, 28.0)))
        .add(row().add(field("", "Il tuo nome", 5).fill_w()).add(search_field("musica", "Cerca", 6).w(200.0)))
        .add(progress(Some(if on { 0.8 } else { 0.3 })))
        .add(row().gap(12.0).h(130.0).add(View::new(Kind::Slider { v: 0.7, act: 1, fat: true, up: true, symbol: "sun.fill".into(), marks: 0 }).h(130.0)).add(View::new(Kind::Slider { v: 0.3, act: 1, fat: true, up: true, symbol: "speaker-high.fill".into(), marks: 0 }).h(130.0)).add(column().add(text(if on { "1284" } else { "1279" }, 40.0).weight(700).roll()).add(small("passi di oggi"))).add(image("music").size(80.0, 80.0)))
        ));
    split(side, main)
}
fn main() {
    let out = std::env::args().nth(1).unwrap(); let (w, h) = (900, 620); let th = Theme { dark: std::env::args().nth(2).is_none(), ..Default::default() }; let mut u = Ui::new(w as f32, h as f32, th); let mut r = Renderer::default(); let s = Image::new(w, h); let wall = gfx::assets::picture("wallpapers/pride.png").unwrap().cover(w, h);
    let mut shot = |u: &mut Ui, n: &str| { let mut c = Rec::new(w, h, 1.0); c.image(&wall, None, rect(0.0, 0.0, w as f32, h as f32), 0.0, None); u.draw(&mut c, None); let t = std::time::Instant::now(); r.draw(&c.list, &s, &[], false); println!("{n}: {:?} {} px", t.elapsed(), r.drawn); std::fs::write(format!("{out}{n}.png"), s.png()).unwrap(); };
    u.set(view(false)); u.tick(0.016); u.moved(300.0, 330.0); shot(&mut u, "a"); u.set(view(true)); for i in 0..60 { u.tick(0.016); if i == 7 { shot(&mut u, "b"); } } shot(&mut u, "c");
    let t = std::time::Instant::now(); for _ in 0..100 { u.set(view(true)); } println!("set {:?}", t.elapsed() / 100); let t = std::time::Instant::now(); for _ in 0..100 { let mut c = Rec::new(w, h, 1.0); u.draw(&mut c, None); } println!("list {:?}", t.elapsed() / 100);
}

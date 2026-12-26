//! Texts of all kinds of people: nothing is lost, and nothing breaks.
use gfx::text::{rich, text, Align, Lay, Part, Style};
#[test] fn right_to_left_breaks_lines() {
    for s in ["مرحبا بك في هذا النظام الجديد الذي يعمل بشكل جيد جدا على جميع الأجهزة", "שלום לכולם וברוכים הבאים למערכת ההפעלה החדשה שלנו", "Ciao مرحبا بك في هذا النظام الجديد mondo שלום לכולם 123 مرحبا", "日本語のテキストはとても長いので折り返します", "สวัสดีชาวโลก นี่คือข้อความยาว", "नमस्ते दुनिया यह एक लंबा पाठ है"] {
        for w in [0.0, 30.0, 60.0, 100.0, 180.0, 400.0] { for n in [0, 1, 2] { let t = text(s, &Style::new(14.0, 400), &Lay { width: w, lines: n, ..Default::default() }); assert!(!t.lines.is_empty()); for x in 0..60 { for y in 0..6 { let _ = t.hit(x as f32 * 7.0, y as f32 * 12.0); } } for i in (0..=s.len()).filter(|i| s.is_char_boundary(*i)) { let _ = t.caret(i); } } }
    }
}
/// The first letter of a text from right to left stands on the right, its line too, and what is marked is as wide as the letters.
#[test] fn right_to_left_is_in_order() {
    let st = Style::new(14.0, 400); let s = "שלום לכם"; let t = text(s, &st, &Lay::default()); assert!(t.caret(0).0 > t.caret(s.len()).0, "{} {}", t.caret(0).0, t.caret(s.len()).0); assert!((t.caret(0).0 - t.w).abs() < 0.5 && t.caret(s.len()).0 < 0.5);
    let m = t.marks(0, s.len()); assert_eq!(m.len(), 1); assert!((m[0].w - t.w).abs() < 0.5); assert_eq!(t.hit(t.w, 2.0), 0); assert_eq!(t.hit(0.0, 2.0), s.len());
    let t = text("abc שלום 12 לכם def", &st, &Lay::default()); let (a, b, c) = (t.caret(0).0, t.caret(4).0, t.caret(16).0); assert!(a < 0.5 && b > t.caret(8).0 && b > c && c > t.caret(20).0, "{a} {b} {c}"); assert_eq!(t.marks(4, 22).len(), 1); assert_eq!(t.marks(0, 8).len(), 2);
    let t = text("שלום לכולם וברוכים הבאים", &st, &Lay { width: 90.0, ..Default::default() }); assert!(t.lines.len() > 1); for l in &t.lines { assert!((l.x + l.w - 90.0).abs() < 0.01); }
}
/// No text of the world is shown as empty boxes.
#[test] fn letters_for_everybody() { for s in ["★☆✓✗→⇧⌘", "日本語中文한국어", "العربية", "עברית", "ไทย", "हिन्दी", "বাংলা", "தமிழ்", "ქართული", "հայերեն", "አማርኛ", "မြန်မာ", "ខ្មែរ", "ລາວ", "සිංහල", "Ελληνικά", "Русский", "Tiếng Việt"] { assert!(gfx::text::known(s), "{s}"); } }
/// Whatever somebody sends: it is laid out, and every place in it can be asked for.
#[test] fn nothing_breaks_it() {
    let pool: Vec<char> = "aZ9 .,:-/()\t\r\u{0}\u{7}\u{ad}éñ\u{301}\u{36f}שלאבمرحب\u{640}\u{64b}\u{200b}\u{200c}\u{200d}\u{200e}\u{200f}\u{202a}\u{202b}\u{202c}\u{202d}\u{202e}\u{2066}\u{2067}\u{2068}\u{2069}\u{2028}\u{2029}\u{85}日本한ไทยนमस्ते👩🏽‍🚀❤️🇮🇹☐☑★1\u{fe0f}\u{20e3}\u{feff}\u{fffd}\u{e000}\u{10ffff}\n".chars().collect();
    let mut r = 0x9e37_79b9_u64; let mut next = |n: usize| { r ^= r << 13; r ^= r >> 7; r ^= r << 17; (r % n as u64) as usize };
    for k in 0..6000 {
        let n = next(40); let s: String = (0..n).map(|_| pool[next(pool.len())]).collect(); let lay = Lay { width: [0.0, 5.0, 40.0, 120.0][next(4)], lines: next(3) as u16, align: [Align::Start, Align::Center, Align::End][next(3)] };
        let mut cuts: Vec<usize> = (0..next(3)).map(|_| next(s.len() + 1)).filter(|i| s.is_char_boundary(*i)).collect(); cuts.sort(); let parts: Vec<Part> = cuts.iter().map(|e| Part { end: *e, ink: 1, weight: Some(700), italic: k % 2 == 0, mono: k % 3 == 0 }).collect();
        let t = rich(&s, &Style::new(13.0, 400), &lay, &parts); assert!(t.w.is_finite() && t.h > 0.0); let all: Vec<usize> = (0..=s.len()).filter(|i| s.is_char_boundary(*i)).collect();
        for i in &all { let _ = t.caret(*i); for j in &all { for m in t.marks(*i, *j) { assert!(m.w >= 0.0 && m.x.is_finite()); } } } for x in 0..12 { for y in 0..4 { let h = t.hit(x as f32 * 12.0 - 10.0, y as f32 * 15.0 - 5.0); assert!(s.is_char_boundary(h), "{s:?} {h}"); } } let _ = t.run(2.0, 0.3, 0.7, false);
    }
}

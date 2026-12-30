//! Programs of others: they learn from GTK's settings what the system looks
//! like, whether it is light or dark, and draw the three lights of a window
//! as we do.
use crate::conf::{home, Conf};
use std::process::{Command, Stdio};

/// GTK 3: only the colour; the rest is our theme (image/root/usr/share/themes).
fn three(accent: &str, ink: &str) -> String { format!("/* written by astraOS */\n@define-color accent_bg_color {accent};\n@define-color accent_color {accent};\n@define-color accent_fg_color {ink};\n@define-color theme_selected_bg_color {accent};\n{}", three_lights()) }
/// The same three lights where our theme is not there: a program in a sandbox has the one of GTK.
fn three_lights() -> String {
    let mut o = String::from("headerbar button.titlebutton, .titlebar button.titlebutton { min-width: 13px; min-height: 13px; padding: 0; margin: 0 4px; border: 0; border-radius: 99px; box-shadow: none; text-shadow: none; -gtk-icon-shadow: none; -gtk-icon-effect: none; background-image: none; }\n");
    for (n, (c, k)) in ["close", "minimize", "maximize"].iter().zip(crate::board::LIGHTS) { o += &format!("headerbar button.titlebutton.{n}, .titlebar button.titlebutton.{n} {{ background-color: #{c:06x}; color: #{k:06x}; }}\n"); } o + "headerbar:backdrop button.titlebutton, .titlebar:backdrop button.titlebutton { background-color: alpha(currentColor, .22); color: transparent; }\nheaderbar:backdrop button.titlebutton:hover, .titlebar:backdrop button.titlebutton:hover { background-color: alpha(currentColor, .4); }\n"
}
/// GTK 4 and Adwaita's own programs, which know no themes: their colours by name, their shapes, and the three lights.
fn four(accent: &str, ink: &str, dark: bool) -> String {
    let p = |a: &'static str, b: &'static str| if dark { b } else { a }; let (win, side, card, view, menu, text) = (p("#f7f7f8", "#1b1b1e"), p("#f0f0f2", "#212124"), p("#ffffff", "#252528"), p("#ffffff", "#1f1f22"), p("#fbfbfc", "#2a2a2d"), p("rgba(23,22,26,.96)", "rgba(255,255,255,.96)"));
    let mut o = format!("/* written by astraOS */\n"); let names = [("window_bg_color", win), ("window_fg_color", text), ("view_bg_color", view), ("view_fg_color", text), ("headerbar_bg_color", win), ("headerbar_fg_color", text), ("headerbar_backdrop_color", win), ("sidebar_bg_color", side), ("sidebar_fg_color", text), ("sidebar_backdrop_color", side), ("secondary_sidebar_bg_color", side), ("card_bg_color", card), ("card_fg_color", text), ("dialog_bg_color", win), ("dialog_fg_color", text), ("popover_bg_color", menu), ("popover_fg_color", text), ("accent_bg_color", accent), ("accent_color", accent), ("accent_fg_color", ink)];
    for (n, c) in names { o += &format!("@define-color {n} {c};\n"); } o += &format!(":root {{ {} --window-radius: 14px; }}\n", names.iter().map(|(n, c)| format!("--{}: {c};", n.replace('_', "-"))).collect::<Vec<_>>().join(" "));
    o += "window.csd { border-radius: 14px; }\nheaderbar { box-shadow: none; }\nbutton:not(.circular):not(.pill) { border-radius: 10px; }\nentry { border-radius: 7px; }\npopover > contents { border-radius: 12px; }\n.card, list.boxed-list { border-radius: 10px; }\n";
    // programs of GTK 4 without Adwaita's library do not ask for colours by name
    o += &format!("window.background {{ background-color: {win}; color: {text}; }}\nheaderbar {{ background: {win}; color: {text}; }}\ntextview, textview > text, listview, columnview, .view {{ background-color: {view}; color: {text}; }}\nbutton.suggested-action, switch:checked, check:checked, radio:checked, progressbar > trough > progress, scale > trough > highlight {{ background-color: {accent}; background-image: none; border-color: {accent}; color: {ink}; }}\nnotebook > stack {{ background-color: {view}; }}\nnotebook > header.top > tabs > tab:checked {{ box-shadow: inset 0 -3px {accent}; }}\n");
    // (GTK makes a button as tall as the bar: the round thing is painted into its middle)
    o += "windowcontrols { border-spacing: 0; }\nwindowcontrols.start:not(.empty) { margin: 0 9px 0 9px; }\nwindowcontrols button { min-width: 21px; min-height: 21px; padding: 0; margin: 0; border: 0; border-radius: 0; box-shadow: none; outline: none; background: none; -gtk-icon-size: 9px; transition: none; }\nwindowcontrols button image, windowcontrols button:hover image, windowcontrols button:active image { background: none; box-shadow: none; padding: 0; min-width: 0; min-height: 0; }\n";
    let round = |c: &str| format!("radial-gradient(circle 7px at center, {c} 6.1px, transparent 6.9px)"); for (n, (c, k)) in ["close", "minimize", "maximize"].iter().zip(crate::board::LIGHTS) { o += &format!("windowcontrols button.{n}, windowcontrols button.{n}:hover, windowcontrols button.{n}:active {{ background: {}; color: #{k:06x}; }}\nwindow:backdrop windowcontrols:not(:hover) button.{n} {{ background: {}; color: transparent; }}\n", round(&format!("#{c:06x}")), round(&format!("alpha({text}, .22)"))); } o
}
/// Qt, through our style for it (tools/qt): the colours stand in the first line.
fn qt(accent: &str, ink: &str, dark: bool) -> String {
    let p = |a: &'static str, b: &'static str| if dark { b } else { a }; let col = [("win", p("#f7f7f8", "#1b1b1e")), ("view", p("#ffffff", "#1f1f22")), ("side", p("#f0f0f2", "#212124")), ("text", p("#17171a", "#f5f5f7")), ("dim", p("#7a7a80", "#909096")), ("soft", p("#e6e6e9", "#303033")), ("hover", p("#dcdce0", "#3b3b3f")), ("line", p("#dedee2", "#343438")), ("menu", p("#fbfbfc", "#2a2a2d")), ("accent", accent), ("ink", ink), ("m", p("black", "white")), ("k", if ink == "#ffffff" { "white" } else { "black" })];
    let mut s = QT.to_string(); for (n, c) in col { s = s.replace(&format!("@{n};"), &format!("{c};")).replace(&format!("@{n} "), &format!("{c} ")).replace(&format!("@{n}."), &format!("{c}.")); } format!("/* written by astraOS: {} */\n{s}", col.iter().filter(|c| c.1.starts_with('#')).map(|(n, c)| format!("{n}={c}")).collect::<Vec<_>>().join(" "))
}
/// Where the buttons of a window are, in the words of GTK.
pub const LAYOUT: &str = "close,minimize,maximize:";
const QT: &str = include_str!("qt.qss");
fn put(p: &str, t: &str) { let p = home().join(".config").join(p); if std::fs::read_to_string(&p).is_ok_and(|o| o == t || !o.contains("astraOS")) { return; } let _ = std::fs::create_dir_all(p.parent().unwrap()); let _ = std::fs::write(p, t); }
/// Our pointers as a theme that GTK, Qt and Firefox read (the format of Xcursor).
#[cfg(target_os = "linux")]
fn pointers() {
    use ui::Cursor::*; let d = std::env::var_os("XDG_DATA_HOME").map_or_else(|| home().join(".local/share"), Into::into).join("icons/astra"); let stamp = format!("[Icon Theme]\nName=astra\nComment=The pointers of astraOS {}\nInherits=Adwaita\n", env!("CARGO_PKG_VERSION")); if std::fs::read_to_string(d.join("index.theme")).is_ok_and(|s| s == stamp) { return; } let c = d.join("cursors"); if std::fs::create_dir_all(&c).is_err() { return; }
    for (k, names) in [(Arrow, "left_ptr default arrow top_left_arrow not-allowed no-drop crossed_circle forbidden circle help question_arrow context-menu dnd-none copy dnd-copy alias dnd-link link dnd-ask"), (Hand, "pointer hand2 hand1 hand pointing_hand e29285e634086352946a0e7090d73106 9d800788f1b08800ae810202380a0822"), (Text, "text xterm ibeam vertical-text"), (Grab, "grab openhand"), (Grabbing, "grabbing closedhand fleur move all-scroll size_all dnd-move"), (Cross, "crosshair cross tcross cell plus zoom-in zoom-out color-picker"), (Wait, "wait watch progress left_ptr_watch half-busy"),
        (EastWest, "ew-resize e-resize w-resize col-resize sb_h_double_arrow h_double_arrow size_hor split_h left_side right_side left-arrow right-arrow"), (NorthSouth, "ns-resize n-resize s-resize row-resize sb_v_double_arrow v_double_arrow size_ver split_v top_side bottom_side nwse-resize nesw-resize nw-resize ne-resize sw-resize se-resize top_left_corner top_right_corner bottom_left_corner bottom_right_corner size_fdiag size_bdiag fd_double_arrow bd_double_arrow")] {
        let l: Vec<_> = [24u32, 30, 36, 48, 60, 72].iter().map(|n| (*n, crate::linux::arrow(k, *n as f32 / 24.0, 256))).collect(); let b = xcur(&l.iter().map(|(n, (i, h))| (*n, i.w as u32, i.h as u32, (h.0 as u32, h.1 as u32), i.px())).collect::<Vec<_>>());
        let mut n = names.split(' '); let first = n.next().unwrap(); if std::fs::write(c.join(first), b).is_err() { return; } for x in n { let p = c.join(x); let _ = std::fs::remove_file(&p); let _ = std::os::unix::fs::symlink(first, p); }
    } let _ = std::fs::write(d.join("index.theme"), stamp);
}
#[allow(dead_code)]
fn xcur(l: &[(u32, u32, u32, (u32, u32), &[u32])]) -> Vec<u8> {
    let mut o = b"Xcur".to_vec(); let w = |o: &mut Vec<u8>, v: u32| o.extend(v.to_le_bytes()); for v in [16, 0x10000, l.len() as u32] { w(&mut o, v); } let mut at = 16 + 12 * l.len() as u32; for i in l { for v in [0xfffd0002, i.0, at] { w(&mut o, v); } at += 36 + 4 * i.1 * i.2; }
    for i in l { for v in [36, 0xfffd0002, i.0, 1, i.1, i.2, i.3 .0, i.3 .1, 0] { w(&mut o, v); } for p in &i.4[..(i.1 * i.2) as usize] { w(&mut o, *p); } } o
}
#[test]
fn a_pointer() { let p = [0xffffffffu32; 4]; let b = xcur(&[(24, 2, 2, (1, 1), &p), (48, 2, 2, (0, 0), &p)]); let g = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap()); assert_eq!((g(12), g(24), g(36)), (2, 40, 40 + 36 + 16)); assert_eq!((g(40), g(48), g(56), b.len()), (36, 24, 2, 40 + 2 * 52)); }
/// Only on the system itself; the commands take their time, so apart.
pub fn look(c: &Conf, dark: bool) {
    if !cfg!(target_os = "linux") { return; } let accent = c.accent.clone(); let scale = 1.0; let ink = u32::from_str_radix(accent.trim_start_matches('#'), 16).is_ok_and(|a| gfx::hex(a).lum() > 0.72);
    std::thread::spawn(move || {
        #[cfg(target_os = "linux")] pointers();
        // (where downloads, pictures and the others are; without it a browser in a sandbox keeps what it downloads to itself)
        if !crate::conf::home().join(".config/user-dirs.dirs").exists() { put("user-dirs.dirs", &format!("# written by astraOS\n{}", [("DESKTOP", "Desktop"), ("DOWNLOAD", "Downloads"), ("DOCUMENTS", "Documents"), ("MUSIC", "Music"), ("PICTURES", "Pictures"), ("VIDEOS", "Videos")].iter().map(|(k, n)| format!("XDG_{k}_DIR=\"$HOME/{n}\"\n")).collect::<String>())); }
        let ink = if ink { "#17161a" } else { "#ffffff" }; put("gtk-3.0/gtk.css", &three(&accent, ink)); put("gtk-4.0/gtk.css", &four(&accent, ink, dark)); put("astra/qt.qss", &qt(&accent, ink, dark)); let theme = if dark { "Astra-dark" } else { "Astra" };
        put("gtk-4.0/settings.ini", &format!("# written by astraOS\n[Settings]\ngtk-icon-theme-name=Astra\ngtk-cursor-theme-name=astra\ngtk-application-prefer-dark-theme={}\ngtk-font-name=Inter 10\ngtk-xft-antialias=1\ngtk-xft-hinting=0\ngtk-decoration-layout=close,minimize,maximize:\n", dark as u8));
        put("gtk-3.0/settings.ini", &format!("# written by astraOS\n[Settings]\ngtk-theme-name={theme}\ngtk-icon-theme-name=Astra\ngtk-cursor-theme-name=astra\ngtk-application-prefer-dark-theme={}\ngtk-font-name=Inter 10\ngtk-xft-antialias=1\ngtk-xft-hinting=0\ngtk-xft-hintstyle=hintnone\ngtk-xft-rgba=none\ngtk-decoration-layout=close,minimize,maximize:\n", dark as u8));
        for (s, k, v) in [("interface", "color-scheme", if dark { "'prefer-dark'" } else { "'prefer-light'" }.to_string()), ("interface", "gtk-theme", format!("'{theme}'")), ("interface", "icon-theme", "'Astra'".into()), ("interface", "font-name", "'Inter 10'".into()), ("interface", "monospace-font-name", "'JetBrains Mono 10'".into()), ("interface", "font-antialiasing", "'grayscale'".into()), ("interface", "font-hinting", "'none'".into()), ("interface", "text-scaling-factor", format!("{scale:.1}")), ("interface", "cursor-theme", "'astra'".into()), ("interface", "cursor-size", "24".into()), ("wm.preferences", "button-layout", "'close,minimize,maximize:'".into())] { let _ = Command::new("gsettings").args(["set", &format!("org.gnome.desktop.{s}"), k, &v]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status(); }
    });
}

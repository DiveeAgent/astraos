//! The pointer: how it looks (a few of our own, or a theme that somebody made for
//! Linux), its pictures for the screen, and the same ones as a theme that other
//! programs read (the format of Xcursor).
use crate::conf::{home, Conf};
use gfx::Image;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{atomic::{AtomicU32, Ordering::Relaxed}, Arc, Mutex};
use ui::Cursor::{self, *};

/// All shapes, and what they are called in themes; the first name is the file.
const NAMES: [(Cursor, &str); 11] = [(Arrow, "left_ptr default arrow top_left_arrow not-allowed no-drop crossed_circle forbidden circle help question_arrow context-menu dnd-none copy dnd-copy alias dnd-link link dnd-ask"), (Hand, "pointer hand2 hand1 hand pointing_hand e29285e634086352946a0e7090d73106 9d800788f1b08800ae810202380a0822"), (Text, "text xterm ibeam vertical-text"), (Grab, "grab openhand"), (Grabbing, "grabbing closedhand fleur move all-scroll size_all dnd-move"), (Cross, "crosshair cross tcross cell plus zoom-in zoom-out color-picker"), (Wait, "wait watch progress left_ptr_watch half-busy"),
    (EastWest, "ew-resize e-resize w-resize col-resize sb_h_double_arrow h_double_arrow size_hor split_h left_side right_side left-arrow right-arrow"), (NorthSouth, "ns-resize n-resize s-resize row-resize sb_v_double_arrow v_double_arrow size_ver split_v top_side bottom_side"),
    (Rising, "nesw-resize ne-resize sw-resize top_right_corner bottom_left_corner size_bdiag fd_double_arrow"), (Falling, "nwse-resize nw-resize se-resize top_left_corner bottom_right_corner size_fdiag bd_double_arrow")];
#[derive(Clone, PartialEq, Default)]
struct Look { style: String, fill: u32, line: u32 }
static LOOK: Mutex<Option<Look>> = Mutex::new(None);
/// Counts how often it changed.
pub static TURN: AtomicU32 = AtomicU32::new(0);
fn look() -> Look { LOOK.lock().unwrap().clone().unwrap_or(Look { style: String::new(), fill: 0x111114, line: 0xffffff }) }
fn paint(style: &str, accent: &str, own: &str) -> Look {
    let hex = |s: &str, d: u32| u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(d) & 0xffffff; let (fill, line) = match style { "light" => (0xffffff, 0x111114), "accent" => (hex(accent, 0xff0084), 0xffffff), "own" => { let c = hex(own, 0x34c759); (c, if gfx::hex(c).lum() > 0.72 { 0x111114 } else { 0xffffff }) } _ => (0x111114, 0xffffff) }; Look { style: style.into(), fill, line }
}
/// Put on what the settings say. True: it is another one.
pub fn wear(c: &Conf) -> bool { let n = paint(&c.cursor, &c.accent, &c.cursor_color); let mut g = LOOK.lock().unwrap(); if g.as_ref() == Some(&n) { return false; } *g = Some(n); TURN.fetch_add(1, Relaxed); true }

pub fn draw(c: &mut gfx::Rec, x: f32, y: f32, k: Cursor) { drawn(c, x, y, k, &look()) }
fn drawn(c: &mut gfx::Rec, x: f32, y: f32, k: Cursor, l: &Look) {
    let f = c.fluid; c.fluid = true; let (ink, edge) = (gfx::hex(l.fill), gfx::hex(l.line)); let soft = l.style == "soft";
    let body = |c: &mut gfx::Rec, d: &str, m: gfx::Xf, w: f32| { let p = gfx::Path::svg(d); c.path(&p, &gfx::Xf { e: m.e + 0.6, f: m.f + 1.6, ..m }, gfx::black(0.25)); c.path(&p.stroke(w, 1.0), &m, edge); c.path(&p, &m, ink); };
    let sym = |c: &mut gfx::Rec, n: &str, r: gfx::Rect| { for (dx, dy) in [(1.1, 0.0), (-1.1, 0.0), (0.0, 1.1), (0.0, -1.1), (0.8, 0.8), (-0.8, 0.8), (0.8, -0.8), (-0.8, -0.8)] { c.symbol(n, r.shift(dx, dy), edge); } c.symbol(n, r, ink); };
    match k {
        Arrow | Wait => body(c, if soft { "M1.2 1.2 C0.2 0.2 -1.2 1.0 -0.8 2.4 L3.6 16.6 C4.1 18.2 6.3 18.3 6.9 16.7 L8.9 11.7 C9.1 11.2 9.5 10.8 10.0 10.6 L14.8 8.7 C16.4 8.1 16.4 5.9 14.8 5.3 L2.4 -0.6 C1.0 -1.2 0.2 0.0 1.2 1.2 Z" } else { "M0 0 L0 17.2 C0 18.1 1.1 18.5 1.7 17.9 L5.6 14.0 C5.8 13.8 6.1 13.7 6.4 13.7 L11.9 13.7 C12.8 13.7 13.2 12.6 12.6 12.0 L1.5 -0.4 C0.9 -1.0 0 -0.8 0 0 Z" }, gfx::Xf::new(1.0, x, y), 2.6),
        Hand => sym(c, "hand-pointing.fill", gfx::rect(x - 8.0, y - 3.0, 22.0, 22.0)), Grab => sym(c, "hand.fill", gfx::rect(x - 11.0, y - 11.0, 22.0, 22.0)), Grabbing => sym(c, "hand-grabbing.fill", gfx::rect(x - 11.0, y - 11.0, 22.0, 22.0)), Cross => sym(c, "crosshair-simple", gfx::rect(x - 12.0, y - 12.0, 24.0, 24.0)),
        Text => { let mut p = gfx::Path::new(); p.go(x - 3.0, y - 8.5); p.quad(x, y - 8.5, x, y - 6.0); p.line(x, y + 6.0); p.quad(x, y + 8.5, x - 3.0, y + 8.5); p.go(x + 3.0, y - 8.5); p.quad(x, y - 8.5, x, y - 6.0); p.go(x, y + 6.0); p.quad(x, y + 8.5, x + 3.0, y + 8.5); c.stroke(&p, 3.4, edge); c.stroke(&p, 1.5, ink); }
        // two heads on one line, turned to where the edge can go
        EastWest | NorthSouth | Rising | Falling => { let t = std::f32::consts::FRAC_PI_4 * match k { NorthSouth => 2.0, Rising => -1.0, Falling => 1.0, _ => 0.0 }; body(c, "M-9.6 -0.5 L-5.2 -4.7 C-4.7 -5.2 -3.9 -4.8 -3.9 -4.1 L-3.9 -1.3 L3.9 -1.3 L3.9 -4.1 C3.9 -4.8 4.7 -5.2 5.2 -4.7 L9.6 -0.5 C9.9 -0.2 9.9 0.2 9.6 0.5 L5.2 4.7 C4.7 5.2 3.9 4.8 3.9 4.1 L3.9 1.3 L-3.9 1.3 L-3.9 4.1 C-3.9 4.8 -4.7 5.2 -5.2 4.7 L-9.6 0.5 C-9.9 0.2 -9.9 -0.2 -9.6 -0.5 Z", gfx::Xf { e: x, f: y, ..gfx::Xf::turn(t) }, 2.4); }
    } c.fluid = f;
}
/// Its picture and the dot that points.
pub fn picture(k: Cursor, scale: f32, most: i32) -> (Arc<Image>, (i32, i32)) { let l = look(); if let Some(p) = l.style.strip_prefix("theme:").and_then(place).and_then(|d| of_theme(&d, k, scale)) { return p; } ours(k, scale, most, &l) }
fn ours(k: Cursor, scale: f32, most: i32, l: &Look) -> (Arc<Image>, (i32, i32)) {
    let z = ((40.0 * scale).ceil() as i32).min(most); let (cx, cy) = match k { Arrow | Wait => (3.0, 3.0), Hand => (10.0, 6.0), _ => (14.0, 14.0) }; let o = Image::new(z, z); let mut c = gfx::Rec::new(z, z, scale); drawn(&mut c, cx, cy, k, l);
    gfx::Renderer::default().draw(&c.list, &o, &[], true); (Image::from(z, z, o.px().to_vec()), ((cx * scale).round() as i32, (cy * scale).round() as i32))
}

// ---- themes of others ----
fn own() -> PathBuf { std::env::var_os("XDG_DATA_HOME").map_or_else(|| home().join(".local/share"), Into::into).join("icons") }
fn good(n: &str) -> bool { !n.is_empty() && !n.starts_with('.') && !n.contains(['/', '\\', '\n']) && n != "astra" }
/// The folder with the pointers of a theme.
fn place(n: &str) -> Option<PathBuf> { if !good(n) { return None; } [own(), home().join(".icons"), "/usr/share/icons".into()].into_iter().map(|d| d.join(n).join("cursors")).find(|d| d.is_dir()) }
fn of_theme(d: &Path, k: Cursor, scale: f32) -> Option<(Arc<Image>, (i32, i32))> {
    let names = NAMES.iter().find(|n| n.0 == k)?.1; let b = names.split(' ').take(if k == Arrow { 4 } else { 99 }).find_map(|n| std::fs::read(d.join(n)).ok()).or_else(|| std::fs::read(d.join("left_ptr")).or_else(|_| std::fs::read(d.join("default"))).ok())?;
    let want = (24.0 * scale).round() as i32; let (i, hot, size) = read(&b, want)?; if size == want || size == 0 { return Some((i, hot)); }
    // (it has no picture of this size: the nearest one, larger or smaller)
    let q = want as f32 / size as f32; let (w, h) = (((i.w as f32 * q).round() as i32).clamp(1, 512), ((i.h as f32 * q).round() as i32).clamp(1, 512)); let mut px = vec![0u32; (w * h) as usize]; for y in 0..h { for x in 0..w { px[(y * w + x) as usize] = gfx::image::sample(i.px(), i.w, i.h, (x as f32 + 0.5) / q - 0.5, (y as f32 + 0.5) / q - 0.5); } } Some((Image::from(w, h, px), ((hot.0 as f32 * q).round() as i32, (hot.1 as f32 * q).round() as i32)))
}
/// The first picture of the size that is nearest to the wanted one (rather too large).
fn read(b: &[u8], want: i32) -> Option<(Arc<Image>, (i32, i32), i32)> {
    let g = |i: usize| b.get(i..i.checked_add(4)?).map(|x| u32::from_le_bytes(x.try_into().unwrap())); if b.get(..4)? != b"Xcur" { return None; } let (head, n) = (g(4)? as usize, g(12)?.min(4096) as usize); let mut best: Option<(i32, usize)> = None;
    for i in 0..n { let o = head + i * 12; if g(o)? != 0xfffd0002 { continue; } let (s, at) = (g(o + 4)? as i32, g(o + 8)? as usize); let far = |s: i32| if s >= want { s - want } else { (want - s) * 3 }; if best.is_none_or(|(b, _)| (far(s), -s) < (far(b), -b)) { best = Some((s, at)); } }
    let (s, at) = best?; let (w, h, x, y) = (g(at + 16)?, g(at + 20)?, g(at + 24)?, g(at + 28)?); if w == 0 || h == 0 || w > 1024 || h > 1024 { return None; } let from = at.checked_add(36)?; let d = b.get(from..from.checked_add((w * h * 4) as usize)?)?;
    Some((Image::from(w as i32, h as i32, d.chunks_exact(4).map(|p| u32::from_le_bytes(p.try_into().unwrap())).collect()), (x.min(w) as i32, y.min(h) as i32), s))
}
fn write(l: &[(u32, u32, u32, (u32, u32), &[u32])]) -> Vec<u8> {
    let mut o = b"Xcur".to_vec(); let w = |o: &mut Vec<u8>, v: u32| o.extend(v.to_le_bytes()); for v in [16, 0x10000, l.len() as u32] { w(&mut o, v); } let mut at = 16 + 12 * l.len() as u32; for i in l { for v in [0xfffd0002, i.0, at] { w(&mut o, v); } at += 36 + 4 * i.1 * i.2; }
    for i in l { for v in [36, 0xfffd0002, i.0, 1, i.1, i.2, i.3 .0, i.3 .1, 0] { w(&mut o, v); } for p in &i.4[..(i.1 * i.2) as usize] { w(&mut o, *p); } } o
}
/// The pointer as the theme "astra", which GTK, Qt and Firefox read.
pub fn share() {
    let l = look(); let d = own().join("astra"); let stamp = format!("[Icon Theme]\nName=astra\nComment=The pointers of astraOS {} {} {:06x}\nInherits=Adwaita\n", env!("CARGO_PKG_VERSION"), l.style.replace('\n', ""), l.fill); if std::fs::read_to_string(d.join("index.theme")).is_ok_and(|s| s == stamp) { return; } let c = d.join("cursors"); if std::fs::create_dir_all(&c).is_err() { return; }
    for (k, names) in NAMES {
        let l: Vec<_> = [24u32, 30, 36, 48, 60, 72].iter().map(|n| (*n, picture(k, *n as f32 / 24.0, 256))).collect(); let b = write(&l.iter().map(|(n, (i, h))| (*n, i.w as u32, i.h as u32, (h.0 as u32, h.1 as u32), i.px())).collect::<Vec<_>>());
        let mut n = names.split(' '); let first = n.next().unwrap(); let _ = std::fs::remove_file(c.join(first)); if std::fs::write(c.join(first), b).is_err() { return; } for x in n { let p = c.join(x); let _ = std::fs::remove_file(&p); let _ = std::os::unix::fs::symlink(first, p); }
    } let _ = std::fs::write(d.join("index.theme"), stamp);
}

// ---- for Settings ----
/// Every style with a picture of it.
pub fn all(c: &Conf) -> Value {
    let d = home().join(".cache/astra/pointers"); let _ = std::fs::create_dir_all(&d); let show = |id: &str, name: &str, l: Option<Look>| { let f = d.join(format!("{}.png", id.replace([':', '/'], "_"))); let p = match &l { Some(l) => ours(Arrow, 2.5, 256, l).0, None => of_theme(&place(name)?, Arrow, 2.0)?.0 }; std::fs::write(&f, p.png()).ok()?; Some(json!({ "id": id, "name": name, "picture": format!("{}?{}", f.display(), l.map_or(0, |l| l.fill)), "own": id.starts_with("theme:") && own().join(name).is_dir() })) };
    let mut v: Vec<Value> = [("", "Classic"), ("light", "White"), ("soft", "Round"), ("accent", "Accent colour"), ("own", "Your colour")].iter().filter_map(|(i, n)| show(i, &crate::lang::t(n), Some(paint(i, &c.accent, &c.cursor_color)))).collect();
    let mut l: Vec<String> = [own(), home().join(".icons"), "/usr/share/icons".into()].iter().flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten()).filter(|e| e.path().join("cursors").is_dir()).filter_map(|e| e.file_name().into_string().ok()).filter(|n| good(n)).collect(); l.sort(); l.dedup(); v.extend(l.iter().filter_map(|n| show(&format!("theme:{n}"), n, None))); v.into()
}
/// A theme from a folder or an archive; says what it is called.
pub fn add(from: &str) -> Result<Value, String> {
    let p = Path::new(from); let t = own().join(format!(".new-{}", std::process::id())); let _ = std::fs::remove_dir_all(&t); std::fs::create_dir_all(&t).map_err(|e| e.to_string())?; let end = |r| { let _ = std::fs::remove_dir_all(&t); r };
    let top = if p.is_dir() { p.to_path_buf() } else { let zip = from.to_lowercase().ends_with(".zip"); let mut c = std::process::Command::new(if zip { "unzip" } else { "tar" }); if zip { c.args(["-q", "-o"]).arg(p).arg("-d").arg(&t); } else { c.arg("-xf").arg(p).arg("-C").arg(&t).args(["--no-same-owner"]); } if !c.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success()) { return end(Err("This archive cannot be opened".into())); } t.clone() };
    fn find(d: &Path, deep: u8, v: &mut Vec<PathBuf>) { if d.join("cursors").is_dir() { v.push(d.into()); return; } if deep > 0 { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { if e.file_type().is_ok_and(|t| t.is_dir()) { find(&e.path(), deep - 1, v); } } } } let mut l = vec![]; find(&top, 4, &mut l); l.sort(); let mut first = String::new();
    for d in l { let n = match d.file_name().and_then(|n| n.to_str()) { Some(n) if d != t && good(n) => n.to_string(), _ => p.file_name().and_then(|n| n.to_str()).and_then(|n| n.split('.').next()).filter(|n| good(n)).unwrap_or("Pointers").to_string() }; if of_theme(&d.join("cursors"), Arrow, 1.0).is_none() { continue; } let to = own().join(&n); let _ = std::fs::remove_dir_all(&to); if std::process::Command::new("cp").arg("-R").arg(&d).arg(&to).status().is_ok_and(|s| s.success()) && first.is_empty() { first = format!("theme:{n}"); } }
    end(if first.is_empty() { Err("There are no pointers for Linux in it".into()) } else { Ok(first.into()) })
}
pub fn drop(id: &str) { if let Some(n) = id.strip_prefix("theme:").filter(|n| good(n)) { let _ = std::fs::remove_dir_all(own().join(n)); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn to_and_fro() {
        let (a, b) = ([0xff112233u32; 4], [0xffffffffu32; 16]); let f = write(&[(24, 2, 2, (1, 1), &a), (48, 4, 4, (2, 3), &b)]); let g = |i: usize| u32::from_le_bytes(f[i..i + 4].try_into().unwrap()); assert_eq!((g(12), g(24), g(36)), (2, 40, 40 + 36 + 16));
        let r = |w: i32| read(&f, w).map(|(i, h, s)| (i.w, h, s, i.px()[0])); assert_eq!((r(24), r(30), r(72)), (Some((2, (1, 1), 24, 0xff112233)), Some((4, (2, 3), 48, 0xffffffff)), Some((4, (2, 3), 48, 0xffffffff)))); assert!(read(&f[..60], 24).is_none() && read(b"Xcur", 24).is_none() && read(b"", 24).is_none());
    }
    #[test] fn a_corner_leans() { let i = |k| ours(k, 1.0, 256, &paint("", "", "")).0; let on = |k, x: i32, y: i32| i(k).px()[(y * 40 + x) as usize] >> 24 > 100; assert!(on(Falling, 9, 9) && on(Falling, 19, 19) && !on(Falling, 19, 9)); assert!(on(Rising, 19, 9) && on(Rising, 9, 19) && !on(Rising, 9, 9)); }
}

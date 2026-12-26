//! The symbols of the system: line drawings that take the colour of the text
//! next to them. "heart" is drawn with lines, "heart.fill" is filled,
//! "heart.bold" has thicker lines.
use crate::path::{Mask, Path, Xf};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

fn table() -> &'static HashMap<(&'static str, u8), &'static str> {
    static T: OnceLock<HashMap<(&'static str, u8), &'static str>> = OnceLock::new();
    T.get_or_init(|| {
        let mut m = HashMap::new();
        for f in ["symbols.txt", "symbols-astra.txt"] {
            let Some(t) = crate::assets::read(f).and_then(|b| std::str::from_utf8(b).ok()) else { continue };
            for l in t.lines() { let mut p = l.splitn(3, '\t'); if let (Some(n), Some(k), Some(d)) = (p.next(), p.next(), p.next()) { m.insert((n, k.as_bytes().first().copied().unwrap_or(b'r')), d); } }
        }
        m
    })
}
fn find(name: &str) -> Option<&'static str> {
    let (n, k) = match name.rsplit_once('.') { Some((n, "fill")) => (n, b'f'), Some((n, "bold")) => (n, b'b'), _ => (name, b'r') };
    let t = table(); t.get(&(n, k)).or_else(|| t.get(&(n, b'r'))).copied()
}
pub fn exists(name: &str) -> bool { find(name).is_some() }
pub fn names() -> Vec<&'static str> { let mut v: Vec<_> = table().keys().filter(|k| k.1 == b'r').map(|k| k.0).collect(); v.sort(); v }
/// Its outline in a square of 256.
pub fn path(name: &str) -> Option<Path> { find(name).map(Path::svg) }

type Made = (f32, Arc<Mask>, u64);
/// The sizes symbols are made in: half pixels.
pub fn fit(px: f32) -> f32 { ((px * 2.0).round() / 2.0).max(1.0) }
/// The symbol `px` pixels high, moved by half pixels: side of its square,
/// coverage, and a number that is the same for the same picture.
pub fn mask(name: &str, px: f32, half: (u8, u8)) -> Option<Made> {
    static C: OnceLock<Mutex<HashMap<(usize, u32), Made>>> = OnceLock::new();
    let d = find(name)?; let q = fit(px);
    let key = (d.as_ptr() as usize, (q * 2.0) as u32 * 4 + half.0 as u32 * 2 + half.1 as u32);
    let mut g = C.get_or_init(Default::default).lock().unwrap();
    if let Some(m) = g.get(&key) { return Some(m.clone()); }
    if g.len() > 3000 { g.clear(); }
    let m = (q, Arc::new(Path::svg(d).map(&Xf::new(q / 256.0, half.0 as f32 / 2.0, half.1 as f32 / 2.0)).fill()), crate::image::new_id());
    g.insert(key, m.clone()); Some(m)
}

//! Pictures, and the surfaces windows are drawn on.
use crate::geom::*;
use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering::Relaxed};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, RwLock};

static NEXT: AtomicU64 = AtomicU64::new(1);
pub fn new_id() -> u64 { NEXT.fetch_add(1, Relaxed) }

pub struct Image { pub id: u64, pub w: i32, pub h: i32, px: UnsafeCell<Vec<u32>>, pub opaque: bool, small: RwLock<Option<Arc<Levels>>>, tag: AtomicU64, place: AtomicU8, used: AtomicBool, news: Mutex<Region>, /// drawn on after it was made
    moved: AtomicBool }
/// Where the pixels are: in memory; only on the graphics card; there, with a
/// fresh copy in memory.
pub const HERE: u8 = 0; pub const FAR: u8 = 1; pub const NEAR: u8 = 2;
type Levels = Vec<(i32, i32, Vec<u32>)>;
/// A picture in one of its sizes.
pub struct Level<'a> { pub w: i32, pub h: i32, whole: &'a [u32], small: Option<(Arc<Levels>, usize)> }
impl Level<'_> { pub fn px(&self) -> &[u32] { match &self.small { Some((l, i)) => &l[*i].2, None => self.whole } } }
// A surface is changed only by whoever draws its window, before the screen is
// put together from the surfaces; never while others read it.
unsafe impl Sync for Image {}
unsafe impl Send for Image {}

impl Image {
    pub fn new(w: i32, h: i32) -> Arc<Image> { Image::from(w, h, vec![0; (w.max(0) as usize) * (h.max(0) as usize)]) }
    pub fn from(w: i32, h: i32, px: Vec<u32>) -> Arc<Image> { let opaque = px.iter().all(|p| p >> 24 == 255); let id = new_id(); Arc::new(Image { id, tag: AtomicU64::new(id), w, h, px: UnsafeCell::new(px), opaque, small: RwLock::new(None), place: AtomicU8::new(HERE), used: AtomicBool::new(false), news: Mutex::default(), moved: AtomicBool::new(false) }) }
    /// A surface to draw on: it takes memory when the processor draws on it, and none if the card does.
    pub fn bare(w: i32, h: i32) -> Arc<Image> { let id = new_id(); Arc::new(Image { id, tag: AtomicU64::new(id), w, h, px: UnsafeCell::new(Vec::new()), opaque: false, small: RwLock::new(None), place: AtomicU8::new(HERE), used: AtomicBool::new(false), news: Mutex::default(), moved: AtomicBool::new(false) }) }
    fn room(&self) { let n = (self.w.max(0) as usize) * (self.h.max(0) as usize); let v = unsafe { &mut *self.px.get() }; if v.len() < n { *v = vec![0; n]; } }
    /// One that lives on the graphics card (see `gl::outside`).
    pub(crate) fn elsewhere(w: i32, h: i32, opaque: bool) -> Arc<Image> { let id = new_id(); Arc::new(Image { id, tag: AtomicU64::new(id), w, h, px: UnsafeCell::new(Vec::new()), opaque, small: RwLock::new(None), place: AtomicU8::new(FAR), used: AtomicBool::new(true), news: Mutex::default(), moved: AtomicBool::new(false) }) }
    pub fn px(&self) -> &[u32] { if self.place.load(Relaxed) == FAR { self.come(); } else if unsafe { (*self.px.get()).is_empty() } { self.room(); } unsafe { &*self.px.get() } }
    /// Fetch the pixels from the card. (Only the thread that draws can.)
    fn come(&self) { self.room(); if crate::gl::fetch(self) { self.place.store(NEAR, Relaxed); *self.small.write().unwrap() = None; } }
    /// The card has all of it: the copy in memory may go. It comes back by itself when somebody asks for a dot of it (only the thread that draws can).
    pub fn rest(&self) -> bool { if self.place() != HERE || self.w * self.h < 1 || !self.news.lock().unwrap().is_empty() || !crate::gl::has(self.id) { return false; } unsafe { *self.px.get() = Vec::new(); } *self.small.write().unwrap() = None; self.place.store(FAR, Relaxed); true }
    /// Somebody looked at the dots of a picture that the card holds: they are not needed any longer.
    pub fn lean(&self) { if self.place() != HERE { unsafe { *self.px.get() = Vec::new(); } *self.small.write().unwrap() = None; self.place.store(FAR, Relaxed); } }
    /// What it is known as in a list. Several pictures that take turns showing
    /// the same thing have one name; what is new in them is said to `draw`.
    pub fn tag(&self) -> u64 { self.tag.load(Relaxed) }
    pub fn tag_as(&self, t: u64) { self.tag.store(t, Relaxed); }
    pub fn place(&self) -> u8 { self.place.load(Relaxed) }
    pub(crate) fn set_place(&self, p: u8) { self.place.store(p, Relaxed); }
    pub(crate) fn used(&self) { self.used.store(true, Relaxed); }
    /// Has the processor drawn anything on it?
    pub(crate) fn shown(&self) -> bool { !self.news.lock().unwrap().is_empty() }
    /// What has changed in memory since the card saw it.
    pub(crate) fn news(&self) -> Option<Region> { let mut g = self.news.lock().unwrap(); if g.is_empty() { None } else { Some(std::mem::take(&mut *g)) } }
    /// # Safety
    /// Nobody may read it at the same time.
    #[allow(clippy::mut_from_ref)]
    pub unsafe fn px_mut(&self) -> &mut [u32] { self.room(); unsafe { &mut *self.px.get() } }
    pub fn rect(&self) -> IRect { irect(0, 0, self.w, self.h) }
    pub fn size(&self) -> (f32, f32) { (self.w as f32, self.h as f32) }

    /// Drawings (SVG) become a picture whose longer side has 512 points, or
    /// their own size if that is more.
    fn drawn(b: &[u8]) -> Option<Arc<Image>> {
        let t = resvg::usvg::Tree::from_data(b, &Default::default()).ok()?; let (w, h) = (t.size().width(), t.size().height()); if w.max(h) <= 0.0 { return None; }
        let k = w.max(h).clamp(512.0, 2048.0) / w.max(h); let (pw, ph) = ((w * k).round().max(1.0) as u32, (h * k).round().max(1.0) as u32); let mut m = resvg::tiny_skia::Pixmap::new(pw, ph)?; resvg::render(&t, resvg::tiny_skia::Transform::from_scale(k, k), &mut m.as_mut());
        Some(Image::from(pw as i32, ph as i32, m.data().chunks_exact(4).map(|p| (p[3] as u32) << 24 | (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32).collect()))
    }
    pub fn decode(b: &[u8]) -> Option<Arc<Image>> {
        if b.iter().find(|c| !c.is_ascii_whitespace() && !matches!(c, 0xEF | 0xBB | 0xBF)) == Some(&b'<') || b.starts_with(&[0x1F, 0x8B]) { return Image::drawn(b); }
        Some(Image::shrunk(&crate::edit::open(b)?, 1))
    }
    /// The mean of each `k` by `k` dots of a picture that was just opened.
    fn shrunk(i: &image::DynamicImage, k: u32) -> Arc<Image> {
        let (w, h) = (i.width(), i.height()); let k = k.clamp(1, w.min(h).max(1)) as usize; let (nw, nh) = (w as usize / k, h as usize / k); let one = |c: [u32; 4]| { let [r, g, b, a] = c; let m = |c: u32| (c * a + 127) / 255; a << 24 | m(r) << 16 | m(g) << 8 | m(b) };
        fn all<const N: usize>(b: &[u8], w: usize, (nw, nh): (usize, usize), k: usize, f: impl Fn(&[u8; N]) -> u32) -> Vec<u32> {
            let b: &[[u8; N]] = b.as_chunks().0; if k == 1 { return b.iter().map(f).collect(); } let n = (k * k) as u32; let mut o = Vec::with_capacity(nw * nh); let mut sum = vec![[0u32; 4]; nw];
            for y in 0..nh { sum.fill([0; 4]); for q in 0..k { for (s, c) in sum.iter_mut().zip(b[(y * k + q) * w..][..nw * k].chunks_exact(k)) { for p in c { let v = f(p); for (j, s) in s.iter_mut().enumerate() { *s += v >> (8 * j) & 255; } } } } o.extend(sum.iter().map(|s| (0..4).fold(0, |v, j| v | (s[j] + n / 2) / n << (8 * j)))); } o
        }
        let (z, w) = ((nw, nh), w as usize); let px = match i { image::DynamicImage::ImageRgb8(i) => all::<3>(i.as_raw(), w, z, k, |p| 0xff00_0000 | (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32), image::DynamicImage::ImageLuma8(i) => all::<1>(i.as_raw(), w, z, k, |p| 0xff00_0000 | p[0] as u32 * 0x01_0101), i => all::<4>(i.to_rgba8().as_raw(), w, z, k, |p| one(p.map(u32::from))) };
        Image::from(nw as i32, nh as i32, px)
    }
    /// Only as large as it is needed: `side` dots on the longer side, or on the shorter one if it is to `cover` a
    /// place. With whether that is all the file has. For a thread of its own: those that draw have other work.
    pub fn decode_for(b: &[u8], side: i32, cover: bool) -> Option<(Arc<Image>, bool)> {
        if b.iter().find(|c| !c.is_ascii_whitespace() && !matches!(c, 0xEF | 0xBB | 0xBF)) == Some(&b'<') || b.starts_with(&[0x1F, 0x8B]) { return Image::drawn(b).map(|i| (i, true)); }
        let i = crate::edit::open(b)?; let (w, h) = (i.width() as f32, i.height() as f32); let (l, s) = (w.max(h), w.min(h)); let q = side.max(1) as f32 / if cover { s } else { l };
        // (a very long and narrow one is not to become larger than the file by that)
        let q = if cover { q.min(side as f32 * 4.0 / l).max(side as f32 / l) } else { q }; if q >= 0.999 { return Some((Image::shrunk(&i, 1), true)); }
        let (tw, th) = (((w * q).round() as i32).max(1), ((h * q).round() as i32).max(1)); let i = Image::shrunk(&i, (1.0 / q) as u32); Some((i.cover_by(tw, th, &|n, f| (0..n).for_each(f)), false))
    }
    /// The bytes of a small copy for the disk.
    pub(crate) fn packed(&self) -> Vec<u8> {
        if !self.opaque { return self.png(); } let raw: Vec<u8> = self.px().iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect(); let mut o = vec![]; let _ = image::ImageEncoder::write_image(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut o, 88), &raw, self.w as u32, self.h as u32, image::ExtendedColorType::Rgb8); o
    }
    pub fn load(p: &std::path::Path) -> Option<Arc<Image>> { Image::decode(&std::fs::read(p).ok()?) }
    pub fn png(&self) -> Vec<u8> {
        let raw: Vec<u8> = self.px().iter().flat_map(|p| { let a = p >> 24; let u = |c: u32| if a == 0 { 0 } else { ((c & 255) * 255 / a).min(255) as u8 }; [u(p >> 16), u(p >> 8), u(*p), a as u8] }).collect();
        let mut o = Vec::new();
        let _ = image::ImageEncoder::write_image(image::codecs::png::PngEncoder::new_with_quality(&mut o, image::codecs::png::CompressionType::Fast, image::codecs::png::FilterType::Adaptive), &raw, self.w as u32, self.h as u32, image::ExtendedColorType::Rgba8);
        o
    }
    /// The same picture in half, a quarter, an eighth...: the one that is just
    /// larger than what is wanted. With its size.
    pub fn level(&self, k: f32) -> Level<'_> {
        let whole = Level { w: self.w, h: self.h, whole: self.px(), small: None }; if k >= 0.75 || self.w < 4 || self.h < 4 { return whole; } let i = ((1.0 / k).log2() + 0.15).floor() as usize; if i == 0 { return whole; }
        let have = self.small.read().unwrap().clone(); let s = match have { Some(s) => s, None => { let mut g = self.small.write().unwrap(); match &*g { Some(s) => s.clone(), None => {
            let mut v: Levels = Vec::new();
            loop {
                let (w, h, p) = v.last().map_or((self.w, self.h, self.px()), |l| (l.0, l.1, &l.2[..]));
                if w < 16 || h < 16 { break; }
                let n = halve(p, w, h); v.push((w / 2, h / 2, n));
            }
            let s = Arc::new(v); *g = Some(s.clone()); s
        } } } };
        if s.is_empty() { return whole; } let i = i.min(s.len()) - 1; Level { w: s[i].0, h: s[i].1, whole: &[], small: Some((s, i)) }
    }
    /// The dots have been changed: the small copies are of no use any more.
    pub fn touch(&self) { self.touch_in(&Region(vec![self.rect()])); }
    pub fn touch_in(&self, r: &Region) { self.moved.store(true, Relaxed); *self.small.write().unwrap() = None; let mut g = self.news.lock().unwrap(); for r in &r.0 { g.add(*r); } }
    /// A copy of exactly this size, filled ("cover") from the middle.
    pub fn cover(&self, w: i32, h: i32) -> Arc<Image> { let p = crate::pool::pool(); self.cover_by(w, h, &|n, f| p.run(n, f)) }
    fn cover_by(&self, w: i32, h: i32, many: Many) -> Arc<Image> {
        if (self.w, self.h) == (w, h) { return Image::from(w, h, self.px().to_vec()); }
        let l = self.near((w as f32 / self.w as f32).max(h as f32 / self.h as f32)); let (sw, sh, s) = (l.w as usize, l.h as usize, l.px());
        let px = fine((sw, sh), &|y, o| wide_row(&s[y * sw..][..sw], o), (w.max(1) as usize, h.max(1) as usize), middle(sw, sh, w, h), w > sw as i32, many); Image::from(w.max(1), h.max(1), px)
    }
    /// The smallest copy that is still at least as large as what is wanted.
    fn near(&self, k: f32) -> Level<'_> { let n = (1.0 / k.max(1e-4)).log2().floor(); if n < 1.0 { self.level(1.0) } else { self.level(2f32.powf(-n) * 0.99) } }
    /// Icons and the like that stand still: made anew in exactly the size in
    /// which they are seen, as sharp as the screen can show them, and kept.
    pub fn exact(self: &Arc<Image>, w: i32, h: i32) -> Option<Arc<Image>> {
        const MOST: i32 = 360; const ROOM: usize = 10 << 20;
        if w < 1 || h < 1 || w > MOST || h > MOST || (w >= self.w && h >= self.h) || self.moved.load(Relaxed) || self.place() != HERE { return None; }
        type Kept = (HashMap<(u64, i32, i32), (Arc<Image>, u32)>, usize, u32); static K: OnceLock<Mutex<Kept>> = OnceLock::new(); let m = K.get_or_init(Default::default); let key = (self.id, w, h);
        { let mut g = m.lock().unwrap(); g.2 += 1; let now = g.2; if let Some(i) = g.0.get_mut(&key) { i.1 = now; return Some(i.0.clone()); } }
        let k = (w as f32 / self.w as f32).max(h as f32 / self.h as f32); let l = self.near((k * 2.0).min(1.0)); let (sw, sh, s) = (l.w as usize, l.h as usize, l.px()); let p = crate::pool::pool();
        let px = fine((sw, sh), &|y, o| wide_row(&s[y * sw..][..sw], o), (w as usize, h as usize), [0.0, sw as f32 / w as f32, 0.0, sh as f32 / h as f32], false, &|n, f| p.run(n, f)); let i = Image::from(w, h, px);
        let mut g = m.lock().unwrap(); if g.1 > ROOM { let mut a: Vec<u32> = g.0.values().map(|v| v.1).collect(); a.sort_unstable(); let mid = a[a.len() / 2]; g.0.retain(|_, v| v.1 > mid); g.1 = g.0.values().map(|v| (v.0.w * v.0.h) as usize).sum(); }
        let now = g.2; g.1 += (w * h) as usize; g.0.insert(key, (i.clone(), now)); Some(i)
    }
    /// For what lies behind everything, in exactly this size: what the maker of
    /// the file left in its soft light (blocks, grain, steps) is taken out,
    /// edges stay. Takes a while; for a thread of its own.
    pub fn ground(&self, w: i32, h: i32) -> Arc<Image> {
        let (sw, sh, s) = (self.w as usize, self.h as usize, self.px()); let k = sw as f32 / 1920.0; let mut out = vec![0u16; sw * sh * 3];
        for c in 0..3 {
            let mut v: Vec<f32> = s.iter().map(|p| (p >> (16 - 8 * c) & 255) as f32).collect(); let (mut a, mut b) = (vec![0f32; v.len()], vec![0f32; v.len()]);
            for (r, t) in [(2.5, 5.0), (8.0, 3.0), (24.0, 1.6)] {
                let r = ((r * k) as usize).max(1); mean_turn(&v, &mut a, sw, sh, r); mean_turn(&a, &mut b, sh, sw, r);
                slices(&mut v, sw * 16, &|i, row| for (x, m) in row.iter_mut().zip(&b[i * sw * 16..]) { let d = m - *x; *x += d * ((2.0 * t - d.abs()) / t).clamp(0.0, 1.0); });
            }
            slices(&mut out, sw * 3 * 16, &|i, row| for (o, x) in row.chunks_exact_mut(3).zip(&v[i * sw * 16..]) { o[c] = (x * 256.0 + 0.5) as u16; });
        }
        let px = fine((sw, sh), &|y, o| for (o, p) in o.iter_mut().zip(out[y * sw * 3..].chunks_exact(3)) { *o = [p[0] as f32 / 256.0, p[1] as f32 / 256.0, p[2] as f32 / 256.0, 255.0]; }, (w.max(1) as usize, h.max(1) as usize), middle(sw, sh, w, h), true, &few); Image::from(w.max(1), h.max(1), px)
    }
    /// The colour one would name for this picture.
    pub fn mean(&self) -> Color {
        let l = self.level(0.02); let p = l.px(); let (mut s, mut n) = ([0.0f32; 3], 0.0001f32);
        for c in p { let f = [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32]; let k = f[0].max(f[1]).max(f[2]) - f[0].min(f[1]).min(f[2]) + 8.0; for i in 0..3 { s[i] += f[i] * k; } n += k; }
        rgba(s[0] / n / 255.0, s[1] / n / 255.0, s[2] / n / 255.0, 1.0)
    }
}

impl Drop for Image { fn drop(&mut self) { if *self.used.get_mut() { crate::gl::lost(self.id); } } }

/// On a few threads that are not those that draw the screen.
fn few(n: usize, f: &(dyn Fn(usize) + Sync)) { let next = std::sync::atomic::AtomicUsize::new(0); let t = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 4); std::thread::scope(|s| for _ in 0..t { s.spawn(|| loop { let i = next.fetch_add(1, Relaxed); if i >= n { break; } f(i); }); }); }
fn slices<T: Send + Sync>(v: &mut [T], each: usize, f: &(dyn Fn(usize, &mut [T]) + Sync)) { let (p, n) = (v.as_mut_ptr() as usize, v.len()); few(n.div_ceil(each), &|i| f(i, unsafe { std::slice::from_raw_parts_mut((p as *mut T).add(i * each), each.min(n - i * each)) })); }
/// The mean of `r` neighbours on both sides along the rows; the result lies on its side.
fn mean_turn(a: &[f32], o: &mut [f32], w: usize, h: usize, r: usize) {
    let op = o.as_mut_ptr() as usize; let step = 16; let k = 1.0 / (2 * r + 1) as f64;
    few(h.div_ceil(step), &|j| {
        let rows = j * step..((j + 1) * step).min(h); let mut out = vec![0f32; w * step];
        for y in rows.clone() { let l = &a[y * w..][..w]; let at = |i: isize| l[i.clamp(0, w as isize - 1) as usize] as f64; let mut s: f64 = (-(r as isize)..=r as isize).map(at).sum(); for x in 0..w { out[x * step + y - rows.start] = (s * k) as f32; s += at((x + r + 1) as isize) - at(x as isize - r as isize); } }
        for x in 0..w { for y in rows.clone() { unsafe { *(op as *mut f32).add(x * h + y) = out[x * step + y - rows.start]; } } }
    });
}
/// Where the middle of a picture lies when it fills `w` by `h`: first dot and dots for each new one, across and down.
fn middle(sw: usize, sh: usize, w: i32, h: i32) -> [f32; 4] { let k = 1.0 / (w as f32 / sw as f32).max(h as f32 / sh as f32); [(sw as f32 - w as f32 * k) / 2.0, k, (sh as f32 - h as f32 * k) / 2.0, k] }
fn wide_row(s: &[u32], o: &mut [[f32; 4]]) { for (o, p) in o.iter_mut().zip(s) { *o = [(p >> 16 & 255) as f32, (p >> 8 & 255) as f32, (p & 255) as f32, (p >> 24) as f32]; } }
/// For every new dot the first old one it is made of, and how much of each.
fn shares(n: usize, at: f32, k: f32) -> (usize, Vec<(i32, Vec<f32>)>) {
    let z = k.max(1.0); let m = (z * 4.0).ceil() as usize + 1; let q = |d: f32| { let d = d.abs(); if d < 1.0 { (1.5 * d - 2.5) * d * d + 1.0 } else if d < 2.0 { ((-0.5 * d + 2.5) * d - 4.0) * d + 2.0 } else { 0.0 } };
    (m, (0..n).map(|x| { let c = at + (x as f32 + 0.5) * k - 0.5; let a = (c - 2.0 * z).ceil() as i32; let mut w: Vec<f32> = (0..m).map(|j| q(((a + j as i32) as f32 - c) / z)).collect(); let s: f32 = w.iter().sum(); for w in &mut w { *w /= s; } (a, w) }).collect())
}
type Many<'a> = &'a dyn Fn(usize, &(dyn Fn(usize) + Sync));
/// Another size, with soft curves between the dots (Catmull and Rom's). `row`
/// gives a row of the old picture. `spread`: what lies between two steps of the
/// screen is spread over the dots around, so that soft light stays soft.
fn fine(from: (usize, usize), row: &(dyn Fn(usize, &mut [[f32; 4]]) + Sync), (w, h): (usize, usize), m: [f32; 4], spread: bool, many: Many) -> Vec<u32> {
    let (nx, xs) = shares(w, m[0], m[1]); let (ny, ys) = shares(h, m[2], m[3]); let mut px = vec![0u32; w * h]; let out = px.as_mut_ptr() as usize; const EACH: usize = 48;
    many(h.div_ceil(EACH), &|j| {
        // (the rows already made narrow or wide, as many as one new row needs)
        let mut have: Vec<(usize, Vec<[f32; 4]>)> = (0..ny).map(|_| (usize::MAX, vec![[0.0; 4]; w])).collect(); let mut old = vec![[0f32; 4]; from.0 + 2 * nx]; let mut sum = vec![[0f32; 4]; w];
        for y in j * EACH..((j + 1) * EACH).min(h) {
            let (a, ws) = &ys[y]; for s in &mut sum { *s = [0.0; 4]; }
            for (i, q) in ws.iter().enumerate() {
                if *q == 0.0 { continue; } let r = (a + i as i32).clamp(0, from.1 as i32 - 1) as usize; let slot = r % ny;
                if have[slot].0 != r {
                    row(r, &mut old[nx..nx + from.0]); let (f, l) = (old[nx], old[nx + from.0 - 1]); old[..nx].fill(f); old[nx + from.0..].fill(l); have[slot].0 = r;
                    for (o, (a, ws)) in have[slot].1.iter_mut().zip(&xs) { let s = (a + nx as i32).clamp(0, (from.0 + nx) as i32) as usize; let mut v = [0f32; 4]; for (p, q) in old[s..].iter().zip(ws) { for c in 0..4 { v[c] += p[c] * q; } } *o = v; }
                }
                for (s, p) in sum.iter_mut().zip(&have[slot].1) { for c in 0..4 { s[c] += p[c] * q; } }
            }
            let o = unsafe { std::slice::from_raw_parts_mut((out as *mut u32).add(y * w), w) }; let by = &crate::render::BAYER[y & 7];
            for (x, (o, s)) in o.iter_mut().zip(&sum).enumerate() { let u = if spread { (by[x & 7] as f32 + 0.5) / 64.0 } else { 0.5 }; let a = (s[3] + 0.5).clamp(0.0, 255.0) as u32; let q = |c: usize| ((s[c] + u).clamp(0.0, 255.0) as u32).min(a); *o = a << 24 | q(0) << 16 | q(1) << 8 | q(2); }
        }
    }); px
}
fn halve(p: &[u32], w: i32, h: i32) -> Vec<u32> {
    let (w, h) = (w as usize, h as usize); let mut o = Vec::with_capacity(w / 2 * (h / 2));
    for y in 0..h / 2 {
        let (a, b) = (&p[y * 2 * w..][..w], &p[(y * 2 + 1) * w..][..w]);
        for x in 0..w / 2 { let q = [a[2 * x], a[2 * x + 1], b[2 * x], b[2 * x + 1]]; o.push(mean4(q)); }
    }
    o
}
#[inline(always)]
pub fn mean4(q: [u32; 4]) -> u32 {
    let m = 0x00ff00ff; let rb = q.iter().fold(0x00020002u32, |s, c| s + (c & m)); let ag = q.iter().fold(0x00020002u32, |s, c| s + (c >> 8 & m));
    (rb >> 2 & m) | (ag >> 2 & m) << 8
}
/// Between four pixels.
#[inline(always)]
pub fn sample(p: &[u32], w: i32, h: i32, x: f32, y: f32) -> u32 {
    let (x, y) = (x.clamp(0.0, (w - 1) as f32), y.clamp(0.0, (h - 1) as f32));
    let (xi, yi) = (x as i32, y as i32); let (fx, fy) = (((x - xi as f32) * 255.0) as u32, ((y - yi as f32) * 255.0) as u32);
    let (x1, y1) = ((xi + 1).min(w - 1), (yi + 1).min(h - 1));
    let g = |x: i32, y: i32| p[(y * w + x) as usize];
    use crate::pixels::lerp;
    lerp(lerp(g(xi, yi), g(x1, yi), fx), lerp(g(xi, y1), g(x1, y1), fx), fy)
}

#[cfg(test)]
mod tests { use super::*;
    fn plain(w: i32, h: i32, f: impl Fn(i32, i32) -> u32) -> Arc<Image> { Image::from(w, h, (0..w * h).map(|i| f(i % w, i / w)).collect()) }
    #[test] fn one_colour_stays_what_it_is() { let i = plain(300, 200, |_, _| 0xff40_80c0); for (w, h) in [(90, 60), (300, 200), (700, 500), (37, 91)] { let c = i.cover(w, h); assert_eq!((c.w, c.h), (w, h)); assert!(c.px().iter().all(|p| *p == 0xff40_80c0), "{w} {h}"); } assert!(i.ground(640, 400).px().iter().all(|p| *p == 0xff40_80c0)); }
    #[test] fn the_middle_stays_in_the_middle() { let i = plain(512, 512, |x, y| if (156..356).contains(&x) && (156..356).contains(&y) { 0xffff_ffff } else { 0 }); let e = i.exact(90, 90).unwrap(); let at = |x: i32, y: i32| e.px()[(y * 90 + x) as usize] >> 24; for q in 0..45 { assert_eq!(at(q, 45), at(89 - q, 45)); assert_eq!(at(45, q), at(45, 89 - q)); assert_eq!(at(q, 45), at(45, q)); } assert_eq!((at(10, 45), at(45, 45)), (0, 255)); assert!(Arc::ptr_eq(&e, &i.exact(90, 90).unwrap())); assert!(i.exact(600, 600).is_none()); }
    #[test] fn grain_goes_and_edges_stay() { let i = plain(400, 300, |x, y| if x < 200 { 0xff30_3030 + 0x010101 * ((x * 7 + y * 13) % 4) as u32 } else { 0xffe0_e0e0 }); let g = i.ground(400, 300); let at = |x: i32, y: i32| (g.px()[(y * 400 + x) as usize] & 255) as i32; for y in 100..200 { assert!((at(100, y) - 0x31).abs() <= 1, "{}", at(100, y)); assert!(at(197, y) < 0x36 && at(203, y) > 0xdc); } }
}

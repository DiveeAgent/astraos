//! On the machine itself: the screen through KMS, the hands through evdev.
use crate::board::{Board, In, Mode};
use crate::{conf::Conf, input::*, keymap::Keymap};
use gfx::{irect, IRect, Image, Region};
use std::ffi::CString;
use std::sync::Arc;

// ---- system calls
fn ioc(dir: u64, ty: u8, nr: u64, size: usize) -> u64 { dir << 30 | (size as u64) << 16 | (ty as u64) << 8 | nr }
fn ctl<T>(fd: i32, nr: u64, v: &mut T) -> bool { loop { let r = unsafe { libc::ioctl(fd, ioc(3, b'd', nr, size_of::<T>()) as _, v as *mut T) }; if r == 0 { return true; } let e = std::io::Error::last_os_error().raw_os_error().unwrap_or(0); if e != libc::EINTR && e != libc::EAGAIN { return false; } } }
fn open(p: &str, f: i32) -> i32 { let c = CString::new(p).unwrap(); unsafe { libc::open(c.as_ptr(), f | libc::O_CLOEXEC) } }
pub fn now() -> f64 { clock(libc::CLOCK_MONOTONIC) }
fn clock(c: i32) -> f64 { let mut t: libc::timespec = unsafe { std::mem::zeroed() }; unsafe { libc::clock_gettime(c, &mut t); } t.tv_sec as f64 + t.tv_nsec as f64 * 1e-9 }

#[repr(C)] #[derive(Clone, Copy)] struct Info { clock: u32, hd: u16, hs: u16, he: u16, ht: u16, hk: u16, vd: u16, vs: u16, ve: u16, vt: u16, vk: u16, hz: u32, flags: u32, ty: u32, name: [u8; 32] }
#[repr(C)] #[derive(Clone, Copy)] struct Res { fbs: u64, crtcs: u64, conns: u64, encs: u64, nf: u32, nc: u32, nn: u32, ne: u32, sizes: [u32; 4] }
#[repr(C)] #[derive(Clone, Copy)] struct Crtc { conns: u64, n: u32, id: u32, fb: u32, x: u32, y: u32, gamma: u32, valid: u32, mode: Info }
#[repr(C)] #[derive(Clone, Copy)] struct Conn { encs: u64, modes: u64, props: u64, vals: u64, nm: u32, np: u32, ne: u32, enc: u32, id: u32, ty: u32, tyid: u32, on: u32, mmw: u32, mmh: u32, sub: u32, pad: u32 }
#[repr(C)] #[derive(Default)] struct Enc { id: u32, ty: u32, crtc: u32, can: u32, clones: u32 }
#[repr(C)] #[derive(Default)] struct Fb { id: u32, w: u32, h: u32, pitch: u32, bpp: u32, depth: u32, handle: u32 }
#[repr(C)] #[derive(Default)] struct Dumb { h: u32, w: u32, bpp: u32, flags: u32, handle: u32, pitch: u32, size: u64 }
#[repr(C)] #[derive(Default)] struct Map { handle: u32, pad: u32, off: u64 }
#[repr(C)] #[derive(Default)] struct Flip { crtc: u32, fb: u32, flags: u32, res: u32, data: u64 }
#[repr(C)] #[derive(Default)] struct Cur { flags: u32, crtc: u32, x: i32, y: i32, w: u32, h: u32, handle: u32 }
#[repr(C)] #[derive(Default)] struct Dirty { fb: u32, flags: u32, color: u32, n: u32, clips: u64 }
#[repr(C)] struct Prop { vals: u64, enums: u64, id: u32, flags: u32, name: [u8; 32], nv: u32, ne: u32 }
#[repr(C)] struct SetProp { val: u64, prop: u32, conn: u32 }

/// Memory the screen reads from.
struct Buf { fb: u32, handle: u32, pitch: usize, size: usize, at: *mut u8, pend: Region, w: u32, h: u32, /// the same memory, for the graphics card
    far: Option<Arc<Image>> }
impl Buf {
    fn new(fd: i32, w: u32, h: u32, show: bool) -> Option<Buf> {
        let mut d = Dumb { h, w, bpp: 32, ..Default::default() }; if !ctl(fd, 0xb2, &mut d) { return None; } let mut f = Fb { w, h, pitch: d.pitch, bpp: 32, depth: 24, handle: d.handle, ..Default::default() }; if show && !ctl(fd, 0xae, &mut f) { return None; }
        let mut m = Map { handle: d.handle, ..Default::default() }; if !ctl(fd, 0xb3, &mut m) { return None; } let at = unsafe { libc::mmap(std::ptr::null_mut(), d.size as usize, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd, m.off as _) }; if at == libc::MAP_FAILED { return None; }
        unsafe { std::ptr::write_bytes(at as *mut u8, 0, d.size as usize); } Some(Buf { fb: f.id, handle: d.handle, pitch: d.pitch as usize, size: d.size as usize, at: at as *mut u8, pend: Region::default(), w, h, far: if show { crate::egl::of_screen(fd, d.handle, w, h, d.pitch) } else { None } })
    }
    fn free(self, fd: i32) { unsafe { libc::munmap(self.at as _, self.size); } let mut f = self.fb; if f != 0 { ctl(fd, 0xaf, &mut f); } let mut h = self.handle; ctl(fd, 0xb4, &mut h); }
    fn put(&self, i: &Image, r: &IRect) { copy(self.at, self.pitch, i, r); }
    /// The card copies the picture here, as large as it fits, and puts the pointer on it.
    fn paint(&self, i: &Arc<Image>, r: &Region, soft: Option<(&Arc<Image>, i32, i32)>) -> bool {
        let Some(far) = &self.far else { return false }; let (w, h) = (self.w as f32, self.h as f32); let mut c = gfx::Rec::new(self.w as i32, self.h as i32, 1.0); let k = (w / i.w as f32).min(h / i.h as f32); let to = gfx::rect(((w - i.w as f32 * k) / 2.0).floor(), ((h - i.h as f32 * k) / 2.0).floor(), (i.w as f32 * k).floor(), (i.h as f32 * k).floor()); let same = (i.w, i.h) == (self.w as i32, self.h as i32); c.image(i, None, to, 0.0, None);
        if let Some((p, x, y)) = soft { c.image(p, None, gfx::rect(x as f32, y as f32, p.w as f32, p.h as f32), 0.0, None); } gfx::gl::paint(far, &c.list, &if same { r.clone() } else { Region(vec![irect(0, 0, self.w as i32, self.h as i32)]) })
    }
    /// What has changed since it was last its turn, and the pointer if it is drawn by hand; true: the card did it.
    fn fill(&mut self, i: &Arc<Image>, soft: Option<(&Arc<Image>, i32, i32)>) -> bool {
        let p = std::mem::take(&mut self.pend); let mut all = p.clone(); if let Some((c, x, y)) = soft { all.add(irect(x, y, x + c.w, y + c.h).and(&i.rect())); } let far = i.place() != gfx::image::HERE && self.paint(i, &all, soft); if far { gfx::gl::done(false); } else { for x in &p.0 { self.put(i, x); } }
        if let Some((c, x, y)) = soft { let r = irect(x, y, x + c.w, y + c.h).and(&i.rect()); if !far { for yy in r.y0..r.y1 { for xx in r.x0..r.x1 { let s = c.px()[((yy - y) * c.w + xx - x) as usize]; let a = s >> 24; if a == 0 { continue; } let q = unsafe { (self.at.add(yy as usize * self.pitch) as *mut u32).add(xx as usize) }; let d = i.px()[(yy * i.w + xx) as usize]; let m = |sh: u32| ((s >> sh & 255) + (d >> sh & 255) * (255 - a) / 255).min(255) << sh; unsafe { q.write_volatile(m(16) | m(8) | m(0)); } } } } self.pend.add(r); } far
    }
    /// The picture as large as it fits here, by hand.
    fn fit(&self, i: &Arc<Image>, r: &Region, m: &Info) {
        let b = self; let (w, h) = (m.hd as i32, m.vd as i32); if (w, h) == (i.w, i.h) { for x in &r.0 { b.put(i, x); } return; }
        let k = (w as f32 / i.w as f32).min(h as f32 / i.h as f32); let (tw, th) = ((i.w as f32 * k) as i32, (i.h as f32 * k) as i32); let (ox, oy) = ((w - tw) / 2, (h - th) / 2); let l = i.level(k); let (lw, lh, l) = (l.w, l.h, l.px()); struct P(*mut u8); unsafe impl Sync for P {} let at = P(b.at); let pitch = b.pitch; gfx::pool::pool().run(th as usize, &|y| { let at = &at; let sy = (y as f32 + 0.5) / th as f32 * lh as f32; let q = unsafe { (at.0.add((y as i32 + oy) as usize * pitch) as *mut u32).add(ox as usize) }; for x in 0..tw { let s = gfx::image::sample(l, lw, lh, (x as f32 + 0.5) / tw as f32 * lw as f32, sy); unsafe { q.add(x as usize).write(s); } } });
    }
}
/// Rows of the picture to where the screen looks; several hands for a lot.
fn copy(at: *mut u8, pitch: usize, i: &Image, r: &IRect) {
    let r = r.and(&i.rect()); if r.is_empty() { return; } struct P(*mut u8); unsafe impl Sync for P {} let p = P(at); let px = i.px(); let w = i.w as usize; let n = (r.x1 - r.x0) as usize; let row = |y: i32| { let p = &p; unsafe { std::ptr::copy_nonoverlapping(px.as_ptr().add(y as usize * w + r.x0 as usize) as *const u8, p.0.add(y as usize * pitch + r.x0 as usize * 4), n * 4); } };
    let h = r.y1 - r.y0; if n * (h as usize) < 200_000 { for y in r.y0..r.y1 { row(y); } } else { let k = 32; gfx::pool::pool().run((h as usize).div_ceil(k), &|j| for y in r.y0 + (j * k) as i32..(r.y0 + ((j + 1) * k) as i32).min(r.y1) { row(y); }); }
}
/// A screen that is plugged in, as it was found.
#[derive(Clone)] struct Plug { conn: u32, crtc: u32, modes: Vec<Info>, mm: (u32, u32), inner: bool, dpms: u32 }
pub struct Screen { fd: i32, plug: Plug, mode: Info, bufs: Vec<Buf>, front: usize, pub flying: bool, flips: bool, hw: bool, cur: Option<Buf>, cw: u32, shown: Option<(u64, i32, i32)>, saved: Option<Crtc>, pub flip_at: f64, off: bool, others: Vec<(Plug, Buf, Info)>, /// pictures that have appeared, and when the one under way was handed over
    pub came: u32, flew: f64, /// the card does not say that a picture has appeared: whatever is asked of it may take many seconds
    pub blind: bool, stuck: u8, /// for tests (astra.flip=lost): nothing is heard of it
    deaf: bool }
/// So long may a picture take to appear, in seconds: the first one, and one after others that did (a game may keep the card busy).
const PATIENCE: [f64; 2] = [2.5, 5.0];
/// The card has kept us waiting for something that takes no time; twice in a row, and it is not asked again.
const STUCK: f64 = 5.0;
/// The desktop fell again and again, or the card hung: no card, no second picture, no pointer of its own.
pub fn safe() -> bool { std::env::var_os("ASTRA_SAFE").is_some() }
fn plugs(fd: i32) -> Vec<Plug> {
    let mut r: Res = unsafe { std::mem::zeroed() }; if !ctl(fd, 0xa0, &mut r) { return vec![]; } let (mut c, mut n, mut e, mut f) = (vec![0u32; r.nc as usize], vec![0u32; r.nn as usize], vec![0u32; r.ne as usize], vec![0u32; r.nf as usize]); r.crtcs = c.as_mut_ptr() as u64; r.conns = n.as_mut_ptr() as u64; r.encs = e.as_mut_ptr() as u64; r.fbs = f.as_mut_ptr() as u64; if !ctl(fd, 0xa0, &mut r) { return vec![]; }
    let mut out: Vec<Plug> = vec![]; for id in n { let mut k: Conn = unsafe { std::mem::zeroed() }; k.id = id; if !ctl(fd, 0xa7, &mut k) || k.on != 1 || k.nm == 0 { continue; }
        let zero: Info = unsafe { std::mem::zeroed() }; let (mut m, mut p, mut v, mut es) = (vec![zero; k.nm as usize], vec![0u32; k.np as usize], vec![0u64; k.np as usize], vec![0u32; k.ne as usize]); k.modes = m.as_mut_ptr() as u64; k.props = p.as_mut_ptr() as u64; k.vals = v.as_mut_ptr() as u64; k.encs = es.as_mut_ptr() as u64; if !ctl(fd, 0xa7, &mut k) { continue; } m.truncate(k.nm as usize); if m.is_empty() { continue; }
        let mut dpms = 0; for q in &p { let mut x: Prop = unsafe { std::mem::zeroed() }; x.id = *q; if ctl(fd, 0xaa, &mut x) && x.name.starts_with(b"DPMS\0") { dpms = *q; } }
        let mut crtc = 0; let mut first = vec![k.enc]; first.extend(&es); for q in first { let mut x = Enc { id: q, ..Default::default() }; if q == 0 || !ctl(fd, 0xa6, &mut x) { continue; } let free = |c: u32| !out.iter().any(|o| o.crtc == c); if x.crtc != 0 && free(x.crtc) { crtc = x.crtc; break; } if let Some((_, c)) = c.iter().enumerate().find(|(i, c)| x.can >> i & 1 != 0 && free(**c)) { crtc = *c; break; } }
        if crtc == 0 { continue; } out.push(Plug { conn: id, crtc, modes: m, mm: (k.mmw, k.mmh), inner: matches!(k.ty, 7 | 14 | 16), dpms });
    } out.sort_by_key(|p| !p.inner); out
}
/// The resolution the screen is made for, as fast as it goes.
fn best(l: &[Info]) -> Info { let mut b = *l.iter().find(|m| m.ty & 8 != 0).unwrap_or(&l[0]); for m in l { if (m.hd, m.vd) == (b.hd, b.vd) && m.hz > b.hz && m.flags & 0x10 == 0 { b = *m; } } b }
fn asked(s: &str) -> Option<(u32, u32, u32)> { let (z, hz) = s.split_once('@')?; let (w, h) = z.split_once('x')?; Some((w.parse().ok()?, h.parse().ok()?, hz.parse().ok()?)) }
impl Screen {
    pub fn open() -> Option<Screen> {
        for i in 0..4 { let fd = open(&format!("/dev/dri/card{i}"), libc::O_RDWR | libc::O_NONBLOCK); if fd < 0 { continue; } unsafe { libc::ioctl(fd, ioc(0, b'd', 0x1e, 0) as _); }
            let mut cap = [1u64, 0]; let dumb = loop { let r = unsafe { libc::ioctl(fd, ioc(3, b'd', 0x0c, 16) as _, cap.as_mut_ptr()) }; break r == 0 && cap[1] != 0 }; let v = plugs(fd); if !dumb || v.is_empty() { unsafe { libc::close(fd); } continue; }
            let plug = v[0].clone(); let mode = best(&plug.modes);
            let mut old: Crtc = unsafe { std::mem::zeroed() }; old.id = plug.crtc; let saved = ctl(fd, 0xa1, &mut old).then_some(old); cap = [8, 0]; unsafe { libc::ioctl(fd, ioc(3, b'd', 0x0c, 16) as _, cap.as_mut_ptr()); } let cw = (cap[1] as u32).clamp(64, 256);
            let mut s = Screen { fd, plug, mode, bufs: vec![], front: 0, flying: false, flips: true, hw: false, cur: None, cw, shown: None, saved, flip_at: 0.0, off: false, others: vec![], came: 0, flew: 0.0, blind: false, stuck: 0, deaf: std::fs::read_to_string("/proc/cmdline").unwrap_or_default().split_whitespace().any(|w| w == "astra.flip=lost") }; if !s.set(mode) { crate::log(&format!("card{i}: the mode cannot be set")); unsafe { libc::close(fd); } continue; }
            s.cur = if safe() { None } else { Buf::new(fd, cw, cw, false) }; s.hw = s.cur.is_some(); s.mirror(v[1..].to_vec()); return Some(s); } None
    }
    fn set(&mut self, m: Info) -> bool { let (w, h) = (m.hd as u32, m.vd as u32); let Some(a) = Buf::new(self.fd, w, h, true) else { return false }; let b = if safe() { None } else { Buf::new(self.fd, w, h, true) }; let mut c = self.plug.conn; let mut k: Crtc = unsafe { std::mem::zeroed() }; k.conns = &mut c as *mut u32 as u64; k.n = 1; k.id = self.plug.crtc; k.fb = a.fb; k.valid = 1; k.mode = m; if !ctl(self.fd, 0xa2, &mut k) { a.free(self.fd); if let Some(b) = b { b.free(self.fd); } return false; } for o in std::mem::take(&mut self.bufs) { o.free(self.fd); } self.flips = b.is_some(); self.bufs = std::iter::once(a).chain(b).collect(); self.front = 0; self.flying = false; self.mode = m; let all = irect(0, 0, w as i32, h as i32); for b in &mut self.bufs { b.pend.add(all); } self.shown = None; true }
    /// Other screens show the same, as large as it fits.
    fn mirror(&mut self, v: Vec<Plug>) { for (_, b, _) in std::mem::take(&mut self.others) { b.free(self.fd); } for p in v { let m = *p.modes.iter().find(|m| m.hd == self.mode.hd && m.vd == self.mode.vd).or(p.modes.iter().find(|m| m.ty & 8 != 0)).unwrap_or(&p.modes[0]); let Some(b) = Buf::new(self.fd, m.hd as u32, m.vd as u32, true) else { continue }; let mut c = p.conn; let mut k: Crtc = unsafe { std::mem::zeroed() }; k.conns = &mut c as *mut u32 as u64; k.n = 1; k.id = p.crtc; k.fb = b.fb; k.valid = 1; k.mode = m; if ctl(self.fd, 0xa2, &mut k) { self.others.push((p, b, m)); } else { b.free(self.fd); } } }
    /// The graphics card draws from now on, if there is one that can.
    pub fn light(&mut self) { if safe() { crate::log("graphics: safe start, the processor draws"); return; } if !crate::egl::start(self.fd) { return; } for b in self.bufs.iter_mut().chain(self.others.iter_mut().map(|o| &mut o.1)) { b.far = crate::egl::of_screen(self.fd, b.handle, b.w, b.h, b.pitch as u32); } if self.bufs.iter().any(|b| b.far.is_none()) { crate::log("graphics: the card cannot paint on the screen, pictures are copied"); } }
    pub fn dark(&mut self) { for b in self.bufs.iter_mut().chain(self.others.iter_mut().map(|o| &mut o.1)) { b.far = None; } }
    pub fn size(&self) -> (i32, i32) { (self.mode.hd as i32, self.mode.vd as i32) }
    /// How many dots make one of ours, for this panel.
    pub fn scale(&self) -> f32 { let (w, h) = self.size(); let mm = self.plug.mm.0 as f32; let dpi = if mm > 60.0 { w as f32 / mm * 25.4 } else { 96.0 }; let k = if self.plug.inner { dpi / 106.0 } else { dpi / 98.0 }; let k = k.clamp(1.0, 3.0).min((h as f32 / 720.0).max(0.8)).min((w as f32 / 1180.0).max(0.8)); if k > 0.99 && k < 1.13 { 1.0 } else { (k * 20.0).round() / 20.0 } }
    pub fn modes(&self) -> Vec<Mode> { let mut v: Vec<Mode> = vec![]; for m in &self.plug.modes { if self.blind && (m.hd, m.vd, m.hz) != (self.mode.hd, self.mode.vd, self.mode.hz) ||  m.flags & 0x10 != 0 || m.vd < 700 { continue; } let n = Mode { w: m.hd as i32, h: m.vd as i32, hz: m.hz, on: m.hd == self.mode.hd && m.vd == self.mode.vd && m.hz == self.mode.hz }; if !v.iter().any(|x| (x.w, x.h, x.hz) == (n.w, n.h, n.hz)) { v.push(n); } } let best = self.plug.modes.iter().find(|m| m.ty & 8 != 0).map(|m| (m.hd as i32, m.vd as i32)); v.sort_by_key(|m| (Some((m.w, m.h)) != best, -m.w * m.h, -(m.hz as i32))); v }
    /// What the settings say, as "2560x1440@120"; if they say nothing, or this screen does not have it, the best. true: it is another one now.
    pub fn want(&mut self, s: &str) -> bool { if self.blind { return false; } let m = asked(s).and_then(|(w, h, hz)| self.plug.modes.iter().find(|m| (m.hd as u32, m.vd as u32, m.hz) == (w, h, hz)).copied()).unwrap_or_else(|| best(&self.plug.modes)); let n = &self.mode; (m.hd, m.vd, m.hz) != (n.hd, n.vd, n.hz) && self.set(m) }
    pub fn choose(&mut self, w: i32, h: i32, hz: u32) -> bool { if self.blind { return false; } let Some(m) = self.plug.modes.iter().find(|m| m.hd as i32 == w && m.vd as i32 == h && (hz == 0 || m.hz == hz)).copied() else { return false }; self.set(m) }
    pub fn period(&self) -> f64 { let m = &self.mode; if m.ht == 0 || m.vt == 0 || m.clock == 0 { 1.0 / 60.0 } else { (m.ht as f64 * m.vt as f64 / (m.clock as f64 * 1000.0)).clamp(1.0 / 360.0, 1.0 / 23.0) } }
    pub fn fd(&self) -> i32 { self.fd }
    /// Something was plugged in or out.
    /// true: the picture has another size now (another screen was connected in the place of the first one).
    pub fn look(&mut self, want: &str) -> bool { if self.blind { return false; } let v = plugs(self.fd); let list = |p: &Plug| p.modes.iter().map(|m| (m.hd, m.vd, m.hz)).collect::<Vec<_>>(); let mut new = false;
        let main = v.iter().find(|p| p.conn == self.plug.conn).or(v.first()); if let Some(p) = main.filter(|p| p.conn != self.plug.conn || list(p) != list(&self.plug)) {
            let p = p.clone(); let was = (self.size(), self.plug.clone()); let other = p.conn != self.plug.conn; if other { self.mirror(vec![]); } self.plug = p; let m = asked(want).and_then(|(w, h, hz)| self.plug.modes.iter().find(|m| (m.hd as u32, m.vd as u32, m.hz) == (w, h, hz)).copied()).unwrap_or_else(|| best(&self.plug.modes)); let same = !other && (m.hd, m.vd, m.hz) == (self.mode.hd, self.mode.vd, self.mode.hz);
            if same || self.set(m) { crate::log(&format!("another screen: {} x {}, {} Hz", m.hd, m.vd, m.hz)); new = self.size() != was.0 || other; } else { self.plug = was.1; } } let ids: Vec<u32> = v.iter().map(|p| p.conn).collect(); let have: Vec<u32> = std::iter::once(self.plug.conn).chain(self.others.iter().map(|o| o.0.conn)).collect(); if ids != have { if let Some(i) = v.iter().position(|p| p.conn == self.plug.conn) { let mut v = v; v.remove(i); self.mirror(v); } } for b in &mut self.bufs { b.pend.add(irect(0, 0, self.mode.hd as i32, self.mode.vd as i32)); } new }
    pub fn sleep(&mut self, off: bool) { if off == self.off || self.blind { return; } self.off = off; for p in std::iter::once(&self.plug).chain(self.others.iter().map(|o| &o.0)) { if p.dpms != 0 { let mut s = SetProp { val: if off { 3 } else { 0 }, prop: p.dpms, conn: p.conn }; ctl(self.fd, 0xab, &mut s); } } }
    /// After the machine slept the mode may be gone.
    pub fn again(&mut self) { if self.blind { return; } let m = self.mode; self.set(m); }
    /// Is the picture under way overdue? true: from now on nothing is asked of the card any more. The picture goes
    /// into all of its memory, so that it is seen whichever part the card shows.
    pub fn late(&mut self) -> bool { if self.blind || !self.flying || now() - self.flew < PATIENCE[(self.came > 0) as usize] { return false; } self.give_up(&format!("a picture has not appeared for {:.1} s ({} have)", now() - self.flew, self.came)); true }
    fn give_up(&mut self, why: &str) { if self.blind { return; } crate::log(&format!("screen: {why}; pictures go straight into its memory")); self.blind = true; self.flying = false; self.shown = None; let all = irect(0, 0, self.mode.hd as i32, self.mode.vd as i32); for b in &mut self.bufs { b.pend.add(all); } }
    /// Nothing is asked of the card: each of its parts gets the same picture.
    fn show_blind(&mut self, i: &Arc<Image>, r: &Region, soft: Option<(&Arc<Image>, i32, i32)>) {
        for b in &mut self.bufs { for x in &r.0 { b.pend.add(*x); } b.fill(i, soft); } for (_, b, m) in &self.others { b.fit(i, r, m); } self.flip_at = now();
        // (the card of a virtual machine shows a copy, and has to be told)
        if self.deaf { self.tell(self.bufs[self.front].fb); }
    }
    pub fn show(&mut self, i: &Arc<Image>, r: &Region, soft: Option<(&Arc<Image>, i32, i32)>) {
        if self.blind { return self.show_blind(i, r, soft); } let from = now(); self.offer(i, r, soft); let t = now() - from; self.stuck = if t > STUCK { self.stuck + 1 } else { 0 }; if self.stuck > 1 { self.give_up(&format!("the card took {t:.1} s for a picture")); }
    }
    /// There is something new in this memory. A driver that keeps a copy and does not know the request for it
    /// makes one when it is to show the same memory again. false: it is still busy with the last one.
    fn tell(&self, fb: u32) -> bool {
        let mut d = Dirty { fb, ..Default::default() }; if ctl(self.fd, 0xb1, &mut d) { return true; } for _ in 0..50 { let mut f = Flip { crtc: self.plug.crtc, fb, ..Default::default() }; if ctl(self.fd, 0xb0, &mut f) { return true; } if std::io::Error::last_os_error().raw_os_error() != Some(libc::EBUSY) { return true; } std::thread::sleep(std::time::Duration::from_millis(2)); } false
    }
    fn offer(&mut self, i: &Arc<Image>, r: &Region, soft: Option<(&Arc<Image>, i32, i32)>) {
        for b in &mut self.bufs { for x in &r.0 { b.pend.add(*x); } } let k = if self.bufs.len() > 1 { 1 - self.front } else { 0 }; let far = self.bufs[k].fill(i, soft);
        if self.bufs.len() > 1 && self.flips { let mut f = Flip { crtc: self.plug.crtc, fb: self.bufs[k].fb, flags: 1, data: 1, ..Default::default() }; if ctl(self.fd, 0xb0, &mut f) { self.front = k; self.flying = true; self.flew = now(); } else { let mut c = self.plug.conn; let mut q: Crtc = unsafe { std::mem::zeroed() }; q.conns = &mut c as *mut u32 as u64; q.n = 1; q.id = self.plug.crtc; q.fb = self.bufs[k].fb; q.valid = 1; q.mode = self.mode; if ctl(self.fd, 0xa2, &mut q) { self.front = k; } self.flip_at = now(); } }
        else { if !self.tell(self.bufs[0].fb) { self.give_up("the card does not take the picture"); } self.flip_at = now(); }
        for (_, b, m) in &self.others { if far && b.paint(i, r, None) { continue; } b.fit(i, r, m); let mut d = Dirty { fb: b.fb, ..Default::default() }; ctl(self.fd, 0xb1, &mut d); }
    }
    /// What the card says about itself: has the new picture appeared?
    pub fn events(&mut self) { let mut b = [0u8; 1024]; loop { let n = unsafe { libc::read(self.fd, b.as_mut_ptr() as _, 1024) }; if n < 8 { break; } let mut i = 0; while i + 8 <= n as usize { let ty = u32::from_ne_bytes(b[i..i + 4].try_into().unwrap()); let l = u32::from_ne_bytes(b[i + 4..i + 8].try_into().unwrap()) as usize; if ty == 2 && l >= 24 && !self.deaf { self.flying = false; self.came = self.came.saturating_add(1); if self.blind { crate::log("screen: pictures appear again"); self.blind = false; let all = irect(0, 0, self.mode.hd as i32, self.mode.vd as i32); for b in &mut self.bufs { b.pend.add(all); } } let s = u32::from_ne_bytes(b[i + 16..i + 20].try_into().unwrap()) as f64; let u = u32::from_ne_bytes(b[i + 20..i + 24].try_into().unwrap()) as f64; let t = s + u * 1e-6; self.flip_at = if (now() - t).abs() < 0.2 { t } else { now() }; } i += l.max(8); } } }
    /// The pointer; false: it has to be drawn by hand.
    pub fn pointer(&mut self, i: &Arc<Image>, hot: (i32, i32), x: i32, y: i32) -> bool {
        if !self.hw || self.blind { return false; } if i.w > self.cw as i32 || i.h > self.cw as i32 { self.hide(); return false; } let Some(b) = &self.cur else { return false }; let (px, py) = (x - hot.0, y - hot.1); let old = self.shown;
        if old.is_none_or(|o| o.0 != i.id) { let n = self.cw as i32; for yy in 0..n { for xx in 0..n { let v = if xx < i.w && yy < i.h { i.px()[(yy * i.w + xx) as usize] } else { 0 }; unsafe { (b.at.add(yy as usize * b.pitch) as *mut u32).add(xx as usize).write_volatile(v); } } } let mut c = Cur { flags: 3, crtc: self.plug.crtc, x: px, y: py, w: self.cw, h: self.cw, handle: b.handle }; if !ctl(self.fd, 0xa3, &mut c) { self.hw = false; let mut c = Cur { flags: 1, crtc: self.plug.crtc, ..Default::default() }; ctl(self.fd, 0xa3, &mut c); return false; } }
        else if old != Some((i.id, px, py)) { let mut c = Cur { flags: 2, crtc: self.plug.crtc, x: px, y: py, ..Default::default() }; ctl(self.fd, 0xa3, &mut c); } self.shown = Some((i.id, px, py)); true
    }
    pub fn hide(&mut self) { if self.shown.take().is_some() && !self.blind { let mut c = Cur { flags: 1, crtc: self.plug.crtc, ..Default::default() }; ctl(self.fd, 0xa3, &mut c); } }
}
impl Drop for Screen { fn drop(&mut self) { self.hide(); if let Some(mut c) = self.saved.take().filter(|_| !self.blind) { let mut n = self.plug.conn; c.conns = &mut n as *mut u32 as u64; c.n = 1; ctl(self.fd, 0xa2, &mut c); } unsafe { libc::ioctl(self.fd, ioc(0, b'd', 0x1f, 0) as _); } } }

// ---- hands
struct Hands { devs: Devs, names: Vec<(i32, String)>, watch: i32 }
fn bits(fd: i32, ty: u8, n: usize) -> Vec<u8> { let mut b = vec![0u8; n]; unsafe { libc::ioctl(fd, ioc(2, b'E', 0x20 + ty as u64, n) as _, b.as_mut_ptr()); } b }
fn has(b: &[u8], n: usize) -> bool { b.get(n / 8).is_some_and(|x| x >> (n % 8) & 1 != 0) }
fn axis(fd: i32, a: u64) -> Axis { let mut v = [0i32; 6]; unsafe { libc::ioctl(fd, ioc(2, b'E', 0x40 + a, 24) as _, v.as_mut_ptr()); } Axis { min: v[1] as f32, max: v[2] as f32, res: v[5] as f32, now: v[0] as f32 } }
impl Hands {
    fn new() -> Hands { let watch = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) }; let p = CString::new("/dev/input").unwrap(); unsafe { libc::inotify_add_watch(watch, p.as_ptr(), libc::IN_CREATE | libc::IN_ATTRIB | libc::IN_DELETE); } let mut h = Hands { devs: Devs::new(), names: vec![], watch }; h.scan(); h }
    fn scan(&mut self) {
        for e in std::fs::read_dir("/dev/input").into_iter().flatten().flatten() { let n = e.file_name().to_string_lossy().into_owned(); if !n.starts_with("event") || self.names.iter().any(|x| x.1 == n) { continue; } let mut fd = open(&format!("/dev/input/{n}"), libc::O_RDWR | libc::O_NONBLOCK); if fd < 0 { fd = open(&format!("/dev/input/{n}"), libc::O_RDONLY | libc::O_NONBLOCK); } if fd < 0 { fd = lent(&n); } if fd < 0 { continue; }
            let (ev, key, rel, abs) = (bits(fd, 0, 4), bits(fd, 1, 96), bits(fd, 2, 2), bits(fd, 3, 8)); let mut prop = [0u8; 4]; unsafe { libc::ioctl(fd, ioc(2, b'E', 0x09, 4) as _, prop.as_mut_ptr()); }
            let mt = has(&abs, 0x35) && has(&abs, 0x36); let kind = if has(&ev, 3) && mt && !has(&prop, 1) && (has(&key, 0x145) || has(&prop, 0)) { Kind::Pad } else if has(&ev, 3) && (mt || has(&abs, 0) && has(&abs, 1)) && (has(&key, 0x14a) || has(&key, 0x110)) && !has(&key, 0x130) { if has(&prop, 1) || mt { Kind::Screen } else { Kind::Tablet } } else if has(&ev, 2) && has(&rel, 0) && has(&rel, 1) { Kind::Mouse } else if has(&ev, 1) || has(&ev, 5) { Kind::Keys } else { unsafe { libc::close(fd); } continue };
            let (x, y) = if mt { (axis(fd, 0x35), axis(fd, 0x36)) } else if has(&ev, 3) { (axis(fd, 0), axis(fd, 1)) } else { Default::default() }; let mut c = libc::CLOCK_MONOTONIC; unsafe { libc::ioctl(fd, ioc(1, b'E', 0xa0, 4) as _, &mut c); } crate::log(&format!("{n}: {kind:?}")); self.devs.insert(fd, Dev::new(kind, x, y)); self.names.push((fd, n)); }
    }
    fn drop(&mut self, fd: i32) { unsafe { libc::close(fd); } self.devs.remove(&fd); self.names.retain(|n| n.0 != fd); }
    fn lights(&self, caps: bool, num: bool) { for (fd, d) in &self.devs { if d.kind != Kind::Keys { continue; } let mut b = [0u8; 72]; for (i, (c, v)) in [(1u16, caps), (0, num)].iter().enumerate() { let o = i * 24; b[o + 16..o + 18].copy_from_slice(&17u16.to_ne_bytes()); b[o + 18..o + 20].copy_from_slice(&c.to_ne_bytes()); b[o + 20..o + 24].copy_from_slice(&(*v as i32).to_ne_bytes()); } unsafe { libc::write(*fd, b.as_ptr() as _, 72); } } }
}

/// Only the helper may open the keyboard; it hands it to the desktop.
fn lent(n: &str) -> i32 {
    use std::io::Write; use std::os::fd::AsRawFd; let Ok(mut s) = std::os::unix::net::UnixStream::connect("/run/astrad.sock") else { return -1 }; let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(2))); if writeln!(s, "{{\"do\":\"hand\",\"with\":\"{n}\"}}").is_err() { return -1; }
    let mut b = [0u8; 1]; let mut iov = libc::iovec { iov_base: b.as_mut_ptr() as _, iov_len: 1 }; let mut c = [0u64; 4]; unsafe { let mut m: libc::msghdr = std::mem::zeroed(); m.msg_iov = &mut iov; m.msg_iovlen = 1; m.msg_control = c.as_mut_ptr() as _; m.msg_controllen = 32; if libc::recvmsg(s.as_raw_fd(), &mut m, libc::MSG_CMSG_CLOEXEC) != 1 || b[0] != b'y' { return -1; } let h = libc::CMSG_FIRSTHDR(&m); if h.is_null() || (*h).cmsg_type != libc::SCM_RIGHTS { return -1; } *(libc::CMSG_DATA(h) as *const i32) }
}
/// The pointer as a picture, and where in it the tip is.
pub fn arrow(k: ui::Cursor, scale: f32, most: i32) -> (Arc<Image>, (i32, i32)) { let z = ((40.0 * scale).ceil() as i32).min(most); let (cx, cy) = match k { ui::Cursor::Arrow | ui::Cursor::Wait => (3.0, 3.0), _ => (14.0, 14.0) }; let (cx, cy) = if k == ui::Cursor::Hand { (10.0, 6.0) } else { (cx, cy) }; let o = Image::new(z, z); let mut c = gfx::Rec::new(z, z, scale); crate::script::draw_pointer(&mut c, cx, cy, k); gfx::Renderer::default().draw(&c.list, &o, &[], true); (Image::from(z, z, o.px().to_vec()), ((cx * scale).round() as i32, (cy * scale).round() as i32)) }

/// The programs and threads that we start from now on are ordinary ones (SCHED_RESET_ON_FORK).
pub fn plain_heirs() { unsafe { let p = libc::syscall(libc::SYS_sched_getscheduler, 0); let mut n = 0i32; if p > 0 && libc::syscall(libc::SYS_sched_getparam, 0, &mut n as *mut i32) == 0 && libc::syscall(libc::SYS_sched_setscheduler, 0, p as i32 | 0x4000_0000, &n as *const i32) != 0 { crate::log(&format!("priority: {}", std::io::Error::last_os_error())); } } }
/// How long the parts of a pass took, the longest of each: when pictures come late the log says why, once in
/// ten seconds at most. `late`: we were to be woken and were not; `serve`: what programs sent; `tick`, `draw`:
/// our own work; `show`: the card. With ASTRA_PACE it says so always.
#[derive(Default)]
struct Pace { from: f64, n: u32, gaps: u32, worst: f64, part: [(f64, f64); 5], always: bool }
const PARTS: [&str; 5] = ["late", "serve", "tick", "draw", "show"];
impl Pace {
    fn add(&mut self, k: usize, s: f64) { let p = &mut self.part[k]; p.0 = p.0.max(s); p.1 += s; }
    /// A picture was shown; `gap`: since the one before, if it was to follow at once.
    fn shown(&mut self, gap: Option<f64>, per: f64, now: f64) {
        self.n += 1; if let Some(g) = gap { if g > per * 1.75 { self.gaps += 1; } self.worst = self.worst.max(g); } if self.from == 0.0 { self.from = now; } if now - self.from < 10.0 { return; }
        if self.always || self.gaps * 12 > self.n && self.gaps > 8 { let l: Vec<String> = PARTS.iter().zip(&self.part).map(|(n, p)| format!("{n} {:.1}/{:.0}", p.0 * 1000.0, p.1 * 1000.0)).collect(); crate::log(&format!("pace: {} pictures in {:.0} s, {} late, the worst {:.0} ms; most/all (ms): {}", self.n, now - self.from, self.gaps, self.worst * 1000.0, l.join(", "))); }
        *self = Pace { from: now, always: self.always, ..Default::default() };
    }
}

pub fn run() -> i32 {
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_IGN); } let wake = crate::waker(); gfx::assets::bell(crate::wake); let conf = Conf::load();
    let mut scr = { let t = now(); loop { if let Some(s) = Screen::open() { break s; } if now() - t > 8.0 { crate::log("no screen"); return 3; } std::thread::sleep(std::time::Duration::from_millis(120)); } };
    if !conf.mode.is_empty() { scr.want(&conf.mode); } scr.light(); let grow = |c: &Conf| if c.scale < 0.1 { 1.0 } else { c.scale }; let (w, h) = scr.size(); let mut factor = grow(&conf); let locked = std::env::args().any(|a| a == "--locked"); let mut b = Board::new(w, h, scr.scale() * factor, conf, false); b.modes = scr.modes(); if locked && b.setup.is_none() { b.lock_at_start(); } if b.setup.is_none() { crate::models::resume(&b.conf.lang, b.conf.miria, b.conf.miria_voice); }
    if let Err(e) = b.clients.listen() { crate::log(&format!("socket: {e}")); } crate::music::start(); crate::portal::start(); let mut way = crate::way::Server::new(); let mut hands = Hands::new(); let mut keys = Keymap::load(&b.conf.keys); let mut layout = b.conf.keys.clone(); let mut rep = Repeat::default(); way.keymap(&keys);
    let mut cur = (ui::Cursor::Wait, arrow(ui::Cursor::Arrow, b.scale, 512)); let mut size = 1.0; let mut last = now(); let mut next = last; let mut again: Option<f64> = None; let mut woke = clock(libc::CLOCK_BOOTTIME) - last; let mut soft_at: Option<IRect> = None; let mut lamps = (false, true); let mut looked = 0.0; let mut slow = 0; let mut moving = true; /* the last pass had nothing to show */ let mut still = false; let mut pace = Pace { always: std::env::var_os("ASTRA_PACE").is_some(), ..Default::default() }; let mut flowing = false; let mut shown = 0.0; let mut lit = crate::egl::on(); let mut most = 96;
    // what the system hears of the screen: `presses`, `typed` and `opened` (the locked screen) mean that somebody sees it
    let (mut told, mut presses, mut typed, mut opened, mut shut) = (false, 0, 0, false, false);
    crate::log(&format!("{w} x {h}, {} Hz, scale {}", scr.modes().iter().find(|m| m.on).map_or(0, |m| m.hz), b.scale)); say_ready(); b.clients.look(&b.conf, b.theme.dark);
    loop {
        // how long there is nothing to do
        let t = now(); let mut wait = if moving && !scr.flying { if still { (last + scr.period() - t).max(0.0) } else { 0.0 } } else if scr.flying { 0.25 } else { 1.0 - (t - last).min(1.0) + 0.001 }; for d in hands.devs.values().filter_map(|d| d.due()).chain(rep.due()).chain(again) { wait = wait.min((d - t).max(0.0)); }
        let mut p: Vec<libc::pollfd> = vec![scr.fd(), wake, hands.watch].into_iter().chain(hands.names.iter().map(|n| n.0)).chain(way.fds()).map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 }).collect(); let ms = (wait * 1000.0).ceil(); if unsafe { libc::poll(p.as_mut_ptr(), p.len() as _, ms as i32) } == 0 { pace.add(0, (now() - t - ms / 1000.0).max(0.0)); }
        if p[0].revents != 0 { scr.events(); } if p[1].revents != 0 { let mut x = [0u8; 256]; while unsafe { libc::read(wake, x.as_mut_ptr() as _, 256) } > 0 {} moving = true; }
        if p[2].revents != 0 { let mut x = [0u8; 4096]; while unsafe { libc::read(hands.watch, x.as_mut_ptr() as _, 4096) } > 0 {} hands.scan(); }
        // hands
        let taste = Taste { speed: b.conf.mouse_speed, tap: b.conf.tap_click, natural: b.conf.natural, corner: b.conf.right_corner }; let mut acts = vec![]; let t = now();
        for q in &p[3..] { if q.revents == 0 || !hands.devs.contains_key(&q.fd) { continue; } let mut x = [0u8; 24 * 64]; loop { let n = unsafe { libc::read(q.fd, x.as_mut_ptr() as _, x.len()) }; if n <= 0 { if n < 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ENODEV) || q.revents & (libc::POLLERR | libc::POLLHUP) != 0 { hands.drop(q.fd); } break; } let Some(d) = hands.devs.get_mut(&q.fd) else { break }; for e in x[..n as usize].chunks_exact(24) { let g = |a: usize| u16::from_ne_bytes([e[a], e[a + 1]]); let v = i32::from_ne_bytes(e[20..24].try_into().unwrap()); acts.extend(d.event(g(16), g(18), v, t, &taste)); } } }
        for d in hands.devs.values_mut() { acts.extend(d.late(t)); } if let Some(c) = rep.take(t) { let k = keys.press(c, true, true); if b.key_for_way().is_none() { b.input(In::Key(k, true)); } }
        keys.stick(b.conf.sticky); let lid = acts.iter().rev().find_map(|a| if let Act::Lid(s) = a { Some(*s) } else { None });
        for a in acts { moving = true; match a {
            Act::Move(x, y) => { let m = b.mouse; let (x, y) = (m[0] + x, m[1] + y); if !way.locks(x - m[0], y - m[1]) { b.input(In::Move(x, y)); } } Act::At(x, y) => { let (x, y) = (x * b.w, y * b.h); b.input(In::Move(x, y)); } Act::In(i) => { let i: In = i.into(); let up = matches!(i, In::Button(_, false)); presses += matches!(i, In::Button(_, true)) as u32; b.input(i); if up { keys.used(); } }
            Act::Key(c, d) => { let k = keys.press(c, d, false); typed += (d && k.text != "") as u32; if d && b.rest.on { b.input(In::Key(k, true)); continue; } rep.press(c, d, keys.repeat_ok(c), t); if d && !matches!(k.name.as_str(), "shift" | "ctrl" | "alt" | "super" | "altgr") && k.text != "" { for x in hands.devs.values_mut() { x.typing(t); } } let grabbed = b.key_for_way().is_some() && !ours(&k) && !(b.dict.on && d && k.name == "escape") && (d || way.holds(c)); let mine = !grabbed; if mine || matches!(k.name.as_str(), "super" | "alt" | "ctrl" | "shift") { b.input(In::Key(k, d)); } if grabbed { way.key(c, d); } way.mods(&keys); let l = (keys.caps(), keys.num()); if l != lamps { lamps = l; hands.lights(l.0, l.1); b.lock.caps(l.0); } }
            Act::Lid(_) => {}
        } }
        opened |= shut && !b.lock.on; shut = b.lock.on;
        // (as it is now: a lid that was shut and opened while the machine slept is open)
        if let Some(shut) = lid { b.lid(shut); } let s = keys.stuck(); if b.eyes.stuck != s { b.eyes.stuck = s; b.dirty = true; moving = true; }
        if b.conf.keys != layout { layout = b.conf.keys.clone(); let n = Keymap::load(&layout); keys = { let mut n = n; n.carry(&keys); n }; way.keymap(&keys); }
        // the machine slept
        let ahead = clock(libc::CLOCK_BOOTTIME) - now(); if ahead - woke > 1.0 { woke = ahead; scr.again(); keys.clear(); rep.stop(); b.wake_up(); b.link_wake(); b.host.look(); moving = true; }
        if t - looked > 3.0 { looked = t; way.rest(); let m = resident(); if m > most + most / 4 { most = m; let (n, z) = gfx::gl::held(); crate::log(&format!("memory: {m} MB, {} windows; on the card {n} pictures, {} MB, the largest {:?}", b.wins.len(), z >> 20, gfx::gl::largest(6))); } if scr.look(&b.conf.mode) { let (w, h) = scr.size(); b.resize(w, h, scr.scale() * factor); b.modes = scr.modes(); cur.0 = ui::Cursor::Wait; way.screen(&b); moving = true; } }
        let t0 = now(); moving |= way.serve(&mut b); for o in std::mem::take(&mut b.ways) { way.tell(&b, o); } pace.add(1, now() - t0);
        if let Some(d) = b.display.take() { let g = |k: &str| d[k].as_i64().unwrap_or(0) as i32; if match d["mode"].as_str() { Some(m) => scr.want(m), None => scr.choose(g("w"), g("h"), g("hz") as u32) } { let (w, h) = scr.size(); b.resize(w, h, scr.scale() * factor); b.modes = scr.modes(); cur.0 = ui::Cursor::Wait; way.screen(&b); } } if (grow(&b.conf) - factor).abs() > 0.01 { factor = grow(&b.conf); let (w, h) = scr.size(); b.resize(w, h, scr.scale() * factor); cur.0 = ui::Cursor::Wait; way.screen(&b); }
        // the pointer follows the hand at once, whatever else is being drawn
        let dark = b.rest.dark() && !scr.flying; scr.sleep(dark); if dark { if t - last > 0.9 { b.pass((t - last) as f32); b.tick(0.001); last = t; } moving = false; continue; }
        let pic = if b.saver.on || b.rest.on { Some((Image::new(0, 0), (0, 0))) } else { way.cursor(&b) }; let kind = b.cursor; let z = b.pointer_size(); if (cur.0 != kind || size != z) && pic.is_none() { size = z; cur = (kind, arrow(kind, b.scale * z, 512)); } let (img, hot) = pic.unwrap_or_else(|| cur.1.clone()); let (mx, my) = ((b.mouse[0] * b.scale) as i32, (b.mouse[1] * b.scale) as i32); if b.reel_on() && b.shot.hand.as_ref().is_none_or(|h| h.0.id != img.id) { b.shot.hand = Some((img.clone(), hot)); } let hidden = img.w == 0; if hidden { scr.hide(); } let hw = hidden || scr.pointer(&img, hot, mx, my); let mut region = Region::default(); let mut need = false;
        if !hw { let r = irect(mx - hot.0, my - hot.1, mx - hot.0 + img.w, my - hot.1 + img.h); if soft_at != Some(r) { if let Some(o) = soft_at.replace(r) { region.add(o); } region.add(r); need = true; } } else if let Some(o) = soft_at.take() { region.add(o); need = true; }
        if scr.flying && !scr.late() { continue; }
        // (a card that has never shown a picture of ours is not to draw one either, and at the next start its driver stays away)
        if scr.blind && !told { told = true; b.modes = scr.modes(); if scr.came == 0 { crate::egl::LAME.store(true, std::sync::atomic::Ordering::Relaxed); if lit { crate::egl::stop(); } tell_screen("bad"); } }
        if !told && scr.came >= 60 && (presses >= 5 || typed >= 12 || opened) { told = true; tell_screen("good"); } if lit && !crate::egl::on() { lit = false; unlit(&mut scr, &mut b, &mut way); }
        // light: one picture for each time the panel shows one
        let t = now(); let news = b.dirty || b.wet; if still && t < last + scr.period() - 0.0005 && !need && !news { continue; } if !moving && !need && !news && t - last < 1.0 && again.is_none_or(|a| t < a) { continue; } let per = scr.period(); let when = (scr.flip_at + per).max(t); let mut dt = when - next; next = when; if dt > 0.05 || dt <= 0.0 { let rest = (dt - per).max(0.0); b.pass(rest as f32); dt = per; } last = t;
        still = true; let asked = moving; ui::soon(); let t0 = now(); moving = b.tick(dt as f32); pace.add(2, now() - t0); again = Some(ui::soon()).filter(|s| *s < 1.0).map(|s| t + s as f64); for o in std::mem::take(&mut b.ways) { way.tell(&b, o); } if b.dirty || b.wet || need { crate::egl::hold(); if b.dirty || b.wet { let t0 = now(); for r in b.frame().0 { region.add(r); } let ms = (now() - t0) * 1000.0; pace.add(3, ms / 1000.0); if ms > per * 1000.0 { slow += 1; if slow % 240 == 1 { crate::log(&format!("slow picture: {ms:.1} ms")); } } } let soft = (!hw).then_some((&img, mx - hot.0, my - hot.1)); if !region.0.is_empty() { let t0 = now(); scr.show(&b.screen, &region, soft); still = false; let e = now(); pace.add(4, e - t0); pace.shown(flowing.then(|| e - shown), per, e); shown = e; } crate::egl::free(); way.drawn(&b); } else if moving || asked { /* (a program may wait to be told when to draw its next picture without a new one now) */ way.drawn(&b); } if lit && !crate::egl::on() { lit = false; unlit(&mut scr, &mut b, &mut way); } flowing = moving && !still;
        if b.quit { break; }
    }
    0
}
/// The card draws no more: what lies in its memory is made anew.
fn unlit(scr: &mut Screen, b: &mut Board, way: &mut crate::way::Server) { scr.dark(); b.anew(); way.lost(); }
/// "good": somebody works at this screen; "bad": it never said that it shows our pictures. The system
/// remembers it for the driver that was started for this card.
fn tell_screen(how: &'static str) { crate::log(&format!("screen: {how}")); std::thread::spawn(move || if let Err(e) = crate::host::root("screen", how.into()) { crate::log(&format!("screen: {e}")); }); }
/// How many megabytes of us are in memory.
fn resident() -> usize { std::fs::read_to_string("/proc/self/statm").ok().and_then(|s| s.split_whitespace().nth(1)?.parse::<usize>().ok()).map_or(0, |n| n / 256) }
/// Keys the system keeps for itself, even while another program has the rest.
fn ours(k: &ui::Key) -> bool { let sup = k.cmd && !k.ctrl; sup || k.name == "super" || k.alt && matches!(k.name.as_str(), "tab" | "f4" | "space") || matches!(k.name.as_str(), "volup" | "voldown" | "mute" | "micmute" | "lightup" | "lightdown" | "kbdup" | "kbddown" | "kbdlight" | "playpause" | "next" | "prev" | "power" | "sleep" | "print" | "airplane" | "touchpad" | "dictate" | "assistant" | "lock") || k.cmd && k.shift && matches!(k.name.as_str(), "3" | "4" | "5") }
/// Whoever started us may take the splash away now.
fn say_ready() { if let Ok(p) = std::env::var("ASTRA_READY") { let _ = std::fs::write(p, b"1"); } }

/// `sysboard --card`: what the graphics card can do for the desktop. It draws a
/// desktop that opens its apps into memory of the kind a screen has, next to
/// what the processor makes of the same, and says how long both take.
pub fn card() -> i32 {
    use gfx::{rect, Image, Look, Lay, Paint, Rec, Region, Renderer, Style};
    let (w, h) = (2560, 1600); let c = gfx::hex;
    let icons: Vec<Arc<Image>> = (0..35u32).map(|k| Image::from(256, 256, (0..65536u32).map(|i| 0xff000000 | (i % 256) << 16 | (i / 256 * k * 7 % 256) << 8 | 255 - i % 256).collect())).collect();
    let back = Image::from(w, h, (0..(w * h) as u32).map(|i| 0xff000000 | (i % 2560 / 20) << 16 | (i / 2560 / 13)).collect());
    let names: Vec<_> = (0..35).map(|k| gfx::text(&format!("App number {k}"), &Style::new(13.0, 500), &Lay { width: 200.0, align: gfx::Align::Center, lines: 1 })).collect();
    let scene = |t: f32, fast: bool| { let mut r = if fast { Rec::fast(w, h, 1.6) } else { Rec::new(w, h, 1.6) }; r.image(&back, None, rect(0.0, 0.0, 1600.0, 1000.0), 0.0, None); for k in 0..3 { let b = rect(200.0 + 260.0 * k as f32, 140.0 + 90.0 * k as f32, 620.0, 420.0); r.shadow(b, 14.0, 60.0, 24.0, c(0x000000).with_a(0.45), true); r.glass(b, [14.0; 4], Look { blur: 34.0, sat: 1.7, gain: 1.0, tint: c(0x1a1a1a).with_a(0.6) }); r.ring(b, 14.0, 1.0, c(0xffffff).with_a(0.12)); }
        r.with(|r| { r.fade(t); r.fluid = true; r.glass(rect(0.0, 0.0, 1600.0, 1000.0), [0.0; 4], Look { blur: 40.0, sat: 1.6, gain: 1.0, tint: c(0x101010).with_a(0.4) }); r.zoom(1.3 - 0.3 * t, 800.0, 500.0); for (k, i) in icons.iter().enumerate() { let (x, y) = (190.0 + (k % 7) as f32 * 190.0, 90.0 + (k / 7) as f32 * 165.0); r.image(i, None, rect(x, y, 92.0, 92.0), 21.0, None); r.text(&names[k], x - 54.0, y + 100.0, c(0xffffff)); } r.fill(rect(620.0, 30.0, 360.0, 40.0), 20.0, Paint::down(c(0xff0084), c(0x660040))); }); r };
    let time = |fast: bool, r: &mut Renderer, to: &Arc<Image>, each: &mut dyn FnMut(&Region)| { let mut v = vec![]; for k in 0..40 { let l = scene(0.05 + k as f32 / 42.0, fast).list; let t = now(); let d = r.draw(&l, to, &[], true); each(&d); v.push((now() - t) * 1000.0); } v.sort_by(|a, b| a.total_cmp(b)); (v[20], v[38], v[39]) };
    for i in 0..4 {
        let fd = open(&format!("/dev/dri/card{i}"), libc::O_RDWR | libc::O_NONBLOCK); if fd < 0 { continue; } let Some(b) = Buf::new(fd, w as u32, h as u32, false) else { println!("card{i}: no memory for a screen"); continue }; if !crate::egl::start(fd) { println!("card{i}: the processor draws (see the log)"); continue; }
        let far = crate::egl::of_screen(fd, b.handle, b.w, b.h, b.pitch as u32); println!("card{i}: it paints on the screen's memory: {}; orders of memory it reads: {}", if far.is_some() { "yes" } else { "no" }, crate::egl::orders().len()); let whole = Region(vec![irect(0, 0, w, h)]);
        let a = Image::new(w, h); let mut r = Renderer::fast(); let show = |a: &Arc<Image>, d: &Region| { if let Some(f) = &far { let mut c = Rec::new(w, h, 1.0); c.image(a, None, rect(0.0, 0.0, w as f32, h as f32), 0.0, None); gfx::gl::paint(f, &c.list, d); } };
        for (n, wait) in [("until it is done", true), ("the processor's part", false)] { crate::egl::hold(); r.forget(); let (m, q, x) = time(true, &mut r, &a, &mut |d| { show(&a, d); gfx::gl::done(wait); }); gfx::gl::done(true); crate::egl::free(); println!("card{i}: {n}: median {m:.2} ms, 95% {q:.2} ms, worst {x:.2} ms"); }
        if let Some(e) = gfx::gl::fault() { println!("card{i}: an error of OpenGL: {e:#x}"); } crate::egl::hold(); show(&a, &whole); gfx::gl::done(true); crate::egl::free();
        let p = Image::new(w, h); let (m, q, x) = time(false, &mut Renderer::default(), &p, &mut |_| ()); println!("processor: median {m:.2} ms, 95% {q:.2} ms, worst {x:.2} ms");
        let near = |g: &dyn Fn(i32, i32) -> u32| { let (mut far, mut most) = (0u32, 0); for y in 0..h { for x in 0..w { let (a, b) = (g(x, y), p.px()[(y * w + x) as usize]); let d = (0..3).map(|k| ((a >> (8 * k) & 255) as i32 - (b >> (8 * k) & 255) as i32).abs()).max().unwrap(); most = most.max(d); far += (d > 12) as u32; } } (most, far) };
        let (m, n) = near(&|x, y| a.px()[(y * w + x) as usize]); println!("the card's picture and the processor's: at most {m} apart, {n} dots by more than 12"); if far.is_some() { let (m, n) = near(&|x, y| unsafe { *(b.at.add(y as usize * b.pitch + x as usize * 4) as *const u32) }); println!("on the screen's memory: at most {m} apart, {n} dots by more than 12"); } crate::egl::good(); return 0;
    }
    1
}

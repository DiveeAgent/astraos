//! The start of the system without text: the picture the boot loader has shown
//! stays in the middle of the screen, and below it a line fills up while the
//! system comes up. It begins before the disk is there and goes on until the
//! desktop has the screen; when the driver of the graphics card takes the
//! screen over from the firmware, everything is drawn once more.
//!
//! Who presses Esc meanwhile sees the last messages of the kernel, small and at
//! the bottom; so does everybody when the start has not come further for a
//! while: a photo of that is what there is to go by when a computer does not start.
//!
//! The picture: "TNUSPL1\n", then as 16-bit little endian numbers the width and
//! height of the picture, the distance of the line's top from the middle of the
//! screen, its width and height, three bytes of the colour of its track, three
//! of the filled part, two of padding; then the picture, four bytes a pixel
//! (red, green, blue, 255), over black. The letters: crates/gfx/examples/bootart.rs.
use std::fs::File;
use std::os::fd::AsRawFd;
use std::os::unix::fs::FileExt;
use std::os::unix::net::UnixDatagram;
use std::time::{Duration, Instant};

pub const DOOR: &str = "/run/astra-splash";
/// How far the start is (0 to 100), "text WORDS" for a line below it, "calm" when something is
/// done that takes long, "end": the desktop has the screen.
pub fn tell(s: &str) { if let Ok(d) = UnixDatagram::unbound() { let _ = d.set_nonblocking(true); let _ = d.send_to(s.as_bytes(), DOOR); } }

pub struct Art { w: usize, h: usize, gap: usize, bw: usize, bh: usize, track: [u8; 3], fill: [u8; 3], px: Vec<u8> }
impl Art {
    pub fn read(d: &[u8]) -> Option<Art> {
        if !d.starts_with(b"TNUSPL1\n") || d.len() < 26 { return None; } let n = |i: usize| u16::from_le_bytes([d[8 + i * 2], d[9 + i * 2]]) as usize;
        let a = Art { w: n(0), h: n(1), gap: n(2), bw: n(3), bh: n(4), track: [d[18], d[19], d[20]], fill: [d[21], d[22], d[23]], px: d[26..].to_vec() }; (a.w > 0 && a.h > 0 && a.bw > 0 && a.bh > 0 && a.bh <= 64 && a.px.len() >= a.w * a.h * 4).then_some(a)
    }
}
/// The letters, each at the size of small and of fine screens.
#[derive(Clone, Copy)] struct Glyph { w: usize, h: usize, x: i32, y: i32, adv: f32, at: usize }
#[derive(Default)] pub struct Letters { d: Vec<u8>, of: std::collections::HashMap<(u32, u32), usize>, l: Vec<Glyph> }
impl Letters {
    pub fn read(d: Vec<u8>) -> Letters {
        let mut o = Letters::default(); if !d.starts_with(b"ASTART1\n") || d.len() < 12 { return o; } let u = |i: usize| u32::from_le_bytes(d[i..i + 4].try_into().unwrap()); let s = |i: usize| u16::from_le_bytes([d[i], d[i + 1]]);
        for i in 0..u(8) as usize { let e = 12 + i * 20; if e + 20 > d.len() { break; } let k = u(e); if k >> 16 & 255 != 1 { continue; } let g = Glyph { w: s(e + 4) as usize, h: s(e + 6) as usize, x: s(e + 8) as i16 as i32, y: s(e + 10) as i16 as i32, adv: s(e + 12) as f32 / 16.0, at: u(e + 16) as usize }; if g.at + g.w * g.h > d.len() { continue; } o.of.insert((k >> 24, k & 0xffff), o.l.len()); o.l.push(g); }
        o.d = d; o
    }
    fn get(&self, k: u32, c: char) -> Option<Glyph> { self.of.get(&(k, c as u32)).or_else(|| self.of.get(&(k, '?' as u32))).map(|i| self.l[*i]) }
    fn wide(&self, k: u32, s: &str) -> f32 { s.chars().filter_map(|c| self.get(k, c)).map(|g| g.adv).sum() }
}

/// The screen as the kernel shows it to everybody.
struct Screen { f: File, w: usize, h: usize, line: usize, bytes: usize, at: [(u32, u32); 3], who: String }
#[repr(C)] #[derive(Clone, Copy, Default)] struct Field { off: u32, len: u32, msb: u32 }
#[repr(C)] #[derive(Clone, Copy)] struct Var { xres: u32, yres: u32, xv: u32, yv: u32, xo: u32, yo: u32, bpp: u32, gray: u32, rgbt: [Field; 4], rest: [u32; 24] }
fn who() -> String { std::fs::canonicalize("/sys/class/graphics/fb0").map(|p| format!("{} {}", p.display(), crate::text(p.join("name")))).unwrap_or_default() }
impl Screen {
    fn open() -> Option<Screen> {
        let who = who(); let f = File::options().read(true).write(true).open("/dev/fb0").ok()?; let mut v: Var = unsafe { std::mem::zeroed() }; let mut fix = [0u8; 80];
        if unsafe { libc::ioctl(f.as_raw_fd(), 0x4600 as _, &mut v) } != 0 || unsafe { libc::ioctl(f.as_raw_fd(), 0x4602 as _, fix.as_mut_ptr()) } != 0 { return None; }
        // (struct fb_fix_screeninfo: 16 letters, an address, then the rest; line_length is after six numbers of 32 and three of 16 bits)
        let line = u32::from_ne_bytes(fix[48..52].try_into().unwrap()) as usize; let bytes = (v.bpp / 8) as usize; if !(2..=4).contains(&bytes) || v.xres == 0 || v.yres == 0 { return None; }
        let line = if line >= v.xres as usize * bytes { line } else { v.xres as usize * bytes }; let c = |i: usize| (v.rgbt[i].off, v.rgbt[i].len.clamp(1, 8)); Some(Screen { f, w: v.xres as usize, h: v.yres as usize, line, bytes, at: [c(0), c(1), c(2)], who })
    }
    /// A block of pixels; false when this screen is gone.
    fn put(&self, x: i32, y: i32, w: usize, h: usize, px: &dyn Fn(usize, usize) -> [u8; 3]) -> bool {
        let mut row = vec![]; for j in 0..h { let y = y + j as i32; if y < 0 || y as usize >= self.h { continue; } row.clear(); let from = (-x).max(0) as usize; let to = w.min((self.w as i32 - x).max(0) as usize); if from >= to { return true; }
            for i in from..to { let p = px(i, j); let v = (0..3).fold(0u32, |v, k| v | (p[k] as u32 >> (8 - self.at[k].1)) << self.at[k].0); row.extend_from_slice(&v.to_le_bytes()[..self.bytes]); }
            if self.f.write_all_at(&row, (y as usize * self.line + (x + from as i32) as usize * self.bytes) as u64).is_err() { return false; } } true
    }
    fn wipe(&self) -> bool { self.put(0, 0, self.w, self.h, &|_, _| [0; 3]) }
}

fn mix(a: [u8; 3], k: f32) -> [u8; 3] { a.map(|c| (c as f32 * k.clamp(0.0, 1.0)) as u8) }
/// How much of the pixel (x, y) a line of this size with round ends covers.
fn round(x: f32, y: f32, w: f32, h: f32) -> f32 { let r = h / 2.0; let dx = (r - (x + 0.5)).max(x + 0.5 - (w - r)).max(0.0); let dy = y + 0.5 - r; (r + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0) }

pub struct Show { art: Art, let_: Letters, s: Option<Screen>, goal: f32, now: f32, words: String, said: bool, news: Instant, calm: bool, esc: bool, log: Vec<String>, shown: usize }
impl Show {
    pub fn new(art: Art, let_: Letters) -> Show { Show { art, let_, s: Screen::open(), goal: 0.0, now: 0.0, words: String::new(), said: false, news: Instant::now(), calm: false, esc: false, log: vec![], shown: 0 } }
    fn all(&mut self, bar: bool) { let ok = self.s.as_ref().is_some_and(|s| { let a = &self.art; s.wipe() && s.put((s.w as i32 - a.w as i32) / 2, (s.h as i32 - a.h as i32) / 2, a.w, a.h, &|x, y| { let i = (y * a.w + x) * 4; [a.px[i], a.px[i + 1], a.px[i + 2]] }) }); if !ok { self.s = None; return; } self.said = false; self.shown = 0; if bar { self.line(); } }
    fn line(&mut self) {
        let Some(s) = &self.s else { return }; let a = &self.art; let full = self.now * a.bw as f32; let (w, h) = (a.bw as f32, a.bh as f32);
        if !s.put((s.w as i32 - a.bw as i32) / 2, s.h as i32 / 2 + a.gap as i32, a.bw, a.bh, &|x, y| { let t = round(x as f32, y as f32, w, h); let f = if full >= 1.0 { round(x as f32, y as f32, full.max(h), h) * (full - x as f32).clamp(0.0, 1.0) } else { 0.0 }; let mut o = [0u8; 3]; for k in 0..3 { o[k] = (a.track[k] as f32 * t * (1.0 - f) + a.fill[k] as f32 * f) as u8; } o }) { self.s = None; }
    }
    fn size(&self) -> u32 { if self.s.as_ref().is_some_and(|s| s.h > 1500) { 2 } else { 1 } }
    fn letters(&self, s: &str, x: f32, y: i32, wide: usize, high: usize, k: u32, light: f32) -> bool {
        let Some(sc) = &self.s else { return false }; let mut row = vec![0u8; wide * high]; let mut at = 0f32; for c in s.chars() { let Some(g) = self.let_.get(k, c) else { continue }; if at + g.adv > wide as f32 { break; } for j in 0..g.h { for i in 0..g.w { let (px, py) = (at.round() as i32 + g.x + i as i32, g.y + j as i32); if px >= 0 && (px as usize) < wide && py >= 0 && (py as usize) < high { let p = &mut row[py as usize * wide + px as usize]; *p = (*p).max(self.let_.d[g.at + j * g.w + i]); } } } at += g.adv; }
        sc.put(x as i32, y, wide, high, &|i, j| mix([255; 3], row[j * wide + i] as f32 / 255.0 * light))
    }
    fn message(&mut self) { let k = self.size(); let Some((w, h)) = self.s.as_ref().map(|s| (s.w, s.h)) else { return }; let l = self.let_.wide(k, &self.words); let high = 26 * k as usize; let room = (w * 9 / 10).min(1400); let y = h as i32 / 2 + self.art.gap as i32 + self.art.bh as i32 + 26 * k as i32; let t = self.words.clone(); if let Some(s) = &self.s { s.put((w as i32 - room as i32) / 2, y, room, high, &|_, _| [0; 3]); } if !t.is_empty() { self.letters(&t, (w as f32 - l) / 2.0, y, (l as usize + 4).min(w), high, k, 0.72); } self.said = true; }
    /// The last messages of the kernel.
    fn talk(&mut self) { let k = self.size(); let Some((w, h)) = self.s.as_ref().map(|s| (s.w, s.h)) else { return }; if self.shown == self.log.len() { return; } self.shown = self.log.len(); let high = 22 * k as usize; let rows = 10.min((h / 2).saturating_sub(self.art.gap + 90 * k as usize) / high); let l: Vec<String> = self.log.iter().rev().take(rows).rev().cloned().collect(); for (i, t) in l.iter().enumerate() { if !self.letters(t, 14.0, (h - 12 - (rows - i) * high) as i32, w - 28, high, k, 0.55) { return; } } }
    /// A picture without a line: the system ends.
    pub fn last(&mut self) { self.all(false); }
}
/// The text console keeps quiet; what is typed is still told.
pub fn quiet() -> Option<File> {
    use std::os::unix::fs::OpenOptionsExt; let f = File::options().read(true).write(true).custom_flags(libc::O_NOCTTY | libc::O_NONBLOCK).open("/dev/tty0").ok()?; unsafe { libc::ioctl(f.as_raw_fd(), 0x4B3A as _, 1); let mut t: libc::termios = std::mem::zeroed(); if libc::tcgetattr(f.as_raw_fd(), &mut t) == 0 { t.c_lflag &= !(libc::ICANON | libc::ECHO | libc::ISIG); libc::tcsetattr(f.as_raw_fd(), libc::TCSANOW, &t); } } Some(f)
}
/// A message of the kernel, without its numbers: "6,1234,567890,-;usb 1-1: ...".
fn message(l: &str) -> Option<String> { let (h, t) = l.split_once(';')?; let p: u32 = h.split(',').next()?.parse().ok()?; let t = t.lines().next()?.trim(); (p & 7 <= 6 && !t.is_empty()).then(|| t.chars().filter(|c| !c.is_control()).take(180).collect()) }

/// Draws until it is told to end. `folder`: where start.splash and art are.
pub fn run(folder: &str) {
    let Some(art) = std::fs::read(format!("{folder}/start.splash")).ok().and_then(|b| Art::read(&b)) else { return }; let let_ = Letters::read(std::fs::read(format!("{folder}/art")).unwrap_or_default());
    let _ = std::fs::remove_file(DOOR); let Ok(door) = UnixDatagram::bind(DOOR) else { return }; let _ = door.set_nonblocking(true); use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(DOOR, std::fs::Permissions::from_mode(0o600));
    let mut tty = quiet(); let mut me = Show::new(art, let_); me.all(true); let mut log = { use std::os::unix::fs::OpenOptionsExt; File::options().read(true).custom_flags(libc::O_NONBLOCK).open("/dev/kmsg").ok() };
    let (mut last, mut looked, mut b, begin) = (Instant::now(), Instant::now(), [0u8; 8192], Instant::now());
    loop {
        while let Ok(n) = door.recv(&mut b) { let t = String::from_utf8_lossy(&b[..n]).trim().to_string(); me.news = Instant::now(); if t == "end" { let _ = std::fs::remove_file(DOOR); return; } else if t == "calm" { me.calm = true; } else if let Some(w) = t.strip_prefix("text") { me.words = w.trim().into(); me.message(); } else if let Ok(p) = t.parse::<f32>() { me.goal = me.goal.max((p / 100.0).min(1.0)); } else if let Some(p) = t.strip_prefix("at ").and_then(|p| p.parse::<f32>().ok()) { me.goal = p / 100.0; me.now = me.now.min(me.goal); } }
        use std::io::Read; if let Some(t) = &mut tty { while let Ok(n) = t.read(&mut b) { if n == 0 { break; } if b[..n] == [0x1b] { me.esc = true; } } } if let Some(l) = &mut log { while let Ok(n) = l.read(&mut b) { if n == 0 { break; } if let Some(m) = message(&String::from_utf8_lossy(&b[..n])) { me.log.push(m); } } if me.log.len() > 4000 { me.log.drain(..2000); me.shown = 0; } }
        if looked.elapsed() > Duration::from_millis(120) { looked = Instant::now(); let gone = me.s.as_ref().is_none_or(|s| s.who != who()); if gone { me.s = Screen::open(); if me.s.is_some() { tty = quiet().or(tty); me.all(true); if !me.words.is_empty() { me.message(); } } } }
        // one step of the line towards its goal, and a little beyond it while there is no news, so that it never seems to have stopped
        let dt = last.elapsed().as_secs_f32().min(0.1); last = Instant::now(); let was = me.now; me.now = if me.now < me.goal { me.now + (me.goal - me.now) * (dt / 0.26).min(1.0) } else { me.now + ((me.goal + 1.0 / 14.0).min(0.97) - me.now).max(0.0) * dt / 6.0 }; if (me.now * me.art.bw as f32 * 8.0) as i32 != (was * me.art.bw as f32 * 8.0) as i32 { me.line(); }
        if !me.words.is_empty() && !me.said { me.message(); } if me.esc || !me.calm && me.news.elapsed().as_secs() >= 25 { me.talk(); } if begin.elapsed().as_secs() > 6 * 3600 { return; } std::thread::sleep(Duration::from_millis(16));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn the_picture_is_read() { let mut d = b"TNUSPL1\n".to_vec(); for n in [2u16, 1, 9, 40, 5] { d.extend(n.to_le_bytes()); } d.extend([1, 2, 3, 4, 5, 6, 0, 0]); d.extend([7; 8]); let a = Art::read(&d).unwrap(); assert_eq!((a.w, a.h, a.gap, a.bw, a.bh, a.track, a.fill), (2, 1, 9, 40, 5, [1, 2, 3], [4, 5, 6])); d.pop(); assert!(Art::read(&d).is_none()); assert!(Art::read(b"x").is_none()); }
    #[test] fn a_line_with_round_ends() { assert_eq!(round(20.0, 2.0, 40.0, 5.0), 1.0); assert!(round(0.0, 0.0, 40.0, 5.0) < 0.5); assert!(round(39.0, 4.0, 40.0, 5.0) < 0.5); }
    #[test] fn messages_of_the_kernel() { assert_eq!(message("6,12,3456,-;usb 1-1: new device\n SUBSYSTEM=usb").as_deref(), Some("usb 1-1: new device")); assert_eq!(message("7,12,3456,-;debug"), None); assert_eq!(message("nothing"), None); }
}

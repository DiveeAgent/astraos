//! Pictures of the disk, as large as they are seen. They are read on threads of their own, what is
//! on the screen now before everything else, and small ones are kept for the next time.
use crate::image::Image;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Instant;

/// A picture in memory. `whole`: it is as large as the file has it.
struct Pic { i: Arc<Image>, whole: bool, used: u32 }
/// Somebody wants `step` dots on the longer side (on the shorter one, if it is to `cover` a place);
/// nought: only to know how large it is. The latest is read first.
struct Ask { step: u32, cover: bool, at: u32, n: u32, busy: bool }
#[derive(Default)]
struct File { size: Option<(f32, f32)>, pics: Vec<Pic>, asks: Vec<Ask>, /// it could not be read: when that was
    bad: Option<u32> }
#[derive(Default)]
struct Shelf { files: HashMap<String, File>, sum: usize, n: u32 }

impl File { /// (somebody may still be writing it: after a while it is tried again)
    fn fails(&mut self, t: u32) -> bool { if self.bad.is_some_and(|b| t.wrapping_sub(b) > 10_000) { self.bad = None; } self.bad.is_some() } }

static S: OnceLock<(Mutex<Shelf>, Condvar)> = OnceLock::new();
static ARRIVED: AtomicU32 = AtomicU32::new(0);
static BELL: OnceLock<fn()> = OnceLock::new();
thread_local! { static MISSED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

/// Asks that are so much older (in thousandths of a second) than the latest are given up: nobody looks there any more.
const STALE: u32 = 2500;
/// Small copies no larger than this are kept on the disk.
const KEPT: u32 = 640;

/// How many have come so far.
pub fn arrived() -> u32 { ARRIVED.load(Relaxed) }
/// Who is told when one has come: whoever draws may be asleep.
pub fn bell(f: fn()) { let _ = BELL.set(f); }
fn news() { ARRIVED.fetch_add(1, Relaxed); if let Some(f) = BELL.get() { f(); } }
/// Did somebody on this thread ask for the size of a picture that is not known yet? (Asked once.)
pub fn missed() -> bool { MISSED.with(|m| m.replace(false)) }

fn now() -> u32 { static T: OnceLock<Instant> = OnceLock::new(); T.get_or_init(Instant::now).elapsed().as_millis() as u32 }
/// Sizes go in steps of a quarter at most, so that something that grows on the screen is not read again for each picture.
fn step(most: f32) -> u32 { let m = (most.ceil().clamp(16.0, 4096.0) as u32).max(16); let p = 1 << (31 - m.leading_zeros()); (4..=8).map(|k| p / 4 * k).find(|s| *s >= m).unwrap_or(m) }
/// Has this picture enough dots?
fn does(p: &Pic, step: u32, cover: bool) -> bool { p.whole || side(p.i.w, p.i.h, cover) >= step as i32 }
fn side(w: i32, h: i32, cover: bool) -> i32 { if cover { w.min(h) } else { w.max(h) } }
/// How much memory pictures may take that nobody shows just now.
fn room() -> usize { static R: OnceLock<usize> = OnceLock::new(); *R.get_or_init(|| { let kb = std::fs::read_to_string("/proc/meminfo").ok().and_then(|t| t.split_whitespace().nth(1)?.parse::<usize>().ok()).unwrap_or(8 << 20); (kb * 1024 / 48).clamp(64 << 20, 224 << 20) }) }

/// The picture at `name`, for a place of `most` dots: the best there is by now, and whether a better one is on its way.
pub fn look(name: &str, most: f32, cover: bool) -> (Option<Arc<Image>>, bool) {
    let (t, step) = (now(), step(most)); let (m, more) = S.get_or_init(Default::default); let mut g = m.lock().unwrap(); g.n = g.n.wrapping_add(1); let n = g.n; let f = g.files.entry(name.into()).or_default();
    // (the smallest that will do; one many times too large makes the card work for nothing)
    if let Some(p) = f.pics.iter_mut().filter(|p| does(p, step, cover)).min_by_key(|p| p.i.w * p.i.h) { p.used = t; if side(p.i.w, p.i.h, cover) <= step as i32 * 4 { return (Some(p.i.clone()), false); } }
    if f.fails(t) { return (None, false); }
    match f.asks.iter_mut().find(|a| a.step == step && a.cover == cover) { Some(a) => (a.at, a.n) = (t, n), None => f.asks.push(Ask { step, cover, at: t, n, busy: false }) }
    let best = f.pics.iter_mut().max_by_key(|p| p.i.w * p.i.h).map(|p| { p.used = t; p.i.clone() }); drop(g);
    if std::env::var_os("ASTRA_SYNC").is_some() { read(name, step, cover); let mut g = m.lock().unwrap(); let f = g.files.get_mut(name).unwrap(); return (f.pics.iter().filter(|p| does(p, step, cover)).min_by_key(|p| p.i.w * p.i.h).map(|p| p.i.clone()), false); }
    hands(); more.notify_one(); (best, true)
}
/// How large the picture is, as the file says it. None: not known yet (then `missed` says so), or it is none.
pub fn size(name: &str) -> Option<(f32, f32)> {
    let (t, (m, more)) = (now(), S.get_or_init(Default::default)); let mut g = m.lock().unwrap(); g.n = g.n.wrapping_add(1); let n = g.n; let f = g.files.entry(name.into()).or_default(); if f.size.is_some() || f.fails(t) { return f.size; }
    if std::env::var_os("ASTRA_SYNC").is_some() { drop(g); read(name, 0, false); return m.lock().unwrap().files.get(name).and_then(|f| f.size); }
    MISSED.with(|m| m.set(true)); match f.asks.iter_mut().find(|a| a.step == 0) { Some(a) => (a.at, a.n) = (t, n), None => f.asks.push(Ask { step: 0, cover: false, at: t, n, busy: false }) } drop(g); hands(); more.notify_one(); None
}

/// The threads that read: they give way to those that draw.
fn hands() {
    static H: std::sync::Once = std::sync::Once::new(); H.call_once(|| { let n = std::thread::available_parallelism().map_or(2, |n| n.get()).saturating_sub(1).clamp(1, 3); for k in 0..n { let _ = std::thread::Builder::new().name(format!("pictures{k}")).spawn(|| { gentle(); loop { let (name, step, cover) = next(); read(&name, step, cover); } }); } });
}
#[cfg(target_os = "linux")] pub fn gentle() { unsafe extern "C" { fn setpriority(which: i32, who: u32, to: i32) -> i32; } unsafe { setpriority(0, 0, 10); } }
#[cfg(not(target_os = "linux"))] pub fn gentle() {}
/// What is to be read next. Sizes first: they take no time, and the window is laid out by them.
fn next() -> (String, u32, bool) {
    let (m, more) = S.get().unwrap(); let mut g = m.lock().unwrap();
    loop {
        let last = g.files.values().flat_map(|f| &f.asks).map(|a| a.at).max().unwrap_or(0); let mut gone = false; for f in g.files.values_mut() { let n = f.asks.len(); f.asks.retain(|a| a.busy || a.step == 0 || last - a.at < STALE); gone |= n != f.asks.len(); }
        // (a window that was hidden and still waits asks again when it hears that there is news)
        if g.files.len() > 8000 { g.files.retain(|_, f| !f.pics.is_empty() || !f.asks.is_empty()); } if gone { ARRIVED.fetch_add(1, Relaxed); }
        // of those that were asked for with one picture of the screen, the first comes first
        let best = g.files.iter_mut().flat_map(|(k, f)| f.asks.iter_mut().filter(|a| !a.busy).map(move |a| (k, a))).max_by_key(|(_, a)| (a.step == 0, a.at / 24, std::cmp::Reverse(a.n)));
        if let Some((k, a)) = best { a.busy = true; return (k.clone(), a.step, a.cover); } g = more.wait(g).unwrap();
    }
}
/// A thread that stumbles over a broken file is not to take the ask with it.
fn read(name: &str, step: u32, cover: bool) {
    let r = std::panic::catch_unwind(|| load(name, step, cover)).unwrap_or_default(); let t = now(); let mut g = S.get().unwrap().0.lock().unwrap(); let mut more = 0; let Some(f) = g.files.get_mut(name) else { return }; f.asks.retain(|a| (a.step, a.cover) != (step, cover)); if r.0.is_some() { f.size = r.0; }
    match r.1 { Some((i, whole)) => { more = weight(&i); f.pics.push(Pic { i, whole, used: t }); } None if step > 0 || r.0.is_none() => f.bad = Some(t), None => {} } g.sum += more; tidy(&mut g, t); drop(g); news();
}
fn weight(i: &Image) -> usize { (i.w * i.h) as usize * 4 }
/// Those that nobody has looked at for longest make room; one that is part of what is on the screen would not give any.
fn tidy(g: &mut Shelf, t: u32) {
    let most = room(); if g.sum <= most { return; } let mut v: Vec<(u32, u64, usize)> = g.files.values().flat_map(|f| &f.pics).filter(|p| Arc::strong_count(&p.i) == 1 && t.wrapping_sub(p.used) > 300).map(|p| (p.used, p.i.id, weight(&p.i))).collect(); v.sort_unstable();
    let mut out = std::collections::HashSet::new(); for (_, id, n) in v { if g.sum <= most / 4 * 3 { break; } g.sum -= n; out.insert(id); } for f in g.files.values_mut() { f.pics.retain(|p| !out.contains(&p.i.id)); }
}

type Read = (Option<(f32, f32)>, Option<(Arc<Image>, bool)>);
/// What stands after a "?" only tells one state of the same file from another.
fn load(name: &str, step: u32, cover: bool) -> Read {
    let p = Path::new(if Path::new(name).exists() { name } else { name.rsplit_once('?').map_or(name, |x| x.0) });
    let Ok(meta) = std::fs::metadata(p) else { return match crate::art::load(p, step.max(16) as i32) { Some(i) => (Some((3840.0, 2400.0)), Some((i, false))), None => (None, None) } };
    let about = crate::edit::size(p); if step == 0 && about.is_some() { return (about, None); }
    // (one that is hardly larger than what is wanted is read as fast as its copy)
    let large = about.is_some_and(|(w, h)| w * h > 700_000.0 && w.min(h) > step as f32 * 1.6); let small = (large && step <= KEPT).then(|| place(p, &meta, step, cover)).flatten();
    if let Some(i) = small.as_deref().and_then(Image::load) { return (about, Some((i, false))); }
    // (very large ones one after the other: each takes hundreds of megabytes while it is opened)
    static HUGE: Mutex<()> = Mutex::new(()); let _one = about.is_some_and(|(w, h)| w * h > 2e7).then(|| HUGE.lock().unwrap_or_else(|e| e.into_inner()));
    let Ok(b) = std::fs::read(p) else { return (about, None) }; let i = if step == 0 { Image::decode(&b).map(|i| (i, true)) } else { Image::decode_for(&b, step as i32, cover) }; let Some((i, whole)) = i else { return (None, None) };
    if let (Some(to), false) = (small, whole) { keep(&to, &i); } (about.or(Some(i.size())), Some((i, whole)))
}

fn attic() -> Option<PathBuf> { let c = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| Some(Path::new(&std::env::var_os("HOME")?).join(".cache")))?; Some(c.join("astra/small")) }
/// Where the small copy of this file lies: another one when the file has changed.
fn place(p: &Path, m: &std::fs::Metadata, step: u32, cover: bool) -> Option<PathBuf> {
    let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos(); let s = format!("{}\0{t}\0{}\0{step}\0{cover}", p.display(), m.len()); let h = |seed: u64| s.bytes().fold(seed, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3).rotate_left(23)); Some(attic()?.join(format!("{:016x}{:016x}", h(0xcbf2_9ce4_8422_2325), h(0x9e37_79b9_7f4a_7c15))))
}
fn keep(to: &Path, i: &Image) {
    let Some(d) = to.parent() else { return }; if !d.is_dir() { if std::fs::create_dir_all(d).is_err() { return; } #[cfg(unix)] let _ = std::fs::set_permissions(d, std::os::unix::fs::PermissionsExt::from_mode(0o700)); }
    static N: AtomicU32 = AtomicU32::new(0); let n = N.fetch_add(1, Relaxed); let part = to.with_extension(format!("{}-{n}", std::process::id())); if std::fs::write(&part, i.packed()).is_err() || std::fs::rename(&part, to).is_err() { let _ = std::fs::remove_file(&part); } if n % 256 == 40 { sweep(d); }
}
/// The oldest go when they are too many together.
fn sweep(d: &Path) {
    const MOST: u64 = 256 << 20; let Ok(l) = std::fs::read_dir(d) else { return }; let mut v: Vec<(std::time::SystemTime, u64, PathBuf)> = l.flatten().filter_map(|e| { let m = e.metadata().ok()?; Some((m.modified().ok()?, m.len(), e.path())) }).collect(); let mut sum: u64 = v.iter().map(|x| x.1).sum(); if sum <= MOST { return; } v.sort(); for (_, n, p) in v { if sum <= MOST / 4 * 3 { break; } if std::fs::remove_file(p).is_ok() { sum -= n; } }
}

#[cfg(test)]
mod tests { use super::*;
    #[test] fn steps() { for m in [1.0, 16.0, 17.0, 100.0, 255.0, 256.0, 257.0, 300.5, 4096.0, 9000.0] { let s = step(m) as f32; assert!(s >= m.min(4096.0) && s <= (m * 1.26).max(16.0), "{m} {s}"); } }
    /// What the Photos app does with a folder of a thousand: only what is seen is read, and what is seen comes.
    #[test] fn what_is_seen_comes_first_and_stays() {
        let d = std::env::temp_dir().join(format!("shelf-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let b = Image::from(600, 400, (0..240_000u32).map(|i| 0xff00_0000 | i * 7).collect()).png(); let names: Vec<String> = (0..60).map(|k| { let p = d.join(format!("{k}.png")); std::fs::write(&p, &b).unwrap(); p.display().to_string() }).collect();
        for n in &names { assert!(look(n, 100.0, true).0.is_none()); } std::thread::sleep(std::time::Duration::from_millis(30)); let t = Instant::now(); let seen = &names[50..58];
        while !seen.iter().all(|n| look(n, 100.0, true).0.is_some()) { assert!(t.elapsed().as_secs() < 20); std::thread::sleep(std::time::Duration::from_millis(3)); }
        let (i, waits) = look(&seen[0], 100.0, true); let i = i.unwrap(); assert!(!waits && i.h >= 100 && i.w == (i.h as f32 * 1.5).round() as i32, "{} {}", i.w, i.h); assert_eq!(size(&seen[0]), Some((600.0, 400.0)));
        // a larger one is wanted: until it is there, the small one stands in for it
        let (s, waits) = look(&seen[0], 380.0, true); assert!(waits && Arc::ptr_eq(&s.unwrap(), &i)); while look(&seen[0], 380.0, true).1 { std::thread::sleep(std::time::Duration::from_millis(3)); } assert_eq!(look(&seen[0], 380.0, true).0.unwrap().h, 384.min(400)); assert_eq!(look(&seen[0], 4000.0, false).0.map(|i| i.h), Some(384));
        let none = d.join("none.jpg").display().to_string(); while look(&none, 100.0, true).1 { std::thread::sleep(std::time::Duration::from_millis(3)); } assert!(look(&none, 100.0, true).0.is_none()); std::fs::remove_dir_all(&d).unwrap();
    }
}

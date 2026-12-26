//! Where the files of the system are: letters, symbols, icons, pictures.
use crate::image::Image;
use crate::geom::Rect;
pub use crate::plate::Dress;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

pub fn dir() -> &'static Path {
    static D: OnceLock<PathBuf> = OnceLock::new();
    D.get_or_init(|| {
        if let Some(d) = std::env::var_os("ASTRA_ASSETS") { return d.into(); }
        // (/host: among the mounts of glibc-run, where Steam lives)
        for d in ["/System/Library/Astra", "/host/System/Library/Astra", concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets")] { if Path::new(d).is_dir() { return d.into(); } }
        "assets".into()
    })
}
pub fn read(p: &str) -> Option<&'static [u8]> { std::fs::read(dir().join(p)).ok().map(|v| &*v.leak()) }

static P: OnceLock<Mutex<HashMap<String, Option<Arc<Image>>>>> = OnceLock::new();
/// From now on this picture stands for the name.
pub fn put(name: &str, i: Arc<Image>) { P.get_or_init(Default::default).lock().unwrap().insert(name.into(), Some(i)); }
/// These are not needed any more.
pub fn leave(from: &str) { P.get_or_init(Default::default).lock().unwrap().retain(|k, _| !k.starts_with(from)); }
/// An icon that gets the outline of ours: its own name, and whether in any case.
fn based(name: &str) -> Option<(&str, bool)> { name.strip_prefix("plate:").map(|n| (n, true)).or_else(|| name.strip_prefix("shape:").map(|n| (n, false))) }
/// A picture of the system or of an app, kept once loaded. A name without a
/// path is one of our icons.
pub fn picture(name: &str) -> Option<Arc<Image>> {
    // "dress:dark:music": this icon in these clothes, whatever the others wear
    if let Some((k, n)) = name.strip_prefix("dress:").and_then(|r| r.split_once(':')) { let d = clothes(k); return Some(cut(name, plain(n)?, d)); }
    let i = plain(name)?; Some(if name.contains('/') && based(name).is_none() || name.starts_with("logo") { i } else { dressed(name, i) }) }
/// What the icons of the apps wear, everywhere.
pub fn wear(kind: &str, accent: u32, day: bool) -> bool { ACCENT.store(accent, Relaxed); DAY.store(day, Relaxed); let d = clothes(kind); let mut g = DRESS.lock().unwrap(); let new = *g != d; *g = d; new }
static DRESS: Mutex<Dress> = Mutex::new(Dress::Own);
static ACCENT: AtomicU32 = AtomicU32::new(0xff0084);
static DAY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn clothes(kind: &str) -> Dress { match kind { "dark" => Dress::Dark, "clear" => Dress::Clear(DAY.load(Relaxed)), "tint" => Dress::Tint(ACCENT.load(Relaxed)), _ => Dress::Own } }
fn dressed(name: &str, i: Arc<Image>) -> Arc<Image> { let d = *DRESS.lock().unwrap(); cut(name, i, d) }
fn cut(name: &str, i: Arc<Image>, d: Dress) -> Arc<Image> {
    if d == Dress::Own { return i; } type Kept = HashMap<String, (u64, Dress, Arc<Image>)>; static M: OnceLock<Mutex<Kept>> = OnceLock::new(); let m = M.get_or_init(Default::default);
    if let Some(o) = m.lock().unwrap().get(name) { if o.0 == i.id && o.1 == d { return o.2.clone(); } } let n = crate::plate::dress(&i, d); let mut g = m.lock().unwrap(); if g.len() > 400 { g.clear(); } g.insert(name.into(), (i.id, d, n.clone())); n
}
/// As large as icons are seen: the files have 512 dots a side, four times as many as a screen shows of them.
const SMALL: i32 = 256;
/// One of our icons for a place that has `most` dots.
fn icon(name: &str, most: f32) -> Option<Arc<Image>> {
    if name.contains('/') || name.contains(':') || name.starts_with("logo") || most > SMALL as f32 * 1.1 { return picture(name); }
    let m = P.get_or_init(Default::default); let have = m.lock().unwrap().get(name).cloned(); if matches!(have, Some(None)) { return None; } type Kept = HashMap<String, (u64, Arc<Image>)>; static S: OnceLock<Mutex<Kept>> = OnceLock::new(); let s = S.get_or_init(Default::default);
    // (one that was put there, as the calendar is every day, counts before the file)
    let from = have.flatten(); if let Some(i) = &from { if i.w <= SMALL { return Some(dressed(name, i.clone())); } }
    let old = s.lock().unwrap().get(name).cloned(); let i = match (old, from) { (Some(o), None) => o.1, (Some(o), Some(f)) if o.0 == f.id || o.0 == 0 => o.1, (_, f) => { let id = f.as_ref().map_or(0, |f| f.id); let Some(f) = f.or_else(|| Image::load(&dir().join("icons/png").join(format!("{name}.png")))) else { m.lock().unwrap().insert(name.into(), None); return None }; let n = if f.w.max(f.h) > SMALL { let k = SMALL as f32 / f.w.max(f.h) as f32; f.cover((f.w as f32 * k) as i32, (f.h as f32 * k) as i32) } else { f }; s.lock().unwrap().insert(name.into(), (id, n.clone())); n } };
    Some(dressed(name, i))
}
fn plain(name: &str) -> Option<Arc<Image>> {
    let m = P.get_or_init(Default::default);
    if let Some(i) = m.lock().unwrap().get(name) { return i.clone(); }
    if let Some((n, always)) = based(name) { let i = plain(n).map(|i| crate::plate::plate(&i, always, 512)); m.lock().unwrap().insert(name.into(), i.clone()); return i; }
    let p = if name.starts_with('/') { PathBuf::from(name) } else if name.contains('/') { dir().join(name) } else { dir().join("icons/png").join(format!("{name}.png")) };
    let i = Image::load(&p).or_else(|| if name.starts_with("wallpapers/") { crate::art::load(&p, 2560) } else { None }); let mut g = m.lock().unwrap();
    if g.len() > 400 { g.retain(|k, _| !k.starts_with('/')); }
    g.insert(name.into(), i.clone()); i
}

/// What another program draws, shown inside a window of ours: a film, the
/// camera. The name in a view is "live:NAME".
pub struct Live { pub w: f32, pub h: f32, pub layers: Vec<(Arc<Image>, Rect, Rect)> }
static LIVE: Mutex<Vec<(String, Arc<Live>, u64)>> = Mutex::new(vec![]);
static FILMS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub fn set_live(name: &str, l: Option<Live>) { let mut g = LIVE.lock().unwrap(); g.retain(|x| x.0 != name); if let Some(l) = l { g.push((name.into(), l.into(), FILMS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1)); } }
/// The pictures of films that have changed since `seen`: they are drawn over in place, so their names alone do not tell.
pub fn films(seen: &mut u64) -> Vec<(u64, crate::geom::Region)> { let g = LIVE.lock().unwrap(); let was = *seen; let mut o = vec![]; for x in g.iter().filter(|x| x.2 > was) { *seen = (*seen).max(x.2); for l in &x.1.layers { let mut r = crate::geom::Region::default(); r.add(l.0.rect()); o.push((l.0.tag(), r)); } } o }
pub fn live(name: &str) -> Option<Arc<Live>> { LIVE.lock().unwrap().iter().find(|x| x.0 == name).map(|x| x.1.clone()) }

/// A picture that may take a while: it is read on another thread, and made
/// about as small as it is needed. `Err(true)`: not here yet. What stands
/// after a "?" only tells one state of the same file from another.
pub fn fetch(name: &str, most: f32) -> Result<Arc<Image>, bool> {
    if name.is_empty() { return Err(false); }
    if let Some((n, always)) = based(name) {
        // (made once for each picture, and again when the file is another one)
        static B: OnceLock<Mutex<HashMap<String, (u64, Arc<Image>)>>> = OnceLock::new(); let small = most <= SMALL as f32 * 1.1; let size = if small { SMALL } else { 512 }; let i = fetch(n, size as f32)?; let m = B.get_or_init(Default::default); let key = if small { name.to_string() } else { format!("{name}@") }; if let Some(o) = m.lock().unwrap().get(&key) { if o.0 == i.id { let p = o.1.clone(); return Ok(dressed(name, p)); } }
        let p = crate::plate::plate(&i, always, size); let mut g = m.lock().unwrap(); if g.len() > 300 { g.clear(); } g.insert(key, (i.id, p.clone())); drop(g); return Ok(dressed(name, p));
    }
    // (wallpapers are large: they are read like files)
    if name.starts_with("wallpapers/") { return fetch(&dir().join(name).to_string_lossy(), most); }
    if !name.starts_with('/') { return icon(name, most).ok_or(false); }
    type Key = (String, u32); struct One { i: Option<Arc<Image>>, here: bool, used: u32, size: usize }
    static P: OnceLock<Mutex<(HashMap<Key, One>, usize)>> = OnceLock::new();
    static Q: OnceLock<std::sync::mpsc::Sender<Key>> = OnceLock::new();
    static NOW: AtomicU32 = AtomicU32::new(0);
    const ROOM: usize = 72 << 20;
    let key = (name.to_string(), (most.max(16.0) as u32).next_power_of_two().min(4096)); let m = P.get_or_init(|| Mutex::new((HashMap::new(), 0))); let now = NOW.fetch_add(1, Relaxed);
    {
        let mut g = m.lock().unwrap(); if let Some(v) = g.0.get_mut(&key) { v.used = now; return v.i.clone().ok_or(!v.here); }
        // the ones that nobody has looked at for longest make room
        if g.1 > ROOM { let mut a: Vec<(u32, usize, Key)> = g.0.iter().filter(|v| v.1.here && now.wrapping_sub(v.1.used) > 500).map(|(k, v)| (v.used, v.size, k.clone())).collect(); a.sort_unstable(); for (_, n, k) in a { if g.1 < ROOM * 3 / 4 { break; } g.0.remove(&k); g.1 -= n; } }
        g.0.insert(key.clone(), One { i: None, here: false, used: now, size: 0 });
    }
    fn read(k: &Key) { let p = if Path::new(&k.0).exists() { &k.0 } else { k.0.rsplit_once('?').map_or(k.0.as_str(), |x| x.0) }; let i = Image::load(Path::new(p)).or_else(|| crate::art::load(Path::new(p), k.1 as i32)).map(|i| { let q = k.1 as f32 * 1.3 / i.w.max(i.h) as f32; if q < 1.0 { i.cover(((i.w as f32 * q) as i32).max(1), ((i.h as f32 * q) as i32).max(1)) } else { i } }); let n = i.as_ref().map_or(0, |i| (i.w * i.h) as usize * 4); let mut g = P.get().unwrap().lock().unwrap(); g.1 += n; g.0.insert(k.clone(), One { i, here: true, used: NOW.load(Relaxed), size: n }); drop(g); ARRIVED.fetch_add(1, Relaxed); }
    if std::env::var_os("ASTRA_SYNC").is_some() { read(&key); return m.lock().unwrap().0.get(&key).and_then(|v| v.i.clone()).ok_or(false); }
    let q = Q.get_or_init(|| { let (a, b) = std::sync::mpsc::channel::<Key>(); let b = Arc::new(Mutex::new(b)); for _ in 0..3 { let b = b.clone(); std::thread::spawn(move || loop { let k = b.lock().unwrap().recv(); match k { Ok(k) => read(&k), Err(_) => break } }); } a });
    let _ = q.send(key); Err(true)
}
/// How many have come so far.
pub fn arrived() -> u32 { ARRIVED.load(Relaxed) }
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
static ARRIVED: AtomicU32 = AtomicU32::new(0);

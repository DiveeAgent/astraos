//! The graphics card draws the desktop where Mesa has a driver for it. EGL is
//! looked for when the program starts and not linked: without it, or when the
//! card does not work, the processor draws as before.
//!
//! The screens keep the plain memory they always had; the card is shown that
//! memory and paints into it. A mark on the disk tells the next start if the
//! card stopped everything the last time.
use gfx::Image;
use std::ffi::{c_char, c_void, CStr, CString};
use std::os::fd::RawFd;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};

type P = *mut c_void; type Attr = i32;
struct Egl { dpy: P, find: unsafe extern "C" fn(*const c_char) -> P, make: unsafe extern "C" fn(P, P, u32, P, *const Attr) -> P, drop: unsafe extern "C" fn(P, P) -> u32, mods: Option<unsafe extern "C" fn(P, i32, i32, *mut u64, *mut u32, *mut i32) -> u32>, reset: Option<unsafe extern "C" fn() -> u32>, dma: bool }
unsafe impl Sync for Egl {} unsafe impl Send for Egl {}
static E: OnceLock<Egl> = OnceLock::new(); static ON: AtomicBool = AtomicBool::new(false); static GOOD: AtomicU32 = AtomicU32::new(0);
/// This card has never shown a picture of ours: programs are not to use it either.
pub static LAME: AtomicBool = AtomicBool::new(false);
/// Does the card draw, and can it read and write the memory of others?
pub fn on() -> bool { ON.load(Relaxed) }
pub fn shares() -> bool { on() && E.get().is_some_and(|e| e.dma) }

fn mark() -> PathBuf { crate::conf::home().join(".local/state/astra/graphics") }
fn boot() -> String { std::fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap_or_default().trim().into() }
/// How often it failed with this version, and in which boot the last time.
fn failed() -> (u32, String) { let t = std::fs::read_to_string(mark()).unwrap_or_default(); let v: Vec<&str> = t.split_whitespace().collect(); match v[..] { ["trying", ver, n, b] if ver == env!("CARGO_PKG_VERSION") => (n.parse().unwrap_or(0) + 1, b.into()), ["failed", ver, n, b] if ver == env!("CARGO_PKG_VERSION") => (n.parse().unwrap_or(1), b.into()), _ => (0, String::new()) } }
fn note(what: &str, n: u32) { let p = mark(); let _ = std::fs::create_dir_all(p.parent().unwrap()); let _ = std::fs::write(p, format!("{what} {} {n} {}\n", env!("CARGO_PKG_VERSION"), boot())); }

static LATE: AtomicUsize = AtomicUsize::new(0);
extern "C" fn late(_: i32) { /* the card does not answer: say so on the disk and end; the desktop is started again without it */ let p = LATE.load(Relaxed) as *const (CString, Vec<u8>); if !p.is_null() { unsafe { let f = libc::open((*p).0.as_ptr(), libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC, 0o644); if f >= 0 { libc::write(f, (*p).1.as_ptr() as _, (*p).1.len()); } } } unsafe { libc::_exit(70) } }
/// Between these two the card has some seconds to answer.
pub fn hold() { if on() { unsafe { libc::alarm(15); } } }
pub fn free() { if on() { unsafe { libc::alarm(0); } let n = GOOD.fetch_add(1, Relaxed); if n == 30 { let _ = std::fs::remove_file(mark()); } if n % 120 == 0 { if let Some(r) = E.get().and_then(|e| e.reset) { let s = unsafe { r() }; if s != 0 { crate::log(&format!("graphics: the card started anew ({s:#x})")); note("failed", failed().0 + 1); stop(); } } if let Some(e) = gfx::gl::fault() { if n < 1000 { crate::log(&format!("graphics: error {e:#x}")); } } } } }
/// It worked: nothing to remember.
pub fn good() { let _ = std::fs::remove_file(mark()); }
/// Go on without the card.
pub fn stop() { ON.store(false, Relaxed); gfx::gl::stop(); }

fn sym(l: P, n: &CStr) -> P { unsafe { libc::dlsym(l, n.as_ptr()) } }
/// Take the card this screen belongs to. False: the processor draws.
pub fn start(card: RawFd) -> bool {
    let line = std::fs::read_to_string("/proc/cmdline").unwrap_or_default(); let said = |k: &str| line.split_whitespace().find_map(|w| w.strip_prefix(k)).map(str::to_string); let want = std::env::var("ASTRA_GL").ok().or(said("astra.gl=")).unwrap_or_default(); let force = want == "force"; if want == "0" || !force && said("gfx.render=").as_deref() == Some("software") { return false; }
    // (without a driver there is only a slow imitation of a card)
    let rdev = |p: &str| { use std::os::unix::fs::MetadataExt; std::fs::metadata(p).map(|m| m.rdev()).ok() }; let render = (128..136).any(|n| rdev(&format!("/dev/dri/renderD{n}")).is_some()); if !render && !force { return false; }
    let (n, b) = failed(); if !force && n > 0 && (b == boot() || n >= 3) { crate::log(&format!("graphics: the card failed {n} times, the processor draws")); note("failed", n); return false; }
    note("trying", n); let t = crate::linux::now(); match unsafe { open(card, force) } {
        Ok(s) => { let _ = NAME.set(s.clone()); crate::log(&format!("graphics: {s} ({:.0} ms)", (crate::linux::now() - t) * 1000.0)); let b: &'static (CString, Vec<u8>) = Box::leak(Box::new((CString::new(mark().to_string_lossy().into_owned()).unwrap_or_default(), format!("failed {} {} {}\n", env!("CARGO_PKG_VERSION"), n + 1, boot()).into_bytes()))); LATE.store(b as *const _ as usize, Relaxed); unsafe { libc::signal(libc::SIGALRM, late as *const () as usize); } ON.store(true, Relaxed); true }
        Err(e) => { crate::log(&format!("graphics: {e}; the processor draws")); let _ = std::fs::remove_file(mark()); false }
    }
}
unsafe fn open(card: RawFd, force: bool) -> Result<String, String> { unsafe {
    let l = libc::dlopen(c"libEGL.so.1".as_ptr(), libc::RTLD_NOW | libc::RTLD_GLOBAL); if l.is_null() { return Err("no EGL".into()); }
    let need = |n: &CStr| { let p = sym(l, n); if p.is_null() { Err(format!("no {n:?}")) } else { Ok(p) } };
    let find: unsafe extern "C" fn(*const c_char) -> P = std::mem::transmute(need(c"eglGetProcAddress")?); let query: unsafe extern "C" fn(P, i32) -> *const c_char = std::mem::transmute(need(c"eglQueryString")?); let init: unsafe extern "C" fn(P, *mut i32, *mut i32) -> u32 = std::mem::transmute(need(c"eglInitialize")?); let api: unsafe extern "C" fn(u32) -> u32 = std::mem::transmute(need(c"eglBindAPI")?); let ctx: unsafe extern "C" fn(P, P, P, *const Attr) -> P = std::mem::transmute(need(c"eglCreateContext")?); let cur: unsafe extern "C" fn(P, P, P, P) -> u32 = std::mem::transmute(need(c"eglMakeCurrent")?); let err: unsafe extern "C" fn() -> i32 = std::mem::transmute(need(c"eglGetError")?);
    let ext = |n: &CStr| find(n.as_ptr()); let text = |p: *const c_char| if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into_owned() };
    let get = ext(c"eglGetPlatformDisplayEXT"); if get.is_null() { return Err("an old EGL".into()); } let get: unsafe extern "C" fn(u32, P, *const Attr) -> P = std::mem::transmute(get);
    // the device whose file is the one our screen hangs on
    let mut dpy: P = std::ptr::null_mut(); let (qd, qs) = (ext(c"eglQueryDevicesEXT"), ext(c"eglQueryDeviceStringEXT"));
    if !qd.is_null() && !qs.is_null() && !force {
        let qd: unsafe extern "C" fn(i32, *mut P, *mut i32) -> u32 = std::mem::transmute(qd); let qs: unsafe extern "C" fn(P, i32) -> *const c_char = std::mem::transmute(qs); let mut v = [std::ptr::null_mut(); 16]; let mut n = 0; qd(16, v.as_mut_ptr(), &mut n); let mut me: libc::stat = std::mem::zeroed(); libc::fstat(card, &mut me);
        for d in &v[..n.clamp(0, 16) as usize] { let f = qs(*d, 0x3233); if f.is_null() { continue; } let mut s: libc::stat = std::mem::zeroed(); if libc::stat(f, &mut s) == 0 && s.st_rdev == me.st_rdev { dpy = get(0x313F, *d, std::ptr::null()); break; } } if dpy.is_null() { return Err("this card has no driver in Mesa".into()); }
    }
    if dpy.is_null() { dpy = get(0x31DD, std::ptr::null_mut(), std::ptr::null()); } if dpy.is_null() { return Err("no display".into()); }
    let (mut a, mut b) = (0, 0); if init(dpy, &mut a, &mut b) == 0 { return Err(format!("EGL does not start ({:#x})", err())); } let exts = text(query(dpy, 0x3055)); let has = |n: &str| exts.split(' ').any(|e| e == n);
    if !has("EGL_KHR_surfaceless_context") || !has("EGL_KHR_no_config_context") && !has("EGL_MESA_configless_context") { return Err("EGL cannot draw without a window".into()); } api(0x30A0);
    let robust = has("EGL_EXT_create_context_robustness"); let mut c: P = std::ptr::null_mut(); for (high, rob) in [(true, true), (false, true), (false, false)] { let mut at = vec![0x3098, 3, 0x30FB, 0]; if high && has("EGL_IMG_context_priority") { at.extend([0x3100, 0x3101]); } if rob && robust { at.extend([0x30BF, 1, 0x3138, 0x31BF]); } at.push(0x3038); c = ctx(dpy, std::ptr::null_mut(), std::ptr::null_mut(), at.as_ptr()); if !c.is_null() { break; } }
    if c.is_null() { return Err(format!("no context ({:#x})", err())); } if cur(dpy, std::ptr::null_mut(), std::ptr::null_mut(), c) == 0 { return Err(format!("the context cannot be used ({:#x})", err())); }
    let gles = libc::dlopen(c"libGLESv2.so.2".as_ptr(), libc::RTLD_NOW | libc::RTLD_GLOBAL); let name = gfx::gl::start(&|n| { let p = if gles.is_null() { std::ptr::null_mut() } else { sym(gles, n) }; if p.is_null() { find(n.as_ptr()) } else { p } }, true)?;
    if !force && ["llvmpipe", "softpipe", "swrast", "Software"].iter().any(|s| name.contains(s)) { gfx::gl::stop(); return Err(format!("{name}: only an imitation")); }
    let (make, drop) = (ext(c"eglCreateImageKHR"), ext(c"eglDestroyImageKHR")); let mods = ext(c"eglQueryDmaBufModifiersEXT"); let reset = if robust { ext(c"glGetGraphicsResetStatusEXT") } else { std::ptr::null_mut() };
    let e = Egl { dpy, find, dma: !make.is_null() && !drop.is_null() && has("EGL_EXT_image_dma_buf_import"), make: std::mem::transmute::<P, _>(if make.is_null() { l } else { make }), drop: std::mem::transmute::<P, _>(if drop.is_null() { l } else { drop }), mods: (!mods.is_null() && has("EGL_EXT_image_dma_buf_import_modifiers")).then(|| std::mem::transmute::<P, _>(mods)), reset: (!reset.is_null()).then(|| std::mem::transmute::<P, _>(reset)) };
    let _ = e.find; let _ = E.set(e); Ok(name)
} }

pub const XR24: u32 = 0x34325258; pub const AR24: u32 = 0x34325241; pub const XB24: u32 = 0x34324258; pub const AB24: u32 = 0x34324241; pub const XR30: u32 = 0x30335258; pub const AR30: u32 = 0x30335241; pub const XB30: u32 = 0x30334258; pub const AB30: u32 = 0x30334241; pub const NONE: u64 = 0x00ff_ffff_ffff_ffff;
/// One piece of memory: whose it is, where in it, how long a row is, in which order.
pub type Plane = (RawFd, u32, u32, u64);
/// Memory of the graphics card as a picture.
pub fn picture(planes: &[Plane], w: i32, h: i32, four: u32) -> Option<Arc<Image>> {
    let e = E.get().filter(|e| e.dma && on())?; let mut a = vec![0x3057, w, 0x3056, h, 0x3271, four as i32]; if planes.is_empty() || planes.len() > 4 { return None; }
    for (i, p) in planes.iter().enumerate() { let k = [0x3272, 0x3275, 0x3278, 0x3440][i]; a.extend([k, p.0, k + 1, p.1 as i32, k + 2, p.2 as i32]); if p.3 != NONE && e.mods.is_some() { let k = 0x3443 + 2 * i as i32; a.extend([k, p.3 as u32 as i32, k + 1, (p.3 >> 32) as i32]); } } a.push(0x3038);
    let i = unsafe { (e.make)(e.dpy, std::ptr::null_mut(), 0x3270, std::ptr::null_mut(), a.as_ptr()) }; if i.is_null() { return None; } let o = gfx::gl::outside(i, w, h, matches!(four, XR24 | XB24 | XR30 | XB30)); unsafe { (e.drop)(e.dpy, i); } o
}
/// Every order of memory the card can read, for each kind of pixel.
pub fn orders() -> Vec<(u32, u64)> {
    let Some(e) = E.get().filter(|e| e.dma && on()) else { return vec![] }; let mut o = vec![];
    for f in [XR24, AR24, XB24, AB24] { if let Some(q) = e.mods { let mut n = 0; unsafe { q(e.dpy, f as i32, 0, std::ptr::null_mut(), std::ptr::null_mut(), &mut n); } let n0 = n.clamp(0, 64) as usize; let (mut m, mut x) = (vec![0u64; n0], vec![0u32; n0]); if n0 > 0 { unsafe { q(e.dpy, f as i32, n0 as i32, m.as_mut_ptr(), x.as_mut_ptr(), &mut n); } } for (m, x) in m.iter().zip(&x).take(n.max(0) as usize) { if *x == 0 { o.push((f, *m)); } } } if !o.iter().any(|x| x.0 == f) { o.push((f, 0)); } o.push((f, NONE)); }
    // (ten bits for each colour, for films with HDR: only where the screen has it too, and the driver says that it knows them)
    if DEEP.load(Relaxed) { if let Some(q) = e.mods { for f in [XR30, AR30, XB30, AB30] { let (mut m, mut x, mut n) = ([0u64; 64], [0u32; 64], 0); let had = o.len(); if unsafe { q(e.dpy, f as i32, 64, m.as_mut_ptr(), x.as_mut_ptr(), &mut n) } == 0 { continue; } for (m, x) in m.iter().zip(&x).take(n.clamp(0, 64) as usize) { if *x == 0 { o.push((f, *m)); } } if o.len() > had { o.push((f, NONE)); } } } }
    o
}
/// The screen can show HDR.
pub static DEEP: AtomicBool = AtomicBool::new(false);
/// Memory for a screen that the card's driver makes itself, in the order it draws and shows best: where the plain kind cannot
/// be painted on, each picture would have to be read back and copied by the processor. Its handle, the length of a row, where
/// it begins, its order (NONE: the driver knows), and the picture. It lives as long as the program.
pub struct Bo { pub handle: u32, pub pitch: u32, pub offset: u32, pub order: u64, pub far: Arc<Image>, own: P }
struct Gbm { dev: P, make: unsafe extern "C" fn(P, u32, u32, u32, u32) -> P, end: unsafe extern "C" fn(P), handle: unsafe extern "C" fn(P) -> u64, pitch: unsafe extern "C" fn(P) -> u32, offset: Option<unsafe extern "C" fn(P, i32) -> u32>, order: Option<unsafe extern "C" fn(P) -> u64>, planes: Option<unsafe extern "C" fn(P) -> i32>, fd: unsafe extern "C" fn(P) -> i32 }
unsafe impl Sync for Gbm {} unsafe impl Send for Gbm {}
fn gbm(card: RawFd) -> Option<&'static Gbm> {
    static G: OnceLock<Option<Gbm>> = OnceLock::new(); G.get_or_init(|| unsafe {
        let l = libc::dlopen(c"libgbm.so.1".as_ptr(), libc::RTLD_NOW | libc::RTLD_GLOBAL); if l.is_null() { return None; } let f = |n: &CStr| Some(sym(l, n)).filter(|p| !p.is_null());
        let new: unsafe extern "C" fn(i32) -> P = std::mem::transmute(f(c"gbm_create_device")?); let dev = new(card); if dev.is_null() { return None; }
        Some(Gbm { dev, make: std::mem::transmute(f(c"gbm_bo_create")?), end: std::mem::transmute(f(c"gbm_bo_destroy")?), handle: std::mem::transmute(f(c"gbm_bo_get_handle")?), pitch: std::mem::transmute(f(c"gbm_bo_get_stride")?), offset: f(c"gbm_bo_get_offset").map(|p| std::mem::transmute(p)), order: f(c"gbm_bo_get_modifier").map(|p| std::mem::transmute(p)), planes: f(c"gbm_bo_get_plane_count").map(|p| std::mem::transmute(p)), fd: std::mem::transmute(f(c"gbm_bo_get_fd")?) })
    }).as_ref()
}
pub fn own_screen(card: RawFd, w: u32, h: u32, four: u32) -> Option<Bo> {
    if !shares() { return None; } let g = gbm(card)?; unsafe {
        /* (to be shown, and drawn into) */ let b = (g.make)(g.dev, w, h, four, 1 | 4); if b.is_null() { return None; } let n = g.planes.map_or(1, |f| f(b)); let fd = (g.fd)(b);
        let (pitch, offset, order) = ((g.pitch)(b), g.offset.map_or(0, |f| f(b, 0)), g.order.map_or(NONE, |f| f(b))); let far = if n == 1 && fd >= 0 { picture(&[(fd, offset, pitch, order)], w as i32, h as i32, four) } else { None }; if fd >= 0 { libc::close(fd); }
        match far { Some(far) => Some(Bo { handle: (g.handle)(b) as u32, pitch, offset, order, far, own: b }), None => { (g.end)(b); None } }
    }
}
pub fn end_screen(card: RawFd, b: &Bo) { if let Some(g) = gbm(card) { unsafe { (g.end)(b.own); } } }
/// Is the plain memory of a screen something the card draws on, but nobody sees? (A virtual one: the host has a copy of its own.)
pub fn plain_blind() -> bool { NAME.get().is_some_and(|n| n.to_lowercase().contains("virgl") || n.contains("Virtio-GPU")) }
static NAME: OnceLock<String> = OnceLock::new();
/// The plain memory of a screen, so that the card can paint on it.
pub fn of_screen(card: RawFd, handle: u32, w: u32, h: u32, pitch: u32, four: u32) -> Option<Arc<Image>> {
    if !shares() { return None; } let mut p = [handle, 0x80002, u32::MAX]; if unsafe { libc::ioctl(card, 0xc00c_642du64 as _, p.as_mut_ptr()) } != 0 { return None; } let f = p[2] as i32; let i = picture(&[(f, 0, pitch, 0)], w as i32, h as i32, four).or_else(|| picture(&[(f, 0, pitch, NONE)], w as i32, h as i32, four)); unsafe { libc::close(f); } i
}

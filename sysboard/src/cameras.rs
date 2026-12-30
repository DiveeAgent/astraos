//! The cameras of this computer, and how each is best read. A computer has more
//! of them for the kernel than for people: the one that sees in the dark for
//! the face, and, with newer chips from Intel, dozens of raw ways into the chip
//! that give no picture. And what a camera gives by itself is often not what it
//! can: five pictures a second, or a small one.
use serde_json::{json, Value};

/// One way to read it: the name of the format for ffmpeg, whether it is as it is (not packed), width, height, pictures in a second.
#[derive(Clone, Debug, PartialEq)]
pub struct Way { pub form: &'static str, pub raw: bool, pub w: u32, pub h: u32, pub fps: u32 }
const FORMS: [(&[u8; 4], &str, bool); 9] = [(b"MJPG", "mjpeg", false), (b"JPEG", "mjpeg", false), (b"YUYV", "yuyv422", true), (b"UYVY", "uyvy422", true), (b"NV12", "nv12", true), (b"YU12", "yuv420p", true), (b"RGB3", "rgb24", true), (b"BGR3", "bgr24", true), (b"GREY", "gray", true)];
/// Smooth first, then large (up to 1920 x 1080), then as it is rather than packed.
fn best(l: &[Way]) -> Option<&Way> { l.iter().filter(|w| w.form != "gray").max_by_key(|w| { let a = w.w * w.h; (w.fps >= 24, if a <= 1920 * 1080 { a } else { 0 }, w.fps.min(30), w.raw, u32::MAX - w.fps) }) }
fn how(w: &Way) -> String { format!("input_format={},video_size={}x{},framerate={}", w.form, w.w, w.h, w.fps) }

pub fn all() -> Value {
    let mut l: Vec<(u32, String, String, Vec<Way>)> = std::fs::read_dir("/sys/class/video4linux").into_iter().flatten().flatten().filter_map(|e| { let n = e.file_name().to_string_lossy().into_owned(); let no: u32 = n.strip_prefix("video")?.parse().ok()?; let name = std::fs::read_to_string(e.path().join("name")).unwrap_or_default().trim().to_string(); let p = format!("/dev/{n}"); let w = ways(&p)?; Some((no, p, name, w)) }).collect(); l.sort_by_key(|c| c.0);
    // (the one in the dark only when there is no other)
    let (day, dark): (Vec<_>, Vec<_>) = l.into_iter().partition(|c| best(&c.3).is_some()); let l = if day.is_empty() { dark } else { day }; let mut seen: Vec<String> = vec![];
    l.into_iter().map(|(_, p, name, w)| { let mut n = short(&name); let k = seen.iter().filter(|s| **s == n).count(); seen.push(n.clone()); if k > 0 { n = format!("{n} {}", k + 1); } json!({ "path": p, "name": n, "with": best(&w).map(how).unwrap_or_default() }) }).collect()
}
/// "Integrated Camera: Integrated C" says it twice.
fn short(n: &str) -> String { match n.split_once(": ") { Some((a, b)) if !b.is_empty() && a.starts_with(b.split(' ').next().unwrap_or(b)) => a.into(), _ => n.into() } }

#[cfg(target_os = "linux")]
fn ways(p: &str) -> Option<Vec<Way>> {
    use std::os::fd::AsRawFd; use std::os::unix::fs::OpenOptionsExt; let f = std::fs::OpenOptions::new().read(true).write(true).custom_flags(libc::O_NONBLOCK).open(p).ok()?; let fd = f.as_raw_fd(); let ask = |n: u64, b: &mut [u32]| unsafe { libc::ioctl(fd, n as _, b.as_mut_ptr()) == 0 };
    let mut c = [0u32; 26]; if !ask(0x8068_5600, &mut c) { return None; } let can = if c[21] & 1 << 31 != 0 { c[22] } else { c[21] };
    // (it takes pictures, and is not one of the raw ways into a chip, which somebody else has to set up)
    if can & 1 == 0 || can & 0x0400_0000 == 0 || can & 0x2000_0000 != 0 { return None; } let mut o = vec![];
    for i in 0..64 { let mut d = [0u32; 16]; (d[0], d[1]) = (i, 1); if !ask(0xc040_5602, &mut d) { break; } let four = d[11]; let Some((_, form, raw)) = FORMS.iter().find(|x| u32::from_le_bytes(*x.0) == four) else { continue };
        for j in 0..64 { let mut s = [0u32; 11]; (s[0], s[1]) = (j, four); if !ask(0xc02c_564a, &mut s) { break; }
            // (a camera that can do any size is asked for the usual ones)
            let sizes: Vec<(u32, u32)> = if s[2] == 1 { vec![(s[3], s[4])] } else { [(1920, 1080), (1280, 720), (640, 480)].into_iter().filter(|z| (s[3]..=s[4]).contains(&z.0) && (s[6]..=s[7]).contains(&z.1)).collect() };
            for (w, h) in sizes { let mut fps = 0; for k in 0..32 { let mut t = [0u32; 13]; (t[0], t[1], t[2], t[3]) = (k, four, w, h); if !ask(0xc034_564b, &mut t) { break; } let f = if t[4] == 1 { t[6] as f32 / t[5].max(1) as f32 } else { (t[6] as f32 / t[5].max(1) as f32).min(30.0) }; let f = f.round() as u32; if fps == 0 || (f <= 30 && (f > fps || fps > 30)) || (fps > 30 && f < fps) { fps = f; } if t[4] != 1 { break; } } o.push(Way { form, raw: *raw, w, h, fps: if fps == 0 { 30 } else { fps } }); }
            if s[2] != 1 { break; } } }
    (!o.is_empty()).then_some(o)
}
#[cfg(not(target_os = "linux"))]
fn ways(_: &str) -> Option<Vec<Way>> { None }

#[cfg(test)]
mod tests { use super::*;
    #[test] fn the_best_way() {
        let w = |form, raw, w, h, fps| Way { form, raw, w, h, fps }; let l = [w("yuyv422", true, 1920, 1080, 5), w("yuyv422", true, 640, 480, 30), w("mjpeg", false, 1920, 1080, 30), w("mjpeg", false, 3840, 2160, 30), w("gray", true, 1920, 1080, 30)];
        assert_eq!(how(best(&l).unwrap()), "input_format=mjpeg,video_size=1920x1080,framerate=30"); assert_eq!(best(&l[..2]).unwrap().w, 640); assert_eq!(best(&l[4..]), None); assert_eq!(best(&[w("mjpeg", false, 1280, 720, 30), w("nv12", true, 1280, 720, 30)]).unwrap().form, "nv12");
        assert_eq!((short("Integrated Camera: Integrated C"), short("vivid-000-vid-cap"), short("USB: Cam")), ("Integrated Camera".into(), "vivid-000-vid-cap".into(), "USB: Cam".into()));
    }
}

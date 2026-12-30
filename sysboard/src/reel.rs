//! Films of the screen: what is drawn goes to ffmpeg, a picture whenever there is
//! a new one, thirty in a second at most. While nothing moves nothing is written.
use crate::board::Board;
use crate::lang::{t, time};
use gfx::{irect, IRect, Image, Rect};
use std::{io::Write, path::PathBuf, process::{Child, Command, Stdio}, sync::{mpsc::{sync_channel, Receiver, SyncSender}, Arc}, time::Instant};

pub struct Reel { r: IRect, tx: Option<SyncSender<Vec<u32>>>, back: Receiver<Vec<u32>>, done: Receiver<bool>, path: PathBuf, from: Instant, last: Instant, spare: Vec<Vec<u32>>, secs: u64, mouse: [f32; 2], pub fresh: bool, small: Option<Arc<Image>>, size: (i32, i32), /// what is on the screen now still shows the tools
    pub wait: u8 }
const EACH: f32 = 1.0 / 30.0;
/// The arrow as it is seen, and its tip: on a screen of its own it is no part of the picture.
pub type Hand = (Arc<Image>, (i32, i32));

fn film(r: &IRect, mic: bool, to: &std::path::Path) -> std::io::Result<Child> {
    let mut c = Command::new("ffmpeg"); c.args(["-hide_banner", "-loglevel", "error", "-nostats", "-y", "-use_wallclock_as_timestamps", "1", "-f", "rawvideo", "-pixel_format", "bgra", "-video_size", &format!("{}x{}", r.w(), r.h()), "-framerate", "30", "-i", "pipe:0"]);
    if mic { c.args(["-thread_queue_size", "1024", "-f", "pulse", "-i", "default", "-c:a", "aac", "-b:a", "160k"]); }
    c.args(["-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p", "-fps_mode", "vfr", "-c:v", "libx264", "-preset", "superfast", "-crf", "20", "-threads", "4", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-movflags", "+faststart"]); if mic { c.arg("-shortest"); }
    c.arg(to).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::inherit()).spawn()
}
pub fn blend(px: &mut [u32], w: i32, h: i32, p: &Image, x: i32, y: i32) {
    let s = p.px(); for j in 0..p.h { let b = y + j; if b < 0 || b >= h { continue; } for i in 0..p.w { let a = x + i; if a < 0 || a >= w { continue; } let c = s[(j * p.w + i) as usize]; let k = c >> 24; if k == 0 { continue; } let d = &mut px[(b * w + a) as usize]; let m = |n: u32| (((c >> n) & 255) + ((*d >> n) & 255) * (255 - k) / 255).min(255) << n; *d = m(0) | m(8) | m(16) | 255 << 24; } }
}
impl Board {
    pub fn reel_on(&self) -> bool { self.shot.reel.is_some() }
    /// Begin: this part of the screen, or all of it.
    pub fn reel_start(&mut self, r: Option<Rect>) {
        if self.shot.reel.is_some() || !self.shot.rolls.is_empty() { return; } let all = self.screen.rect(); let k = self.scale; let q = r.map_or(all, |r| irect((r.x * k).round() as i32, (r.y * k).round() as i32, (r.right() * k).round() as i32, (r.bottom() * k).round() as i32).and(&all));
        // (this kind of film wants even sides)
        let q = irect(q.x0, q.y0, q.x0 + q.w() / 2 * 2, q.y0 + q.h() / 2 * 2); if q.w() < 32 || q.h() < 32 { return; }
        let dir = crate::conf::videos().join(t("Screen Recordings")); let _ = std::fs::create_dir_all(&dir); let tm = time(); let path = dir.join(format!("{} {:04}-{:02}-{:02} {:02}.{:02}.{:02}.mp4", t("Recording"), tm.y, tm.mon + 1, tm.day, tm.h, tm.m, tm.s));
        let mut child = match film(&q, self.conf.film_mic, &path) { Ok(c) => c, Err(e) => { eprintln!("record: {e}"); self.notify_own("warning.fill", &t("The screen could not be recorded"), &e.to_string()); return; } };
        let mut pipe = child.stdin.take().unwrap(); let (tx, rx) = sync_channel::<Vec<u32>>(1); let (bt, back) = sync_channel(4); let (dt, done) = sync_channel(1);
        let _ = std::thread::Builder::new().name("record".into()).spawn(move || { let mut ok = true; while let Ok(v) = rx.recv() { let b = unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 4) }; if pipe.write_all(b).is_err() { ok = false; break; } let _ = bt.try_send(v); } drop(pipe); let ok = child.wait().is_ok_and(|s| s.success()) && ok; let _ = dt.send(ok); ui::soon(); });
        let n = Instant::now(); self.shot.reel = Some(Reel { r: q, tx: Some(tx), back, done, path, from: n, last: n, wait: 2, spare: vec![], secs: 0, mouse: [-1.0; 2], fresh: true, small: None, size: (self.screen.w, self.screen.h) }); self.shot.recording = Some("0:00".into()); self.stale = true; self.dirty = true;
    }
    pub fn reel_stop(&mut self) {
        let Some(mut r) = self.shot.reel.take() else { return }; if r.wait > 0 { r.wait = 0; } r.small = self.reel_shot(&mut r, true); self.screen.lean(); r.tx = None; self.shot.recording = None; self.shot.rolls.push(r); self.stale = true; self.dirty = true;
    }
    /// One picture. `keep`: also for ourselves, in small.
    fn reel_shot(&self, r: &mut Reel, keep: bool) -> Option<Arc<Image>> {
        while let Ok(v) = r.back.try_recv() { r.spare.push(v); } let s = &self.screen; let q = &r.r; let mut v = r.spare.pop().unwrap_or_default(); v.clear(); v.reserve((q.w() * q.h()) as usize); let px = s.px(); for y in q.y0..q.y1 { let o = (y * s.w) as usize; v.extend_from_slice(&px[o + q.x0 as usize..o + q.x1 as usize]); }
        if let Some((p, hot)) = &self.shot.hand { let [x, y] = self.mouse; blend(&mut v, q.w(), q.h(), p, (x * self.scale) as i32 - hot.0 - q.x0, (y * self.scale) as i32 - hot.1 - q.y0); }
        let small = keep.then(|| Image::from(q.w(), q.h(), v.clone())); let tx = r.tx.as_ref()?; if keep { let _ = tx.send(v); } else if let Err(std::sync::mpsc::TrySendError::Full(v)) = tx.try_send(v) { r.spare.push(v); r.fresh = true; } small
    }
    pub fn reel_tick(&mut self) -> bool {
        let mut go = false; for i in (0..self.shot.rolls.len()).rev() { match self.shot.rolls[i].done.try_recv() {
            Ok(ok) => { let r = self.shot.rolls.remove(i); go = true; if ok { if let Some(s) = r.small { let k = self.scale; let q = r.r; self.shot_thumb(s, Rect { x: q.x0 as f32 / k, y: q.y0 as f32 / k, w: q.w() as f32 / k, h: q.h() as f32 / k }, r.path.display().to_string()); } } else { let _ = std::fs::remove_file(&r.path); self.notify_own("warning.fill", &t("The screen could not be recorded"), ""); } }
            Err(std::sync::mpsc::TryRecvError::Empty) => ui::later(0.1), Err(_) => { self.shot.rolls.remove(i); } } }
        let Some(mut r) = self.shot.reel.take() else { return go }; if r.done.try_recv().is_ok() { let _ = std::fs::remove_file(&r.path); self.shot.recording = None; self.stale = true; self.notify_own("warning.fill", &t("The screen could not be recorded"), ""); return true; } if (self.screen.w, self.screen.h) != r.size || self.lock.on { let gone = (self.screen.w, self.screen.h) != r.size; if gone { r.tx = None; self.shot.recording = None; self.shot.rolls.push(r); } else { self.shot.reel = Some(r); self.reel_stop(); } return true; }
        ui::later(EACH); if r.wait > 0 { self.dirty = true; go = true; } else if (r.fresh || r.mouse != self.mouse) && r.last.elapsed().as_secs_f32() >= EACH * 0.9 { r.fresh = false; r.mouse = self.mouse; r.last = Instant::now(); self.reel_shot(&mut r, false); }
        let s = r.from.elapsed().as_secs(); if s != r.secs { r.secs = s; self.shot.recording = Some(if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }); go = true; } self.shot.reel = Some(r); go
    }
}

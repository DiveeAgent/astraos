//! What the phone plays, heard here: pieces of sound (48 kHz, two channels, 16
//! bits) go to a player of PipeWire. It is heard now or never: what comes while
//! the player is still busy is left out, so the sound does not fall behind.
use std::{io::Write, os::fd::AsRawFd, process::{Child, Command, Stdio}};

/// The most that goes into a pipe in one go or not at all, in whole samples.
const PIECE: usize = 3840;
/// What goes ahead of the first sound, 80 ms of nothing: a network does not deliver to the minute.
const AHEAD: [u8; PIECE * 4] = [0; PIECE * 4];
pub struct Noise { child: Child, lost: u64 }
impl Noise {
    pub fn new() -> Option<Noise> { Noise::with("pw-cat", &["--playback", "--raw", "--format", "s16", "--rate", "48000", "--channels", "2", "--latency", "50ms", "--media-role", "Music", "-"]) }
    fn with(p: &str, a: &[&str]) -> Option<Noise> { let child = Command::new(p).args(a).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok()?; let f = child.stdin.as_ref()?.as_raw_fd(); unsafe { #[cfg(target_os = "linux")] libc::fcntl(f, libc::F_SETPIPE_SZ, 32768); libc::fcntl(f, libc::F_SETFL, libc::O_NONBLOCK); } Some(Noise { child, lost: 0 }) }
    /// False: the player is gone.
    pub fn play(&mut self, b: &[u8]) -> bool { let Some(o) = self.child.stdin.as_mut() else { return false }; let mut left: libc::c_int = 1; unsafe { libc::ioctl(o.as_raw_fd(), libc::FIONREAD, &mut left); }
        // (the player has nothing left: it starts anew, with a little in hand)
        if left == 0 { let _ = o.write(&AHEAD); }
        for p in b.chunks(PIECE) { match o.write(p) { Ok(_) => {} Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => self.lost += 1, Err(_) => return false } } true }
}
impl Drop for Noise { fn drop(&mut self) { drop(self.child.stdin.take()); let _ = self.child.kill(); let _ = self.child.wait(); if self.lost > 0 { eprintln!("astra-link: {} pieces of sound were left out", self.lost); } } }

#[cfg(test)]
mod tests { use super::*;
    /// A player that does not keep up does not hold anybody up; one that is gone is noticed.
    #[test] fn heard_now_or_never() { let mut n = Noise::with("sleep", &["5"]).unwrap(); let t = std::time::Instant::now(); for _ in 0..200 { assert!(n.play(&[1; PIECE])); } assert!(n.lost > 100 && t.elapsed().as_millis() < 500); drop(n);
        let mut n = Noise::with("true", &[]).unwrap(); std::thread::sleep(std::time::Duration::from_millis(300)); assert!(!(n.play(&[0; 8]) && n.play(&[0; 8]))); }
}

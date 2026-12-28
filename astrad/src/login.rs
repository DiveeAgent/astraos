//! elogind is told who sits at the computer. Whoever is known there may use the disks, the controllers and the
//! printers that come (udev and polkit ask it), and it keeps /run/user/UID for as long as somebody is there:
//! without this it would throw that folder away as soon as any other session of the same person ends, "su" for one.
use crate::log;
use crate::people::Pw;
use std::ffi::CString;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::process::Child;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The session lasts as long as this is kept.
pub struct Session { _line: OwnedFd, uid: u32 }
struct Room { uid: u32, id: String, procs: CString }
static ROOM: Mutex<Option<Room>> = Mutex::new(None);
/// Where a program of this person has to go to belong to the session, and the session's name.
pub fn room(uid: u32) -> Option<(String, CString)> { ROOM.lock().unwrap().as_ref().filter(|r| r.uid == uid).map(|r| (r.id.clone(), r.procs.clone())) }
impl Drop for Session { fn drop(&mut self) { let mut r = ROOM.lock().unwrap(); if r.as_ref().is_some_and(|r| r.uid == self.uid) { *r = None; } } }

/// It does nothing at all, and is what the session belongs to: `astrad hold`.
pub fn hold() -> ! { unsafe { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM); if libc::getppid() == 1 { libc::_exit(0); } loop { libc::pause(); } } }
/// `class`: "user", or "greeter" while nobody is there yet.
pub fn open(p: &Pw, class: &str, leader: &Child) -> Option<Session> {
    let t = Instant::now(); loop {
        match ask(p, class, leader.id()) {
            Ok((id, line)) => {
                let at = std::fs::read_to_string(format!("/proc/{}/cgroup", leader.id())).unwrap_or_default(); let Some(at) = at.lines().find_map(|l| l.strip_prefix("0::")).filter(|a| a.contains("session")) else { log(&format!("elogind: session {id} has no group of its own: {}", at.trim())); return Some(Session { _line: line, uid: p.uid }) };
                *ROOM.lock().unwrap() = CString::new(format!("/sys/fs/cgroup{at}/cgroup.procs")).ok().map(|procs| Room { uid: p.uid, id, procs }); return Some(Session { _line: line, uid: p.uid }) }
            Err(e) if t.elapsed() > Duration::from_secs(3) => { log(&format!("elogind: {e}")); return None }
            Err(_) => std::thread::sleep(Duration::from_millis(100)),
        }
    }
}

/// What D-Bus sends over its line: little endian, everything at a multiple of its own size.
#[derive(Default)] struct Out(Vec<u8>);
impl Out {
    fn to(&mut self, n: usize) { while self.0.len() % n != 0 { self.0.push(0); } }
    fn u(&mut self, v: u32) { self.to(4); self.0.extend(v.to_le_bytes()); }
    fn s(&mut self, s: &str) { self.u(s.len() as u32); self.0.extend(s.as_bytes()); self.0.push(0); }
    fn field(&mut self, k: u8, t: char, v: &str) { self.to(8); self.0.extend([k, 1, t as u8, 0]); if t == 'g' { self.0.push(v.len() as u8); self.0.extend(v.as_bytes()); self.0.push(0); } else { self.s(v); } }
}
fn call(serial: u32, to: &str, path: &str, face: &str, what: &str, sig: &str, body: &[u8]) -> Vec<u8> {
    let mut f = Out::default(); f.field(1, 'o', path); f.field(2, 's', face); f.field(3, 's', what); f.field(6, 's', to); if !sig.is_empty() { f.field(8, 'g', sig); }
    let mut m = Out(vec![b'l', 1, 0, 1]); m.u(body.len() as u32); m.u(serial); m.u(f.0.len() as u32); m.0.extend(f.0); m.to(8); m.0.extend(body); m.0
}
/// How long the first message in here is, once its head is there, and where its body begins.
fn size(b: &[u8]) -> Option<(usize, usize)> { if b.len() < 16 { return None; } let u = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize; let body = (16 + u(12)).div_ceil(8) * 8; Some((body + u(4), body)) }
fn words(b: &[u8]) -> Option<String> { let n = u32::from_le_bytes(b.get(..4)?.try_into().ok()?) as usize; Some(String::from_utf8_lossy(b.get(4..4 + n)?).into_owned()) }

fn ask(p: &Pw, class: &str, pid: u32) -> Result<(String, OwnedFd), String> {
    let e = |e: std::io::Error| e.to_string(); let mut s = UnixStream::connect("/run/dbus/system_bus_socket").map_err(e)?; s.set_read_timeout(Some(Duration::from_secs(5))).map_err(e)?; let me: String = unsafe { libc::getuid() }.to_string().bytes().map(|b| format!("{b:02x}")).collect();
    let line = |s: &mut UnixStream, say: &str, want: &str| -> Result<(), String> { s.write_all(say.as_bytes()).map_err(e)?; let mut l = vec![]; let mut b = [0]; while !l.ends_with(b"\r\n") { if s.read(&mut b).map_err(e)? == 0 { return Err("the bus has hung up".into()); } l.push(b[0]); } if l.starts_with(want.as_bytes()) { Ok(()) } else { Err(String::from_utf8_lossy(&l).trim().to_string()) } };
    line(&mut s, &format!("\0AUTH EXTERNAL {me}\r\n"), "OK")?; line(&mut s, "NEGOTIATE_UNIX_FD\r\n", "AGREE_UNIX_FD")?; s.write_all(b"BEGIN\r\n").map_err(e)?;
    s.write_all(&call(1, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "Hello", "", &[])).map_err(e)?;
    let mut b = Out::default(); b.u(p.uid); b.u(pid); for w in ["astra", "wayland", class, "astraOS", "seat0"] { b.s(w); } b.u(1); b.s(""); b.s(""); b.u(0); b.s(""); b.s(""); b.u(0); b.to(8);
    s.write_all(&call(2, "org.freedesktop.login1", "/org/freedesktop/login1", "org.freedesktop.login1.Manager", "CreateSession", "uusssssussbssa(sv)", &b.0)).map_err(e)?;
    let (mut got, mut fds, mut back) = (vec![], vec![], 0); loop {
        while let Some((n, body)) = size(&got).filter(|(n, _)| got.len() >= *n) { let m: Vec<u8> = got.drain(..n).collect(); if m[1] == 3 { return Err(words(&m[body..]).unwrap_or("it says no".into())); } if m[1] != 2 { continue; } back += 1; if back == 2 { let id = words(&m[body..]).ok_or("no session")?; return fds.pop().map(|f| (id, f)).ok_or("the session came without its line".into()); } }
        take(&s, &mut got, &mut fds)?;
    }
}
fn take(s: &UnixStream, got: &mut Vec<u8>, fds: &mut Vec<OwnedFd>) -> Result<(), String> {
    let mut b = [0u8; 4096]; let mut c = [0u64; 8]; let mut iov = libc::iovec { iov_base: b.as_mut_ptr() as _, iov_len: b.len() }; unsafe {
        let mut m: libc::msghdr = std::mem::zeroed(); m.msg_iov = &mut iov; m.msg_iovlen = 1; m.msg_control = c.as_mut_ptr() as _; m.msg_controllen = size_of_val(&c) as _; let n = libc::recvmsg(s.as_raw_fd(), &mut m, libc::MSG_CMSG_CLOEXEC); if n <= 0 { return Err(if n == 0 { "the bus has hung up".into() } else { std::io::Error::last_os_error().to_string() }); }
        let mut h = libc::CMSG_FIRSTHDR(&m); while !h.is_null() { if (*h).cmsg_level == libc::SOL_SOCKET && (*h).cmsg_type == libc::SCM_RIGHTS { let k = ((*h).cmsg_len as usize - libc::CMSG_LEN(0) as usize) / 4; for i in 0..k { fds.push(OwnedFd::from_raw_fd(std::ptr::read_unaligned((libc::CMSG_DATA(h) as *const i32).add(i)))); } } h = libc::CMSG_NXTHDR(&m, h); }
        got.extend(&b[..n as usize]);
    } Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn a_message_is_as_long_as_it_says() {
        let mut b = Out::default(); b.u(7); b.s("astra"); b.u(1); assert_eq!(b.0.len(), 20); let m = call(2, "a.b", "/a", "a.b", "C", "usu", &b.0); let (n, body) = size(&m).unwrap(); assert_eq!((n, &m[body..]), (m.len(), &b.0[..])); assert_eq!(body % 8, 0); assert_eq!(words(&m[body + 4..]).as_deref(), Some("astra")); assert!(size(&m[..9]).is_none());
    }
}

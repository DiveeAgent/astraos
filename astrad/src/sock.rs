//! Where the desktop asks. One line in, one line out.
use crate::{log, now};
use serde_json::{json, Value};
use std::io::{BufRead, Read, Write};
use std::os::fd::{AsRawFd, IntoRawFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::atomic::Ordering::SeqCst;

pub const PATH: &str = "/run/astrad.sock";
pub struct Peer { pub pid: i32, pub uid: u32, pub gid: u32 }
pub fn listen() -> std::io::Result<()> { let _ = std::fs::remove_file(PATH); let l = UnixListener::bind(PATH)?; let p = std::ffi::CString::new(PATH).unwrap(); unsafe { libc::chmod(p.as_ptr(), 0o666); } std::thread::spawn(move || for s in l.incoming().flatten() { std::thread::spawn(move || one(s)); }); Ok(()) }
fn peer(s: &UnixStream) -> Option<Peer> { let mut c = libc::ucred { pid: 0, uid: u32::MAX, gid: 0 }; let mut n = size_of::<libc::ucred>() as u32; (unsafe { libc::getsockopt(s.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, &mut c as *mut _ as _, &mut n) } == 0).then_some(Peer { pid: c.pid, uid: c.uid, gid: c.gid }) }
fn one(s: UnixStream) {
    let Some(p) = peer(&s) else { return }; if p.uid != 0 && p.uid != now().uid.load(SeqCst) { return; } let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(20))); let mut l = String::new(); if std::io::BufReader::new((&s).take(1 << 20)).read_line(&mut l).is_err() { return; } let Ok(v) = serde_json::from_str::<Value>(&l) else { return }; let what = v["do"].as_str().unwrap_or("");
    if what == "hand" { hand(&s, &p, v["with"].as_str().unwrap_or("")); return; }
    let say = |v: Value| { let _ = writeln!(&s, "{v}"); }; let r = crate::work::work(what, &v["with"], &p, &mut |x| say(json!({ "now": x }))); if let Err(e) = &r { log(&format!("{what}: {e}")); } match r { Ok(x) => say(json!({ "ok": true, "with": x })), Err(e) => say(json!({ "ok": false, "with": e })) }
}
/// A keyboard or a mouse, for the desktop alone: no other program can listen to what is typed.
fn hand(s: &UnixStream, p: &Peer, n: &str) {
    if p.pid != now().board.load(SeqCst) && p.uid != 0 { return; } if !n.starts_with("event") || !n[5..].bytes().all(|c| c.is_ascii_digit()) { return; } let f = std::os::unix::fs::OpenOptionsExt::custom_flags(std::fs::OpenOptions::new().read(true).write(true), libc::O_NONBLOCK).open(format!("/dev/input/{n}")); let Ok(f) = f else { let _ = (&*s).write_all(b"n"); return }; let fd = f.into_raw_fd();
    let mut b = [b'y']; let mut iov = libc::iovec { iov_base: b.as_mut_ptr() as _, iov_len: 1 }; let mut c = [0u64; 4]; unsafe { let mut m: libc::msghdr = std::mem::zeroed(); m.msg_iov = &mut iov; m.msg_iovlen = 1; m.msg_control = c.as_mut_ptr() as _; m.msg_controllen = libc::CMSG_SPACE(4) as _; let h = libc::CMSG_FIRSTHDR(&m); (*h).cmsg_level = libc::SOL_SOCKET; (*h).cmsg_type = libc::SCM_RIGHTS; (*h).cmsg_len = libc::CMSG_LEN(4) as _; *(libc::CMSG_DATA(h) as *mut i32) = fd; libc::sendmsg(s.as_raw_fd(), &m, 0); libc::close(fd); }
}

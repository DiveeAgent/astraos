//! Mail. `mime` reads and writes messages, `imap` and `smtp` talk to the
//! servers, `html` makes simple paragraphs of a page.
pub mod html;
pub mod imap;
pub mod mime;
pub mod smtp;
use std::io::{self, Read, Write};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

pub type Out<T> = Result<T, String>;
/// How the line is protected.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lock { /// from the first letter
    Tls, /// asked for after the greeting
    Start, /// not at all: only for this computer, for trying things
    None }
/// A line to a server. The TLS is the one of the system's `openssl`, which is
/// kept up to date with everything else.
pub enum Line { Tcp(std::net::TcpStream), Tls(Child, Duration), Own(Box<dyn Two>) }
/// A line that somebody else has made (a phone has no `openssl` to call), and
/// how it is made there.
pub trait Two: Read + Write + Send { /// one that reads and one that writes, at the same time
    fn halves(&self, most: Duration) -> io::Result<(Box<dyn Read + Send>, Box<dyn Write + Send>)>; }
pub static MAKE: std::sync::OnceLock<fn(&str, u16) -> Out<Box<dyn Two>>> = std::sync::OnceLock::new();
/// Waits until there is something to read, but not for ever: a computer that
/// slept or changed its network has lines that nobody will ever end.
#[cfg(unix)] pub fn wait(f: &impl std::os::fd::AsRawFd, most: Duration) -> io::Result<()> { let end = std::time::Instant::now() + most; loop { let left = end.saturating_duration_since(std::time::Instant::now()); let mut p = libc::pollfd { fd: f.as_raw_fd(), events: libc::POLLIN, revents: 0 }; match unsafe { libc::poll(&mut p, 1, left.as_millis().min(i32::MAX as u128) as i32) } { 0 => return Err(io::Error::new(io::ErrorKind::TimedOut, "The server is not responding")), n if n > 0 => return Ok(()), _ => { let e = io::Error::last_os_error(); if e.kind() != io::ErrorKind::Interrupted { return Err(e); } } } } }
#[cfg(not(unix))] pub fn wait<T>(_: &T, _: Duration) -> io::Result<()> { Ok(()) }
/// A reader that has only so much patience.
pub struct Patient<R> { pub r: R, pub most: Duration }
#[cfg(not(unix))] impl<R: Read> Read for Patient<R> { fn read(&mut self, b: &mut [u8]) -> io::Result<usize> { self.r.read(b) } }
#[cfg(unix)] impl<R: Read + std::os::fd::AsRawFd> Read for Patient<R> { fn read(&mut self, b: &mut [u8]) -> io::Result<usize> { wait(&self.r, self.most)?; self.r.read(b) } }
impl Line {
    pub fn open(host: &str, port: u16, lock: Lock, talk: &str) -> Out<Line> {
        if host.is_empty() || !host.bytes().all(|c| c.is_ascii_alphanumeric() || b".-_".contains(&c)) || host.starts_with('-') { return Err("The server name is not valid".into()); }
        if lock == Lock::None { if host != "127.0.0.1" && host != "localhost" { return Err("Unencrypted connections are not supported".into()); } let s = std::net::TcpStream::connect((host, port)).map_err(|_| "The server is not responding".to_string())?; let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(60))); return Ok(Line::Tcp(s)); }
        if let Some(f) = MAKE.get() { return if lock == Lock::Tls { f(host, port).map(Line::Own) } else { Err("A secure connection is not possible".into()) }; }
        let mut c = Command::new("openssl"); c.args(["s_client", "-quiet", "-verify_quiet", "-verify_return_error", "-verify_hostname", host, "-servername", host, "-connect", &format!("{host}:{port}")]); if lock == Lock::Start { c.args(["-starttls", talk]); } if std::env::var_os("SSL_CERT_FILE").is_none() { for f in ["/etc/ssl/certs/ca-certificates.crt", "/etc/ssl/cert.pem"] { if std::path::Path::new(f).exists() { c.args(["-CAfile", f]); break; } } }
        Ok(Line::Tls(c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|_| "A secure connection is not possible: openssl is missing".to_string())?, Duration::from_secs(60)))
    }
    /// Why the line was not made, in words for people.
    pub fn why(&mut self) -> String { let Line::Tls(c, _) = self else { return "The server is not responding".into() }; let _ = c.kill(); let mut s = String::new(); if let Some(e) = &mut c.stderr { let _ = e.take(20000).read_to_string(&mut s); } let l = s.to_lowercase(); if l.contains("verify error") || l.contains("verification") || l.contains("mismatch") { "The server cannot prove who it is: the line was not opened".into() } else if l.contains("getaddrinfo") || l.contains("name") && l.contains("lookup") || l.contains("not known") || l.contains("nodename") { "There is no server with this name, or no network".into() } else if l.contains("refused") { "The server refuses the connection".into() } else if l.contains("timed out") { "The server is not responding".into() } else { "The connection was closed".into() } }
}
impl Read for Line { fn read(&mut self, b: &mut [u8]) -> io::Result<usize> { match self { Line::Tcp(s) => s.read(b), Line::Tls(c, most) => { let o = c.stdout.as_mut().unwrap(); wait(o, *most)?; o.read(b) } Line::Own(o) => o.read(b) } } }
impl Write for Line { fn write(&mut self, b: &[u8]) -> io::Result<usize> { match self { Line::Tcp(s) => s.write(b), Line::Tls(c, _) => c.stdin.as_mut().unwrap().write(b), Line::Own(o) => o.write(b) } } fn flush(&mut self) -> io::Result<()> { match self { Line::Tcp(s) => s.flush(), Line::Tls(c, _) => c.stdin.as_mut().unwrap().flush(), Line::Own(o) => o.flush() } } }
impl Drop for Line { fn drop(&mut self) { if let Line::Tls(c, _) = self { let _ = c.kill(); let _ = c.wait(); } } }
#[cfg(test)]
#[test] fn nobody_waits_for_ever() { let mut c = Command::new("sleep").arg("20").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap(); let t = std::time::Instant::now(); let mut p = Patient { r: c.stdout.take().unwrap(), most: Duration::from_millis(300) }; assert_eq!(p.read(&mut [0; 4]).unwrap_err().kind(), io::ErrorKind::TimedOut); assert!(t.elapsed() < Duration::from_secs(3)); let _ = c.kill(); let _ = c.wait(); }

//! Requests and open lines (WebSocket) to our server, over the same locked
//! line that Mail uses.
use post::{Line, Lock};
use serde_json::Value;
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, PartialEq)]
pub struct Url { pub secure: bool, pub host: String, pub port: u16 }
impl Url {
    /// "https://astraos.it", "http://astra.localhost:8080"
    pub fn read(s: &str) -> Option<Url> { let (secure, r) = if let Some(r) = s.strip_prefix("https://") { (true, r) } else { (false, s.strip_prefix("http://")?) }; let r = r.split('/').next()?; let (h, p) = match r.rsplit_once(':') { Some((h, p)) => (h, p.parse().ok()?), None => (r, if secure { 443 } else { 80 }) }; let ok = !h.is_empty() && !h.starts_with('-') && h.bytes().all(|c| c.is_ascii_alphanumeric() || b".-".contains(&c)); (ok && (secure || h == "localhost" || h == "127.0.0.1" || h.ends_with(".localhost"))).then(|| Url { secure, host: h.into(), port: p }) }
    pub fn sub(&self, n: &str) -> Url { Url { host: format!("{n}.{}", self.host), ..self.clone() } }
    pub fn origin(&self) -> String { format!("{}://{}", if self.secure { "https" } else { "http" }, self.name()) }
    fn name(&self) -> String { if self.port == if self.secure { 443 } else { 80 } { self.host.clone() } else { format!("{}:{}", self.host, self.port) } }
    fn line(&self) -> Result<Line, String> { if self.secure { Line::open(&self.host, self.port, Lock::Tls, "") } else { Line::open("127.0.0.1", self.port, Lock::None, "") } }
}
#[derive(Debug, Clone, Default)]
pub struct Answer { pub code: u16, pub heads: Vec<(String, String)>, pub body: Vec<u8> }
impl Answer { pub fn json(&self) -> Value { serde_json::from_slice(&self.body).unwrap_or(Value::Null) } pub fn head(&self, k: &str) -> &str { self.heads.iter().find(|h| h.0 == k).map_or("", |h| &h.1) } }
/// In words what the system says with a number.
fn lost(e: std::io::Error) -> String { use std::io::ErrorKind::*; match e.kind() { TimedOut | WouldBlock | ConnectionRefused => "The server is not responding".into(), ConnectionReset | ConnectionAborted | BrokenPipe | UnexpectedEof | NotConnected => "The connection was lost".into(), _ => e.to_string() } }
fn heads(l: &mut impl Read) -> Result<(u16, Vec<(String, String)>), String> { let mut b = vec![]; let mut c = [0; 1]; while !b.ends_with(b"\r\n\r\n") { if l.read(&mut c).map_err(lost)? == 0 { return Err("The server is not responding".into()); } b.push(c[0]); if b.len() > 65536 { return Err("The server sent an invalid response".into()); } } let t = String::from_utf8_lossy(&b); let mut i = t.split("\r\n"); let code = i.next().and_then(|l| l.split(' ').nth(1)).and_then(|c| c.parse().ok()).ok_or("The server sent an invalid response")?; Ok((code, i.filter_map(|l| l.split_once(':')).map(|(a, b)| (a.to_lowercase(), b.trim().to_string())).collect())) }
/// Something to send: in memory, or from a file with its length.
pub enum Body<'a> { None, Json(&'a Value), Bytes(&'a [u8]), From(&'a mut dyn Read, u64) }
/// Whoever tries things out can say another pass than that of this computer.
pub static PASS: Mutex<Option<String>> = Mutex::new(None);
/// What shows that this computer is activated (astrad keeps it).
pub fn pass() -> String { if let Some(p) = PASS.lock().unwrap().clone() { return p; } let d = std::env::var("ASTRA_DEVICE").unwrap_or("/var/lib/astra/device".into()); std::fs::read(std::path::Path::new(&d).join("state.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| v["pass"].as_str().map(String::from)).unwrap_or_default() }
/// The language of the system, for the letters that the server writes.
pub static LANG: Mutex<String> = Mutex::new(String::new());
/// Who asks, when it is not astraOS itself: MeChat on a phone.
pub static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
/// Who asks: astraOS and its version, with the pass (or what the caller says).
fn who(more: &[(&str, &str)]) -> String { if more.iter().any(|m| m.0 == "User-Agent") { return String::new(); } let p = pass(); let p: String = p.chars().filter(|c| c.is_ascii_graphic()).collect(); format!("User-Agent: {}\r\n{}", NAME.get().cloned().unwrap_or(concat!("astraOS/", env!("CARGO_PKG_VERSION")).into()), if p.is_empty() { String::new() } else { format!("X-Astra-Pass: {p}\r\n") }) + &{ let l = LANG.lock().unwrap(); if l.len() == 2 && l.bytes().all(|c| c.is_ascii_lowercase()) { format!("X-Lang: {l}\r\n") } else { String::new() } } }
/// One request. `to` gets the body if the answer is good (else it is in the answer).
pub fn ask(u: &Url, how: &str, path: &str, more: &[(&str, &str)], body: Body, mut to: Option<&mut dyn Write>) -> Result<Answer, String> {
    if path.contains(['\r', '\n', ' ']) { return Err("This address is not right".into()); } let mut l = u.line()?; let e = lost; let mut h = format!("{how} {path} HTTP/1.1\r\nHost: {}\r\n{}Connection: close\r\nAccept-Encoding: identity\r\n", u.name(), who(more)); for (k, v) in more { h += &format!("{k}: {}\r\n", v.replace(['\r', '\n'], " ")); }
    let r = (|| { match body { Body::None => { h += "\r\n"; l.write_all(h.as_bytes()) } Body::Json(v) => { let j = v.to_string(); h += &format!("Content-Type: application/json\r\nContent-Length: {}\r\n\r\n", j.len()); l.write_all(h.as_bytes())?; l.write_all(j.as_bytes()) } Body::Bytes(b) => { h += &format!("Content-Length: {}\r\n\r\n", b.len()); l.write_all(h.as_bytes())?; l.write_all(b) } Body::From(r, n) => { h += &format!("Content-Length: {n}\r\n\r\n"); l.write_all(h.as_bytes())?; std::io::copy(&mut r.take(n), &mut l).map(|_| ()) } }?; l.flush() })();
    let (code, hs) = match heads(&mut l) { Ok(x) => x, Err(x) => return Err(if u.secure { l.why() } else if let Err(r) = r { lost(r) } else { x }) }; let mut a = Answer { code, heads: hs, body: vec![] }; let good = (200..300).contains(&code); let mut put = |b: &[u8], a: &mut Answer| -> Result<(), String> { match &mut to { Some(w) if good => w.write_all(b).map_err(e), _ => { if a.body.len() + b.len() > 64 << 20 { return Err("The answer is too long".into()); } a.body.extend_from_slice(b); Ok(()) } } }; let mut b = vec![0; 65536];
    if how == "HEAD" || code == 204 || code == 304 { return Ok(a); }
    if a.head("transfer-encoding").contains("chunked") { loop { let mut s = vec![]; let mut c = [0; 1]; while !s.ends_with(b"\r\n") { if l.read(&mut c).map_err(e)? == 0 || s.len() > 100 { return Err("The connection was lost".into()); } s.push(c[0]); } let mut n = usize::from_str_radix(String::from_utf8_lossy(&s).trim().split(';').next().unwrap_or(""), 16).map_err(|_| "The server sent an invalid response")?; if n == 0 { break; } while n > 0 { let k = b.len().min(n); let k = l.read(&mut b[..k]).map_err(e)?; if k == 0 { return Err("The connection was lost".into()); } put(&b[..k], &mut a)?; n -= k; } let mut two = [0; 2]; l.read_exact(&mut two).map_err(e)?; } }
    else { let mut left = a.head("content-length").parse::<u64>().ok(); loop { let k = left.map_or(b.len(), |n| (b.len() as u64).min(n) as usize); if k == 0 { break; } let k = l.read(&mut b[..k]).map_err(e)?; if k == 0 { if left.is_some_and(|n| n > 0) { return Err("The connection was lost".into()); } break; } put(&b[..k], &mut a)?; if let Some(n) = &mut left { *n -= k as u64; } } }
    Ok(a)
}

/// The server says something every 25 seconds: after so long a silence the line is dead.
const QUIET: std::time::Duration = std::time::Duration::from_secs(60);
pub enum Msg { Text(String), Bytes(Vec<u8>) }
/// A line that stays open. `read` belongs to one thread; `Pen` may be with many.
pub struct Ws { r: Box<dyn Read + Send>, pen: Pen, _keep: Line }
#[derive(Clone)]
pub struct Pen(Arc<Mutex<Box<dyn Write + Send>>>);
impl Pen {
    fn put(&self, op: u8, b: &[u8]) -> bool { let m: [u8; 4] = crate::keys::random(); let mut f = Vec::with_capacity(b.len() + 14); f.push(0x80 | op); match b.len() { n if n < 126 => f.push(0x80 | n as u8), n if n < 65536 => { f.push(0x80 | 126); f.extend((n as u16).to_be_bytes()); } n => { f.push(0x80 | 127); f.extend((n as u64).to_be_bytes()); } } f.extend(m); f.extend(b.iter().enumerate().map(|(i, x)| x ^ m[i & 3])); let Ok(mut w) = self.0.lock() else { return false }; w.write_all(&f).and_then(|_| w.flush()).is_ok() }
    pub fn text(&self, s: &str) -> bool { self.put(1, s.as_bytes()) }
    pub fn json(&self, v: &Value) -> bool { self.text(&v.to_string()) }
    pub fn bytes(&self, b: &[u8]) -> bool { self.put(2, b) }
    pub fn ping(&self) -> bool { self.put(9, b"") }
    pub fn close(&self) { self.put(8, &[3, 232]); }
}
impl Ws {
    pub fn open(u: &Url, path: &str, more: &[(&str, &str)]) -> Result<Ws, String> {
        let mut l = u.line()?; let k = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, crate::keys::random::<16>()); let mut h = format!("GET {path} HTTP/1.1\r\nHost: {}\r\n{}Upgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: {k}\r\n", u.name(), who(more)); for (a, b) in more { h += &format!("{a}: {}\r\n", b.replace(['\r', '\n'], " ")); } h += "\r\n"; l.write_all(h.as_bytes()).and_then(|_| l.flush()).map_err(|e| e.to_string())?;
        let (c, hs) = match heads(&mut l) { Ok(x) => x, Err(e) => return Err(if u.secure { l.why() } else { e }) }; let want = { use sha1::Digest; base64::Engine::encode(&base64::engine::general_purpose::STANDARD, sha1::Sha1::digest(format!("{k}258EAFA5-E914-47DA-95CA-C5AB0DC85B11"))) }; if c != 101 || !hs.iter().any(|h| h.0 == "sec-websocket-accept" && h.1 == want) { return Err(format!("The server does not want this line ({c})")); }
        let (r, w): (Box<dyn Read + Send>, Box<dyn Write + Send>) = match &mut l { Line::Tcp(s) => { let _ = s.set_read_timeout(Some(QUIET)); (Box::new(s.try_clone().map_err(|e| e.to_string())?), Box::new(s.try_clone().map_err(|e| e.to_string())?)) } Line::Tls(c, _) => (Box::new(post::Patient { r: c.stdout.take().ok_or("no line")?, most: QUIET }), Box::new(c.stdin.take().ok_or("no line")?)), Line::Own(o) => o.halves(QUIET).map_err(|e| e.to_string())? }; Ok(Ws { r, pen: Pen(Arc::new(Mutex::new(w))), _keep: l })
    }
    pub fn pen(&self) -> Pen { self.pen.clone() }
    /// The next message; None when the line has ended.
    pub fn read(&mut self) -> Option<Msg> { let mut all = vec![]; let mut kind = 0; loop { let mut h = [0; 2]; self.r.read_exact(&mut h).ok()?; let op = h[0] & 15; let n = match h[1] & 127 { 126 => { let mut b = [0; 2]; self.r.read_exact(&mut b).ok()?; u16::from_be_bytes(b) as u64 } 127 => { let mut b = [0; 8]; self.r.read_exact(&mut b).ok()?; u64::from_be_bytes(b) } n => n as u64 }; if n + all.len() as u64 > 32 << 20 { return None; } let mut b = vec![0; n as usize]; self.r.read_exact(&mut b).ok()?; match op { 8 => { self.pen.close(); return None; } 9 => { self.pen.put(10, &b); } 10 => {} _ => { if op != 0 { kind = op; } all.extend(b); if h[0] & 0x80 != 0 { return Some(if kind == 1 { Msg::Text(String::from_utf8_lossy(&all).into()) } else { Msg::Bytes(all) }); } } } } }
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn addresses() { assert_eq!(Url::read("https://astraos.it/x"), Some(Url { secure: true, host: "astraos.it".into(), port: 443 })); assert_eq!(Url::read("http://astra.localhost:81").unwrap().sub("id").name(), "id.astra.localhost:81"); assert_eq!(Url::read("http://astraos.it"), None); assert_eq!(Url::read("https://-x y"), None); }
}

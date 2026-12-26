//! The bus on which programs for Linux tell things to each other (D-Bus), as
//! far as astraOS speaks it: calls and their answers, signals, and names.
use std::collections::HashMap;
use std::io::{Error, ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A value, named by the letter that stands for its kind.
#[derive(Clone, Debug, PartialEq)]
pub enum V {
    Y(u8), B(bool), N(i16), Q(u16), I(i32), U(u32), X(i64), T(u64), D(f64), S(String), O(String), G(String), H(u32),
    /// what its parts are, and the parts
    A(String, Vec<V>), R(Vec<V>), E(Box<V>, Box<V>), W(Box<V>),
}
impl V {
    pub fn sig(&self) -> String { match self { V::Y(_) => "y".into(), V::B(_) => "b".into(), V::N(_) => "n".into(), V::Q(_) => "q".into(), V::I(_) => "i".into(), V::U(_) => "u".into(), V::X(_) => "x".into(), V::T(_) => "t".into(), V::D(_) => "d".into(), V::S(_) => "s".into(), V::O(_) => "o".into(), V::G(_) => "g".into(), V::H(_) => "h".into(), V::A(s, _) => format!("a{s}"), V::R(v) => format!("({})", v.iter().map(V::sig).collect::<String>()), V::E(k, v) => format!("{{{}{}}}", k.sig(), v.sig()), V::W(_) => "v".into() } }
    /// What is inside of a value of any kind.
    pub fn bare(&self) -> &V { match self { V::W(v) => v.bare(), v => v } }
    pub fn str(&self) -> &str { match self.bare() { V::S(s) | V::O(s) | V::G(s) => s, _ => "" } }
    pub fn num(&self) -> Option<f64> { Some(match self.bare() { V::Y(n) => *n as f64, V::N(n) => *n as f64, V::Q(n) => *n as f64, V::I(n) => *n as f64, V::U(n) => *n as f64, V::X(n) => *n as f64, V::T(n) => *n as f64, V::D(n) => *n, _ => return None }) }
    pub fn yes(&self) -> Option<bool> { match self.bare() { V::B(b) => Some(*b), _ => None } }
    pub fn list(&self) -> &[V] { match self.bare() { V::A(_, v) | V::R(v) => v, _ => &[] } }
    /// Bytes, as names of files are told.
    pub fn bytes(&self) -> Vec<u8> { self.list().iter().filter_map(|v| if let V::Y(b) = v { Some(*b) } else { None }).collect() }
    /// The entry of a list of names and values.
    pub fn at(&self, k: &str) -> Option<&V> { self.list().iter().find_map(|e| match e { V::E(n, v) if n.str() == k => Some(v.bare()), _ => None }) }
    pub fn pairs(&self) -> impl Iterator<Item = (&str, &V)> { self.list().iter().filter_map(|e| if let V::E(k, v) = e { Some((k.str(), v.bare())) } else { None }) }
}
impl From<&str> for V { fn from(s: &str) -> V { V::S(s.into()) } }
impl From<String> for V { fn from(s: String) -> V { V::S(s) } }
impl From<bool> for V { fn from(b: bool) -> V { V::B(b) } }
impl From<u32> for V { fn from(n: u32) -> V { V::U(n) } }
impl From<i32> for V { fn from(n: i32) -> V { V::I(n) } }
impl From<f64> for V { fn from(n: f64) -> V { V::D(n) } }
/// A value whose kind is told along with it.
pub fn any(v: impl Into<V>) -> V { V::W(Box::new(v.into())) }
/// Names and values of any kind.
pub fn dict(v: Vec<(&str, V)>) -> V { V::A("{sv}".into(), v.into_iter().map(|(k, v)| V::E(Box::new(k.into()), Box::new(if let V::W(_) = v { v } else { any(v) }))).collect()) }
pub fn list(v: Vec<String>) -> V { V::A("s".into(), v.into_iter().map(V::S).collect()) }

fn even(c: u8) -> usize { match c { b'y' | b'g' | b'v' => 1, b'n' | b'q' => 2, b'x' | b't' | b'd' | b'(' | b'{' => 8, _ => 4 } }
fn pad(o: &mut Vec<u8>, n: usize) { while o.len() % n != 0 { o.push(0); } }
fn put(o: &mut Vec<u8>, v: &V) {
    let text = |o: &mut Vec<u8>, s: &str| { pad(o, 4); o.extend((s.len() as u32).to_le_bytes()); o.extend(s.bytes()); o.push(0); };
    match v {
        V::Y(n) => o.push(*n), V::B(b) => { pad(o, 4); o.extend((*b as u32).to_le_bytes()); } V::N(n) => { pad(o, 2); o.extend(n.to_le_bytes()); } V::Q(n) => { pad(o, 2); o.extend(n.to_le_bytes()); }
        V::I(n) => { pad(o, 4); o.extend(n.to_le_bytes()); } V::U(n) | V::H(n) => { pad(o, 4); o.extend(n.to_le_bytes()); } V::X(n) => { pad(o, 8); o.extend(n.to_le_bytes()); } V::T(n) => { pad(o, 8); o.extend(n.to_le_bytes()); } V::D(n) => { pad(o, 8); o.extend(n.to_le_bytes()); }
        V::S(s) | V::O(s) => text(o, s), V::G(s) => { o.push(s.len() as u8); o.extend(s.bytes()); o.push(0); }
        V::A(s, l) => { pad(o, 4); let at = o.len(); o.extend([0; 4]); pad(o, even(s.as_bytes().first().copied().unwrap_or(b'y'))); let from = o.len(); for v in l { put(o, v); } let n = (o.len() - from) as u32; o[at..at + 4].copy_from_slice(&n.to_le_bytes()); }
        V::R(l) => { pad(o, 8); for v in l { put(o, v); } } V::E(k, v) => { pad(o, 8); put(o, k); put(o, v); } V::W(v) => { put(o, &V::G(v.sig())); put(o, v); }
    }
}
/// The end of the kind that begins here.
fn whole(s: &[u8], i: usize) -> Option<usize> { match *s.get(i)? { b'a' => whole(s, i + 1), o @ (b'(' | b'{') => { let c = if o == b'(' { b')' } else { b'}' }; let mut i = i + 1; while *s.get(i)? != c { i = whole(s, i)?; } Some(i + 1) } _ => Some(i + 1) } }
struct Get<'a> { b: &'a [u8], at: usize, big: bool }
impl Get<'_> {
    fn pad(&mut self, n: usize) { self.at = self.at.div_ceil(n) * n; }
    fn take(&mut self, n: usize) -> Option<&[u8]> { let e = self.at.checked_add(n)?; let r = self.b.get(self.at..e)?; self.at = e; Some(r) }
    fn n<const N: usize>(&mut self) -> Option<[u8; N]> { self.pad(N); let big = self.big; let mut a: [u8; N] = self.take(N)?.try_into().ok()?; if big { a.reverse(); } Some(a) }
    fn u(&mut self) -> Option<u32> { Some(u32::from_le_bytes(self.n()?)) }
    fn text(&mut self, n: usize) -> Option<String> { let s = String::from_utf8_lossy(self.take(n)?).to_string(); self.take(1)?; Some(s) }
    fn one(&mut self, s: &[u8], deep: u32) -> Option<V> {
        if deep > 40 { return None; }
        Some(match *s.first()? {
            b'y' => V::Y(self.take(1)?[0]), b'b' => V::B(self.u()? != 0), b'n' => V::N(i16::from_le_bytes(self.n()?)), b'q' => V::Q(u16::from_le_bytes(self.n()?)), b'i' => V::I(i32::from_le_bytes(self.n()?)), b'u' => V::U(self.u()?), b'h' => V::H(self.u()?), b'x' => V::X(i64::from_le_bytes(self.n()?)), b't' => V::T(u64::from_le_bytes(self.n()?)), b'd' => V::D(f64::from_le_bytes(self.n()?)),
            b's' => { let n = self.u()?; V::S(self.text(n as usize)?) } b'o' => { let n = self.u()?; V::O(self.text(n as usize)?) } b'g' => { let n = self.take(1)?[0]; V::G(self.text(n as usize)?) }
            b'a' => { let n = self.u()? as usize; self.pad(even(*s.get(1)?)); let end = self.at.checked_add(n)?; if end > self.b.len() { return None; } let mut v = vec![]; while self.at < end { let was = self.at; v.push(self.one(&s[1..], deep + 1)?); if self.at == was { return None; } } V::A(String::from_utf8_lossy(&s[1..whole(s, 1)?]).to_string(), v) }
            b'(' => { self.pad(8); V::R(self.all(&s[1..whole(s, 0)? - 1], deep + 1)?) } b'{' => { self.pad(8); let m = whole(s, 1)?; let k = self.one(&s[1..], deep + 1)?; V::E(Box::new(k), Box::new(self.one(&s[m..], deep + 1)?)) }
            b'v' => { let n = self.take(1)?[0]; let t = self.text(n as usize)?; V::W(Box::new(self.one(t.as_bytes(), deep + 1)?)) } _ => return None })
    }
    fn all(&mut self, s: &[u8], deep: u32) -> Option<Vec<V>> { let mut i = 0; let mut v = vec![]; while i < s.len() { v.push(self.one(&s[i..], deep)?); i = whole(s, i)?; } Some(v) }
}

pub const CALL: u8 = 1; pub const ANSWER: u8 = 2; pub const FAULT: u8 = 3; pub const SIGNAL: u8 = 4;
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Msg { pub kind: u8, pub quiet: bool, pub serial: u32, pub to: u32, pub path: String, pub face: String, pub name: String, pub fault: String, pub dest: String, pub from: String, pub body: Vec<V> }
impl Msg {
    fn pack(&self, serial: u32) -> Vec<u8> {
        let mut o = vec![b'l', self.kind, self.quiet as u8, 1]; let mut body = vec![]; for v in &self.body { put(&mut body, v); } o.extend((body.len() as u32).to_le_bytes()); o.extend(serial.to_le_bytes());
        let mut f = vec![]; let mut add = |c: u8, v: V| f.push(V::R(vec![V::Y(c), any(v)])); if !self.path.is_empty() { add(1, V::O(self.path.clone())); } for (c, s) in [(2, &self.face), (3, &self.name), (4, &self.fault), (6, &self.dest)] { if !s.is_empty() { add(c, V::S(s.clone())); } } if self.to != 0 { add(5, V::U(self.to)); } if !self.body.is_empty() { add(8, V::G(self.body.iter().map(V::sig).collect())); }
        put(&mut o, &V::A("(yv)".into(), f)); pad(&mut o, 8); o.extend(body); o
    }
    fn read(s: &mut impl Read) -> std::io::Result<Msg> {
        let bad = || Error::new(ErrorKind::InvalidData, "not a message"); let mut h = [0u8; 16]; s.read_exact(&mut h)?; let big = match h[0] { b'l' => false, b'B' => true, _ => return Err(bad()) }; let n = |a: &[u8]| { let a: [u8; 4] = a.try_into().unwrap(); if big { u32::from_be_bytes(a) } else { u32::from_le_bytes(a) } }; let (len, heads) = (n(&h[4..8]) as usize, n(&h[12..16]) as usize); let head = (16 + heads).div_ceil(8) * 8; if heads > 1 << 26 || len > 1 << 27 { return Err(bad()); }
        let mut b = vec![0u8; head + len]; b[..16].copy_from_slice(&h); s.read_exact(&mut b[16..])?; let mut g = Get { b: &b[..head], at: 12, big }; let f = g.one(b"a(yv)", 0).ok_or_else(bad)?; let mut m = Msg { kind: h[1], quiet: h[2] & 1 != 0, serial: n(&h[8..12]), ..Default::default() }; let mut sig = String::new();
        for r in f.list() { let l = r.list(); let (V::Y(c), v) = (&l[0], &l[1]) else { continue }; let t = v.str().to_string(); match c { 1 => m.path = t, 2 => m.face = t, 3 => m.name = t, 4 => m.fault = t, 5 => m.to = v.num().unwrap_or(0.0) as u32, 6 => m.dest = t, 7 => m.from = t, 8 => sig = t, _ => {} } }
        m.body = Get { b: &b[head..], at: 0, big }.all(sig.as_bytes(), 0).ok_or_else(bad)?; Ok(m)
    }
    pub fn arg(&self, i: usize) -> &V { static NONE: V = V::B(false); self.body.get(i).unwrap_or(&NONE) }
}

/// One's own end of the bus; it may be used from every thread.
#[derive(Clone)]
pub struct Bus { out: Arc<Mutex<(UnixStream, u32)>>, waits: Arc<Mutex<HashMap<u32, Sender<Msg>>>>, pub name: String }
const DBUS: &str = "org.freedesktop.DBus";
impl Bus {
    /// The bus of the person who is there.
    pub fn session() -> std::io::Result<(Bus, Receiver<Msg>)> { let a = std::env::var("DBUS_SESSION_BUS_ADDRESS").map_err(|_| Error::new(ErrorKind::NotFound, "no bus"))?; Bus::open(&a) }
    /// That of the whole computer.
    pub fn system() -> std::io::Result<(Bus, Receiver<Msg>)> { Bus::open("unix:path=/run/dbus/system_bus_socket") }
    pub fn open(address: &str) -> std::io::Result<(Bus, Receiver<Msg>)> {
        let p = address.split(';').find_map(|a| a.strip_prefix("unix:")?.split(',').find_map(|k| k.strip_prefix("path="))).ok_or_else(|| Error::new(ErrorKind::InvalidInput, "an address of another kind"))?; Bus::on(UnixStream::connect(p)?)
    }
    /// Over a line that is open already.
    pub fn on(mut s: UnixStream) -> std::io::Result<(Bus, Receiver<Msg>)> {
        s.set_read_timeout(Some(Duration::from_secs(5)))?; let id: String = unsafe { libc::getuid() }.to_string().bytes().map(|b| format!("{b:02x}")).collect(); s.write_all(format!("\0AUTH EXTERNAL {id}\r\n").as_bytes())?; let mut l = vec![]; let mut b = [0u8]; while !l.ends_with(b"\r\n") && l.len() < 512 { s.read_exact(&mut b)?; l.push(b[0]); } if !l.starts_with(b"OK") { return Err(Error::new(ErrorKind::PermissionDenied, "the bus does not know us")); } s.write_all(b"BEGIN\r\n")?; s.set_read_timeout(None)?;
        let (tx, rx) = channel(); let mut bus = Bus { out: Arc::new(Mutex::new((s.try_clone()?, 0))), waits: Default::default(), name: String::new() }; let waits = bus.waits.clone();
        std::thread::spawn(move || { let mut s = std::io::BufReader::new(s); while let Ok(m) = Msg::read(&mut s) { if m.kind == ANSWER || m.kind == FAULT { if let Some(w) = waits.lock().unwrap().remove(&m.to) { let _ = w.send(m); } } else if tx.send(m).is_err() { break; } } let _ = s.get_ref().shutdown(std::net::Shutdown::Both); waits.lock().unwrap().clear(); });
        bus.name = bus.call(DBUS, "/org/freedesktop/DBus", DBUS, "Hello", vec![]).map_err(Error::other)?.first().map_or(String::new(), |v| v.str().into()); Ok((bus, rx))
    }
    pub fn send(&self, m: &Msg) -> std::io::Result<u32> { let mut o = self.out.lock().unwrap(); o.1 += 1; let n = o.1; o.0.write_all(&m.pack(n))?; Ok(n) }
    /// Ask, and wait for the answer.
    pub fn call(&self, dest: &str, path: &str, face: &str, name: &str, body: Vec<V>) -> Result<Vec<V>, String> { self.call_for(dest, path, face, name, body, 5) }
    pub fn call_for(&self, dest: &str, path: &str, face: &str, name: &str, body: Vec<V>, secs: u64) -> Result<Vec<V>, String> {
        let m = Msg { kind: CALL, path: path.into(), face: face.into(), name: name.into(), dest: dest.into(), body, ..Default::default() }; let (tx, rx) = channel();
        // (the number is known before the answer can come: the line is held meanwhile)
        let n = { let mut o = self.out.lock().unwrap(); o.1 += 1; let n = o.1; self.waits.lock().unwrap().insert(n, tx); if let Err(e) = o.0.write_all(&m.pack(n)) { self.waits.lock().unwrap().remove(&n); return Err(e.to_string()); } n };
        match rx.recv_timeout(Duration::from_secs(secs)) { Ok(m) if m.kind == ANSWER => Ok(m.body), Ok(m) => Err(format!("{}: {}", m.fault, m.arg(0).str())), Err(_) => { self.waits.lock().unwrap().remove(&n); Err("no answer".into()) } }
    }
    pub fn answer(&self, m: &Msg, body: Vec<V>) { if !m.quiet { let _ = self.send(&Msg { kind: ANSWER, to: m.serial, dest: m.from.clone(), body, ..Default::default() }); } }
    pub fn refuse(&self, m: &Msg, fault: &str, why: &str) { if !m.quiet { let _ = self.send(&Msg { kind: FAULT, to: m.serial, dest: m.from.clone(), fault: fault.into(), body: vec![why.into()], ..Default::default() }); } }
    pub fn signal(&self, path: &str, face: &str, name: &str, body: Vec<V>) { let _ = self.send(&Msg { kind: SIGNAL, path: path.into(), face: face.into(), name: name.into(), body, ..Default::default() }); }
    pub fn hear(&self, rule: &str) -> Result<(), String> { self.call(DBUS, "/org/freedesktop/DBus", DBUS, "AddMatch", vec![rule.into()]).map(|_| ()) }
    /// Be known by a name; one that has it already gives it up if it lets.
    pub fn be(&self, name: &str) -> bool { self.call(DBUS, "/org/freedesktop/DBus", DBUS, "RequestName", vec![name.into(), V::U(3)]).is_ok_and(|b| matches!(b.first(), Some(V::U(1 | 4)))) }
    pub fn names(&self) -> Vec<String> { self.call(DBUS, "/org/freedesktop/DBus", DBUS, "ListNames", vec![]).ok().and_then(|b| b.into_iter().next()).map_or(vec![], |l| l.list().iter().map(|v| v.str().to_string()).collect()) }
    pub fn owner(&self, name: &str) -> Option<String> { self.call(DBUS, "/org/freedesktop/DBus", DBUS, "GetNameOwner", vec![name.into()]).ok()?.first().map(|v| v.str().to_string()) }
    pub fn all(&self, dest: &str, path: &str, face: &str) -> Option<V> { self.call(dest, path, "org.freedesktop.DBus.Properties", "GetAll", vec![face.into()]).ok()?.into_iter().next() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn there_and_back() {
        let b = vec![V::Y(7), V::S("città".into()), V::T(1 << 40), dict(vec![("a", V::I(-3)), ("l", list(vec!["x".into(), "".into()])), ("deep", dict(vec![("n", V::D(0.5))]))]), V::A("(sa(us))".into(), vec![V::R(vec!["Pictures".into(), V::A("(us)".into(), vec![V::R(vec![V::U(0), "*.png".into()])])])]), V::A("{sv}".into(), vec![]), V::B(true), V::A("y".into(), vec![V::Y(1), V::Y(0)])];
        let m = Msg { kind: CALL, path: "/a/b".into(), face: "x.Y".into(), name: "Do".into(), dest: "x.y".into(), body: b, ..Default::default() }; let p = m.pack(9); let mut r = Msg::read(&mut &p[..]).unwrap(); assert_eq!(r.serial, 9); r.serial = 0; assert_eq!(r, m); assert_eq!(r.arg(3).at("a").unwrap().num(), Some(-3.0)); assert_eq!(r.arg(3).at("deep").unwrap().at("n").unwrap().num(), Some(0.5)); assert_eq!(r.arg(7).bytes(), [1, 0]); assert_eq!(r.arg(99), &V::B(false));
        for i in 0..p.len() { let _ = Msg::read(&mut &p[..i]); let mut q = p.clone(); q[i] ^= 0x5a; let _ = Msg::read(&mut &q[..]); }
    }
    /// A bus of one line, which says hello and answers a call.
    #[test] fn a_call() {
        let (a, mut b) = UnixStream::pair().unwrap(); let t = std::thread::spawn(move || { let mut l = vec![]; let mut c = [0u8]; while !l.ends_with(b"\r\n") { b.read_exact(&mut c).unwrap(); l.push(c[0]); } assert!(l.starts_with(b"\0AUTH EXTERNAL 3")); b.write_all(b"OK 1234\r\n").unwrap(); let mut g = [0u8; 7]; b.read_exact(&mut g).unwrap(); assert_eq!(&g, b"BEGIN\r\n");
            let h = Msg::read(&mut b).unwrap(); assert_eq!(h.name, "Hello"); b.write_all(&Msg { kind: ANSWER, to: h.serial, body: vec![":1.5".into()], ..Default::default() }.pack(1)).unwrap(); b.write_all(&Msg { kind: SIGNAL, path: "/x".into(), face: "f".into(), name: "Moved".into(), ..Default::default() }.pack(2)).unwrap();
            let c = Msg::read(&mut b).unwrap(); b.write_all(&Msg { kind: FAULT, to: c.serial, fault: "no.Way".into(), body: vec!["shut".into()], ..Default::default() }.pack(3)).unwrap(); });
        let (bus, rx) = Bus::on(a).unwrap(); assert_eq!(bus.name, ":1.5"); assert_eq!(rx.recv().unwrap().name, "Moved"); assert_eq!(bus.call("a", "/a", "a.b", "C", vec![]), Err("no.Way: shut".into())); t.join().unwrap(); assert!(rx.recv().is_err());
    }
}

//! A computer is activated once, when it is new, and says every few days that
//! it is still there. What it shows: a key of its own, made here; a little
//! work, so that nobody makes thousands of computers out of nothing; and the
//! numbers its maker has given to its parts, not as they are but as a sum
//! that cannot be turned back. The server alone decides.
use link::net::{ask, Body, Url};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub type Parts = BTreeMap<String, Vec<String>>;
fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
fn unhex(s: &str) -> Option<Vec<u8>> { let s = s.trim(); (s.len() % 2 == 0 && s.is_ascii()).then(|| (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect::<Option<Vec<u8>>>())? }
/// The sum of a number, different for each kind of part.
pub fn sum(kind: &str, n: &str) -> String { use sha2::Digest; hex(&sha2::Sha256::digest(format!("astraOS hardware\0{kind}\0{}", n.trim().to_lowercase()))[..16]) }
/// What makers write when they have written nothing: it is the same on
/// thousands of computers and says nothing about this one.
pub fn empty(n: &str) -> bool {
    let n = n.trim().to_lowercase(); let c: String = n.chars().filter(|c| c.is_ascii_alphanumeric()).collect(); let first = c.chars().next();
    c.len() < 4 || c.chars().all(|x| Some(x) == first) || ["123456789", "0123456789", "03000200040005000006000700080009", "ffffffff", "none", "null", "tobefilled", "defaultstring", "systemserial", "serialnumber", "baseboardserial", "chassisserial", "notspecified", "notapplicable", "notavailable", "invalid", "unknown", "empty", "oem", "xxxx", "123456"].iter().any(|b| c.starts_with(b)) || n.contains("o.e.m")
}
/// The parts of this computer. `root` is "/" but for the tests.
pub fn parts(root: &Path) -> Parts {
    let mut o = Parts::new(); let rd = |p: &str| std::fs::read_to_string(root.join(p)).unwrap_or_default().trim().to_string();
    for (k, f) in [("uuid", "product_uuid"), ("product", "product_serial"), ("board", "board_serial"), ("chassis", "chassis_serial")] { let v = rd(&format!("sys/class/dmi/id/{f}")); if !empty(&v) { o.entry(k.into()).or_default().push(sum(k, &v)); } }
    // the network cards that are built in: those of a USB port come and go
    let mut m = vec![]; for e in std::fs::read_dir(root.join("sys/class/net")).into_iter().flatten().flatten() { let d = e.path(); let Ok(at) = std::fs::canonicalize(d.join("device")) else { continue }; if at.to_string_lossy().contains("usb") { continue; } let a = std::fs::read_to_string(d.join("address")).unwrap_or_default().trim().to_lowercase(); let first = u8::from_str_radix(a.get(..2).unwrap_or("ff"), 16).unwrap_or(255); if a.len() == 17 && first & 3 == 0 && !a.starts_with("00:00:00") { m.push(sum("mac", &a)); } } m.sort(); m.dedup(); if !m.is_empty() { o.insert("mac".into(), m); } o
}
pub fn model(root: &Path) -> String { let rd = |f: &str| std::fs::read_to_string(root.join("sys/class/dmi/id").join(f)).unwrap_or_default().trim().to_string(); let (a, b) = (rd("sys_vendor"), rd("product_name")); if b.is_empty() { a } else if b.starts_with(&a) { b } else { format!("{a} {b}") }.chars().take(80).collect() }
/// A computer inside another one.
pub fn virtual_(model: &str) -> bool { let m = model.to_lowercase(); ["qemu", "kvm", "vmware", "virtualbox", "innotek", "virtual machine", "bochs", "parallels", "xen", "bhyve"].iter().any(|v| m.contains(v)) }

/// Small numbers are tried until the sum begins with so many zeros.
/// (What stands before the number is summed once and not for each: millions are tried.)
pub fn work(nonce: &str, key: &str, bits: u32) -> u64 {
    use sha2::Digest; use std::io::Write; let first = sha2::Sha256::new_with_prefix(format!("{nonce}:{key}:"));
    (0u64..).find(|n| { let mut b = [0u8; 20]; let mut left = &mut b[..]; let _ = write!(left, "{n}"); let k = 20 - left.len(); zeros(&first.clone().chain_update(&b[..k]).finalize(), bits) }).unwrap()
}
pub fn proves(nonce: &str, key: &str, n: u64, bits: u32) -> bool { use sha2::Digest; zeros(&sha2::Sha256::digest(format!("{nonce}:{key}:{n}")), bits) }
fn zeros(h: &[u8], bits: u32) -> bool { u64::from_be_bytes(h[..8].try_into().unwrap()).leading_zeros() >= bits.min(60) }

/// What the server has said, kept for the time without a network.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct State { /// "" (never asked), active, refused
    pub state: String, /// why not: hardware, accounts, evasion, guessing, crowd
    pub why: String, /// until when it is refused, or the pass is good
    pub until: u64, pub pass: String, pub checked: u64, /// who, of the people here, may open the developer options
    pub dev: String, pub id: String, /// the number of the ban, to say that it is wrong
    pub ban: String }
/// Where the key and the last answer are.
pub struct Home(pub PathBuf);
fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
fn write(p: &Path, b: &[u8], mode: u32) -> Result<(), String> { use std::io::Write; use std::os::unix::fs::OpenOptionsExt; if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); } let t = p.with_extension("new"); let _ = std::fs::remove_file(&t); std::fs::OpenOptions::new().write(true).create_new(true).mode(mode).open(&t).and_then(|mut f| { f.write_all(b)?; f.sync_all() }).and_then(|_| std::fs::rename(&t, p)).map_err(|e| e.to_string()) }
impl Home {
    pub fn system() -> Home { Home("/var/lib/astra/device".into()) }
    fn key(&self, fresh: bool) -> Result<ed25519_dalek::SigningKey, String> { let p = self.0.join("key"); if !fresh { if let Some(k) = std::fs::read_to_string(&p).ok().and_then(|t| unhex(&t)?.try_into().ok()) { return Ok(ed25519_dalek::SigningKey::from_bytes(&k)); } } let mut b = [0u8; 32]; getrandom::fill(&mut b).map_err(|e| e.to_string())?; write(&p, hex(&b).as_bytes(), 0o600)?; Ok(ed25519_dalek::SigningKey::from_bytes(&b)) }
    /// (others may read this: the pass goes along with what the person asks the server)
    pub fn state(&self) -> State { std::fs::read(self.0.join("state.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    pub fn keep(&self, s: &State) -> Result<(), String> { write(&self.0.join("state.json"), &serde_json::to_vec(s).unwrap(), 0o644) }
    /// Show this computer to the server at `base`, and keep what it says.
    /// Err: it could not be asked (no network, or the server is not there).
    pub fn activate(&self, base: &str, root: &Path, version: &str) -> Result<State, String> { self.go(base, &parts(root), &model(root), version, false) }
    pub fn go(&self, base: &str, parts: &Parts, model: &str, version: &str, fresh: bool) -> Result<State, String> {
        use ed25519_dalek::Signer; let u = Url::read(base).ok_or("The server address is not valid")?.sub("id"); let key = self.key(fresh)?; let name = hex(key.verifying_key().as_bytes());
        let good = |a: link::net::Answer| -> Result<Value, String> { if a.code == 200 { Ok(a.json()) } else { Err(a.json()["error"].as_str().map_or(format!("The server answers {}", a.code), String::from)) } };
        let q = good(ask(&u, "POST", "/api/device/start", &[], Body::Json(&json!({ "key": name })), None)?)?; let nonce = q["nonce"].as_str().unwrap_or("").to_string(); let bits = q["work"].as_u64().unwrap_or(0) as u32; if bits > 32 { return Err("The server sent an invalid request".into()); }
        let say = json!({ "nonce": nonce, "key": name, "work": work(&nonce, &name, bits), "parts": parts, "model": model, "virtual": virtual_(model), "version": version }).to_string(); let v = good(ask(&u, "POST", "/api/device/activate", &[], Body::Json(&json!({ "say": say, "sig": hex(&key.sign(say.as_bytes()).to_bytes()) })), None)?)?;
        // (a copy of another computer's disk: this one gets a key of its own)
        if v["state"] == "again" { if fresh { return Err("The server sent an invalid response".into()); } return self.go(base, parts, model, version, true); }
        let s = State { checked: now(), ..serde_json::from_value(v).map_err(|_| "The server sent an invalid response")? }; if s.state != "active" && s.state != "refused" { return Err("The server sent an invalid response".into()); } self.keep(&s)?; Ok(s)
    }
}
#[cfg(test)]
mod tests { use super::*;
    #[test] fn numbers_that_say_nothing() { for n in ["", "To be filled by O.E.M.", "Default string", "0000000000", "System Serial Number", "00000000-0000-0000-0000-000000000000", "ffffffff-ffff-ffff-ffff-ffffffffffff", "03000200-0400-0500-0006-000700080009", "123456789", "None", "N/A"] { assert!(empty(n), "{n}"); } for n in ["NBQ0123456789AB", "4c4c4544-0051-3510-8052-b4c04f4d3432", "PF1ABCDE", "MP2-778"] { assert!(!empty(n), "{n}"); } }
    #[test] fn the_first_number_that_proves_it() { let key = "5a".repeat(32); for nonce in ["", "x", &"0123456789abcdef".repeat(2), &"7".repeat(64)] { for bits in [0, 1, 9, 13] { assert_eq!(work(nonce, &key, bits), (0u64..).find(|n| proves(nonce, &key, *n, bits)).unwrap()); } } }
    /// How long it takes: cargo test -p hardware --release -- --ignored --nocapture
    #[test] #[ignore] fn how_fast() { let (nonce, key) = ("0123456789abcdef".repeat(2), "5a".repeat(32)); let t = std::time::Instant::now(); let n = work(&nonce, &key, 21); let a = t.elapsed(); let t = std::time::Instant::now(); let m = (0u64..).find(|n| proves(&nonce, &key, *n, 21)).unwrap(); println!("{n} numbers: {a:?}, summed whole each time: {:?}", t.elapsed()); assert_eq!(n, m); }
    #[test] fn a_little_work() { let n = work("a", "b", 12); assert!(proves("a", "b", n, 12) && !proves("a", "c", n, 12)); assert_ne!(sum("mac", "x"), sum("uuid", "x")); assert_eq!(sum("board", " AB1 "), sum("board", "ab1")); assert!(virtual_("QEMU Standard PC") && !virtual_("ASUSTeK Vivobook")); }
}

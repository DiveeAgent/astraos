//! The keys of a person. The web page (id.astraos.it) and the
//! phone do the same, so what one closes the others open:
//!
//!   master = PBKDF2-HMAC-SHA256(password, salt, rounds)
//!   auth   = HKDF(master, "astra auth")     goes to the server
//!   lid    = HKDF(master, "astra keys")     stays here, and closes the data key
//!   words  = 20 random bytes, base32        the way back; two keys in the same way
//!   box    = nonce (12) + AES-256-GCM, with the name of the thing as its label
use aes_gcm::{aead::{Aead, KeyInit, Payload}, Aes256Gcm};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use sha2::Sha256;

pub const ROUNDS: u32 = 600_000;
pub type Key = [u8; 32];
pub fn random<const N: usize>() -> [u8; N] { let mut b = [0; N]; getrandom::fill(&mut b).expect("random"); b }
pub fn b64(b: &[u8]) -> String { URL_SAFE_NO_PAD.encode(b) }
pub fn unb64(s: &str) -> Option<Vec<u8>> { URL_SAFE_NO_PAD.decode(s).ok() }
pub fn hex(b: &[u8]) -> String { b.iter().map(|b| format!("{b:02x}")).collect() }
pub fn derive(k: &[u8], what: &str) -> Key { let mut o = [0; 32]; hkdf::Hkdf::<Sha256>::new(None, k).expand(what.as_bytes(), &mut o).unwrap(); o }
pub fn close(k: &Key, label: &str, m: &[u8]) -> String { b64(&close_raw(k, label, m)) }
pub fn close_raw(k: &Key, label: &str, m: &[u8]) -> Vec<u8> { let n: [u8; 12] = random(); let mut o = n.to_vec(); o.extend(Aes256Gcm::new(k.into()).encrypt(&n.into(), Payload { msg: m, aad: label.as_bytes() }).unwrap()); o }
/// With a nonce that is said, and put in front.
pub fn seal_raw(k: &Key, n: &[u8; 12], label: &str, m: &[u8]) -> Vec<u8> { let mut o = n.to_vec(); o.extend(Aes256Gcm::new(k.into()).encrypt(n.into(), Payload { msg: m, aad: label.as_bytes() }).unwrap()); o }
pub fn open(k: &Key, label: &str, s: &str) -> Option<Vec<u8>> { open_raw(k, label, &unb64(s)?) }
pub fn open_raw(k: &Key, label: &str, b: &[u8]) -> Option<Vec<u8>> { let n: [u8; 12] = b.get(..12)?.try_into().ok()?; Aes256Gcm::new(k.into()).decrypt(&n.into(), Payload { msg: &b[12..], aad: label.as_bytes() }).ok() }

/// From the password: what the server sees, and what it does not.
pub fn from_word(word: &str, salt: &str, rounds: u32) -> Option<(String, Key)> { let s = unb64(salt)?; let mut m = [0; 32]; pbkdf2::pbkdf2_hmac::<Sha256>(word.as_bytes(), &s, rounds.clamp(100_000, 10_000_000), &mut m); Some((b64(&derive(&m, "astra auth")), derive(&m, "astra keys"))) }
const LETTERS: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
/// The way back, to be written down: eight groups of four, without letters that look alike.
pub fn words(b: &[u8; 20]) -> String { let mut o = String::new(); let (mut n, mut k) = (0u32, 0); for x in b { n = n << 8 | *x as u32; k += 8; while k >= 5 { k -= 5; if o.len() % 5 == 4 { o.push('-'); } o.push(LETTERS[(n >> k & 31) as usize] as char); } } o }
/// Forgives small letters, blanks and lines.
pub fn unwords(s: &str) -> Option<[u8; 20]> { let l: Vec<u32> = s.to_uppercase().bytes().filter(|c| c.is_ascii_alphanumeric()).map(|c| LETTERS.iter().position(|l| *l == c).map(|p| p as u32)).collect::<Option<_>>()?; if l.len() != 32 { return None; } let mut o = [0; 20]; let (mut n, mut k, mut i) = (0u32, 0, 0); for x in l { n = n << 5 | x; k += 5; if k >= 8 { k -= 8; o[i] = (n >> k) as u8; i += 1; } } Some(o) }
pub fn from_words(b: &[u8; 20]) -> (String, Key) { (b64(&derive(b, "astra back auth")), derive(b, "astra back keys")) }

/// Everything a new account needs. The words are only here.
pub struct New { pub salt: String, pub auth: String, pub keys: String, pub back: String, pub back_keys: String, pub words: String, pub key: Key }
pub fn new(word: &str) -> New { let salt = b64(&random::<16>()); let (auth, lid) = from_word(word, &salt, ROUNDS).unwrap(); let key: Key = random(); let w: [u8; 20] = random(); let (back, blid) = from_words(&w); New { salt, auth, keys: close(&lid, "keys", &key), back, back_keys: close(&blid, "keys", &key), words: words(&w), key } }
/// The data key, from the box that the server keeps.
pub fn unlock(lid: &Key, keys: &str) -> Option<Key> { open(lid, "keys", keys)?.try_into().ok() }

#[cfg(test)]
mod tests { use super::*;
    #[test] fn way_back() { for _ in 0..50 { let b: [u8; 20] = random(); let w = words(&b); assert_eq!(w.len(), 39); assert_eq!(unwords(&w.to_lowercase().replace('-', " ")), Some(b)); } assert_eq!(unwords("ABCD"), None); }
    #[test] fn boxes() { let n = new("prova prova"); let (a, lid) = from_word("prova prova", &n.salt, ROUNDS).unwrap(); assert_eq!(a, n.auth); assert_eq!(unlock(&lid, &n.keys), Some(n.key)); let (_, l2) = from_words(&unwords(&n.words).unwrap()); assert_eq!(unlock(&l2, &n.back_keys), Some(n.key)); let c = close(&n.key, "contacts/1", b"ciao"); assert_eq!(open(&n.key, "contacts/1", &c).unwrap(), b"ciao"); assert!(open(&n.key, "contacts/2", &c).is_none()); assert!(open(&n.key, "x", "").is_none()); }
    /// The same numbers are in the web page's test.
    #[test] fn as_the_page_does() { let (a, l) = from_word("Sakura 27", &b64(&[7; 16]), 100_000).unwrap(); assert_eq!((a.as_str(), hex(&l).as_str()), include_str!("same.txt").trim().split_once(' ').unwrap()); }
}

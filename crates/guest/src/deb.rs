//! Packages of Debian and Ubuntu: an archive with two archives in it.
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// The parts of the outer archive: name, where, how long.
fn parts(f: &mut std::fs::File) -> Option<Vec<(String, u64, u64)>> { let end = f.metadata().ok()?.len(); let mut m = [0u8; 8]; f.read_exact(&mut m).ok()?; if &m != b"!<arch>\n" { return None; } let (mut o, mut v) = (8u64, vec![]); while o + 60 <= end && v.len() < 16 { let mut h = [0u8; 60]; f.seek(SeekFrom::Start(o)).ok()?; f.read_exact(&mut h).ok()?; let s = |r: std::ops::Range<usize>| String::from_utf8_lossy(&h[r]).trim().to_string(); let n: u64 = s(48..58).parse().ok()?; v.push((s(0..16).trim_end_matches('/').to_string(), o + 60, n)); o += 60 + n + n % 2; } Some(v) }
/// Reads and says how far it is.
struct Told<'a, R> { r: R, at: u64, of: u64, last: u64, say: &'a mut dyn FnMut(f64) }
impl<R: Read> Read for Told<'_, R> { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { let n = self.r.read(b)?; self.at += n as u64; if self.at - self.last > self.of / 100 { self.last = self.at; (self.say)(self.at as f64 / self.of.max(1) as f64); } Ok(n) } }
/// Opens one of the two, whatever it was packed with.
fn inner<T>(p: &Path, which: &str, say: &mut dyn FnMut(f64), go: impl FnOnce(&mut dyn Read) -> Result<T, String>) -> Result<T, String> {
    let no = || "This package is damaged".to_string(); let mut f = std::fs::File::open(p).map_err(|e| e.to_string())?; let v = parts(&mut f).ok_or_else(no)?; let (n, at, len) = v.into_iter().find(|x| x.0.starts_with(which)).ok_or_else(no)?; f.seek(SeekFrom::Start(at)).map_err(|e| e.to_string())?; let mut r = std::io::BufReader::with_capacity(1 << 16, Told { r: f.take(len), at: 0, of: len, last: 0, say });
    match n.rsplit('.').next().unwrap_or("") {
        "gz" => go(&mut flate2::read::GzDecoder::new(r)), "tar" => go(&mut r), "zst" => go(&mut ruzstd::decoding::StreamingDecoder::new(r).map_err(|_| no())?),
        // (this one gives all at once: it goes through a file that has no name)
        "xz" => { let mut t = nameless()?; { let mut w = std::io::BufWriter::new(&mut t); lzma_rs::xz_decompress(&mut r, &mut w).map_err(|_| no())?; std::io::Write::flush(&mut w).map_err(|e| e.to_string())?; } t.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?; go(&mut std::io::BufReader::new(t)) }
        _ => Err("The format of this package is not supported".into()),
    }
}
fn nameless() -> Result<std::fs::File, String> { let d = crate::home().join(".cache"); let _ = std::fs::create_dir_all(&d); let p = d.join(format!(".astra-guest-{}", std::process::id())); let f = std::fs::OpenOptions::new().read(true).write(true).create_new(true).open(&p).map_err(|e| e.to_string())?; let _ = std::fs::remove_file(&p); Ok(f) }
/// What the package says of itself.
pub fn control(p: &Path) -> Result<HashMap<String, String>, String> {
    inner(p, "control.tar", &mut |_| (), |r| { let mut a = tar::Archive::new(r); for e in a.entries().map_err(|e| e.to_string())? { let mut e = e.map_err(|e| e.to_string())?; if e.path().is_ok_and(|p| p.file_name().is_some_and(|n| n == "control")) { let mut t = String::new(); e.read_to_string(&mut t).map_err(|e| e.to_string())?; let mut m = HashMap::new(); let mut k = String::new(); for l in t.lines() { if l.starts_with(' ') { let v: &mut String = m.entry(k.clone()).or_default(); v.push('\n'); v.push_str(l.trim()); } else if let Some((a, b)) = l.split_once(':') { k = a.to_lowercase(); m.insert(k.clone(), b.trim().to_string()); } } return Ok(m); } } Err("This package contains no description".into()) })
}
/// Its small files that tell more: entries for the menu and icons.
pub fn few(p: &Path, want: impl Fn(&str) -> bool) -> Vec<(String, Vec<u8>)> { inner(p, "data.tar", &mut |_| (), |r| { let mut v = vec![]; let mut a = tar::Archive::new(r); for e in a.entries().map_err(|e| e.to_string())? { let Ok(mut e) = e else { break }; let n = e.path().map(|p| p.to_string_lossy().trim_start_matches("./").to_string()).unwrap_or_default(); if e.header().entry_type().is_file() && e.size() < 4 << 20 && want(&n) { let mut b = vec![]; if e.read_to_end(&mut b).is_ok() { v.push((n, b)); } } } Ok(v) }).unwrap_or_default() }
/// All of it into a folder. (tar never leaves the folder, whatever a name says.)
pub fn unpack(p: &Path, to: &Path, say: &mut dyn FnMut(f64)) -> Result<(), String> { std::fs::create_dir_all(to).map_err(|e| e.to_string())?; inner(p, "data.tar", say, |r| { let mut a = tar::Archive::new(r); a.set_preserve_permissions(false); a.set_overwrite(true); for e in a.entries().map_err(|e| e.to_string())? { let mut e = e.map_err(|_| "This package is damaged".to_string())?; if matches!(e.header().entry_type(), tar::EntryType::Block | tar::EntryType::Char | tar::EntryType::Fifo) { continue; } e.unpack_in(to).map_err(|e| e.to_string())?; } Ok(()) }) }

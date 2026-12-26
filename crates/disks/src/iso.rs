//! What lies beside the system on the stick it was started from: the kernel
//! holds the live system in memory and does not read the stick, so the files
//! in a folder of its ISO 9660 image (with Joliet names) are found here.
use crate::at;
use std::fs::File;

/// A file on the stick: its name, where it begins, how long it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry { pub name: String, pub at: u64, pub size: u64 }
const BLOCK: u64 = 2048;

fn list(f: &File, lba: u64, size: u64) -> Vec<(String, u64, u64, bool)> {
    let size = size.min(1 << 20); let b = at(f, lba * BLOCK, size as usize); let mut v: Vec<(String, u64, u64, bool)> = vec![]; let mut i = 0; let mut more = false;
    while i < b.len() {
        let n = b[i] as usize; if n == 0 { i = (i / BLOCK as usize + 1) * BLOCK as usize; continue; } if n < 34 || i + n > b.len() { break; }
        let r = &b[i..i + n]; i += n; let u = |k: usize| u32::from_le_bytes(r[k..k + 4].try_into().unwrap()) as u64; let l = r[32] as usize; if 33 + l > n { break; } if l == 1 && r[33] < 2 { continue; }
        let name: String = char::decode_utf16(r[33..33 + l].chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]]))).map(|c| c.unwrap_or('?')).collect(); let name = name.split(';').next().unwrap_or("").to_string();
        // (a file above 4 GiB is several entries, one after the other)
        if more { if let Some(x) = v.last_mut() { x.2 += u(10); } } else { v.push((name, u(2), u(10), r[25] & 2 != 0)); } more = r[25] & 0x80 != 0;
    } v
}
/// The files of a folder at the top of the stick. None: this is no such stick.
pub fn folder(f: &File, label: &str, name: &str) -> Option<Vec<Entry>> {
    let first = at(f, 16 * BLOCK, BLOCK as usize); if &first[1..6] != b"CD001" || String::from_utf8_lossy(&first[40..72]).trim() != label { return None; }
    let root = (17..32).map(|n| at(f, n * BLOCK, BLOCK as usize)).take_while(|b| &b[1..6] == b"CD001" && b[0] != 255).find(|b| b[0] == 2 && b[88] == 0x25 && b[89] == 0x2f)?;
    let u = |k: usize| u32::from_le_bytes(root[k..k + 4].try_into().unwrap()) as u64; let Some(d) = list(f, u(158), u(166)).into_iter().find(|e| e.3 && e.0 == name) else { return Some(vec![]) };
    Some(list(f, d.1, d.2).into_iter().filter(|e| !e.3).map(|e| Entry { name: e.0, at: e.1 * BLOCK, size: e.2 }).collect())
}

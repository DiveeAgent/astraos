//! Which libraries a program for Linux asks for.
use std::os::unix::fs::FileExt;
use std::path::Path;

pub fn needs(p: &Path) -> Vec<String> { list(p).unwrap_or_default() }
fn list(p: &Path) -> Option<Vec<String>> {
    let f = std::fs::File::open(p).ok()?; let mut h = [0u8; 64]; f.read_exact_at(&mut h, 0).ok()?; if &h[..6] != b"\x7fELF\x02\x01" { return None; } let q = |b: &[u8], o: usize| u64::from_le_bytes(b[o..o + 8].try_into().unwrap()); let n = u16::from_le_bytes([h[56], h[57]]) as usize; let mut ph = vec![0u8; (n * 56).min(56 * 64)]; f.read_exact_at(&mut ph, q(&h, 32)).ok()?;
    let seg: Vec<(u32, u64, u64, u64)> = ph.chunks(56).map(|c| (u32::from_le_bytes(c[..4].try_into().unwrap()), q(c, 8), q(c, 16), q(c, 32))).collect(); let at = |v: u64| seg.iter().find(|s| s.0 == 1 && v >= s.2 && v < s.2 + s.3).map(|s| v - s.2 + s.1);
    let d = seg.iter().find(|s| s.0 == 2)?; let mut b = vec![0u8; d.3.min(1 << 16) as usize & !15]; f.read_exact_at(&mut b, d.1).ok()?; let e: Vec<(u64, u64)> = b.chunks(16).map(|c| (q(c, 0), q(c, 8))).take_while(|e| e.0 != 0).collect(); let get = |k| e.iter().find(|x| x.0 == k).map(|x| x.1); let (s, l) = (at(get(5)?)?, get(10)?.min(1 << 24)); let mut t = vec![0u8; l as usize]; f.read_exact_at(&mut t, s).ok()?;
    Some(e.iter().filter(|x| x.0 == 1).filter_map(|x| { let r = t.get(x.1 as usize..)?; Some(String::from_utf8_lossy(&r[..r.iter().position(|c| *c == 0)?]).into_owned()) }).collect())
}

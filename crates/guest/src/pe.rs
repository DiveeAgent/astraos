//! What a program for Windows says of itself: its name, who made it, its icon.
use std::collections::HashMap;

fn u16_(d: &[u8], o: usize) -> usize { d.get(o..o + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as usize) }
fn u32_(d: &[u8], o: usize) -> usize { d.get(o..o + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize) }
#[derive(Default, Debug)]
pub struct Pe { pub bits: u32, pub console: bool, pub words: HashMap<String, String>, pub icon: Option<Vec<u8>> }

/// `d` is the start of the file, with all of its resources if they are near.
pub fn read(d: &[u8]) -> Option<Pe> {
    if d.get(..2)? != b"MZ" { return None; } let p = u32_(d, 0x3c); if d.get(p..p + 4)? != b"PE\0\0" { return None; }
    let machine = u16_(d, p + 4); let n = u16_(d, p + 6); let opt = u16_(d, p + 20); let o = p + 24; let wide = u16_(d, o) == 0x20b; let mut out = Pe { bits: match machine { 0x8664 => 64, 0x14c => 32, _ => 0 }, console: u16_(d, o + 68) == 3, ..Default::default() };
    let dir = o + if wide { 112 } else { 96 }; let rva = u32_(d, dir + 16); if rva == 0 { return Some(out); }
    let secs: Vec<(usize, usize, usize)> = (0..n.min(96)).map(|i| { let s = o + opt + i * 40; (u32_(d, s + 12), u32_(d, s + 16).max(u32_(d, s + 8)), u32_(d, s + 20)) }).collect(); let at = |r: usize| secs.iter().find(|s| r >= s.0 && r < s.0 + s.1).map(|s| r - s.0 + s.2); let Some(base) = at(rva) else { return Some(out) };
    // the tree of resources: kind → name → language → where
    let list = |off: usize| -> Vec<(usize, usize)> { let t = base + off; let k = u16_(d, t + 12) + u16_(d, t + 14); (0..k.min(4096)).map(|i| (u32_(d, t + 16 + i * 8), u32_(d, t + 20 + i * 8))).collect() }; const DIR: usize = 0x8000_0000;
    let leaf = |mut e: usize| -> Option<&[u8]> { for _ in 0..4 { if e & DIR == 0 { let (r, l) = (u32_(d, base + e), u32_(d, base + e + 4)); let a = at(r)?; return d.get(a..a + l); } e = list(e & !DIR).first()?.1; } None };
    let kind = |k: usize| list(0).into_iter().find(|e| e.0 == k && e.1 & DIR != 0).map_or(vec![], |e| list(e.1 & !DIR));
    if let Some(v) = kind(16).first().and_then(|e| leaf(e.1)) { version(v, &mut out.words); }
    if let Some(g) = kind(14).first().and_then(|e| leaf(e.1)) { let all = kind(3); let mut l: Vec<(usize, usize, usize)> = (0..u16_(g, 4).min(64)).map(|i| { let e = 6 + i * 14; let w = match g.get(e) { Some(0) | None => 256, Some(w) => *w as usize }; (w, u16_(g, e + 6), u16_(g, e + 12)) }).collect(); l.sort_by_key(|x| (x.0, x.1)); for x in l.iter().rev() { if let Some(b) = all.iter().find(|e| e.0 == x.2).and_then(|e| leaf(e.1)) { out.icon = if b.starts_with(b"\x89PNG") { Some(b.to_vec()) } else { dib(b) }; if out.icon.is_some() { break; } } } }
    Some(out)
}
fn wide(d: &[u8], mut o: usize) -> (String, usize) { let mut v = vec![]; while o + 1 < d.len() { let c = u16_(d, o) as u16; o += 2; if c == 0 { break; } v.push(c); } (String::from_utf16_lossy(&v), o) }
/// VS_VERSIONINFO: blocks in blocks, each with a length, a name and a value.
fn version(d: &[u8], out: &mut HashMap<String, String>) {
    fn walk(d: &[u8], mut o: usize, end: usize, deep: u32, out: &mut HashMap<String, String>) {
        while o + 6 < end && deep < 5 { let len = u16_(d, o); let vl = u16_(d, o + 2); let kind = u16_(d, o + 4); if len < 6 { return; } let stop = (o + len).min(end); let (k, a) = wide(d, o + 6); let a = (a + 3) & !3;
            if deep == 3 { if kind == 1 && vl > 0 { let v = wide(d, a).0.trim().to_string(); if !v.is_empty() { out.entry(k).or_insert(v); } } } else { walk(d, (a + if kind == 0 { vl } else { vl * 2 } + 3) & !3, stop, deep + 1, out); }
            o = (o + len + 3) & !3; }
    }
    walk(d, 0, d.len(), 0, out);
}
/// An icon of old: rows from below, a palette perhaps, and a mask.
fn dib(d: &[u8]) -> Option<Vec<u8>> {
    let head = u32_(d, 0); let (w, h) = (u32_(d, 4), u32_(d, 8) / 2); let bpp = u16_(d, 14); if w == 0 || h == 0 || w > 1024 || h > 1024 || head < 40 || !matches!(bpp, 1 | 4 | 8 | 24 | 32) { return None; } let used = u32_(d, 32); let pal = if bpp <= 8 { if used == 0 { 1 << bpp } else { used } } else { 0 };
    let px = head + pal * 4; let row = (w * bpp).div_ceil(32) * 4; let mask = px + row * h; let mrow = w.div_ceil(32) * 4; let mut out = vec![0u8; w * h * 4]; let mut any = false;
    for y in 0..h { for x in 0..w { let r = px + (h - 1 - y) * row; let c = match bpp { 32 => { let o = r + x * 4; d.get(o..o + 4)?.to_vec() } 24 => { let o = r + x * 3; let s = d.get(o..o + 3)?; vec![s[0], s[1], s[2], 255] } b => { let v = *d.get(r + x * b / 8)? as usize; let i = v >> (8 - b - x * b % 8) & ((1 << b) - 1); let o = head + i * 4; let s = d.get(o..o + 3)?; vec![s[0], s[1], s[2], 255] } }; let k = (y * w + x) * 4; out[k] = c[2]; out[k + 1] = c[1]; out[k + 2] = c[0]; out[k + 3] = c[3]; any |= bpp == 32 && c[3] != 0; } }
    if !any { for y in 0..h { for x in 0..w { let m = d.get(mask + (h - 1 - y) * mrow + x / 8).is_some_and(|b| b >> (7 - x % 8) & 1 == 1); out[(y * w + x) * 4 + 3] = if m { 0 } else { 255 }; } } }
    Some(png(w as u32, h as u32, &out))
}
pub fn png(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    use std::io::Write; let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default()); for y in 0..h as usize { let r = w as usize * 4; let _ = z.write_all(&[0]); let _ = z.write_all(&rgba[y * r..(y + 1) * r]); } let z = z.finish().unwrap_or_default();
    let mut o = b"\x89PNG\r\n\x1a\n".to_vec(); let mut part = |k: &[u8; 4], d: &[u8]| { o.extend((d.len() as u32).to_be_bytes()); let mut c = flate2::Crc::new(); c.update(k); c.update(d); o.extend(k); o.extend(d); o.extend(c.sum().to_be_bytes()); }; let mut head = vec![]; head.extend(w.to_be_bytes()); head.extend(h.to_be_bytes()); head.extend([8, 6, 0, 0, 0]); part(b"IHDR", &head); part(b"IDAT", &z); part(b"IEND", &[]); o
}

#[cfg(test)]
mod tests { use super::*;
    /// A block as in VS_VERSIONINFO: length, length of the value, kind, name, value, children.
    fn block(k: &str, text: bool, v: &[u8], sub: &[Vec<u8>]) -> Vec<u8> { let fill = |b: &mut Vec<u8>| while b.len() % 4 != 0 { b.push(0) }; let mut b = vec![0, 0]; b.extend(((if text { v.len() / 2 } else { v.len() }) as u16).to_le_bytes()); b.extend((text as u16).to_le_bytes()); b.extend(k.encode_utf16().chain([0]).flat_map(u16::to_le_bytes)); fill(&mut b); b.extend(v); for s in sub { fill(&mut b); b.extend(s); } let n = b.len() as u16; b[..2].copy_from_slice(&n.to_le_bytes()); b }
    fn w(s: &str) -> Vec<u8> { s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect() }
    #[test] fn who_made_it() { let t = block("040904b0", true, &[], &[block("CompanyName", true, &w("Someone Ltd"), &[]), block("ProductName", true, &w("A Thing"), &[]), block("FileDescription", true, &w("Thing Setup"), &[])]); let d = block("VS_VERSION_INFO", false, &[7; 52], &[block("StringFileInfo", true, &[], &[t]), block("VarFileInfo", true, &[], &[])]); let mut m = HashMap::new(); version(&d, &mut m); assert_eq!((m["CompanyName"].as_str(), m["ProductName"].as_str(), m["FileDescription"].as_str()), ("Someone Ltd", "A Thing", "Thing Setup")); }
    #[test] fn an_old_icon() { let mut d = vec![0u8; 40]; d[0] = 40; d[4] = 2; d[8] = 4; d[14] = 24; d.extend([1, 2, 3, 4, 5, 6, 0, 0, 7, 8, 9, 10, 11, 12, 0, 0]); d.extend([0, 0, 0, 0, 0x80, 0, 0, 0]); assert!(dib(&d).unwrap().starts_with(b"\x89PNG")); assert!(dib(&d[..50]).is_none()); assert!(read(b"MZ").is_none()); assert!(read(&[0u8; 9]).is_none()); }
}

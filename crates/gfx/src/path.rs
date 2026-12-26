//! Outlines: letters, symbols, arcs, lines. Filled with exact coverage.
use crate::geom::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg { M(f32, f32), L(f32, f32), Q(f32, f32, f32, f32), C(f32, f32, f32, f32, f32, f32), Z }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path(pub Vec<Seg>);

/// x' = a x + c y + e, y' = b x + d y + f
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Xf { pub a: f32, pub b: f32, pub c: f32, pub d: f32, pub e: f32, pub f: f32 }
impl Xf {
    pub const ONE: Xf = Xf { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: 0.0 };
    pub fn new(s: f32, x: f32, y: f32) -> Xf { Xf { a: s, b: 0.0, c: 0.0, d: s, e: x, f: y } }
    pub fn turn(r: f32) -> Xf { let (s, c) = r.sin_cos(); Xf { a: c, b: s, c: -s, d: c, e: 0.0, f: 0.0 } }
    pub fn at(&self, x: f32, y: f32) -> (f32, f32) { (self.a * x + self.c * y + self.e, self.b * x + self.d * y + self.f) }
    /// First `o`, then `self`.
    pub fn then(&self, o: &Xf) -> Xf {
        Xf { a: self.a * o.a + self.c * o.b, b: self.b * o.a + self.d * o.b, c: self.a * o.c + self.c * o.d, d: self.b * o.c + self.d * o.d, e: self.a * o.e + self.c * o.f + self.e, f: self.b * o.e + self.d * o.f + self.f }
    }
    pub fn back(&self) -> Option<Xf> {
        let k = self.a * self.d - self.b * self.c; if k.abs() < 1e-9 { return None; }
        let (a, b, c, d) = (self.d / k, -self.b / k, -self.c / k, self.a / k);
        Some(Xf { a, b, c, d, e: -(a * self.e + c * self.f), f: -(b * self.e + d * self.f) })
    }
    pub fn size(&self) -> f32 { (self.a * self.d - self.b * self.c).abs().sqrt() }
}

impl Path {
    pub fn new() -> Path { Path::default() }
    pub fn go(&mut self, x: f32, y: f32) -> &mut Self { self.0.push(Seg::M(x, y)); self }
    pub fn line(&mut self, x: f32, y: f32) -> &mut Self { self.0.push(Seg::L(x, y)); self }
    pub fn quad(&mut self, a: f32, b: f32, x: f32, y: f32) -> &mut Self { self.0.push(Seg::Q(a, b, x, y)); self }
    pub fn cubic(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) -> &mut Self { self.0.push(Seg::C(a, b, c, d, x, y)); self }
    pub fn close(&mut self) -> &mut Self { self.0.push(Seg::Z); self }
    /// Part of a circle, from angle `a` to `b` (0: three o'clock, clockwise).
    pub fn arc(&mut self, cx: f32, cy: f32, r: f32, a: f32, b: f32) -> &mut Self {
        let n = (((b - a).abs() / 0.8).ceil() as usize).max(1); let d = (b - a) / n as f32; let k = 4.0 / 3.0 * (d / 4.0).tan();
        for i in 0..n {
            let (s0, c0) = (a + d * i as f32).sin_cos(); let (s1, c1) = (a + d * (i + 1) as f32).sin_cos();
            let p = (cx + r * c0, cy + r * s0);
            if i == 0 { if self.0.is_empty() || matches!(self.0.last(), Some(Seg::Z)) { self.go(p.0, p.1); } else { self.line(p.0, p.1); } }
            self.cubic(p.0 - k * r * s0, p.1 + k * r * c0, cx + r * c1 + k * r * s1, cy + r * s1 - k * r * c1, cx + r * c1, cy + r * s1);
        }
        self
    }
    pub fn circle(cx: f32, cy: f32, r: f32) -> Path { let mut p = Path::new(); p.arc(cx, cy, r, 0.0, std::f32::consts::TAU).close(); p }
    /// The `d` of an SVG path.
    pub fn svg(d: &str) -> Path {
        let mut p = Path::new(); let b = d.as_bytes(); let mut i = 0;
        let (mut x, mut y, mut sx, mut sy, mut cx, mut cy, mut last) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, b' ');
        let mut cmd = b' ';
        fn num(b: &[u8], i: &mut usize, flag: bool) -> Option<f32> {
            while *i < b.len() && matches!(b[*i], b' ' | b',' | b'\n' | b'\t' | b'\r') { *i += 1; }
            let s = *i; if s >= b.len() { return None; }
            if flag { *i += 1; return Some((b[s] == b'1') as u8 as f32); }
            if matches!(b[*i], b'-' | b'+') { *i += 1; }
            let mut dot = false;
            while *i < b.len() { match b[*i] { b'0'..=b'9' => {} b'.' if !dot => dot = true, b'e' | b'E' => { if matches!(b.get(*i + 1), Some(b'-' | b'+')) { *i += 1; } } _ => break } *i += 1; }
            std::str::from_utf8(&b[s..*i]).ok()?.parse().ok()
        }
        loop {
            while i < b.len() && matches!(b[i], b' ' | b',' | b'\n' | b'\t' | b'\r') { i += 1; }
            if i >= b.len() { break; }
            if b[i].is_ascii_alphabetic() { cmd = b[i]; i += 1; } else if cmd == b'M' { cmd = b'L'; } else if cmd == b'm' { cmd = b'l'; }
            let rel = cmd.is_ascii_lowercase(); let (ox, oy) = if rel { (x, y) } else { (0.0, 0.0) };
            let mut n = |f: bool| num(b, &mut i, f);
            let mut go = || -> Option<()> {
                match cmd.to_ascii_uppercase() {
                    b'M' => { x = ox + n(false)?; y = oy + n(false)?; (sx, sy) = (x, y); p.go(x, y); }
                    b'L' => { x = ox + n(false)?; y = oy + n(false)?; p.line(x, y); }
                    b'H' => { x = ox + n(false)?; p.line(x, y); }
                    b'V' => { y = oy + n(false)?; p.line(x, y); }
                    b'C' => { let v = [n(false)?, n(false)?, n(false)?, n(false)?, n(false)?, n(false)?]; p.cubic(ox + v[0], oy + v[1], ox + v[2], oy + v[3], ox + v[4], oy + v[5]); (cx, cy, x, y) = (ox + v[2], oy + v[3], ox + v[4], oy + v[5]); }
                    b'S' => { let v = [n(false)?, n(false)?, n(false)?, n(false)?]; let (a, c) = if matches!(last, b'C' | b'S') { (2.0 * x - cx, 2.0 * y - cy) } else { (x, y) }; p.cubic(a, c, ox + v[0], oy + v[1], ox + v[2], oy + v[3]); (cx, cy, x, y) = (ox + v[0], oy + v[1], ox + v[2], oy + v[3]); }
                    b'Q' => { let v = [n(false)?, n(false)?, n(false)?, n(false)?]; p.quad(ox + v[0], oy + v[1], ox + v[2], oy + v[3]); (cx, cy, x, y) = (ox + v[0], oy + v[1], ox + v[2], oy + v[3]); }
                    b'T' => { let v = [n(false)?, n(false)?]; let (a, c) = if matches!(last, b'Q' | b'T') { (2.0 * x - cx, 2.0 * y - cy) } else { (x, y) }; p.quad(a, c, ox + v[0], oy + v[1]); (cx, cy, x, y) = (a, c, ox + v[0], oy + v[1]); }
                    b'A' => { let v = [n(false)?, n(false)?, n(false)?, n(true)?, n(true)?, n(false)?, n(false)?]; let to = (ox + v[5], oy + v[6]); p.ellipse_to((x, y), v[0], v[1], v[2], v[3] != 0.0, v[4] != 0.0, to); (x, y) = to; }
                    b'Z' => { p.close(); (x, y) = (sx, sy); }
                    _ => return None,
                }
                Some(())
            };
            if go().is_none() { break; }
            last = cmd.to_ascii_uppercase();
            if last == b'Z' { cmd = b' '; }
        }
        p
    }
    fn ellipse_to(&mut self, from: (f32, f32), rx: f32, ry: f32, rot: f32, large: bool, sweep: bool, to: (f32, f32)) {
        if rx == 0.0 || ry == 0.0 || from == to { self.line(to.0, to.1); return; }
        let (mut rx, mut ry, (sf, cf)) = (rx.abs(), ry.abs(), rot.to_radians().sin_cos());
        let (dx, dy) = ((from.0 - to.0) / 2.0, (from.1 - to.1) / 2.0);
        let (x1, y1) = (cf * dx + sf * dy, -sf * dx + cf * dy);
        let l = (x1 / rx).powi(2) + (y1 / ry).powi(2); if l > 1.0 { rx *= l.sqrt(); ry *= l.sqrt(); }
        let q = ((rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1) / (rx * rx * y1 * y1 + ry * ry * x1 * x1)).max(0.0).sqrt() * if large == sweep { -1.0 } else { 1.0 };
        let (cx1, cy1) = (q * rx * y1 / ry, -q * ry * x1 / rx);
        let c = (cf * cx1 - sf * cy1 + (from.0 + to.0) / 2.0, sf * cx1 + cf * cy1 + (from.1 + to.1) / 2.0);
        let a0 = ((y1 - cy1) / ry).atan2((x1 - cx1) / rx); let a1 = ((-y1 - cy1) / ry).atan2((-x1 - cx1) / rx);
        let mut d = a1 - a0; let tau = std::f32::consts::TAU; if sweep && d < 0.0 { d += tau; } if !sweep && d > 0.0 { d -= tau; }
        let mut u = Path::new(); u.arc(0.0, 0.0, 1.0, a0, a0 + d);
        let x = Xf { a: cf * rx, b: sf * rx, c: -sf * ry, d: cf * ry, e: c.0, f: c.1 };
        self.0.extend(u.map(&x).0.into_iter().skip(1));
    }
    pub fn map(&self, m: &Xf) -> Path {
        Path(self.0.iter().map(|s| match *s {
            Seg::M(x, y) => { let p = m.at(x, y); Seg::M(p.0, p.1) }
            Seg::L(x, y) => { let p = m.at(x, y); Seg::L(p.0, p.1) }
            Seg::Q(a, b, x, y) => { let (q, p) = (m.at(a, b), m.at(x, y)); Seg::Q(q.0, q.1, p.0, p.1) }
            Seg::C(a, b, c, d, x, y) => { let (q, r, p) = (m.at(a, b), m.at(c, d), m.at(x, y)); Seg::C(q.0, q.1, r.0, r.1, p.0, p.1) }
            Seg::Z => Seg::Z,
        }).collect())
    }
    /// As straight pieces, one list for each part; with whether it is closed.
    pub fn flat(&self) -> Vec<(Vec<(f32, f32)>, bool)> {
        let mut out: Vec<(Vec<(f32, f32)>, bool)> = Vec::new(); let mut cur: Vec<(f32, f32)> = Vec::new();
        for s in &self.0 {
            let p = cur.last().copied().unwrap_or((0.0, 0.0));
            match *s {
                Seg::M(x, y) => { if cur.len() > 1 { out.push((std::mem::take(&mut cur), false)); } cur.clear(); cur.push((x, y)); }
                Seg::L(x, y) => { if cur.is_empty() { cur.push(p); } cur.push((x, y)); }
                Seg::Q(a, b, x, y) => {
                    let dd = ((p.0 - 2.0 * a + x).abs() + (p.1 - 2.0 * b + y).abs()) * 0.25; let n = ((dd / 0.05).sqrt().ceil() as usize).clamp(1, 40);
                    for i in 1..=n { let t = i as f32 / n as f32; let u = 1.0 - t; cur.push((u * u * p.0 + 2.0 * u * t * a + t * t * x, u * u * p.1 + 2.0 * u * t * b + t * t * y)); }
                }
                Seg::C(a, b, c, d, x, y) => {
                    let dd = ((p.0 - 2.0 * a + c).abs() + (p.1 - 2.0 * b + d).abs()).max((a - 2.0 * c + x).abs() + (b - 2.0 * d + y).abs()) * 0.75; let n = ((dd / 0.05).sqrt().ceil() as usize).clamp(1, 60);
                    for i in 1..=n { let t = i as f32 / n as f32; let u = 1.0 - t; let k = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t); cur.push((k.0 * p.0 + k.1 * a + k.2 * c + k.3 * x, k.0 * p.1 + k.1 * b + k.2 * d + k.3 * y)); }
                }
                Seg::Z => { if cur.len() > 1 { let f = cur[0]; out.push((std::mem::take(&mut cur), true)); cur.push(f); } }
            }
        }
        if cur.len() > 1 { out.push((cur, false)); }
        out
    }
    /// A line of this width along the path, with round ends; `upto`: only this
    /// share of its length (a line that is being drawn).
    pub fn stroke(&self, w: f32, upto: f32) -> Path {
        let (h, mut o) = (w / 2.0, Path::new());
        let parts = self.flat();
        let len = |v: &Vec<(f32, f32)>, z: bool| { let mut l: f32 = v.windows(2).map(|p| (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1)).sum(); if z { let (a, b) = (v[0], v[v.len() - 1]); l += (a.0 - b.0).hypot(a.1 - b.1); } l };
        let mut left = parts.iter().map(|(v, z)| len(v, *z)).sum::<f32>() * upto.clamp(0.0, 1.0);
        for (v, closed) in &parts {
            let mut pts = v.clone(); if *closed { pts.push(v[0]); }
            pts.dedup_by(|a, b| (a.0 - b.0).hypot(a.1 - b.1) < 1e-4); if pts.len() < 2 { continue; }
            let way: Vec<(f32, f32)> = pts.windows(2).map(|p| { let l = (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1); ((p[1].0 - p[0].0) / l, (p[1].1 - p[0].1) / l) }).collect();
            // the edge at a slight bend is shared by both pieces; at a sharp one there is a disc
            let slight = |i: usize| i > 0 && i < way.len() && way[i - 1].0 * way[i].0 + way[i - 1].1 * way[i].1 > 0.9;
            let edge = |i: usize, own: (f32, f32)| if slight(i) { let (a, b) = (way[i - 1], way[i]); let (x, y) = (a.0 + b.0, a.1 + b.1); let l = x.hypot(y); let k = h / (0.5 * l); (-y / l * k, x / l * k) } else { (-own.1 * h, own.0 * h) };
            for (i, p) in pts.windows(2).enumerate() {
                if left <= 0.0 { break; }
                let (a, mut b, d) = (p[0], p[1], way[i]); let l = (b.0 - a.0).hypot(b.1 - a.1); let cut = l > left;
                if cut { let k = left / l; b = (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k); } left -= l;
                let (n, m) = (edge(i, d), if cut { (-d.1 * h, d.0 * h) } else { edge(i + 1, d) });
                o.go(a.0 - n.0, a.1 - n.1).line(b.0 - m.0, b.1 - m.1).line(b.0 + m.0, b.1 + m.1).line(a.0 + n.0, a.1 + n.1).close();
                if !slight(i) { o.0.extend(Path::circle(a.0, a.1, h).0); }
                if cut || i + 2 == pts.len() { o.0.extend(Path::circle(b.0, b.1, h).0); }
            }
        }
        o
    }
    pub fn bounds(&self) -> Rect {
        let (mut a, mut b) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
        let mut p = |x: f32, y: f32| { a = (a.0.min(x), a.1.min(y)); b = (b.0.max(x), b.1.max(y)); };
        for s in &self.0 { match *s { Seg::M(x, y) | Seg::L(x, y) => p(x, y), Seg::Q(c, d, x, y) => { p(c, d); p(x, y) } Seg::C(c, d, e, f, x, y) => { p(c, d); p(e, f); p(x, y) } Seg::Z => {} } }
        if a.0 > b.0 { return Rect::default(); }
        rect(a.0, a.1, b.0 - a.0, b.1 - a.1)
    }
    /// Filled: a mask of coverage.
    pub fn fill(&self) -> Mask { self.fill_in(None) }
    pub fn fill_in(&self, within: Option<IRect>) -> Mask {
        let mut r = self.bounds().out(); if let Some(i) = within { r = r.and(&i); }
        if r.is_empty() || r.area() > 1 << 25 { return Mask::default(); }
        let (w, h) = (r.w() as usize, r.h() as usize);
        let mut acc = vec![0f32; (w + 2) * h];
        for (v, _) in self.flat() { for i in 0..v.len() { let (a, b) = (v[i], v[(i + 1) % v.len()]); edge(&mut acc, w, h, (a.0 - r.x0 as f32, a.1 - r.y0 as f32), (b.0 - r.x0 as f32, b.1 - r.y0 as f32)); } }
        let mut a = vec![0u8; w * h];
        for y in 0..h { let mut s = 0.0f32; for x in 0..w { s += acc[y * (w + 2) + x]; a[y * w + x] = (s.abs().min(1.0) * 255.0 + 0.5) as u8; } }
        Mask { x: r.x0, y: r.y0, w: w as i32, h: h as i32, a }
    }
}

/// The signed area to the right of an edge, row by row.
fn edge(acc: &mut [f32], w: usize, h: usize, a: (f32, f32), b: (f32, f32)) {
    if a.1 == b.1 { return; }
    let (dir, a, b) = if a.1 < b.1 { (1.0, a, b) } else { (-1.0, b, a) };
    let k = (b.0 - a.0) / (b.1 - a.1);
    let mut x = a.0; if a.1 < 0.0 { x -= a.1 * k; }
    let most = w as f32;
    for y in (a.1.max(0.0) as usize)..h.min(b.1.max(0.0).ceil() as usize) {
        let row = &mut acc[y * (w + 2)..(y + 1) * (w + 2)];
        let dy = ((y + 1) as f32).min(b.1) - (y as f32).max(a.1); if dy <= 0.0 { continue; }
        let xn = x + k * dy; let d = dy * dir;
        let (x0, x1) = if x < xn { (x, xn) } else { (xn, x) };
        x = xn;
        let (x0, x1) = (x0.clamp(0.0, most), x1.clamp(0.0, most));
        let (f, i0) = (x0.floor(), x0 as usize); let c = x1.ceil(); let i1 = c as usize;
        if i1 <= i0 + 1 { let m = 0.5 * (x0 + x1) - f; row[i0] += d - d * m; row[i0 + 1] += d * m; }
        else {
            let s = 1.0 / (x1 - x0); let x0f = x0 - f; let a0 = 0.5 * s * (1.0 - x0f) * (1.0 - x0f); let x1f = x1 - c + 1.0; let am = 0.5 * s * x1f * x1f;
            row[i0] += d * a0;
            if i1 == i0 + 2 { row[i0 + 1] += d * (1.0 - a0 - am); }
            else { let a1 = s * (1.5 - x0f); row[i0 + 1] += d * (a1 - a0); for xi in i0 + 2..i1 - 1 { row[xi] += d * s; } let a2 = a1 + (i1 - i0 - 3) as f32 * s; row[i1 - 1] += d * (1.0 - a2 - am); }
            row[i1] += d * am;
        }
    }
}

/// How much of each pixel is covered.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mask { pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub a: Vec<u8> }
impl Mask { pub fn rect(&self) -> IRect { irect(self.x, self.y, self.x + self.w, self.y + self.h) } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn area_is_exact() {
        let mut p = Path::new(); p.go(1.25, 1.5).line(7.75, 1.5).line(7.75, 6.25).line(1.25, 6.25).close();
        let s: u32 = p.fill().a.iter().map(|v| *v as u32).sum(); assert!((s as f32 / 255.0 - 6.5 * 4.75).abs() < 0.15);
        let s: u32 = Path::circle(20.3, 20.7, 15.0).fill().a.iter().map(|v| *v as u32).sum(); assert!((s as f32 / 255.0 - 706.86).abs() < 2.5, "{}", s as f32 / 255.0);
    }
    #[test]
    fn reads_svg() { let p = Path::svg("M144,204a16,16,0,1,1-16-16A16,16,0,0,1,144,204Z"); let b = p.bounds(); assert!((b.w - 32.0).abs() < 0.5 && (b.h - 32.0).abs() < 0.5, "{b:?}"); }
}

//! A greeting written by hand, one line from the first letter to the last.
use gfx::{Path, Xf};

type P = (f32, f32, bool);
/// Letters: how far to the next one, the places the pen goes through (true: it turns there, or
/// goes back on its way), a dot (1) or an accent (2) and where it stands. Up is positive, a small
/// letter is 1 high. The curve through the places is worked out below, over the whole word.
fn letter(c: char) -> Option<(f32, &'static [P], u8, f32)> {
    Some(match c {
        'h' => (1.50, &[(0.52, 1.16, false), (0.68, 1.86, false), (0.48, 2.28, false), (0.25, 1.90, false), (0.16, 1.00, false), (0.12, 0.00, true), (0.28, 0.62, false), (0.66, 1.00, false), (0.96, 0.70, false), (0.93, 0.26, false), (1.14, 0.00, false)], 0, 0.00),
        'e' => (1.00, &[(0.36, 0.40, false), (0.72, 0.76, false), (0.46, 1.02, false), (0.12, 0.52, false), (0.48, 0.00, false)], 0, 0.00),
        'l' => (0.86, &[(0.50, 1.16, false), (0.62, 1.86, false), (0.42, 2.28, false), (0.19, 1.86, false), (0.12, 0.90, false), (0.17, 0.24, false), (0.42, 0.00, false)], 0, 0.00),
        'o' => (1.40, &[(0.12, 0.66, false), (0.38, 0.97, false), (0.64, 1.00, true), (0.38, 0.97, false), (0.07, 0.50, false), (0.50, 0.00, false), (0.95, 0.54, false), (0.72, 0.97, false), (0.54, 0.80, false), (0.78, 0.67, false)], 0, 0.00),
        'a' => (1.42, &[(0.10, 0.62, false), (0.54, 1.02, false), (0.90, 0.84, true), (0.54, 1.02, false), (0.06, 0.48, false), (0.42, 0.00, false), (0.80, 0.40, false), (0.94, 1.00, true), (0.90, 0.62, false), (0.90, 0.26, false), (1.12, 0.00, false)], 0, 0.00),
        'c' => (1.06, &[(0.10, 0.62, false), (0.54, 1.02, false), (0.86, 0.80, true), (0.54, 1.02, false), (0.07, 0.50, false), (0.52, 0.00, false)], 0, 0.00),
        'i' => (0.86, &[(0.06, 0.40, false), (0.34, 1.02, true), (0.29, 0.62, false), (0.28, 0.24, false), (0.50, 0.00, false)], 1, 0.35),
        'u' => (1.42, &[(0.24, 1.00, true), (0.18, 0.62, false), (0.19, 0.26, false), (0.46, 0.00, false), (0.80, 0.36, false), (0.94, 1.00, true), (0.90, 0.62, false), (0.90, 0.26, false), (1.12, 0.00, false)], 0, 0.00),
        'n' => (1.52, &[(0.18, 0.98, false), (0.27, 0.66, false), (0.24, 0.00, true), (0.38, 0.62, false), (0.76, 1.00, false), (1.05, 0.70, false), (1.02, 0.26, false), (1.24, 0.00, false)], 0, 0.00),
        'r' => (1.10, &[(0.02, 0.42, false), (0.22, 1.12, true), (0.38, 0.95, false), (0.72, 0.94, true), (0.60, 0.60, false), (0.57, 0.24, false), (0.80, 0.00, false)], 0, 0.00),
        'b' => (1.26, &[(0.50, 1.16, false), (0.62, 1.86, false), (0.42, 2.28, false), (0.19, 1.86, false), (0.12, 0.90, false), (0.15, 0.24, false), (0.46, 0.00, false), (0.86, 0.48, false), (0.60, 0.96, false), (0.44, 0.78, false), (0.66, 0.65, false)], 0, 0.00),
        'j' => (0.84, &[(0.08, 0.40, false), (0.38, 1.02, true), (0.33, 0.40, false), (0.25, -0.50, false), (-0.02, -1.04, false), (-0.22, -0.76, false), (0.14, -0.24, false)], 1, 0.39),
        'á' => { let (w, p, _, _) = letter('a')?; (w, p, 2, 0.52) } _ => return None,
    })
}
/// Letters that end high, and how high.
fn high(c: char) -> Option<f32> { matches!(c, 'o' | 'b').then_some(0.80) }
/// The smoothest curve through some places (J. Hobby, "Smooth, easy to compute interpolating splines").
fn smooth(p: &[P], o: &mut Path) {
    let n = p.len() - 1; if n == 0 { return; } let (dx, dy): (Vec<f32>, Vec<f32>) = (0..n).map(|k| (p[k + 1].0 - p[k].0, p[k + 1].1 - p[k].1)).unzip(); if n == 1 { o.cubic(p[0].0 + dx[0] / 3.0, p[0].1 + dy[0] / 3.0, p[1].0 - dx[0] / 3.0, p[1].1 - dy[0] / 3.0, p[1].0, p[1].1); return; }
    let d: Vec<f32> = (0..n).map(|k| dx[k].hypot(dy[k]).max(1e-4)).collect(); let mut turn = vec![0.0; n + 1]; for k in 1..n { turn[k] = (dy[k] * dx[k - 1] - dx[k] * dy[k - 1]).atan2(dx[k] * dx[k - 1] + dy[k] * dy[k - 1]); }
    let (mut b, mut c, mut r) = (vec![3.0; n + 1], vec![0.0; n + 1], vec![0.0; n + 1]); c[0] = 3.0; r[0] = -3.0 * turn[1]; let mut a = vec![3.0; n + 1];
    for k in 1..n { let q = d[k - 1] * d[k]; a[k] = 1.0 / d[k - 1]; b[k] = 2.0 * (d[k - 1] + d[k]) / q; c[k] = 1.0 / d[k]; r[k] = -(2.0 * turn[k] * d[k] + turn[k + 1] * d[k - 1]) / q; }
    for k in 1..=n { let m = a[k] / b[k - 1]; b[k] -= m * c[k - 1]; r[k] -= m * r[k - 1]; } let mut t = vec![0.0; n + 1]; t[n] = r[n] / b[n]; for k in (0..n).rev() { t[k] = (r[k] - c[k] * t[k + 1]) / b[k]; }
    let far = |x: f32, y: f32| ((2.0 + std::f32::consts::SQRT_2 * (x.sin() - y.sin() / 16.0) * (y.sin() - x.sin() / 16.0) * (x.cos() - y.cos())) / (1.0 + 0.618034 * x.cos() + 0.381966 * y.cos())).min(3.0) / 3.0;
    for k in 0..n { let (t, f) = (t[k], -turn[k + 1] - t[k + 1]); let (u, v) = (far(t, f), far(f, t)); o.cubic(p[k].0 + u * (t.cos() * dx[k] - t.sin() * dy[k]), p[k].1 + u * (t.sin() * dx[k] + t.cos() * dy[k]), p[k + 1].0 - v * (f.cos() * dx[k] + f.sin() * dy[k]), p[k + 1].1 - v * (f.cos() * dy[k] - f.sin() * dx[k]), p[k + 1].0, p[k + 1].1); }
}
/// The whole word, its foot on zero, and how wide it is. Dots and accents are written last.
pub fn write(word: &str) -> (Path, f32) {
    let n = word.chars().count(); let mut run: Vec<P> = vec![]; let mut late = vec![]; let mut x = 0.0; let mut before = None;
    for (i, c) in word.chars().enumerate() {
        let Some((w, s, dot, at)) = letter(c) else { x += 0.6; continue }; let mut s = s; if i == 0 { match c { 'h' | 'b' | 'l' => run.push((-0.42, 0.12, false)), 'c' | 'o' | 'a' => s = &s[2..], _ => {} } } else if before.and_then(high).is_some() && matches!(c, 'c' | 'o' | 'a') { s = &s[1..]; } before = Some(c);
        run.extend(s.iter().map(|p| (x + p.0, p.1, p.2))); let last = i + 1 == n; match high(c) { Some(e) => run.push(if last { (x + w + 0.06, e + 0.14, false) } else { (x + w - 0.18, e + 0.02, false) }), None => if last { run.push((x + w + 0.20, 0.34, false)) } } if dot > 0 { late.push((x + at, dot)); } x += w;
    }
    let mut p = Path::new(); if run.is_empty() { return (p, x); } p.go(run[0].0, run[0].1); let mut from = 0; for i in 1..run.len() { if run[i].2 || i + 1 == run.len() { smooth(&run[from..=i], &mut p); from = i; } }
    for (q, k) in late { if k == 1 { p.go(q, 1.46); p.line(q + 0.012, 1.46); } else { p.go(q, 1.36); p.line(q + 0.24, 1.66); } } (p, x)
}
/// Placed in the middle of a point, small letters so high, leaning a little.
pub fn at(word: &str, cx: f32, cy: f32, s: f32) -> Path { let (p, w) = write(word); p.map(&Xf { a: s, b: 0.0, c: 0.20 * s, d: -s, e: cx - (w * 0.5 + 0.12) * s, f: cy + s * 0.80 }) }

#[cfg(test)]
mod tests {
    #[test]
    fn every_word_is_written() { for w in ["ciao", "hello", "hola", "bonjour", "hallo", "olá"] { let (p, wide) = super::write(w); let b = p.bounds(); assert!(wide > 3.0 && b.w > 3.0 && b.w < wide + 1.5 && b.h > 1.0 && b.h < 4.0, "{w} {b:?}"); } }
}

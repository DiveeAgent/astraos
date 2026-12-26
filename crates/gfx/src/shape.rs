//! Rectangles with soft corners. The corner is not a quarter of a circle: it
//! begins earlier and bends gently, so that light runs around it without a
//! break. For every row of pixels it is known where the edge is and how it
//! leans; that is enough for smooth edges.
use crate::geom::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shape { pub r: Rect, c: [(f32, f32); 4], pub rad: [f32; 4] }

/// One row: pixels a..b and c..d are at an edge, b..c are whole (but for `cy`,
/// the share of the row that is covered).
#[derive(Clone, Copy, Debug)]
pub struct Span { pub a: i32, pub b: i32, pub c: i32, pub d: i32, pub cy: f32, py: f32, s: Shape }

impl Shape {
    pub fn rect(r: Rect) -> Shape { Shape { r, c: [(0.0, 2.0); 4], rad: [0.0; 4] } }
    pub fn round(r: Rect, rad: f32) -> Shape { Shape::corners(r, [rad; 4]) }
    /// Corner radii: top left, top right, bottom right, bottom left.
    pub fn corners(r: Rect, rad: [f32; 4]) -> Shape {
        let half = (r.w.min(r.h) / 2.0).max(0.0);
        let one = |q: f32| {
            let q = q.clamp(0.0, half);
            if q < 0.01 { return (0.0, 2.0); }
            // as much room as there is for the gentle bend; a pill has none
            let k = ((half - q) / (0.4 * q)).clamp(0.0, 1.0);
            (q * (1.0 + 0.4 * k), 2.0 + k)
        };
        Shape { r, c: [one(rad[0]), one(rad[1]), one(rad[2]), one(rad[3])], rad }
    }
    pub fn is_rect(&self) -> bool { self.c.iter().all(|c| c.0 == 0.0) }
    pub fn inset(&self, d: f32) -> Shape { Shape::corners(self.r.inset(d), self.rad.map(|q| if q > 0.0 { (q - d).max(0.0) } else { 0.0 })) }
    /// Pixels that are certainly inside.
    pub fn solid(&self) -> IRect {
        let m = self.c.iter().fold(0.0f32, |a, c| a.max(c.0)) * 0.3;
        irect((self.r.x + m).ceil() as i32, (self.r.y + m).ceil() as i32, (self.r.right() - m).floor() as i32, (self.r.bottom() - m).floor() as i32)
    }
    /// How far the edge is from the side, this far from the top or bottom.
    fn bend(c: (f32, f32), at: f32) -> f32 {
        let (q, n) = c; if at >= q || q <= 0.0 { return 0.0; } let t = ((q - at) / q).clamp(0.0, 1.0);
        q * (1.0 - if n < 2.001 { (1.0 - t * t).max(0.0).sqrt() } else if n > 2.999 { (1.0 - t * t * t).max(0.0).cbrt() } else { (1.0 - t.powf(n)).max(0.0).powf(1.0 / n) })
    }
    pub fn span(&self, y: i32) -> Option<Span> {
        let (t, b) = (self.r.y, self.r.bottom()); let (y0, y1) = (t.max(y as f32), b.min(y as f32 + 1.0));
        let cy = (y1 - y0).clamp(0.0, 1.0); if cy <= 0.0 || self.r.w <= 0.0 { return None; }
        // the outermost and innermost place of the edge within this row
        let both = |top: (f32, f32), bot: (f32, f32)| {
            let (f, g) = (Shape::bend(top, y0 - t), Shape::bend(top, y1 - t)); let (h, i) = (Shape::bend(bot, b - y1), Shape::bend(bot, b - y0)); (g.max(i), f.max(h))
        };
        let (lo, li) = both(self.c[0], self.c[3]); let (ro, ri) = both(self.c[1], self.c[2]);
        let (l, r) = (self.r.x, self.r.right());
        let a = ((l + lo - 1.0).floor() as i32).max(l.floor() as i32); let d = ((r - ro + 1.0).ceil() as i32).min(r.ceil() as i32); if d <= a { return None; }
        let mut b = if li > 0.0 { (l + li + 0.7).ceil() as i32 } else { l.ceil() as i32 }; let mut c = if ri > 0.0 { (r - ri - 0.7).floor() as i32 } else { r.floor() as i32 };
        if b > c { let m = ((b + c) / 2).clamp(a, d); b = m; c = m; }
        Some(Span { a, b: b.clamp(a, d), c: c.clamp(a, d), d, cy, py: y as f32 + 0.5, s: *self })
    }
}
impl Span {
    #[inline]
    pub fn cov(&self, x: i32) -> f32 {
        let s = &self.s; let px = x as f32 + 0.5; let (l, r, t, b) = (px - s.r.x, s.r.right() - px, self.py - s.r.y, s.r.bottom() - self.py);
        let mut k = (l + 0.5).min(r + 0.5).min(self.cy); let (h, v) = (l.min(r), t.min(b));
        let (q, n) = s.c[match (l < r, t < b) { (true, true) => 0, (false, true) => 1, (false, false) => 2, (true, false) => 3 }];
        if h < q && v < q {
            let (u, w) = ((q - h) / q, (q - v) / q);
            let d = if n < 2.001 { q - q * (u * u + w * w).sqrt() } else {
                // how far inside, by the slope of the curve here
                let (pu, pw) = if n > 2.999 { (u * u, w * w) } else { (u.powf(n - 1.0), w.powf(n - 1.0)) }; let f = pu * u + pw * w;
                let f1 = if n > 2.999 { f.cbrt() } else { f.powf(1.0 / n) }; q * (1.0 - f1) * (f / f1.max(1e-6)) / (pu * pu + pw * pw).sqrt().max(1e-6)
            };
            k = k.min(d + 0.5);
        }
        k.clamp(0.0, 1.0)
    }
}

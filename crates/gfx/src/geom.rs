//! Places and colours.

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect { Rect { x, y, w, h } }
impl Rect {
    pub fn right(&self) -> f32 { self.x + self.w }
    pub fn bottom(&self) -> f32 { self.y + self.h }
    pub fn cx(&self) -> f32 { self.x + self.w / 2.0 }
    pub fn cy(&self) -> f32 { self.y + self.h / 2.0 }
    pub fn has(&self, x: f32, y: f32) -> bool { x >= self.x && y >= self.y && x < self.right() && y < self.bottom() }
    pub fn inset(&self, d: f32) -> Rect { self.inset2(d, d) }
    pub fn inset2(&self, dx: f32, dy: f32) -> Rect { rect(self.x + dx, self.y + dy, (self.w - 2.0 * dx).max(0.0), (self.h - 2.0 * dy).max(0.0)) }
    pub fn shift(&self, dx: f32, dy: f32) -> Rect { rect(self.x + dx, self.y + dy, self.w, self.h) }
    /// Scaled around its middle.
    pub fn zoom(&self, s: f32) -> Rect { rect(self.cx() - self.w * s / 2.0, self.cy() - self.h * s / 2.0, self.w * s, self.h * s) }
    pub fn and(&self, o: &Rect) -> Rect { let (x, y) = (self.x.max(o.x), self.y.max(o.y)); rect(x, y, (self.right().min(o.right()) - x).max(0.0), (self.bottom().min(o.bottom()) - y).max(0.0)) }
    pub fn or(&self, o: &Rect) -> Rect { let (x, y) = (self.x.min(o.x), self.y.min(o.y)); rect(x, y, self.right().max(o.right()) - x, self.bottom().max(o.bottom()) - y) }
    pub fn is_empty(&self) -> bool { self.w <= 0.0 || self.h <= 0.0 }
    pub fn meets(&self, o: &Rect) -> bool { !self.and(o).is_empty() }
    pub fn out(&self) -> IRect { IRect { x0: self.x.floor() as i32, y0: self.y.floor() as i32, x1: self.right().ceil() as i32, y1: self.bottom().ceil() as i32 } }
    pub fn mix(&self, o: &Rect, t: f32) -> Rect { let l = |a: f32, b: f32| a + (b - a) * t; rect(l(self.x, o.x), l(self.y, o.y), l(self.w, o.w), l(self.h, o.h)) }
    /// The part of `self` of the given size, centred.
    pub fn mid(&self, w: f32, h: f32) -> Rect { rect(self.cx() - w / 2.0, self.cy() - h / 2.0, w, h) }
    pub fn arr(&self) -> [f32; 4] { [self.x, self.y, self.w, self.h] }
    pub fn from(a: [f32; 4]) -> Rect { rect(a[0], a[1], a[2], a[3]) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub struct IRect { pub x0: i32, pub y0: i32, pub x1: i32, pub y1: i32 }
pub const fn irect(x0: i32, y0: i32, x1: i32, y1: i32) -> IRect { IRect { x0, y0, x1, y1 } }
impl IRect {
    pub fn w(&self) -> i32 { (self.x1 - self.x0).max(0) }
    pub fn h(&self) -> i32 { (self.y1 - self.y0).max(0) }
    pub fn is_empty(&self) -> bool { self.x1 <= self.x0 || self.y1 <= self.y0 }
    pub fn area(&self) -> i64 { self.w() as i64 * self.h() as i64 }
    pub fn and(&self, o: &IRect) -> IRect { irect(self.x0.max(o.x0), self.y0.max(o.y0), self.x1.min(o.x1), self.y1.min(o.y1)) }
    pub fn or(&self, o: &IRect) -> IRect { if self.is_empty() { return *o; } if o.is_empty() { return *self; } irect(self.x0.min(o.x0), self.y0.min(o.y0), self.x1.max(o.x1), self.y1.max(o.y1)) }
    pub fn grow(&self, d: i32) -> IRect { irect(self.x0 - d, self.y0 - d, self.x1 + d, self.y1 + d) }
    pub fn meets(&self, o: &IRect) -> bool { !self.and(o).is_empty() }
    pub fn holds(&self, o: &IRect) -> bool { o.x0 >= self.x0 && o.y0 >= self.y0 && o.x1 <= self.x1 && o.y1 <= self.y1 }
    pub fn align(&self, g: i32) -> IRect { irect(self.x0.div_euclid(g) * g, self.y0.div_euclid(g) * g, -(-self.x1).div_euclid(g) * g, -(-self.y1).div_euclid(g) * g) }
    pub fn shift(&self, x: i32, y: i32) -> IRect { irect(self.x0 + x, self.y0 + y, self.x1 + x, self.y1 + y) }
}

/// A set of areas that do not overlap.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Region(pub Vec<IRect>);
impl Region {
    pub fn is_empty(&self) -> bool { self.0.is_empty() }
    pub fn area(&self) -> i64 { self.0.iter().map(|r| r.area()).sum() }
    pub fn all(&self) -> IRect { self.0.iter().fold(IRect::default(), |a, r| a.or(r)) }
    pub fn meets(&self, r: &IRect) -> bool { self.0.iter().any(|x| x.meets(r)) }
    /// Add an area. Those near each other become one: a few pixels drawn for
    /// nothing cost less than another area.
    pub fn add(&mut self, r: IRect) {
        if r.is_empty() { return; }
        let mut r = r;
        loop {
            let mut hit = None;
            for (i, o) in self.0.iter().enumerate() {
                if o.holds(&r) { return; }
                let u = o.or(&r);
                if o.meets(&r) || u.area() <= (o.area() + r.area()) * 5 / 4 + 512 { hit = Some(i); break; }
            }
            match hit { Some(i) => r = r.or(&self.0.swap_remove(i)), None => break }
        }
        self.0.push(r);
        while self.0.len() > 12 { let a = self.0.pop().unwrap(); let b = self.0.pop().unwrap(); self.add(a.or(&b)); }
    }
    pub fn clip(&self, r: &IRect) -> Region { Region(self.0.iter().map(|x| x.and(r)).filter(|x| !x.is_empty()).collect()) }
}

/// Red, green, blue (0 to 1, sRGB) and how opaque it is.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Color(pub [f32; 4]);
pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Color { Color([r, g, b, a]) }
pub const fn hex(c: u32) -> Color { Color([(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0, 1.0]) }
pub const fn white(a: f32) -> Color { Color([1.0, 1.0, 1.0, a]) }
pub const fn black(a: f32) -> Color { Color([0.0, 0.0, 0.0, a]) }
pub const CLEAR: Color = Color([0.0; 4]);
impl Color {
    pub fn a(self) -> f32 { self.0[3] }
    pub fn fade(self, a: f32) -> Color { let c = self.0; Color([c[0], c[1], c[2], c[3] * a]) }
    pub fn with_a(self, a: f32) -> Color { let c = self.0; Color([c[0], c[1], c[2], a]) }
    pub fn mix(self, o: Color, t: f32) -> Color {
        // (premultiplied, so that nothing turns grey on the way to clear)
        let (a, b) = (self.0, o.0); let l = |x: f32, y: f32| x + (y - x) * t;
        let al = l(a[3], b[3]); if al <= 0.0001 { return Color([b[0], b[1], b[2], 0.0]); }
        let k = |i: usize| l(a[i] * a[3], b[i] * b[3]) / al;
        Color([k(0), k(1), k(2), al])
    }
    pub fn lum(self) -> f32 { self.0[0] * 0.3 + self.0[1] * 0.59 + self.0[2] * 0.11 }
    pub fn lighter(self, t: f32) -> Color { self.mix(white(self.a()), t) }
    pub fn darker(self, t: f32) -> Color { self.mix(black(self.a()), t) }
    /// What is written on it: white or nearly black.
    pub fn ink(self) -> Color { if self.lum() > 0.72 { hex(0x1c1c1e) } else { white(1.0) } }
    pub fn premul(self) -> u32 {
        let a = self.0[3].clamp(0.0, 1.0); let q = |x: f32| (x.clamp(0.0, 1.0) * a * 255.0 + 0.5) as u32;
        ((a * 255.0 + 0.5) as u32) << 24 | q(self.0[0]) << 16 | q(self.0[1]) << 8 | q(self.0[2])
    }
    pub fn parse(s: &str) -> Option<Color> {
        let h = s.strip_prefix('#')?; let v = u32::from_str_radix(h, 16).ok()?;
        match h.len() { 6 => Some(hex(v)), 8 => Some(hex(v >> 8).with_a((v & 255) as f32 / 255.0)), 3 => Some(hex((v >> 8) * 0x110000 | (v >> 4 & 15) * 0x1100 | (v & 15) * 0x11)), _ => None }
    }
    pub fn hsv(h: f32, s: f32, v: f32) -> Color {
        let f = |n: f32| { let k = (n + h * 6.0) % 6.0; v - v * s * k.min(4.0 - k).clamp(0.0, 1.0) };
        rgba(f(5.0), f(3.0), f(1.0), 1.0)
    }
}

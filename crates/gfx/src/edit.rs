//! Pictures as files: what they are, and what can be done to them.
use image::{metadata::Orientation, DynamicImage, ImageDecoder, ImageReader};
use std::path::Path;

/// What the camera has written about a picture.
#[derive(Default, Debug, Clone)]
pub struct About { pub w: u32, pub h: u32, pub taken: String, pub camera: String, pub place: Option<[f64; 2]>, pub turn: u8 }

/// The few things we look for in what a camera writes (TIFF inside Exif).
struct Tiff<'a> { b: &'a [u8], le: bool }
impl Tiff<'_> {
    fn n(&self, i: usize, l: usize) -> Option<u32> { let s = self.b.get(i..i + l)?; Some(if self.le { s.iter().rev().fold(0, |a, b| a << 8 | *b as u32) } else { s.iter().fold(0, |a, b| a << 8 | *b as u32) }) }
    fn dir(&self, at: usize) -> Vec<(u16, u16, usize, usize)> { let n = self.n(at, 2).unwrap_or(0).min(512) as usize; (0..n).filter_map(|i| { let e = at + 2 + i * 12; let (t, k, c) = (self.n(e, 2)? as u16, self.n(e + 2, 2)? as u16, self.n(e + 4, 4)? as usize); let z = c.checked_mul(match k { 3 => 2, 4 | 9 => 4, 5 | 10 => 8, _ => 1 })?; Some((t, k, c, if z <= 4 { e + 8 } else { self.n(e + 8, 4)? as usize })) }).collect() }
    fn text(&self, e: &(u16, u16, usize, usize)) -> String { self.b.get(e.3..e.3 + e.2.min(200)).map_or(String::new(), |b| String::from_utf8_lossy(b).trim_end_matches('\0').trim().to_string()) }
    fn three(&self, e: &(u16, u16, usize, usize)) -> Option<f64> { let r = |i: usize| -> Option<f64> { let (a, b) = (self.n(e.3 + i * 8, 4)? as f64, self.n(e.3 + i * 8 + 4, 4)? as f64); Some(if b == 0.0 { 0.0 } else { a / b }) }; Some(r(0)? + r(1)? / 60.0 + r(2)? / 3600.0) }
}
fn read_exif(b: &[u8], a: &mut About) {
    let t = Tiff { b, le: b.starts_with(b"II") }; let Some(d) = t.n(4, 4) else { return }; let d = t.dir(d as usize); let mut make = String::new();
    for e in &d { match e.0 { 0x10f => make = t.text(e), 0x110 => a.camera = t.text(e), 0x132 if a.taken.is_empty() => a.taken = t.text(e), 0x8769 => if let Some(p) = t.n(e.3, 4) { for e in t.dir(p as usize) { if e.0 == 0x9003 { a.taken = t.text(&e); } } }, 0x8825 => if let Some(p) = t.n(e.3, 4) { let g = t.dir(p as usize); let f = |k: u16| g.iter().find(|e| e.0 == k); if let (Some(la), Some(lo)) = (f(2).and_then(|e| t.three(e)), f(4).and_then(|e| t.three(e))) { let s = |k: u16, c: &str| f(k).is_some_and(|e| t.text(e).starts_with(c)); a.place = Some([if s(1, "S") { -la } else { la }, if s(3, "W") { -lo } else { lo }]); } }, _ => {} } }
    if !make.is_empty() && !a.camera.to_lowercase().starts_with(&make.to_lowercase()) { a.camera = format!("{make} {}", a.camera); }
}
pub fn about(p: &Path) -> Option<About> {
    let mut d = ImageReader::open(p).ok()?.with_guessed_format().ok()?.into_decoder().ok()?; let (w, h) = d.dimensions(); let mut a = About { w, h, ..Default::default() };
    let o = d.orientation().unwrap_or(Orientation::NoTransforms); a.turn = o.to_exif(); if a.turn >= 5 { (a.w, a.h) = (h, w); } if let Ok(Some(x)) = d.exif_metadata() { let x = x.strip_prefix(b"Exif\0\0").unwrap_or(&x); read_exif(x, &mut a); } Some(a)
}
/// How large it is when it is the right way up. (Only the beginning of the file is read.)
pub fn size(p: &Path) -> Option<(f32, f32)> { let mut d = ImageReader::open(p).ok()?.with_guessed_format().ok()?.into_decoder().ok()?; let (w, h) = d.dimensions(); let o = d.orientation().unwrap_or(Orientation::NoTransforms); let (w, h) = (w as f32, h as f32); Some(if o.to_exif() >= 5 { (h, w) } else { (w, h) }) }
/// The picture the right way up.
pub fn open(b: &[u8]) -> Option<DynamicImage> {
    if b.starts_with(b"<svg") || b.starts_with(b"<?xml") { return drawn(b); }
    let mut d = ImageReader::new(std::io::Cursor::new(b)).with_guessed_format().ok()?.into_decoder().ok()?; let o = d.orientation().unwrap_or(Orientation::NoTransforms); let mut i = DynamicImage::from_decoder(d).ok()?; if o != Orientation::NoTransforms { i.apply_orientation(o); } Some(i)
}

/// A drawing (SVG) at the size it says, but no side longer than 8192 points.
fn drawn(b: &[u8]) -> Option<DynamicImage> {
    let t = resvg::usvg::Tree::from_data(b, &Default::default()).ok()?; let (w, h) = (t.size().width(), t.size().height()); if w.max(h) <= 0.0 { return None; } let k = (8192.0 / w.max(h)).min(1.0);
    let mut m = resvg::tiny_skia::Pixmap::new((w * k).round().max(1.0) as u32, (h * k).round().max(1.0) as u32)?; resvg::render(&t, resvg::tiny_skia::Transform::from_scale(k, k), &mut m.as_mut());
    image::RgbaImage::from_raw(m.width(), m.height(), m.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect()).map(DynamicImage::ImageRgba8)
}

/// What is to be done to a picture; nought is as it is.
#[derive(Clone, Debug, Default)]
pub struct Edit { pub turn: i32, pub flip: bool, pub angle: f32, pub crop: Option<[f32; 4]>, pub light: f32, pub contrast: f32, pub color: f32, pub warm: f32, pub fade: f32, pub edge: f32, pub sharp: f32, pub look: String, pub most: u32 }
pub fn edit(p: &Path, to: &Path, e: &Edit) -> Result<(u32, u32), String> {
    let mut i = open(&std::fs::read(p).map_err(|e| e.to_string())?).ok_or("This picture cannot be read")?;
    if e.most > 0 && i.width().max(i.height()) > e.most { i = i.resize(e.most, e.most, image::imageops::FilterType::Triangle); }
    i = match e.turn.rem_euclid(4) { 1 => i.rotate90(), 2 => i.rotate180(), 3 => i.rotate270(), _ => i }; if e.flip { i = i.fliph(); }
    let mut i = i.into_rgba8(); if e.angle.abs() > 0.05 { i = level(&i, e.angle); }
    if let Some([x, y, w, h]) = e.crop { let (iw, ih) = (i.width() as f32, i.height() as f32); let c = |v: f32, m: f32| (v.clamp(0.0, 1.0) * m).round() as u32; let (x, y) = (c(x, iw), c(y, ih)); let (w, h) = (c(w, iw).clamp(1, i.width() - x.min(i.width() - 1)), c(h, ih).clamp(1, i.height() - y.min(i.height() - 1))); i = image::imageops::crop_imm(&i, x.min(i.width() - 1), y.min(i.height() - 1), w, h).to_image(); }
    if e.sharp > 0.01 { i = image::imageops::unsharpen(&i, 1.2, (12.0 * (1.0 - e.sharp)) as i32); }
    tint(&mut i, e); let (w, h) = i.dimensions(); let i = DynamicImage::ImageRgba8(i);
    let ext = to.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default(); let part = to.with_file_name(format!(".{}.new", to.file_name().unwrap_or_default().to_string_lossy())); let f = std::io::BufWriter::new(std::fs::File::create(&part).map_err(|e| e.to_string())?);
    match ext.as_str() { "jpg" | "jpeg" => i.to_rgb8().write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(f, 92)), "webp" => i.write_with_encoder(image::codecs::webp::WebPEncoder::new_lossless(f)), "bmp" => { let mut f = f; i.write_to(&mut f, image::ImageFormat::Bmp) } _ => i.write_with_encoder(image::codecs::png::PngEncoder::new_with_quality(f, image::codecs::png::CompressionType::Fast, image::codecs::png::FilterType::Adaptive)) }.map_err(|e| e.to_string())?;
    std::fs::rename(&part, to).map_err(|e| e.to_string())?; Ok((w, h))
}
/// Turned by a few degrees and grown, so that no corner is empty.
fn level(i: &image::RgbaImage, deg: f32) -> image::RgbaImage {
    let (w, h) = (i.width() as f32, i.height() as f32); let a = deg.to_radians(); let (s, c) = a.sin_cos(); let k = (c.abs() + s.abs() * (w / h).max(h / w)).max(1.0);
    image::RgbaImage::from_fn(i.width(), i.height(), |x, y| { let (dx, dy) = ((x as f32 - w / 2.0) / k, (y as f32 - h / 2.0) / k); let (u, v) = (dx * c + dy * s + w / 2.0, -dx * s + dy * c + h / 2.0); let (u, v) = (u.clamp(0.0, w - 1.01), v.clamp(0.0, h - 1.01)); let (fx, fy) = (u.fract(), v.fract()); let q = |x: u32, y: u32| i.get_pixel(x.min(i.width() - 1), y.min(i.height() - 1)).0; let (a, b, c, d) = (q(u as u32, v as u32), q(u as u32 + 1, v as u32), q(u as u32, v as u32 + 1), q(u as u32 + 1, v as u32 + 1)); image::Rgba(std::array::from_fn(|n| { let l = |p: u8, q: u8, t: f32| p as f32 + (q as f32 - p as f32) * t; l(l(a[n], b[n], fx) as u8, l(c[n], d[n], fx) as u8, fy) as u8 })) })
}
fn tint(i: &mut image::RgbaImage, e: &Edit) {
    let (mut light, mut con, mut sat, mut warm, mut fade) = (e.light, e.contrast, e.color, e.warm, e.fade); let mut one: Option<[f32; 3]> = None;
    match e.look.as_str() { "vivid" => { sat += 0.35; con += 0.14; } "warm" => { warm += 0.35; sat += 0.08; } "cool" => { warm -= 0.35; sat += 0.05; } "soft" => { fade += 0.25; con -= 0.12; light += 0.06; } "film" => { fade += 0.18; warm += 0.14; sat -= 0.18; con += 0.06; } "drama" => { con += 0.32; sat -= 0.22; light -= 0.05; } "mono" => one = Some([1.0; 3]), "noir" => { one = Some([1.0; 3]); con += 0.38; } "sepia" => { one = Some([1.09, 0.98, 0.80]); fade += 0.08; } _ => {} }
    if light == 0.0 && con == 0.0 && sat == 0.0 && warm == 0.0 && fade == 0.0 && e.edge == 0.0 && one.is_none() { return; }
    let gain = 2f32.powf(light * 1.4); let ck = if con >= 0.0 { 1.0 + con * 1.3 } else { 1.0 + con * 0.8 }; let curve = |v: f32| -> f32 { let v = (v * gain).min(1.0); let v = 0.5 + (v - 0.5) * ck; let v = v.clamp(0.0, 1.0); fade * 0.32 + v * (1.0 - fade * 0.32) }; let lut: Vec<[f32; 3]> = (0..256).map(|n| { let v = n as f32 / 255.0; [curve(v * (1.0 + warm * 0.22)), curve(v * (1.0 + warm * 0.03)), curve(v * (1.0 - warm * 0.24))] }).collect();
    let (w, h) = (i.width() as usize, i.height() as usize); let rows = h.div_ceil(std::thread::available_parallelism().map_or(4, |n| n.get())).max(1); let lut = &lut; let sat = 1.0 + sat; let edge = e.edge;
    std::thread::scope(|s| for (n, part) in i.as_mut().chunks_mut(rows * w * 4).enumerate() { s.spawn(move || for (j, p) in part.chunks_exact_mut(4).enumerate() { let mut c = [lut[p[0] as usize][0], lut[p[1] as usize][1], lut[p[2] as usize][2]]; let l = c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114; if let Some(t) = one { c = [l * t[0], l * t[1], l * t[2]]; } else { for v in &mut c { *v = l + (*v - l) * sat; } } if edge != 0.0 { let (x, y) = ((j % w) as f32 / w as f32 - 0.5, (n * rows + j / w) as f32 / h as f32 - 0.5); let k = 1.0 - edge * ((x * x + y * y) * 2.0).powf(1.2) * 1.25; for v in &mut c { *v *= k; } } for (q, v) in p.iter_mut().zip(c) { *q = (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8; } }); });
}

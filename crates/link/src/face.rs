//! One picture for the person: that of the astraID is also the one of their
//! account on this computer, and the one they choose here becomes that of the
//! astraID.
use crate::{keys, site::Me, sync::{put, Places}};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const SIDE: u32 = 320;
fn dir(p: &Places) -> PathBuf { p.data().join("id") }
fn sum(b: &[u8]) -> String { use sha2::Digest; keys::hex(&sha2::Sha256::digest(b)[..12]) }
/// The picture of the account of this computer, wherever it is.
fn here(p: &Places) -> Option<PathBuf> { let u = std::env::var("USER").unwrap_or_default(); std::env::var_os("ASTRA_FACE").map(PathBuf::from).into_iter().chain([PathBuf::from(format!("/var/lib/astra/faces/{u}")), p.home.join(".face")]).find(|f| f.is_file()) }
/// A picture as the server takes it: square, small, and the right way up.
pub fn small(f: &Path) -> Option<Vec<u8>> {
    use image::ImageDecoder; let mut d = image::ImageReader::open(f).ok()?.with_guessed_format().ok()?.into_decoder().ok()?; let o = d.orientation().ok(); let mut i = image::DynamicImage::from_decoder(d).ok()?; if let Some(o) = o { i.apply_orientation(o); }
    let i = i.resize_to_fill(SIDE, SIDE, image::imageops::FilterType::Triangle).to_rgb8(); let mut b = vec![]; image::codecs::jpeg::JpegEncoder::new_with_quality(&mut b, 86).encode_image(&i).ok()?; Some(b)
}
/// What is inside "data:image/jpeg;base64,…", if it is a picture.
fn inside(s: &str) -> Option<Vec<u8>> { let b = STANDARD.decode(s.strip_prefix("data:image/")?.split_once(";base64,")?.1).ok()?; image::load_from_memory(&b).ok()?; Some(b) }
/// The person has just chosen one here: it goes to the astraID, now or when it can be reached.
pub fn chosen(p: &Places) -> Result<(), String> { let d = dir(p); std::fs::create_dir_all(&d).and_then(|_| std::fs::write(d.join("face.send"), b"")).map_err(|e| e.to_string()) }
/// What is known of the astraID's picture: {file, sum}, or nothing.
pub fn known(me: &Me, p: &Places) -> Value { let v: Value = std::fs::read(dir(p).join("face.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default(); let f = dir(p).join("face"); if v["who"] == me.id.as_str() && f.is_file() { json!({ "file": f, "sum": v["sum"] }) } else { Value::Null } }
fn keep(me: &Me, p: &Places, b: &[u8]) -> Result<(), String> { let e = |e: std::io::Error| e.to_string(); let d = dir(p); std::fs::create_dir_all(&d).map_err(e)?; home::files::keep(&d.join("face"), b).map_err(e)?; put(&d.join("face.json"), &json!({ "who": me.id, "sum": sum(b) })).map_err(e) }
/// Both ways: what was chosen here goes there, else what is there comes here.
pub fn both(me: &Me, p: &Places) -> Result<Value, String> {
    let mark = dir(p).join("face.send"); if mark.exists() {
        if let Some(b) = here(p).and_then(|f| small(&f)) { me.call("PUT", "/api/id/me", Some(&json!({ "face": format!("data:image/jpeg;base64,{}", STANDARD.encode(&b)) })))?; keep(me, p, &b)?; } let _ = std::fs::remove_file(mark); return Ok(known(me, p));
    }
    let v = me.call("GET", "/api/id/me", None)?; let Some(b) = inside(v["face"].as_str().unwrap_or("")) else { return Ok(Value::Null) }; if known(me, p)["sum"] != sum(&b).as_str() { keep(me, p, &b)?; } Ok(known(me, p))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn square_and_small() {
        let d = std::env::temp_dir().join(format!("astra-face-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let f = d.join("a.png"); image::RgbImage::from_fn(900, 500, |x, _| image::Rgb([(x / 4) as u8, 80, 90])).save(&f).unwrap();
        let b = small(&f).unwrap(); let i = image::load_from_memory(&b).unwrap(); assert_eq!((i.width(), i.height()), (SIDE, SIDE)); let s = format!("data:image/jpeg;base64,{}", STANDARD.encode(&b)); assert!(s.len() < 300_000); assert_eq!(inside(&s).unwrap(), b);
        assert!(inside("data:image/png;base64,AAAA").is_none() && inside("").is_none() && inside("https://x/y.png").is_none()); std::fs::remove_dir_all(d).unwrap();
    }
}

//! The weather, from open-meteo.com: free, without an account. Only the
//! place of the chosen town is sent, rounded to a few kilometres.
use crate::lang::t;
use gfx::{hex, Color};
use serde_json::Value;
use std::sync::Mutex;

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Sky { pub city: String, pub temp: i32, pub feels: i32, pub code: u8, pub day: bool, pub hi: i32, pub lo: i32, pub wet: i32, pub wind: i32, pub hours: Vec<(u32, i32, u8, bool)>, pub days: Vec<(usize, u8, i32, i32)>, pub known: bool }
static NOW: Mutex<Option<Sky>> = Mutex::new(None);
pub fn now() -> Sky { NOW.lock().unwrap().clone().unwrap_or_default() }
pub fn demo(city: &str) { *NOW.lock().unwrap() = Some(Sky { city: city.into(), temp: 14, feels: 13, code: 2, day: true, hi: 16, lo: 7, wet: 61, wind: 9, hours: vec![(11, 14, 2, true), (12, 15, 1, true), (13, 16, 0, true), (14, 16, 2, true), (15, 15, 3, true), (16, 13, 61, true), (17, 11, 61, false)], days: vec![(5, 2, 7, 16), (6, 61, 8, 13), (0, 80, 6, 12), (1, 0, 4, 14), (2, 1, 5, 15)], known: true }); }
pub fn symbol(code: u8, day: bool) -> &'static str { match code { 0 => if day { "sun.fill" } else { "moon-stars.fill" }, 1 | 2 => if day { "cloud-sun.fill" } else { "cloud-moon.fill" }, 3 => "cloud.fill", 45 | 48 => "cloud-fog.fill", 51..=67 | 80..=82 => "cloud-rain.fill", 71..=77 | 85 | 86 => "cloud-snow.fill", 95..=99 => "cloud-lightning.fill", _ => "cloud.fill" } }
/// The sun is yellow, what hides it is white.
pub fn icon(code: u8, day: bool, z: f32) -> ui::View { use ui::*; let sun = hex(0xffd84a); let w = gfx::white(1.0); match (code, day) { (0, true) => symbol("sun.fill", z).col(sun), (1 | 2, _) => pile().size(z * 1.15, z).add(symbol(if day { "sun.fill" } else { "moon.fill" }, z * 0.74).col(if day { sun } else { hex(0xe4e0ff) }).at(1.0, 0.0)).add(symbol("cloud.fill", z * 0.82).col(w).at(0.0, 1.0)), _ => symbol(symbol_of(code, day), z).col(w) } }
fn symbol_of(c: u8, d: bool) -> &'static str { crate::sky::symbol(c, d) }
/// The hour as people say it: 15, or 3 PM.
pub fn hour(h: u32) -> String { if crate::lang::h24() { format!("{h:02}") } else { format!("{} {}", (h + 11) % 12 + 1, if h % 24 < 12 { "AM" } else { "PM" }) } }
pub fn word(code: u8) -> String { t(match code { 0 => "Clear sky", 1 => "Mostly clear", 2 => "Partly cloudy", 3 => "Cloudy", 45 | 48 => "Fog", 51..=57 => "Drizzle", 61..=67 => "Rain", 71..=77 | 85 | 86 => "Snow", 80..=82 => "Showers", 95..=99 => "Thunderstorm", _ => "Cloudy" }) }
/// Colours of the sky, top and bottom.
pub fn colors(code: u8, day: bool) -> (Color, Color) { match (code, day) { (0..=2, true) => (hex(0x2f8bf0), hex(0x7cc4ff)), (0..=2, false) => (hex(0x141a44), hex(0x4a3f8f)), (95..=99, _) => (hex(0x2a2d44), hex(0x5d5a86)), (_, true) => (hex(0x5a7699), hex(0x9db4c9)), _ => (hex(0x1d2438), hex(0x49546e)) } }
pub fn get(city: &str, p: [f64; 2]) -> Option<()> {
    let r = |v: f64| (v * 20.0).round() / 20.0; let u = format!("https://api.open-meteo.com/v1/forecast?latitude={:.2}&longitude={:.2}&current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,is_day,wind_speed_10m&hourly=temperature_2m,weather_code,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=7", r(p[0]), r(p[1]));
    let v: Value = serde_json::from_str(&crate::host::run("curl", &["-fsS", "-m", "15", &u])).ok()?; let c = &v["current"]; let n = |x: &Value| x.as_f64().unwrap_or(0.0).round() as i32; let hour: usize = c["time"].as_str()?.get(11..13)?.parse().ok()?; let h = &v["hourly"]; let d = &v["daily"];
    let s = Sky { city: city.into(), temp: n(&c["temperature_2m"]), feels: n(&c["apparent_temperature"]), code: n(&c["weather_code"]) as u8, day: n(&c["is_day"]) == 1, hi: n(&d["temperature_2m_max"][0]), lo: n(&d["temperature_2m_min"][0]), wet: n(&c["relative_humidity_2m"]), wind: n(&c["wind_speed_10m"]), hours: (hour + 1..hour + 9).map(|i| ((i % 24) as u32, n(&h["temperature_2m"][i]), n(&h["weather_code"][i]) as u8, n(&h["is_day"][i]) == 1)).collect(), days: (0..7).filter_map(|i| { let s = d["time"][i].as_str()?; let q: Vec<u32> = s.split('-').filter_map(|x| x.parse().ok()).collect(); Some((crate::lang::weekday(q[0] as i32, q[1] as usize - 1, q[2]), n(&d["weather_code"][i]) as u8, n(&d["temperature_2m_min"][i]), n(&d["temperature_2m_max"][i]))) }).collect(), known: true };
    *NOW.lock().unwrap() = Some(s); Some(())
}

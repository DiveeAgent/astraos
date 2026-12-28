//! What is copied or dragged out of our own apps, as programs of Linux want it.
//! Ours hand over words; files are words too, one path on every line. A program
//! that is not ours gets the files themselves from those, and of one picture the
//! picture, so that it can be pasted into a message.
use std::path::{Path, PathBuf};

pub const TEXT: [&str; 5] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain", "STRING", "TEXT"];
pub const PNG: &str = "image/png"; pub const LIST: &str = "text/uri-list"; const GNOME: &str = "x-special/gnome-copied-files";
/// The files that these words name, if they name nothing else.
pub fn files(s: &str) -> Vec<String> { if !s.starts_with('/') { return vec![]; } let l: Vec<String> = s.lines().map(String::from).collect(); if l.len() > 500 || !l.iter().all(|f| f.starts_with('/') && Path::new(f).exists()) { return vec![]; } l }
fn picture(l: &[String]) -> Option<&'static str> { let [f] = l else { return None }; let e = f.rsplit('.').next().unwrap_or("").to_lowercase(); if !Path::new(f).is_file() { return None; } Some(match e.as_str() { "png" => PNG, "jpg" | "jpeg" => "image/jpeg", "webp" => "image/webp", "gif" => "image/gif", "bmp" => "image/bmp", "heic" | "heif" => "image/heif", _ => return None }) }
/// The kinds in which they can be had. `boxed`: by a program that sees little of the
/// disk; one picture that is pasted goes to it as such, since the file would be shut to it.
/// (What is dragged goes as files always: browsers take nothing else, and it is lent to them.)
pub fn kinds(s: &str, boxed: bool) -> Vec<String> {
    let l = files(s); if s.is_empty() { return vec![]; } if l.is_empty() { return TEXT.iter().map(|t| t.to_string()).collect(); } let p = picture(&l); let mut v: Vec<&str> = vec![];
    if let Some(m) = p { v.push(PNG); if m != PNG { v.push(m); } } if p.is_none() || !boxed { v.extend([LIST, GNOME]); } if p.is_none() { v.extend(TEXT); } v.into_iter().map(Into::into).collect()
}
/// One of these. It may take a while (a picture is made anew): not for the thread of the screen.
pub fn bytes(s: &str, kind: &str, boxed: Option<&str>) -> Vec<u8> {
    let l = files(s); if l.is_empty() || TEXT.contains(&kind) { return s.as_bytes().to_vec(); }
    match kind {
        LIST | GNOME => { let l: Vec<String> = l.iter().map(|f| format!("file://{}", web(&boxed.and_then(|b| lent(f, b)).unwrap_or(f.clone())))).collect(); if kind == LIST { l.iter().map(|f| format!("{f}\r\n")).collect::<String>() } else { format!("copy\n{}", l.join("\n")) }.into_bytes() }
        k if picture(&l) == Some(k) => std::fs::read(&l[0]).unwrap_or_default(), PNG => gfx::Image::load(Path::new(&l[0])).map_or(vec![], |i| i.png()), _ => vec![],
    }
}
/// A file for a program in a room of its own: the way it finds it there.
fn lent(f: &str, app: &str) -> Option<String> { let o = std::process::Command::new("flatpak").args(["document-export", "--allow-read", "--app"]).arg(app).arg(f).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok()?; let p = String::from_utf8(o.stdout).ok()?.trim().to_string(); (o.status.success() && p.starts_with('/')).then_some(p) }
fn web(p: &str) -> String { p.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
/// The files of a list that a program gives.
pub fn from_list(v: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(v).lines().filter_map(|l| { let p = l.trim().strip_prefix("file://")?; let p = &p[p.find('/')?..]; let b = p.as_bytes(); let mut o = vec![]; let mut i = 0; while i < b.len() { if b[i] == b'%' { if let Some(n) = p.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) { o.push(n); i += 3; continue; } } o.push(b[i]); i += 1; } String::from_utf8(o).ok() }).filter(|f| Path::new(f).exists()).collect()
}
fn dir() -> PathBuf { std::env::var_os("XDG_CACHE_HOME").map_or_else(|| crate::conf::home().join(".cache"), PathBuf::from).join("astra/copied") }
/// Whether these words stand for a picture that a program had copied.
pub fn kept(s: &str) -> bool { s.starts_with('/') && Path::new(s).parent() == Some(&dir()) }
/// A picture that a program copied becomes a file, which can be pasted like any other. The last few stay.
pub fn keep(png: &[u8]) -> Option<String> {
    if !png.starts_with(b"\x89PNG") { return None; } let d = dir(); std::fs::create_dir_all(&d).ok()?; let mut old: Vec<PathBuf> = std::fs::read_dir(&d).ok()?.flatten().map(|e| e.path()).collect(); old.sort_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok()); for p in old.iter().rev().skip(7) { let _ = std::fs::remove_file(p); }
    let tm = crate::lang::time(); let n = format!("{} {:04}-{:02}-{:02} {:02}.{:02}.{:02}", crate::lang::t("Picture"), tm.y, tm.mon + 1, tm.day, tm.h, tm.m, tm.s); let mut f = d.join(format!("{n}.png")); let mut i = 2; while f.exists() { f = d.join(format!("{n} {i}.png")); i += 1; } std::fs::write(&f, png).ok()?; Some(f.display().to_string())
}
#[test] fn a_picture_goes_as_one() {
    let d = std::env::temp_dir().join(format!("astra goods {}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let p = |n: &str| d.join(n).display().to_string(); let i = gfx::Image::from(2, 1, vec![0xff112233, 0xff445566]); std::fs::write(p("a ü.png"), i.png()).unwrap(); std::fs::write(p("b.txt"), "x").unwrap();
    let a = p("a ü.png"); assert_eq!(kinds(&a, false), [PNG, LIST, GNOME]); assert_eq!(kinds(&a, true), [PNG]); assert!(bytes(&a, PNG, None).starts_with(b"\x89PNG")); let l = bytes(&a, LIST, None); assert!(String::from_utf8_lossy(&l).ends_with("a%20%C3%BC.png\r\n")); assert_eq!(from_list(&l), std::slice::from_ref(&a));
    let two = format!("{a}\n{}", p("b.txt")); assert_eq!(kinds(&two, true)[0], LIST); assert_eq!(from_list(&bytes(&two, LIST, None)).len(), 2); assert_eq!(kinds("hello", false), TEXT); assert_eq!(bytes("hello", "text/plain", None), b"hello"); assert_eq!(files("/no/such\nthing"), Vec::<String>::new()); assert!(kinds("", false).is_empty()); let _ = std::fs::remove_dir_all(&d);
}

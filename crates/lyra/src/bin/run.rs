//! `astra-run App.apkg [files]`: runs an app of astraOS.
//! `astra-run --open LINK|FILE...`: opened by the desktop with the app for it.
//! `astra-run --start APP [words]`: the desktop starts this app (a program in a cage of its own cannot, it would not be known as ours).
fn main() {
    let mut a = std::env::args().skip(1); let Some(p) = a.next() else { eprintln!("astra-run App.apkg [files]"); std::process::exit(2) }; let mut r: Vec<String> = a.collect();
    if p == "--open" { let files: Vec<String> = r.into_iter().map(|f| match f.strip_prefix("file://") { Some(x) => undo(x), None => f }).collect(); let sent = std::os::unix::net::UnixStream::connect(wire::socket()).and_then(|mut s| { wire::send(&mut s, &wire::ToBoard::Launch { app: String::new(), files })?; wire::send(&mut s, &wire::ToBoard::Bye) }); if let Err(e) = sent { eprintln!("the desktop does not answer: {e}"); std::process::exit(1); } return; }
    if p == "--start" && !r.is_empty() { let app = r.remove(0); if let Err(e) = std::os::unix::net::UnixStream::connect(wire::socket()).and_then(|mut s| { wire::send(&mut s, &wire::ToBoard::Launch { app, files: r })?; wire::send(&mut s, &wire::ToBoard::Bye) }) { eprintln!("the desktop does not answer: {e}"); std::process::exit(1); } return; }
    // some of the system's own are programs of the machine
    if let Ok((_, m)) = lyra::run::Files::open(std::path::Path::new(&p)) { // (an app that stands for a program: `--window` asks for its own window instead)
        let w: Vec<&str> = m.run.split_whitespace().collect(); if r.first().is_some_and(|a| a == "--window") { r.remove(0); } else if let Some(n) = w.first() { use std::os::unix::process::CommandExt; let e = std::process::Command::new(n).args(&w[1..]).args(&r).exec(); eprintln!("{n}: {e}"); if e.kind() != std::io::ErrorKind::NotFound { std::process::exit(1); } } }
    match lyra::run::App::start(std::path::Path::new(&p), r) { Ok(mut a) => a.run(), Err(e) => { eprintln!("{e}"); std::process::exit(1); } }
}
/// %20 and the like.
fn undo(s: &str) -> String { let b = s.as_bytes(); let mut o = vec![]; let mut i = 0; while i < b.len() { let h = b.get(i + 1..i + 3).filter(|_| b[i] == b'%').and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok()); match h { Some(c) => { o.push(c); i += 3; } None => { o.push(b[i]); i += 1; } } } String::from_utf8_lossy(&o).into_owned() }

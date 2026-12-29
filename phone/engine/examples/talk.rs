//! The engine without a phone: talk BASE DIR; a line on stdin is `what {json}`.
use std::io::{BufRead, Write};
fn main() { let a: Vec<String> = std::env::args().collect(); let e = mechat::Engine::new(&a[2], &a[1], "en", "MeChat/0 (trial)"); { let e = e.clone(); std::thread::spawn(move || loop { println!("{}", e.next()); }); } for l in std::io::stdin().lock().lines().map_while(Result::ok) { let (w, v) = l.split_once(' ').unwrap_or((&l, "{}")); println!("= {}", mechat::answer(&e, w, v)); let _ = std::io::stdout().flush(); } }

//! The engine without a phone: talk BASE DIR; a line on stdin is `what {json}`,
//! and what happens is said on stdout, one JSON a line. `new {mail, word, name}`
//! makes an account on a server of one's own, to try things out.
use std::io::{BufRead, Write};
fn main() {
    let a: Vec<String> = std::env::args().collect(); let e = mechat::Engine::new(&a[2], &a[1], "en", "MeChat/0 (trial)"); { let e = e.clone(); std::thread::spawn(move || loop { let l = e.next(); let mut o = std::io::stdout().lock(); let _ = writeln!(o, "{l}"); let _ = o.flush(); }); }
    for l in std::io::stdin().lock().lines().map_while(Result::ok) { let (w, v) = l.split_once(' ').unwrap_or((&l, "{}"));
        let r = if w == "new" { let q: serde_json::Value = serde_json::from_str(v).unwrap_or_default(); let s = |k: &str| q[k].as_str().unwrap_or("").to_string(); match link::site::Me::new(&a[1], &s("name"), &s("mail"), &s("word"), ("Trial", "chat")) { Ok((m, _)) => serde_json::json!({ "ok": true, "with": m }).to_string(), Err(e) => serde_json::json!({ "ok": false, "with": e }).to_string() } } else { mechat::answer(&e, w, v) };
        let mut o = std::io::stdout().lock(); let _ = writeln!(o, "= {r}"); let _ = o.flush(); }
}

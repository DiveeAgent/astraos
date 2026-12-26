//! `apkg`: makes, checks, packs and runs apps of astraOS.
use std::path::PathBuf;

const HELP: &str = "apkg new NAME            a new app, in a folder of its own\napkg check [FOLDER]      reads the code and tells what is wrong\napkg pack [FOLDER] [-o FILE] [-k KEY]   one file, signed\napkg words FOLDER it     what lang/it.txt still lacks\napkg run [FOLDER]        starts it without packing it\napkg info FILE           what is in a package, and whether it is whole\napkg unpack FILE FOLDER";
fn die(s: impl std::fmt::Display) -> ! { eprintln!("{s}"); std::process::exit(1) }
/// The key of the one who makes the app: made the first time.
fn key(k: Option<PathBuf>) -> PathBuf { k.unwrap_or_else(lyra::maker::key) }
fn a_args() -> Vec<String> { std::env::args().collect() }
fn a_has(a: &[String], s: &str) -> bool { a.iter().any(|x| x == s) }
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let get = |f: &str| a.iter().position(|x| x == f).and_then(|i| a.get(i + 1)).map(PathBuf::from); let mut plain = vec![]; let mut skip = false; for x in a.iter().skip(1) { if skip { skip = false; continue; } if x == "-o" || x == "-k" || x == "--system" { skip = true; continue; } plain.push(x.clone()); } let dir = PathBuf::from(plain.first().cloned().unwrap_or(".".into()));
    match a.first().map(|s| s.as_str()) {
        Some("new") => { let n = plain.first().cloned().unwrap_or_else(|| die("a name is needed")); let id: String = n.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect(); if id.is_empty() { die("the name needs letters") } let d = PathBuf::from(&n); if d.exists() { die(format!("{n} exists already")) } std::fs::create_dir_all(d.join("src")).unwrap_or_else(|e| die(e)); let m = wire::json!({ "id": id, "name": n, "version": "1.0.0", "author": std::env::var("USER").unwrap_or_default(), "about": "", "icon": "app", "category": "tools", "opens": [], "allow": [] }); std::fs::write(d.join("app.json"), serde_json::to_string_pretty(&m).unwrap() + "\n").unwrap_or_else(|e| die(e)); std::fs::write(d.join("src/main.lyra"), include_str!("../new.lyra").replace("NAME", &n)).unwrap_or_else(|e| die(e)); println!("{n}: made. Try it with: apkg run {n:?}"); }
        Some("check") => { let (f, _) = lyra::run::Files::open(&dir).unwrap_or_else(|e| die(e)); let c = f.code(); if c.is_empty() { die("there is no code in src/") } let v = lyra::run::check(&c); for f in &v { println!("{}:{}:{}: {}", f.file, f.line, f.col, f.what); } let w = if v.is_empty() { let mut w = lyra::lint::doubled(&c); w.extend(lyra::lint::unknown(&c)); w.extend(lyra::lint::drawn(&c)); w } else { vec![] }; for f in &w { println!("{f}"); } if v.is_empty() && w.is_empty() { println!("good"); } else { std::process::exit(1) } }
        // what there is to translate: one string on a line, first those that are shown, then others
        // what the file of one language lacks, ready to be filled in
        Some("words") if plain.get(1).is_some_and(|l| !l.starts_with('-')) => { let (f, _) = lyra::run::Files::open(&dir).unwrap_or_else(|e| die(e)); let (a, b) = lyra::run::untold(&f, &plain[1]).unwrap_or_else(|e| die(e.iter().map(|f| f.what.clone()).collect::<Vec<_>>().join("\n"))); for s in &a { println!("{} = ", s.replace('\n', "\\n")); } if !b.is_empty() { println!("# in tables, perhaps shown:"); for s in &b { println!("{} = ", s.replace('\n', "\\n")); } } }
        Some("words") => { let (f, _) = lyra::run::Files::open(&dir).unwrap_or_else(|e| die(e)); let (a, b) = lyra::run::words(&f.code()).unwrap_or_else(|e| die(e.iter().map(|f| f.what.clone()).collect::<Vec<_>>().join("\n"))); let esc = |s: &String| s.replace('\n', "\\n"); for s in &a { println!("{}", esc(s)); } if a_has(&a_args(), "--all") { println!("----"); for s in &b { println!("{}", esc(s)); } } }
        Some("pack") => {
            let (_, m) = lyra::run::Files::open(&dir).unwrap_or_else(|e| die(e)); let to = get("-o").unwrap_or_else(|| dir.join(format!("{}.apkg", m.name))); lyra::maker::pack_for(&dir, &key(get("-k")), &to, get("--system").as_ref().and_then(|s| s.to_str())).unwrap_or_else(|e| die(e)); println!("{}", to.display());
        }
        Some("run") => { use std::os::unix::process::CommandExt; let r = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("astra-run"))).filter(|p| p.exists()).unwrap_or("/System/Core/astra-run".into()); let e = std::process::Command::new(r).arg(&dir).args(plain.iter().skip(1)).exec(); die(e) }
        Some("info") => { let p = apkg::Apkg::open(&dir).unwrap_or_else(|e| die(e)); println!("{}", serde_json::to_string_pretty(&p.manifest).unwrap()); for n in p.names() { println!("  {n}"); } match p.check() { Some(k) => println!("whole, signed by {k}"), None => die("this package was changed after it was signed") } }
        Some("unpack") => { let p = apkg::Apkg::open(&dir).unwrap_or_else(|e| die(e)); let t = PathBuf::from(plain.get(1).cloned().unwrap_or_else(|| die("where to?"))); p.unpack(&t).unwrap_or_else(|e| die(e)); std::fs::write(t.join("app.json"), serde_json::to_string_pretty(&p.manifest).unwrap()).unwrap_or_else(|e| die(e)); }
        _ => { println!("{HELP}"); }
    }
}

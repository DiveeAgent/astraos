//! Colours for programs, line by line, and the words that can come next.
use gfx::text::Part;

/// The reference of Lyra: "form<tab>what it does", in parts that begin with "# ".
pub const WORDS: &str = include_str!("words.txt");

/// What can be written here.
#[derive(Clone, Debug, PartialEq)]
pub struct Next { pub name: String, pub form: String, pub about: String }
/// What begins with `p`, best first. `p` may hold a point: ".ma", "files.re".
pub fn next(lang: &str, p: &str, near: &[String]) -> Vec<Next> {
    let low = p.to_lowercase(); let dot = p.find('.'); let mut v: Vec<(u8, Next)> = vec![]; let rank = |n: &str| -> Option<u8> { if n.starts_with(p) { Some(0) } else if n.to_lowercase().starts_with(&low) { Some(1) } else { None } };
    if dot.is_none() { let own = |n: &str| lang == "lyra" && WORDS.lines().any(|l| l.strip_prefix(n).is_some_and(|r| !r.starts_with(|c: char| c.is_alphanumeric()))); for n in near { if n != p && !own(n) { if let Some(r) = rank(n) { v.push((r * 2, Next { name: n.clone(), form: n.clone(), about: String::new() })); } } } }
    if lang == "lyra" {
        // after a point: the members of that table, or else those of any value
        let table = dot.is_some_and(|d| d > 0 && WORDS.lines().any(|l| l.starts_with(&p[..=d]))); let q = if table || dot.is_none() { p } else { &p[dot.unwrap()..] }; let ql = q.to_lowercase();
        for l in WORDS.lines() { let Some((form, about)) = l.split_once('\t') else { continue }; let name: String = form.chars().take_while(|c| c.is_alphanumeric() || *c == '.' || *c == '_').collect(); if name.is_empty() || name == q && form == name { continue; }
            // (`app` and `files` first, not everything that is in them)
            if dot.is_none() && name.contains('.') { let head = name.split('.').next().unwrap_or(""); if !head.is_empty() && head.to_lowercase().starts_with(&ql) && !v.iter().any(|n| n.1.name == head) { v.push((1, Next { name: head.into(), form: format!("{head}."), about: String::new() })); } continue; }
            let r = if name.starts_with(q) { 0 } else if name.to_lowercase().starts_with(&ql) { 1 } else { continue }; if v.iter().any(|n| n.1.name == name && n.1.form == form) { continue; } v.push((r * 2 + 1, Next { name, form: form.into(), about: about.into() })); }
    } else { for w in words(lang) { if *w != p { if let Some(r) = rank(w) { v.push((r * 2 + 1, Next { name: w.to_string(), form: w.to_string(), about: String::new() })); } } } }
    v.sort_by_key(|n| (n.0, n.1.name.len())); let mut o: Vec<Next> = vec![]; for (_, n) in v { if !o.contains(&n) { o.push(n); } } o.truncate(60); o
}
/// The names that a text gives to things.
pub fn names(s: &str) -> Vec<String> {
    let mut v: Vec<String> = vec![]; let mut w = String::new(); let mut n = 0usize; let mut put = |w: &mut String| { if w.len() > 2 && !w.starts_with(|c: char| c.is_ascii_digit()) { if !v.contains(w) && n < 4000 { n += 1; v.push(std::mem::take(w)); } } w.clear(); };
    for c in s.chars() { if c.is_alphanumeric() || c == '_' { w.push(c); } else { put(&mut w); } } put(&mut w); v
}

fn words(lang: &str) -> &'static [&'static str] {
    match lang {
        "lyra" => &["app", "window", "state", "func", "view", "if", "else", "for", "in", "while", "return", "let", "var", "struct", "import", "true", "false", "none", "and", "or", "not", "break", "continue", "match", "on", "every", "spawn", "component", "menu", "command", "sheet", "save", "self"],
        "rs" => &["fn", "let", "mut", "pub", "struct", "enum", "impl", "for", "in", "while", "loop", "if", "else", "match", "return", "use", "mod", "crate", "self", "Self", "super", "trait", "where", "as", "const", "static", "true", "false", "ref", "move", "unsafe", "async", "await", "break", "continue", "type", "dyn"],
        "py" => &["def", "class", "return", "if", "elif", "else", "for", "in", "while", "import", "from", "as", "with", "try", "except", "finally", "raise", "lambda", "True", "False", "None", "and", "or", "not", "is", "pass", "break", "continue", "yield", "global", "async", "await", "self"],
        "js" | "ts" => &["function", "const", "let", "var", "return", "if", "else", "for", "of", "in", "while", "import", "from", "export", "default", "class", "extends", "new", "this", "true", "false", "null", "undefined", "async", "await", "try", "catch", "throw", "typeof", "switch", "case", "break", "continue", "interface", "type"],
        "c" | "cpp" | "h" => &["int", "char", "void", "long", "short", "unsigned", "signed", "float", "double", "struct", "union", "enum", "typedef", "static", "const", "extern", "return", "if", "else", "for", "while", "do", "switch", "case", "break", "continue", "goto", "sizeof", "include", "define", "class", "public", "private", "namespace", "using", "template", "auto", "new", "delete", "true", "false", "NULL", "nullptr"],
        "sh" => &["if", "then", "else", "elif", "fi", "for", "in", "do", "done", "while", "case", "esac", "function", "return", "export", "local", "echo", "exit", "set"],
        _ => &["true", "false", "null"],
    }
}

/// Parts of the line (their inks: see `Theme::code`) and whether a remark or
/// text goes on in the next line.
pub fn parts(lang: &str, l: &str, state: u8) -> (Vec<Part>, u8) {
    if lang.is_empty() || lang == "txt" { return (vec![], 0); }
    let mut out: Vec<Part> = Vec::new(); let b = l.as_bytes(); let mut i = 0; let mut st = state;
    let mut push = |end: usize, ink: u8| { if let Some(p) = out.last_mut() { if p.end == end { return; } if p.ink == ink { p.end = end; return; } } if end > 0 { out.push(Part { end, ink, ..Default::default() }); } };
    if lang == "md" { let ink = if l.starts_with('#') { 1 } else if l.trim_start().starts_with(['-', '*', '>']) { 6 } else if l.starts_with("```") { 5 } else { 0 }; return (vec![Part { end: l.len(), ink, weight: l.starts_with('#').then_some(700), ..Default::default() }], 0); }
    let hash = matches!(lang, "py" | "sh" | "toml" | "yaml"); let ws = words(lang);
    while i < b.len() {
        if st == 1 { match l[i..].find("*/") { Some(n) => { i += n + 2; st = 0; } None => i = b.len() } push(i, 5); continue; }
        let c = b[i];
        if hash && c == b'#' || !hash && b[i..].starts_with(b"//") { i = b.len(); push(i, 5); }
        else if !hash && b[i..].starts_with(b"/*") { st = 1; i += 2; push(i, 5); }
        else if c == b'"' || c == b'\'' && lang != "rs" || c == b'`' && lang != "rs" { let q = c; i += 1; while i < b.len() && b[i] != q { if b[i] == b'\\' { i += 1; } i += 1; } i = (i + 1).min(b.len()); while !l.is_char_boundary(i) { i += 1; } push(i, 3); }
        else if c.is_ascii_digit() { while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'.' && b.get(i + 1).is_some_and(|c| c.is_ascii_digit()) || b[i] == b'_') { i += 1; } push(i, 4); }
        else if c.is_ascii_alphabetic() || c == b'_' || c == b'@' || c >= 0x80 {
            let s = i; i += 1; while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] >= 0x80) { i += 1; } let w = &l[s..i];
            let ink = if ws.contains(&w) { 1 } else if b.get(i) == Some(&b'(') || b.get(i) == Some(&b'!') && lang == "rs" { 6 } else if w.starts_with(|c: char| c.is_uppercase()) { 2 } else { 0 }; push(i, ink);
        } else { i += 1; while !l.is_char_boundary(i) { i += 1; } push(i, if c == b' ' { 0 } else { 7 }); }
    }
    (out, st)
}

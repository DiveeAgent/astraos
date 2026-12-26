//! Small dialogs that scripts of others open with `zenity` or `kdialog`: the
//! same words on the command line, the same answers, and a window of ours.
use serde_json::{json, Map, Value};
use std::io::{BufRead, Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

const CHOOSE: &str = "/System/Applications/Choose.apkg";
/// Programs that glibc-run starts (Steam) see the system in /host.
fn here(p: &str) -> String { if std::path::Path::new(p).exists() { p.into() } else { format!("/host{p}") } }

/// What is asked for: `do` is say, ask, entry, list, progress, files or note.
pub fn zenity(a: &[String]) -> Value {
    let mut m = Map::new(); let mut rest = vec![]; let mut i = 0; m.insert("do".into(), "say".into()); let mut cols = 0; let mut kinds: Vec<Value> = vec![];
    while i < a.len() {
        let Some(f) = a[i].strip_prefix("--") else { rest.push(a[i].clone()); i += 1; continue }; let (k, mut v) = f.split_once('=').map_or((f, None), |(k, v)| (k, Some(v.to_string())));
        // (those that take a value may also have it as the next word)
        if v.is_none() && ["title", "text", "ok-label", "cancel-label", "extra-button", "entry-text", "filename", "file-filter", "column", "percentage", "width", "height", "timeout", "separator", "print-column", "hide-column", "window-icon", "icon-name", "value", "min-value", "max-value", "step", "initial-value"].contains(&k) { i += 1; v = a.get(i).cloned(); }
        let v = v.unwrap_or_default(); let mut set = |k: &str, v: Value| { m.insert(k.into(), v); };
        match k {
            "info" => set("kind", "info".into()), "error" => set("kind", "error".into()), "warning" => set("kind", "warning".into()), "question" => set("do", "ask".into()), "entry" => set("do", "entry".into()), "password" => { set("do", "entry".into()); set("secret", true.into()); } "username" => set("user", true.into()), "list" => set("do", "list".into()), "progress" => set("do", "progress".into()), "file-selection" => set("do", "files".into()), "notification" => set("do", "note".into()), "text-info" | "calendar" | "scale" | "forms" | "color-selection" => set("do", "none".into()),
            "title" => set("title", v.into()), "text" => set("text", v.replace("\\n", "\n").into()), "ok-label" => set("ok", v.into()), "cancel-label" => set("cancel", v.into()), "entry-text" => set("value", v.into()), "filename" => set("from", v.into()), "save" => set("saving", true.into()), "directory" => set("folder", true.into()), "multiple" => set("many", true.into()), "separator" => set("sep", v.into()), "percentage" => set("part", v.parse::<f64>().unwrap_or(0.0).into()), "pulsate" => set("pulse", true.into()), "auto-close" => set("close", true.into()), "no-cancel" => set("fixed", true.into()), "checklist" => set("check", "many".into()), "radiolist" => set("check", "one".into()),
            "column" => cols += 1, "file-filter" => { let (n, p) = v.split_once('|').map_or((v.clone(), v.clone()), |(n, p)| (n.trim().into(), p.into())); let e: Vec<String> = p.split_whitespace().filter_map(|g| g.strip_prefix("*.")).map(|e| e.to_lowercase()).collect(); kinds.push(json!({ "name": n, "kinds": if e.is_empty() || p.split_whitespace().any(|g| g == "*") { Value::Null } else { e.into() } })); }
            _ => {}
        } i += 1;
    }
    if !kinds.is_empty() { m.insert("filters".into(), kinds.into()); m.insert("filter".into(), 0.into()); } m.insert("columns".into(), cols.max(1).into()); if !rest.is_empty() { m.insert("rows".into(), rest.into()); } m.into()
}
/// The dialogs of KDE, in the same words.
pub fn kdialog(a: &[String]) -> Value {
    let mut m = Map::new(); m.insert("do".into(), "none".into()); let mut i = 0; let get = |i: usize| a.get(i).cloned().unwrap_or_default();
    while i < a.len() {
        let mut set = |k: &str, v: Value| { m.insert(k.into(), v); }; let n = get(i); let n = n.trim_start_matches("--");
        match n {
            "title" => { i += 1; set("title", get(i).into()); } "msgbox" | "error" | "sorry" | "detailederror" | "detailedsorry" => { set("do", "say".into()); set("kind", if n == "msgbox" { "info" } else { "error" }.into()); i += 1; set("text", get(i).replace("\\n", "\n").into()); }
            "yesno" | "yesnocancel" | "warningyesno" | "warningcontinuecancel" | "warningyesnocancel" => { set("do", "ask".into()); i += 1; set("text", get(i).replace("\\n", "\n").into()); if n.contains("continue") { set("ok", "Continue".into()); } } "yes-label" | "continue-label" => { i += 1; set("ok", get(i).into()); } "no-label" | "cancel-label" => { i += 1; set("cancel", get(i).into()); }
            "inputbox" | "password" => { set("do", "entry".into()); set("secret", (n == "password").into()); i += 1; set("text", get(i).into()); if n == "inputbox" && a.get(i + 1).is_some_and(|s| !s.starts_with("--")) { i += 1; set("value", get(i).into()); } }
            "getopenfilename" | "getsavefilename" | "getexistingdirectory" => { set("do", "files".into()); set("saving", (n == "getsavefilename").into()); set("folder", (n == "getexistingdirectory").into()); if a.get(i + 1).is_some_and(|s| !s.starts_with("--")) { i += 1; set("from", get(i).into()); } } "multiple" => set("many", true.into()), "passivepopup" => { set("do", "note".into()); i += 1; set("text", get(i).into()); } _ => {}
        } i += 1;
    } m.into()
}
fn open(q: &Value) -> Option<Child> { Command::new(here("/System/Core/astra-run")).arg(here(CHOOSE)).arg(q.to_string()).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok() }
fn answer(o: &str) -> Value { o.split_once("picked ").and_then(|(_, r)| serde_json::Deserializer::from_str(r).into_iter::<Value>().next()?.ok()).unwrap_or_default() }
fn plain(s: &str) -> String { let mut o = String::new(); let mut on = true; for c in s.chars() { match c { '<' => on = false, '>' if !on => on = true, c if on => o.push(c), _ => {} } } o.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&") }

/// 0: yes, 1: no (as `zenity` says it).
pub fn run(name: &str, a: &[String]) -> i32 {
    if a.iter().any(|x| x == "--version") { println!("3.44.0"); return 0; } let mut q = if name == "kdialog" { kdialog(a) } else { zenity(a) }; let what = q["do"].as_str().unwrap_or("").to_string(); let m = q.as_object_mut().unwrap(); if !m.contains_key("title") && std::env::var_os("STEAM_ZENITY").is_some() { m.insert("title".into(), "Steam".into()); } if let Some(t) = m.get("text").and_then(|t| t.as_str()).map(plain) { m.insert("text".into(), t.into()); }
    match what.as_str() {
        "none" => return 1,
        "note" => { let _ = Command::new("notify-send").arg(q["title"].as_str().filter(|t| !t.is_empty()).unwrap_or(q["text"].as_str().unwrap_or(""))).arg(if q["title"].is_string() { q["text"].as_str().unwrap_or("") } else { "" }).status(); return 0; }
        "files" => { let from = q["from"].as_str().unwrap_or("").to_string(); let p = PathBuf::from(&from); let (dir, file) = if from.is_empty() || p.is_dir() { (from.clone(), String::new()) } else { (p.parent().map_or(String::new(), |d| d.display().to_string()), p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned())) }; let m = q.as_object_mut().unwrap(); m.insert("from".into(), dir.into()); m.insert("name".into(), file.into()); for k in ["saving", "folder", "many"] { m.entry(k).or_insert(false.into()); } m.entry("filters").or_insert(json!([])); m.entry("filter").or_insert(0.into()); m.entry("title").or_insert("".into()); m.insert("yes".into(), "".into()); }
        "progress" => return progress(q),
        "list" => { let n = q["columns"].as_u64().unwrap_or(1).max(1) as usize; let mut l: Vec<String> = q["rows"].as_array().map(|r| r.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default(); if l.is_empty() { l = std::io::stdin().lock().lines().map_while(Result::ok).take(4000).collect(); } q["rows"] = l.chunks(n).map(|c| Value::from(c.to_vec())).collect::<Vec<_>>().into(); }
        _ => {}
    }
    let sep = q["sep"].as_str().unwrap_or("|").to_string(); let Some(c) = open(&q) else { return 1 }; let o = c.wait_with_output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default(); let v = answer(&o);
    if what == "files" { let l: Vec<&str> = v["files"].as_array().map(|f| f.iter().filter_map(|f| f.as_str()).collect()).unwrap_or_default(); if l.is_empty() { return 1; } println!("{}", l.join(if name == "kdialog" { "\n" } else { &sep })); return 0; }
    if v["yes"] != true { return if what == "say" { 0 } else { 1 }; } if what == "entry" { println!("{}", v["value"].as_str().unwrap_or("")); } if what == "list" { println!("{}", v["rows"].as_array().map(|r| r.iter().filter_map(|r| r.as_str()).collect::<Vec<_>>().join(&sep)).unwrap_or_default()); } 0
}
/// Numbers and lines with # come in as they come; the window reads them from a file.
fn progress(mut q: Value) -> i32 {
    let f = std::env::var_os("XDG_RUNTIME_DIR").map_or("/tmp".into(), PathBuf::from).join(format!("astra-ask-{}", std::process::id())); let mut now = json!({ "part": q["part"].as_f64().unwrap_or(0.0), "text": q["text"].as_str().unwrap_or("") }); let put = |v: &Value| { let t = f.with_extension("new"); if std::fs::File::create(&t).and_then(|mut o| o.write_all(v.to_string().as_bytes())).is_ok() { let _ = std::fs::rename(&t, &f); } }; put(&now); q["file"] = f.display().to_string().into();
    let Some(mut c) = open(&q) else { return 1 }; let mut out = c.stdout.take(); let (tx, rx) = std::sync::mpsc::channel(); std::thread::spawn(move || { for l in std::io::stdin().lock().lines().map_while(Result::ok) { if tx.send(l).is_err() { break; } } });
    let r = loop {
        if let Ok(Some(_)) = c.try_wait() { let mut s = String::new(); if let Some(o) = &mut out { let _ = o.read_to_string(&mut s); } break if answer(&s)["yes"] == true { 0 } else { 1 }; }
        match rx.recv_timeout(std::time::Duration::from_millis(120)) {
            Ok(l) => { let l = l.trim(); if let Some(t) = l.strip_prefix('#') { now["text"] = plain(t.trim()).into(); } else if let Ok(p) = l.trim_end_matches('%').parse::<f64>() { now["part"] = p.into(); } if now["part"].as_f64().unwrap_or(0.0) >= 100.0 { if q["close"] == true { let _ = c.kill(); let _ = c.wait(); break 0; } now["over"] = true.into(); } put(&now); }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => { if q["close"] == true { let _ = c.kill(); let _ = c.wait(); break 0; } now["over"] = true.into(); put(&now); std::thread::sleep(std::time::Duration::from_millis(200)); } Err(_) => {}
        }
    }; let _ = std::fs::remove_file(&f); r
}

#[test]
fn words_of_zenity() {
    let a = |s: &str| s.split('|').map(String::from).collect::<Vec<_>>(); let q = zenity(&a("--question|--title=Steam|--text|Remove <b>it</b>?|--ok-label=Yes")); assert_eq!((q["do"].as_str(), q["text"].as_str(), q["ok"].as_str()), (Some("ask"), Some("Remove <b>it</b>?"), Some("Yes"))); assert_eq!(plain("a <b>b</b> &amp; c"), "a b & c");
    let q = zenity(&a("--list|--column=A|--column|B|--checklist|1|2|3|4")); assert_eq!((q["columns"].as_u64(), q["rows"].as_array().unwrap().len()), (Some(2), 4)); let q = zenity(&["--file-selection".into(), "--file-filter=Pictures | *.png *.JPG".into()]); assert_eq!(q["filters"][0]["kinds"], json!(["png", "jpg"]));
    let q = kdialog(&a("--title|X|--yesno|Go on?")); assert_eq!((q["do"].as_str(), q["title"].as_str()), (Some("ask"), Some("X"))); assert_eq!(answer("picked {\n \"yes\": true\n}\n")["yes"], true);
}

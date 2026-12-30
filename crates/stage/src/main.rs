//! Shows apps of astraOS where there is no astraOS: on macOS, Windows and
//! Linux. Without anything named it opens Astra Code, which it brings along;
//! Astra Code starts it again, with the app somebody is writing.
#![cfg_attr(windows, windows_subsystem = "windows")]
mod frame;
mod near;
mod script;
mod show;
mod stage;
#[path = "../../../sysboard/src/menu.rs"]
mod menu;
use std::path::{Path, PathBuf};

/// What the menus of the desktop need from around them.
mod board {
    #[derive(Clone, Copy, PartialEq, Debug)]
    pub enum MenuFor { /// a menu of the app itself
        App, Win(u32) }
    #[cfg(test)] impl MenuFor { pub const ANY: MenuFor = MenuFor::App; }
    pub const CTRL: &str = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl" };
}
mod pane { #[derive(Default)] pub struct Acts; }
mod lang { pub use tongue::t; }

/// Set for the programs that are started from here: they run an app.
const CHILD: &str = "ASTRA_STAGE";
/// Set where nobody is to be asked anything.
const QUIET: &str = "ASTRA_QUIET";

/// Where the letters, the symbols and Astra Code itself lie.
fn things() -> PathBuf {
    let exe = std::env::current_exe().and_then(|p| p.canonicalize()).unwrap_or_default(); let d = exe.parent().unwrap_or(Path::new("."));
    for p in [d.join("../Resources"), d.join("things"), d.join("../share/astra-code"), d.join("../lib/astra-code")] { if p.join("assets/fonts").is_dir() { return p; } } d.into()
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect(); if args.first().is_some_and(|a| a == "--version") { println!("Astra Code {}", home::version()); return; }
    let child = std::env::var_os(CHILD).is_some(); let t = things(); let (l, h24, us) = near::language(); let set = |k: &str, v: &str| std::env::set_var(k, v);
    // (nobody else runs yet: this is the time to say where things are)
    if std::env::var_os("ASTRA_ASSETS").is_none() && t.join("assets/fonts").is_dir() { set("ASTRA_ASSETS", &t.join("assets").display().to_string()); }
    set("ASTRA_LANG", &l); if std::env::var_os("ASTRA_WAY").is_none() { set("ASTRA_WAY", &format!("{}{}", if h24 { "24" } else { "12" }, if us { "us" } else { "" })); }
    #[cfg(windows)] set("HOME", &std::env::var("USERPROFILE").unwrap_or("C:/".into()).replace('\\', "/"));
    if child { set(QUIET, "1"); } set(CHILD, "1");
    let own = std::env::var_os("ASTRA_CODE").map(PathBuf::from).or_else(|| Some(t.join("code")).filter(|p| p.join("app.json").exists())).unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/code"));
    let (path, files, ours) = match args.split_first() {
        Some((p, r)) if child => (PathBuf::from(p), r.to_vec(), false),
        Some((p, r)) if p == "--run" && !r.is_empty() => (PathBuf::from(&r[0]), r[1..].to_vec(), false),
        _ => (own, args.iter().filter(|a| !a.starts_with('-')).map(|a| near::whole(a)).collect(), true),
    };
    if args.first().is_some_and(|a| a == "--icon") && args.len() == 4 { script::icon(&args[1], args[2].parse().unwrap_or(256), args[3].parse().unwrap_or(0.0)); return; }
    let name = lyra::run::Files::open(&path).map(|(_, m)| m.name).unwrap_or("Astra Code".into());
    let r = match std::env::var("ASTRA_SCRIPT") { Ok(s) => script::run(&s, path, files, ours, name.clone()), Err(_) => show::run(path, files, ours, name.clone()) };
    if let Err(e) = r { near::fault(&name, &e); std::process::exit(1); }
}

//! Windows of ours in place of windows of others that are drawn as in another
//! age. Steam shows how far its own update is before any of its real windows
//! exist; that window is not shown, ours says the same from what Steam writes.
use crate::board::{Board, Msg}; use crate::lang::{t, tf}; use crate::pane::Acts; use ui::*; use ui::kit::pane::{button};

pub const STEAM: u8 = 7;
pub struct Stand { pub x: u32, pub win: u32, at: f64, said: Step }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Step { pub what: String, pub more: String, pub part: Option<f32> }

/// Is the window without a name of its own the one of Steam's update?
pub fn steam(title: &str, class: &str) -> bool {
    title == "Steam" && class.is_empty() && std::fs::read_dir("/proc").is_ok_and(|d| d.flatten().filter(|e| e.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit())).any(|e| std::fs::read(e.path().join("cmdline")).is_ok_and(|c| { let c = String::from_utf8_lossy(&c); c.contains("/steam\0") && c.contains("-child-update-ui") })))
}
/// The last thing Steam wrote about its update that says something to a person.
pub fn step(log: &str) -> Step {
    for l in log.lines().rev() {
        let l = l.split_once("] ").map_or(l, |x| x.1).trim(); let two = |l: &str| -> Option<(f32, f32)> { let i = l.split_once('(')?.1; let (a, b) = i.split_once(" of ")?; let n = |s: &str| s.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse::<f32>().ok(); Some((n(a)?, n(b.split(' ').next()?)?)) };
        if l.starts_with("Downloading update") { let Some((a, b)) = two(l) else { return Step { what: t("Downloading the update…"), ..Default::default() } }; let mb = |k: f32| crate::control::size(k as f64 * 1024.0); return Step { what: t("Downloading the update…"), more: tf("{} of {}", &mb(a)).replacen("{}", &mb(b), 1), part: Some((a / b.max(1.0)).clamp(0.0, 1.0)) }; }
        for (k, s) in [("Extracting", t("Unpacking the update…")), ("Installing", t("Installing the update…")), ("Cleaning up", t("Almost done…")), ("Update complete", t("Almost done…")), ("Verifying", t("Checking what is there…")), ("Checking for", t("Checking for updates…")), ("Startup - updater", t("Checking for updates…"))] { if l.starts_with(k) { return Step { what: s, ..Default::default() }; } }
        if l.starts_with("Error") || l.starts_with("Fatal") { return Step { what: t("The update failed"), more: l.trim_start_matches("Error: ").to_string(), part: None }; }
    }
    Step { what: t("Checking for updates…"), ..Default::default() }
}
fn view(icon: &str, s: &Step, close: u32) -> View {
    let mut c = column().gap(0.0).align(Side::Fill).fill().bg(Tone::Window).pad4(26.0, 50.0, 26.0, 22.0).add(row().gap(16.0).align(Side::Center).add(app_icon(icon, 60.0)).add(column().gap(3.0).fill_w().add(text(t("Updating Steam"), 17.0).weight(650)).add(text(s.what.clone(), 13.0).col(Tone::Text2).lines(2))));
    c = c.add(space(20.0)).add(progress(s.part)).add(space(9.0)).add(row().h(17.0).add(text(s.more.clone(), 12.0).digits().col(Tone::Text2).lines(1)).add(gap()).add(text(s.part.map_or(String::new(), |p| format!("{} %", (p * 100.0) as u32)), 12.0).digits().col(Tone::Text2)));
    c.add(gap()).add(row().add(gap()).add(button(&t("Cancel"), Look::Soft, close)))
}
fn log() -> String { use std::io::{Read, Seek, SeekFrom}; let mut o = vec![]; if let Ok(mut f) = std::fs::File::open(crate::conf::home().join(".local/share/Steam/logs/bootstrap_log.txt")) { let n = f.metadata().map_or(0, |m| m.len()); let _ = f.seek(SeekFrom::Start(n.saturating_sub(16384))); let _ = f.take(16384).read_to_end(&mut o); } String::from_utf8_lossy(&o).into_owned() }

impl Board {
    pub fn stand_in(&mut self, x: u32) {
        if self.stands.iter().any(|s| s.x == x) { return; } if self.apps.get("steam").is_none() { self.apps.guest("steam", "Steam".into(), String::new()); }
        let s = step(&log()); let icon = self.apps.icon("steam"); let spec = wire::Spec { title: "Steam".into(), w: 440.0, h: 232.0, min_w: 440.0, min_h: 232.0, fixed: true, ..Default::default() };
        let win = self.own_win("steam", STEAM, spec, |a| view(&icon, &s, a.on(Msg::StandOff(x)))); self.clients.landed("steam"); self.dock.landed("steam"); self.stands.push(Stand { x, win, at: self.now, said: s });
    }
    /// The window it stands for has gone.
    pub fn stand_down(&mut self, x: u32) -> bool { let Some(i) = self.stands.iter().position(|s| s.x == x) else { return false }; let s = self.stands.remove(i); self.gone(s.win); true }
    /// Those whose window of ours was closed: the other one is told.
    pub fn stand_tick(&mut self) -> Vec<u32> {
        if self.stands.is_empty() { return vec![]; } let mut shut = vec![]; let mut v = std::mem::take(&mut self.stands); v.retain(|s| { let on = self.wins.iter().any(|w| w.id == s.win && !w.dying); if !on { shut.push(s.x); } on });
        for s in &mut v { if self.now - s.at < 0.25 { continue; } s.at = self.now; let n = step(&log()); if n == s.said { continue; } s.said = n; let icon = self.apps.icon("steam"); let mut a = Acts::default(); let c = view(&icon, &s.said, a.on(Msg::StandOff(s.x))); if let Some(w) = self.win(s.win) { w.acts = a; w.ui.set(c); } self.dirty = true; }
        self.stands = v; shut
    }
}

#[test]
fn what_steam_writes() {
    let s = step("[2026-12-26 03:25:20] Manifest download: send request\n[2026-12-26 03:25:21] Downloading update (40206 of 504927 KB)...\n[2026-12-26 03:25:21] Add pending download: https://x/y\n"); assert!((s.part.unwrap() - 0.0796).abs() < 0.001); assert!(s.more.contains("MB"), "{s:?}");
    let s = step("[2026-12-26 03:25:21] Downloading update (504,927 of 504,927 KB)...\n[2026-12-26 03:28:21] Extracting package...\n"); assert_eq!(s.part, None); assert_eq!(s.what, "Unpacking the update…"); assert_eq!(step("").what, "Checking for updates…");
}

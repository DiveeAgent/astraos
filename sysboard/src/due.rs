//! What is to be said at its time: alarms, reminders, what the calendar has.
//! The apps write `~/.local/share/astra/due/APP.json`, a list of
//! `{ id, title, text, symbol, at, days, h, m, ring }`, and may then be
//! closed: the board keeps the time. `days` (0: Monday) with `h` and `m`
//! come back every week, `at` (seconds since 1970) comes once. What rings
//! starts the app with "ring:ID"; the rest is a notification.
use crate::lang::{self, Time};
use serde::Deserialize;
use std::{collections::HashMap, path::PathBuf, time::SystemTime};

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct One { pub id: String, pub title: String, pub text: String, pub symbol: String, pub at: f64, pub days: Vec<u8>, pub h: u32, pub m: u32, pub ring: bool }
#[derive(Default)]
pub struct Dues { all: HashMap<String, (Option<SystemTime>, Vec<One>)>, last: f64, wrote: f64 }
#[cfg(not(test))] fn dir() -> PathBuf { crate::conf::home().join(".local/share/astra/due") }
/// (what the person who runs the tests has to remember wakes the screen, also in the tests)
#[cfg(test)] fn dir() -> PathBuf { std::env::temp_dir().join("astra-nothing-is-due") }
impl One {
    fn when(&self, t: &Time) -> f64 { if self.days.is_empty() { self.at } else if self.days.contains(&((t.wday as u8 + 6) % 7)) { lang::secs(t.y, t.mon as i32, t.day as i32, self.h as i32, self.m as i32, 0) } else { 0.0 } }
}
impl Dues {
    /// What has become due since the last look: the app, and what it has to say.
    pub fn look(&mut self) -> Vec<(String, One)> {
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64()); let mark = dir().join(".last");
        if self.last == 0.0 { self.last = std::fs::read_to_string(&mark).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(now).clamp(now - 86400.0, now); }
        for e in std::fs::read_dir(dir()).into_iter().flatten().flatten() { let p = e.path(); if p.extension().is_none_or(|x| x != "json") { continue; } let Some(n) = p.file_stem().map(|s| s.to_string_lossy().to_string()) else { continue }; let s = e.metadata().and_then(|m| m.modified()).ok(); let k = self.all.entry(n).or_default(); if k.0 != s || s.is_none() { k.0 = s; k.1 = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default(); } }
        let t = lang::time(); let from = self.last; let mut v: Vec<(String, One)> = self.all.iter().flat_map(|(n, l)| l.1.iter().filter(|o| { let a = o.when(&t); a > from && a <= now && (!o.ring || now - a < 600.0) }).map(|o| (n.clone(), o.clone()))).collect(); v.sort_by(|a, b| a.1.when(&t).total_cmp(&b.1.when(&t)));
        self.last = now; if !v.is_empty() || now - self.wrote > 600.0 { self.wrote = now; if dir().exists() { let _ = std::fs::write(mark, now.to_string()); } } v
    }
}

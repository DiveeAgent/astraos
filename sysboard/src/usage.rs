//! Screen Time: how long which app was in front, day by day. It is counted on
//! this computer, for the person alone, and kept in one file.
use crate::{board::*, control::Dialog, lang::{self, t, tf}};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// So many days are kept.
const KEEP: usize = 56;
/// Nobody touches anything for so long: nobody is there.
const AWAY: f32 = 150.0;
#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Day { /// seconds in front
    pub apps: BTreeMap<String, u32>, pub hours: Vec<u32>, /// messages, and how often it was unlocked
    pub notes: BTreeMap<String, u32>, pub opened: u32,
    /// more time for an app than its limit (seconds); u32::MAX: today it has none
    pub more: BTreeMap<String, u32> }
impl Day { fn total(&self) -> u32 { self.apps.values().sum() } }
#[derive(Default)]
pub struct Usage { days: BTreeMap<String, Day>, last: f64, new: bool, saved: f64, warned: Vec<String>, part: f64 }
fn file() -> std::path::PathBuf { crate::conf::dir().join("usage.json") }
fn key(t: &lang::Time) -> String { format!("{:04}-{:02}-{:02}", t.y, t.mon + 1, t.day) }
impl Usage {
    pub fn load() -> Usage { let days = std::fs::read(file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default(); Usage { days, ..Default::default() } }
    fn save(&mut self) { if !self.new { return; } self.new = false; while self.days.len() > KEEP { self.days.pop_first(); } home::files::soon(file(), serde_json::to_vec(&self.days).unwrap()); }
    fn day(&mut self, t: &lang::Time) -> &mut Day { let d = self.days.entry(key(t)).or_default(); d.hours.resize(24, 0); d }
}
/// "1 h 20 min"
pub fn span(s: u32) -> String { let m = s / 60; if m < 60 { format!("{m} min") } else if m % 60 == 0 { format!("{} h", m / 60) } else { format!("{} h {} min", m / 60, m % 60) } }

impl Board {
    /// Once a second.
    pub fn usage_tick(&mut self) {
        let dt = (self.now - self.usage.last).clamp(0.0, 4.0); self.usage.last = self.now; if !self.conf.usage || self.setup.is_some() { return; }
        let away = self.lock.on || self.rest.on || self.saver.on || self.idle > AWAY && !(self.host.sys.awake || crate::portal::held()); let app = self.active().map(|w| (w.app.clone(), w.id)).filter(|a| !a.0.is_empty());
        if self.now - self.usage.saved > 60.0 || away { self.usage.saved = self.now; self.usage.save(); } let Some((app, id)) = app.filter(|_| !away) else { return };
        self.usage.part += dt; let n = self.usage.part as u32; self.usage.part -= n as f64; if n == 0 { return; } let now = self.time; self.usage.new = true; let d = self.usage.day(&now); d.hours[now.h as usize % 24] += n; let used = { let u = d.apps.entry(app.clone()).or_default(); *u += n; *u };
        let Some(limit) = self.conf.limits.get(&app).copied().filter(|l| *l > 0) else { return }; let more = d.more.get(&app).copied().unwrap_or(0); if more == u32::MAX { return; } let most = limit * 60 + more; let left = most.saturating_sub(used);
        if left == 0 { let name = self.apps.name(&app); let icon = self.apps.icon(&app); self.usage.warned.retain(|a| *a != app); if self.wins.iter().any(|w| w.id == id && w.fit == crate::win::Fit::Full) { self.fit(id, crate::win::Fit::Free); } for i in self.wins.iter().filter(|w| w.app == app && !w.min).map(|w| w.id).collect::<Vec<_>>() { self.minimize(i); }
            self.close_panels(); let say = |k: &str| Some(Box::new(Msg::Conf(k.into(), app.clone().into()))); self.dialog = Some(Dialog { icon, title: tf("Time is up for {}", &name), text: tf("Daily limit: {}.", &span(limit * 60)), yes: t("15 more minutes"), red: false, go: say("limit_more"), or: Some((t("No limit today"), say("limit_none").unwrap())), only: false }); self.about.show(true); self.stale = true; }
        else if left <= 300 && most > 600 && !self.usage.warned.contains(&app) { self.usage.warned.push(app.clone()); let n = self.apps.name(&app); self.notify_own("hourglass-medium.fill", &tf("5 more minutes with {}", &n), &t("You will then have reached the daily limit you set.")); }
    }
    pub fn usage_note(&mut self, app: &str) { if !self.conf.usage || self.setup.is_some() { return; } let now = self.time; *self.usage.day(&now).notes.entry(app.into()).or_default() += 1; self.usage.new = true; }
    pub fn usage_opened(&mut self) { if !self.conf.usage { return; } let now = self.time; self.usage.day(&now).opened += 1; self.usage.new = true; }
    /// More time today: a quarter of an hour, or as much as there is.
    pub fn usage_more(&mut self, app: &str, all: bool) {
        let now = self.time; let limit = self.conf.limits.get(app).copied().unwrap_or(0) * 60; let d = self.usage.day(&now); let used = d.apps.get(app).copied().unwrap_or(0); let m = d.more.entry(app.into()).or_default(); *m = if all { u32::MAX } else { used.saturating_sub(limit) + 900 }; self.usage.new = true;
        self.dialog = None; self.about.show(false); if let Some(w) = self.wins.iter().rev().find(|w| w.app == app).map(|w| w.id) { self.raise(w); } self.stale = true;
    }
    /// The last days, the oldest first; days without anything as well.
    pub fn usage_all(&mut self) -> Value {
        self.usage.save(); let now = lang::time(); let none = Day { hours: vec![0; 24], ..Default::default() }; let l: Vec<Value> = (0..28).rev().map(|n| { let d = lang::at(lang::secs(now.y, now.mon as i32, now.day as i32 - n, 12, 0, 0)); let k = key(&d); let x = self.usage.days.get(&k).unwrap_or(&none);
            json!({ "day": k, "wday": d.wday, "name": match n { 0 => t("Today"), 1 => t("Yesterday"), _ => lang::long_day(&d) }, "total": x.total(), "hours": x.hours, "apps": x.apps.iter().map(|(a, s)| json!({ "id": a, "name": self.apps.name(a), "icon": self.apps.icon(a), "s": s })).collect::<Vec<_>>(), "notes": x.notes.iter().map(|(a, s)| json!({ "id": a, "name": self.apps.name(a), "icon": self.apps.icon(a), "n": s })).collect::<Vec<_>>(), "opened": x.opened }) }).collect(); json!(l)
    }
    pub fn usage_forget(&mut self) { self.usage.days.clear(); self.usage.new = true; self.usage.save(); }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn it_counts_and_ends() {
        let mut b = Board::new(1440, 900, 1.0, crate::conf::Conf { done: true, ..Default::default() }, true); b.setup = None; b.usage = Usage::default(); crate::script::windows(&mut b); b.conf.limits.insert("notes".into(), 1); let go = |b: &mut Board, s: u32| for _ in 0..s * 60 { b.idle = 0.0; b.tick(1.0 / 60.0); }; let used = |b: &Board| b.usage.days.values().next().map_or(0, |d| d.apps.get("notes").copied().unwrap_or(0));
        let n = b.wins.iter().find(|w| w.app == "notes").unwrap().id; b.raise(n); go(&mut b, 30); assert!((28..=31).contains(&used(&b)), "{}", used(&b)); assert!(b.dialog.is_none()); go(&mut b, 32); assert!(b.dialog.is_some() && b.wins.iter().find(|w| w.id == n).unwrap().min);
        b.special("limit_more", &json!("notes")); go(&mut b, 5); assert!(b.dialog.is_none() && !b.wins.iter().find(|w| w.id == n).unwrap().min && used(&b) > 60); let u = used(&b); b.idle = 1000.0; for _ in 0..600 { b.tick(1.0 / 60.0); } assert!(used(&b) <= u + 1); let a = b.usage_all(); let d = &a.as_array().unwrap()[27]; assert_eq!(d["total"].as_u64().unwrap(), d["hours"].as_array().unwrap().iter().map(|h| h.as_u64().unwrap()).sum::<u64>()); assert_eq!((span(45), span(3600), span(4900)), ("0 min".into(), "1 h".into(), "1 h 21 min".into()));
    }
}

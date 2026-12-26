//! What the calendar has for a day. The app Calendar writes the file:
//! a list of `{ "title", "y", "mon" (1-12), "d", "h", "m", "all", "repeat" }`,
//! `repeat` being "", "day", "week", "month" or "year".
use crate::lang::{self, Time};
use serde::Deserialize;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Event { pub title: String, pub y: i32, pub mon: u32, pub d: u32, pub h: u32, pub m: u32, pub all: bool, pub repeat: String }
#[derive(Default)]
pub struct Agenda { pub all: Vec<Event>, stamp: Option<std::time::SystemTime> }
pub fn file() -> std::path::PathBuf { crate::conf::home().join(".local/share/astra/calendar.json") }
impl Event {
    fn on(&self, y: i32, mon: u32, d: u32) -> bool { let (a, b) = ((self.y, self.mon, self.d), (y, mon, d)); if a == b { return true; } if a > b { return false; } match self.repeat.as_str() { "day" => true, "week" => lang::weekday(self.y, self.mon as usize - 1, self.d) == lang::weekday(y, mon as usize - 1, d), "month" => self.d == d, "year" => (self.mon, self.d) == (mon, d), _ => false } }
}
impl Agenda {
    /// true: something has changed.
    pub fn look(&mut self) -> bool { let s = std::fs::metadata(file()).and_then(|m| m.modified()).ok(); if s == self.stamp { return false; } self.stamp = s; self.all = std::fs::read(file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default(); self.all.retain(|e: &Event| (1..=12).contains(&e.mon)); true }
    /// What is still to come today, the next one first.
    pub fn today(&self, t: &Time) -> Vec<&Event> { let mut v: Vec<&Event> = self.all.iter().filter(|e| e.on(t.y, t.mon as u32 + 1, t.day as u32) && (e.all || (e.h, e.m) >= (t.h as u32, t.m as u32))).collect(); v.sort_by_key(|e| (!e.all, e.h, e.m)); v }
}

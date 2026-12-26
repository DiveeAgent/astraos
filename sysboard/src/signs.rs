//! Emoji and signs, and what was copied before: chosen here, written where
//! one was writing. Super and the full stop opens it, Super+Shift+V what was copied.
use crate::board::*;
use crate::lang::t;
use crate::pane::Acts;
use crate::spot::{plain, S};
use crate::win::Owner;
use gfx::{black, rect};
use ui::*;

/// id, symbol, name
const GROUPS: [(&str, &str, &str); 13] = [("recent", "clock", "Used lately"), ("smile", "smiley", "Smileys"), ("hand", "hand-waving", "People"), ("paw", "paw-print", "Animals & Nature"), ("food", "fork-knife", "Food & Drink"), ("ball", "soccer-ball", "Activities"), ("car", "car", "Travel & Places"), ("bulb", "lightbulb", "Objects"), ("heart", "heart", "Symbols"), ("flag", "flag", "Flags"), ("sign", "function", "Letters & Signs"), ("", "", ""), ("copied", "clipboard-text", "Copied before")];
pub const COPIED: u8 = 12;
const ROW: usize = 9;
const CELL: f32 = 40.0;
struct Sign { group: &'static str, sign: &'static str, words: String }
fn all() -> &'static Vec<Sign> { static A: std::sync::OnceLock<Vec<Sign>> = std::sync::OnceLock::new(); A.get_or_init(|| include_str!("../../assets/signs.txt").lines().filter_map(|l| { let mut p = l.split('\t'); Some(Sign { group: p.next()?, sign: p.next()?, words: plain(p.next()?) }) }).collect()) }

impl Board {
    pub fn signs_open(&mut self, group: u8) { let was = self.spot.pane.shown && self.spot.mode == 5 && self.spot.group == group; self.close_panels(); if was || !self.free() { return; } self.spot.start(); self.spot.mode = 5; self.spot.group = if group == 0 && self.conf.signs.is_empty() { 1 } else { group }; }
    /// What is offered now.
    fn signs_now(&self) -> Vec<String> {
        let q = plain(self.spot.text.trim()); if self.spot.group == COPIED { return self.clips.iter().filter(|c| q.is_empty() || plain(c).contains(&q)).take(40).cloned().collect(); }
        if !q.is_empty() { let mut v: Vec<(u8, usize, &str)> = all().iter().enumerate().filter_map(|(i, s)| { if s.sign == self.spot.text.trim() { return Some((0, i, s.sign)); } let k = q.split(' ').map(|w| s.words.split(' ').map(|x| if x == w { 1 } else if x.starts_with(w) { 2 } else if w.len() > 2 && x.contains(w) { 3 } else { 9 }).min().unwrap_or(9)).max()?; (k < 9).then_some((k, i, s.sign)) }).collect(); v.sort(); let mut o: Vec<String> = vec![]; for x in v { if !o.iter().any(|y| y == x.2) { o.push(x.2.into()); } if o.len() == 135 { break; } } return o; }
        if self.spot.group == 0 { return self.conf.signs.clone(); } let g = GROUPS[self.spot.group as usize].0; all().iter().filter(|s| s.group == g).map(|s| s.sign.to_string()).collect()
    }
    pub fn sign_take(&mut self, i: usize, stay: bool) {
        let Some(s) = self.signs_now().get(i).cloned() else { return }; if self.spot.group != COPIED && s.chars().count() < 12 { let mut l = self.conf.signs.clone(); l.retain(|x| *x != s); l.insert(0, s.clone()); l.truncate(ROW * 4); self.conf.signs = l; self.conf.save(); }
        // (a program that draws itself hears of it only when the panel is away)
        if let Some((c, id)) = self.sign_for.take() { self.clients.send(c, &wire::ToApp::Answer { id, ok: true, with: s.into() }); self.spot.hide(); self.stale = true; return; }
        let way = self.top().is_some_and(|i| matches!(self.wins[i].owner, Owner::Way(_))); if !stay || way { self.spot.hide(); } self.stale = true; self.put(&s);
    }
    /// Written where one was writing; without such a place it can be pasted.
    pub fn put(&mut self, s: &str) {
        if let Some(t) = self.notes.writes() { t.pane.ui.paste(s); return; } if self.miria.pane.shown && self.miria.keys { self.miria.pane.ui.paste(s); return; }
        match self.top() {
            Some(i) if matches!(self.wins[i].owner, Owner::Way(_)) => { let n = self.now; self.puts.retain(|p| !matches!(p.1, WayOut::Back)); self.puts.extend([(n + 0.16, WayOut::Say(s.into())), (n + 0.5, WayOut::Said), (n + 2.0, WayOut::Back)]); }
            Some(i) if self.wins[i].ui.writes() => self.wins[i].ui.paste(s),
            _ => { self.copy(s.into()); self.osd.show("clipboard-text.fill", 1.0); }
        }
    }
    /// An app wants one: chosen here, it hears which (`give`), or it is written where one writes there.
    pub fn sign_ask(&mut self, who: Option<(u32, u32)>) -> bool { if !self.free() { return false; } self.spot.hide(); self.spot.mode = 0; self.sign_gone(); self.signs_open(0); self.sign_for = who; true }
    fn sign_gone(&mut self) { if !(self.spot.pane.shown && self.spot.mode == 5) { if let Some((c, id)) = self.sign_for.take() { self.clients.send(c, &wire::ToApp::Answer { id, ok: true, with: serde_json::Value::Null }); } } }
    pub fn puts_tick(&mut self) -> bool { self.sign_gone(); let n = self.now; let mut i = 0; while i < self.puts.len() { if self.puts[i].0 <= n { let p = self.puts.remove(i); self.ways.push(p.1); } else { i += 1; } } !self.puts.is_empty() }
    pub fn signs_key(&mut self, k: &Key) {
        let n = self.signs_now().len(); let list = self.spot.group == COPIED; let w = if list { 1 } else { ROW }; let at = self.spot.at; let last = n.saturating_sub(1); self.stale = true; match k.name.as_str() {
            "escape" => if self.spot.text.is_empty() { self.spot.hide(); } else { self.spot.text.clear(); self.spot.at = 0; }, "down" => self.spot.at = (at + w).min(last), "up" => self.spot.at = at.saturating_sub(w), "right" if !list && self.spot.text.is_empty() | !k.shift => self.spot.at = (at + 1).min(last), "left" if !list => self.spot.at = at.saturating_sub(1),
            "enter" | "return" => self.sign_take(at, k.shift), "tab" => { let mut g = self.spot.group as i32; let n = GROUPS.len() as i32; loop { g = (g + if k.shift { n - 1 } else { 1 }) % n; if !GROUPS[g as usize].0.is_empty() { break; } } self.spot_do(S::Group(g as u8)); }
            _ => { self.spot.pane.ui.key(k); }
        }
    }
    pub fn signs_view(&mut self) {
        let l = self.signs_now(); let sp = &self.spot; let mut a = Acts::default(); let list = sp.group == COPIED; let q = !sp.text.trim().is_empty(); let at = sp.at.min(l.len().saturating_sub(1));
        let mut f = field(sp.text.clone(), t(if list { "Search what was copied" } else { "Search emoji and signs" }), a.text(|s| Msg::Spot(S::Text(s)))).fill_w().focus().key("q"); if let Kind::Field { bare, size, .. } = &mut f.kind { *bare = true; *size = 14.5; }
        let find = row().gap(8.0).h(38.0).fill_w().pad2(13.0, 0.0).round(19.0).bg(Tone::Field).key("find").add(symbol("magnifying-glass.bold", 14.0).col(Tone::Text2)).add(f);
        let name = if q && !list { t("Found") } else { t(GROUPS[sp.group as usize].2) }; let mut inner = column().gap(2.0).align(Side::Fill).fill_w().pad4(12.0, 0.0, 12.0, 10.0).add(text(name, 11.5).weight(600).col(Tone::Text3).pad4(4.0, 2.0, 0.0, 4.0).key("name"));
        if l.is_empty() { inner = inner.add(text(t(if list { "Nothing was copied yet" } else { "Nothing like this" }), 13.0).col(Tone::Text2).pad2(4.0, 22.0).key("none")); }
        else if list { for (i, s) in l.iter().enumerate() { let on = i == at; let mut r = row().fill_w().pad2(11.0, 8.0).round(12.0).key(("c", s)).tap(a.on(Msg::Spot(S::Sign(i)))).add(text(s.trim().replace('\n', " ").chars().take(160).collect::<String>(), 13.0).col(if on { Tone::OnAccent } else { Tone::Text }).lines(2).fill_w()); if on { r = r.bg(Tone::Accent); } else { r = r.hover(Tone::Hover); } r.m.sel = on; inner = inner.add(r); } }
        else { for (y, line) in l.chunks(ROW).enumerate() { let mut r = row().gap(0.0).key(("r", y)); for (x, s) in line.iter().enumerate() { let i = y * ROW + x; let on = i == at; let mut c = pile().size(CELL, CELL).round(11.0).key(("s", i)).press(0.82).tap(a.on(Msg::Spot(S::Sign(i)))).add(text(s.clone(), if all_letters(s) { 21.0 } else { 25.0 }).weight(500)); if on { c = c.bg(Tone::Press).border(1.5, Tone::Accent); } else { c = c.hover(Tone::Hover); } c.m.sel = on; r = r.add(c); } inner = inner.add(r); } }
        let mut tabs = row().gap(1.0).h(44.0).fill_w().pad2(9.0, 0.0).key("tabs"); for (i, g) in GROUPS.iter().enumerate() { if g.0.is_empty() { tabs = tabs.add(gap()); continue; } let on = i as u8 == sp.group && (!q || list); tabs = tabs.add(pile().size(28.5, 30.0).round(10.0).key(("t", g.0)).press(0.85).tap(a.on(Msg::Spot(S::Group(i as u8)))).tip(t(g.2)).add(if on { pile().size(28.5, 28.5).round(10.0).bg(Tone::Press).trans(Trans::Zoom) } else { space(0.0) }).add(symbol(if on { format!("{}.fill", g.1) } else { g.1.into() }, 17.0).col(if on { Tone::Accent } else { Tone::Text2 }))); }
        let card = column().align(Side::Fill).fill().glass(Glass::Panel).border(1.0, Tone::Line).shadow(44.0, 18.0, black(0.42)).round(26.0).clip().key("card").add(column().fill_w().pad4(12.0, 12.0, 12.0, 8.0).add(find)).add(scroll(inner).fill().key(("list", sp.group, q))).add(tabs);
        let (w, h) = (ROW as f32 * CELL + 24.0, 402.0f32.min(self.h - 120.0)); let r = match self.top() { Some(i) => { let r = self.wins[i].r; (r.x + (r.w - w) / 2.0, r.y + r.h - h - 26.0) } None => ((self.w - w) / 2.0, self.h - h - 130.0) };
        let r = rect(r.0.clamp(10.0, (self.w - w - 10.0).max(10.0)).round(), r.1.clamp(crate::bar::H + 10.0, (self.h - h - 14.0).max(crate::bar::H + 10.0)).round(), w, h); self.spot.pane.view(r, |o| { *o = a; card });
    }
}
fn all_letters(s: &str) -> bool { s.chars().all(|c| (c as u32) < 0x2b50 && c != '\u{fe0f}') }
#[cfg(test)]
mod tests { use super::*;
    #[test] fn signs() { assert!(all().len() > 1500); for g in GROUPS.iter().filter(|g| !g.0.is_empty()) { assert!(gfx::symbol::exists(g.1) && gfx::symbol::exists(&format!("{}.fill", g.1)), "{}", g.1); assert!(["recent", "copied"].contains(&g.0) || all().iter().any(|s| s.group == g.0), "{}", g.0); } assert!(all().iter().any(|s| s.sign == "🍕" && s.words.contains("pizza"))); }
}

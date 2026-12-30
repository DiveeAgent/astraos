//! Where the windows were and how large: they open there again.
use crate::board::Board;
use crate::win::{Fit, Owner};
use gfx::{rect, Rect};
use std::collections::BTreeMap;

/// By app and window ("notes/main", "stickies/note.3"): place and size.
pub struct Stays { at: BTreeMap<String, [f32; 4]>, there: bool }
fn file() -> std::path::PathBuf { crate::conf::dir().join("windows.json") }
const MOST: usize = 400;
impl Stays { pub fn load() -> Stays { let b = std::fs::read(file()).ok(); Stays { there: b.is_some(), at: b.and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() } } }
impl Board {
    /// Where a window of this app opens: as it was, or a step beside another one of its kind.
    pub fn stay_of(&self, app: &str, spec: &wire::Spec) -> Option<Rect> {
        if spec.key.is_empty() { return None; } let k = format!("{app}/{}", spec.key); let a = self.work_in(self.stays.at.get(&k).map_or(self.main_r(), |q| self.head_at(q[0] + q[2] / 2.0, q[1] + 20.0))); let twin = self.wins.iter().rev().find(|w| !w.dying && w.stay == k).map(|w| if w.fit == Fit::Free { w.r } else { w.old.unwrap_or(w.r) });
        // (little notes lie beside each other: one looks for room to the right of the last, then below)
        let beside = || if !spec.bare { None } else { let l: Vec<Rect> = self.wins.iter().filter(|w| w.app == app && !w.dying && w.spec.bare && !w.stay.is_empty()).map(|w| w.r).collect(); let r = *l.last()?; let free = |x: f32, y: f32| { let q = rect(x, y, spec.w, spec.h); q.x >= 8.0 && q.y >= a.y && q.right() <= a.right() - 8.0 && q.bottom() <= a.bottom() - 6.0 && !l.iter().any(|o| o.x < q.right() && q.x < o.right() && o.y < q.bottom() && q.y < o.bottom()) }; [(r.right() + 14.0, r.y), (r.x, r.bottom() + 14.0), (r.x - spec.w - 14.0, r.y), (r.x, r.y - spec.h - 14.0)].into_iter().find(|p| free(p.0, p.1)).map(|p| [p.0, p.1, spec.w, spec.h]) };
        let q = twin.map(|r| [r.x + 28.0, r.y + 26.0, r.w, r.h]).or_else(|| self.stays.at.get(&k).copied()).or_else(beside).filter(|q| q.iter().all(|v| v.is_finite()))?;
        let (w, h) = if spec.fixed { (spec.w, spec.h) } else { (q[2].max(spec.min_w), q[3].max(spec.min_h)) }; let (w, h) = (w.min(a.w - 16.0), h.min(a.h - 12.0));
        // (always so that it can be taken hold of, on a smaller screen too)
        Some(rect(q[0].clamp(a.x + 8.0, (a.right() - w - 8.0).max(a.x + 8.0)), q[1].clamp(a.y + 6.0, (a.bottom() - h - 6.0).max(a.y + 6.0)), w, h))
    }
    /// Look now and then where they are now.
    pub fn stay_look(&mut self) {
        let mut new = false; let mut now: BTreeMap<&str, [f32; 4]> = BTreeMap::new();
        for w in self.wins.iter().filter(|w| !w.stay.is_empty() && w.fit == Fit::Free && w.little.is_none() && !w.dying && w.ready && matches!(w.owner, Owner::Client(..))) { now.insert(&w.stay, w.r.arr().map(f32::round)); }
        for (k, r) in now { if self.stays.at.get(k) != Some(&r) { self.stays.at.insert(k.into(), r); new = true; } }
        if !new { return; } while self.stays.at.len() > MOST { let Some(k) = self.stays.at.keys().find(|k| !self.wins.iter().any(|w| w.stay == **k)).cloned() else { break }; self.stays.at.remove(&k); }
        self.stays.there = true; home::files::soon(file(), serde_json::to_vec(&self.stays.at).unwrap_or_default());
    }
    /// Everything opens in the middle again.
    pub fn stay_forget(&mut self) { self.stays.at.clear(); if std::mem::take(&mut self.stays.there) { let _ = std::fs::remove_file(file()); } }
}
#[cfg(test)]
mod tests {
    use crate::{board::Board, conf::Conf, win::Owner};
    #[test] fn a_window_opens_where_it_was() {
        let mut b = Board::new(1440, 900, 1.0, Conf { done: true, ..Default::default() }, true); b.setup = None; b.stay_forget(); let spec = |k: &str| wire::Spec { title: "x".into(), w: 400.0, h: 300.0, min_w: 200.0, min_h: 100.0, key: k.into(), ..Default::default() };
        let id = b.new_win(Owner::Client(1, 1), "notes", spec("main")); { let w = b.win(id).unwrap(); w.ready = true; w.go(gfx::rect(90.0, 120.0, 510.0, 340.0)); } b.stay_look();
        let two = b.new_win(Owner::Client(1, 2), "notes", spec("main")); let r = b.win(two).unwrap().r; assert_eq!((r.x, r.y, r.w, r.h), (118.0, 146.0, 510.0, 340.0)); b.wins.clear();
        let id = b.new_win(Owner::Client(1, 3), "notes", spec("main")); let r = b.win(id).unwrap().r; assert_eq!((r.x, r.y, r.w, r.h), (90.0, 120.0, 510.0, 340.0)); let o = b.new_win(Owner::Client(2, 1), "other", spec("main")); assert_eq!(b.win(o).unwrap().r.w, 400.0);
        b.wins.clear(); b.stays.at.insert("notes/main".into(), [5000.0, 4000.0, 9000.0, 50.0]); let id = b.new_win(Owner::Client(1, 4), "notes", spec("main")); let r = b.win(id).unwrap().r; assert!(r.x >= 8.0 && r.right() <= 1440.0 && r.bottom() <= 900.0 && r.h == 100.0, "{r:?}"); b.stay_forget();
    }
}

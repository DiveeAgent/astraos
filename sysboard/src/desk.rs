//! What lies on the desktop: the files of the folder Desktop, each in its place.
//! They are taken by hand, renamed, thrown away, and put in piles by their kind.
use crate::board::*;
use crate::lang::{t, tf};
use crate::pane::{Acts, Pane};
use gfx::{black, rect, white, Align, Lay, Rec, Rect, Style};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use sysanim::{Motion, Spring};
use ui::{item, line, Item, Key, Theme, Tone};

/// What is done with the chosen ones, or with all of them.
#[derive(Clone, Debug, PartialEq)]
pub enum D { Open, With(String), Look, Info, Name, Says(String), Named, Twin, Pack, Trash, Petal, Copy, Paste, Tidy, Pile(&'static str), New, /// one that lies elsewhere
    Bin(String) }
/// What the pointer is on.
#[derive(Clone, Copy, PartialEq, Debug)]
enum On { Thing(usize), Pile(&'static str) }
struct Thing { path: String, name: String, dir: bool, kind: &'static str, time: u64, size: u64, /// where it is, how much of it there is, how much of its name
    at: Motion<4>, gone: bool, /// how deep it lies in a closed pile
    deep: Option<usize>, /// an app: its picture and its name
    app: Option<(String, String)> }
pub struct Desk { /// where they are when they lie freely: how far from the right and from the top
    loose: BTreeMap<String, [f32; 2]>, list: Vec<Thing>, spots: BTreeMap<String, [i32; 2]>, piles: Vec<(&'static str, Rect, usize)>, open: BTreeSet<&'static str>, pub sel: BTreeSet<String>, /// the keys are for the desktop
    pub on: bool, /// a frame is drawn: from where, to where, and what was chosen before
    band: Option<([f32; 2], [f32; 2], BTreeSet<String>)>, press: Option<(String, [f32; 2], bool)>, /// taken from here, and the pointer was there
    drag: Option<[f32; 2]>, over: Option<usize>, last: (f64, String), pub pane: Pane, naming: Option<(String, String)>, next: f64, eager: f64, stamp: (u64, usize), size: (i32, i32), typed: (f64, String) }
const CW: f32 = 104.0;
const CH: f32 = 108.0;
const ICON: f32 = 62.0;

pub fn folder() -> PathBuf { crate::conf::home().join("Desktop") }
fn frees() -> PathBuf { crate::conf::dir().join("desktop-free.json") }
fn places() -> PathBuf { crate::conf::dir().join("desktop.json") }
fn kind_of(name: &str, dir: bool) -> &'static str {
    if dir { return "folder"; } let e = name.rsplit_once('.').map_or(String::new(), |x| x.1.to_lowercase());
    match e.as_str() { "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "svg" | "heic" => "image", "mp4" | "mkv" | "mov" | "webm" | "avi" | "m4v" | "ogv" => "video", "mp3" | "flac" | "ogg" | "opus" | "m4a" | "wav" | "aac" => "audio", "zip" | "tar" | "gz" | "xz" | "zst" | "bz2" | "7z" | "rar" | "tgz" => "archive", "rs" | "c" | "h" | "cpp" | "py" | "js" | "ts" | "lyra" | "sh" | "html" | "css" | "json" | "toml" | "yaml" | "yml" | "xml" | "java" | "go" => "code", "pdf" => "pdf", "apkg" | "exe" | "msi" | "deb" | "appimage" | "flatpak" | "desktop" => "app", _ => "document" }
}
fn kind_name(k: &str) -> &'static str { match k { "image" => "Pictures", "video" => "Videos", "audio" => "Sounds", "archive" => "Archives", "code" => "Code", "pdf" => "PDF Documents", "app" => "Apps", _ => "Documents" } }
/// A name that is still free in that folder.
fn free(d: &Path, name: &str) -> PathBuf { let mut p = d.join(name); let (a, b) = match name.rsplit_once('.') { Some((a, b)) if !a.is_empty() && !d.join(name).is_dir() => (a.to_string(), format!(".{b}")), _ => (name.to_string(), String::new()) }; let mut i = 2; while p.symlink_metadata().is_ok() { p = d.join(format!("{a} {i}{b}")); i += 1; } p }
/// The picture of a file as it is here; one that shows itself (a photograph) has its own shape.
fn face(b: &Board, t: &Thing) -> (String, bool) { match &t.app { Some(a) => (a.0.clone(), false), None => of_kind(b, t.kind, &t.path, &t.name, t.time) } }
fn of_kind(b: &Board, k: &str, path: &str, name: &str, time: u64) -> (String, bool) { match k { "folder" => ("folder".into(), false), "image" if !name.ends_with(".svg") && !name.ends_with(".heic") => (if time > 0 { format!("{path}?{time}") } else { path.into() }, true), "app" => (b.file_icon(path), false), "document" => ("document".into(), false), k => (format!("doc-{k}"), false) } }
/// The same for any file.
pub fn picture(b: &Board, path: &str, name: &str, dir: bool, time: u64) -> (String, bool) { of_kind(b, kind_of(name, dir), path, name, time) }

impl Desk {
    pub fn new(t: Theme) -> Desk { let spots = std::fs::read(places()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default(); let loose = std::fs::read(frees()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default(); Desk { loose, list: vec![], spots, piles: vec![], open: BTreeSet::new(), sel: BTreeSet::new(), on: false, band: None, press: None, drag: None, over: None, last: (-9.0, String::new()), pane: Pane::new(t), naming: None, next: 0.0, eager: 0.0, stamp: (0, 0), size: (0, 0), typed: (-9.0, String::new()) } }
    /// Something is being done to the folder: look often for a while.
    fn soon(&mut self, now: f64) { self.eager = now + 6.0; self.next = now + 0.12; self.stamp = (0, 0); }
    pub fn writes(&self) -> bool { self.naming.is_some() }
    fn keep(&self) { let _ = std::fs::write(places(), serde_json::to_vec(&self.spots).unwrap_or_default()); if !self.loose.is_empty() { let _ = std::fs::write(frees(), serde_json::to_vec(&self.loose).unwrap_or_default()); } }
    pub fn tick(&mut self, dt: f32) -> bool { let mut go = self.pane.tick(dt); for t in &mut self.list { go |= t.at.tick(dt); } let n = self.list.len(); self.list.retain(|t| !(t.gone && !t.at.moving)); go | (n != self.list.len()) }
    /// Which of them are chosen, in the order in which they lie.
    fn chosen(&self) -> Vec<String> { self.list.iter().filter(|t| !t.gone && self.sel.contains(&t.path)).map(|t| t.path.clone()).collect() }
}

impl Board {
    fn desk_grid(&self) -> (Rect, i32, i32) { let y = crate::bar::H + 12.0; let [l, r, d] = self.dock.gaps(&self.conf); let a = rect(8.0 + l, y, self.w - 20.0 - l - r, self.h - y - d - 2.0); (a, (a.w / CW).floor().max(1.0) as i32, (a.h / CH).floor().max(1.0) as i32) }
    fn desk_cell(&self, c: i32, r: i32) -> Rect { let (a, ..) = self.desk_grid(); rect((a.right() - (c + 1) as f32 * CW).round(), (a.y + r as f32 * CH).round(), CW, CH) }
    /// Look what is in the folder. It is read when it has changed, and now and then for what changed in the files.
    pub fn desk_look(&mut self) {
        let [l, r, d] = self.dock.gaps(&self.conf); let size = ((self.w - l - r) as i32, (self.h - d) as i32); let moved = size != self.desk.size; self.desk.size = size; if moved && !self.desk.list.is_empty() { self.desk_lay(); }
        if cfg!(test) && std::env::var_os("ASTRA_CONFIG").is_none() { return; } if self.now < self.desk.next || !self.free() || !self.conf.desk_icons { return; } self.desk.next = self.now + if self.now < self.desk.eager { ui::later(0.35); 0.35 } else { 2.0 };
        let d = folder(); let at = std::fs::metadata(&d).and_then(|m| m.modified()).ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |m| m.as_nanos() as u64); let n = self.desk.stamp.1 + 1; if at == self.desk.stamp.0 && n < 8 { self.desk.stamp.1 = n; return; } self.desk.stamp = (at, 0);
        let mut new: Vec<(String, String, bool, u64, u64)> = vec![]; for e in std::fs::read_dir(&d).into_iter().flatten().flatten() { let name = e.file_name().to_string_lossy().into_owned(); if name.starts_with('.') || matches!(name.as_str(), "desktop.ini" | "Thumbs.db") { continue; } let Ok(m) = std::fs::metadata(e.path()).or_else(|_| e.metadata()) else { continue }; new.push((e.path().display().to_string(), name, m.is_dir(), m.modified().ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |m| m.as_secs()), m.len())); }
        let mut ch = false; for t in &mut self.desk.list { match new.iter().position(|n| n.0 == t.path && n.2 == t.dir) { Some(i) if !t.gone => { let n = new.swap_remove(i); if t.time != n.3 || t.size != n.4 { ch = true; (t.time, t.size) = (n.3, n.4); } } _ => if !t.gone { ch = true; t.gone = true; let [x, y, ..] = t.at.x; t.at.go_with([x, y, 0.0, 0.0], Spring::new(0.24, 1.0)); } } }
        for (path, name, dir, time, size) in new { ch = true; let kind = kind_of(&name, dir); let app = if kind == "app" { self.app_behind(&path).map(|a| (a.icon.clone(), a.name.clone())) } else { None }; self.desk.list.push(Thing { app, path, kind, name, dir, time, size, at: Motion::new([f32::NAN, 0.0, 0.0, 0.0]).with(Spring::new(0.4, 0.82)).eps(0.01), gone: false, deep: None }); }
        if ch { let l: BTreeSet<String> = self.desk.list.iter().filter(|t| !t.gone).map(|t| t.path.clone()).collect(); self.desk.sel.retain(|p| l.contains(p)); self.desk_lay(); self.dirty = true; }
    }
    /// Everything into its place.
    pub fn desk_lay(&mut self) {
        let (_, cols, rows) = self.desk_grid(); let sort = self.conf.desk_sort.clone(); let piles = self.conf.desk_piles; let mut ix: Vec<usize> = (0..self.desk.list.len()).filter(|i| !self.desk.list[*i].gone).collect(); let low = |i: usize| self.desk.list[i].name.to_lowercase();
        let by = |a: &usize, b: &usize| { let (x, y) = (&self.desk.list[*a], &self.desk.list[*b]); match sort.as_str() { "kind" => (x.kind != "folder", x.kind).cmp(&(y.kind != "folder", y.kind)), "date" => y.time.cmp(&x.time), "size" => y.size.cmp(&x.size), _ => std::cmp::Ordering::Equal }.then_with(|| low(*a).cmp(&low(*b))) }; ix.sort_by(by);
        let mut at: Vec<(usize, Rect, Option<usize>)> = vec![]; let mut heaps = vec![]; let mut n = 0; let mut next = || { let q = (n / rows, n % rows); n += 1; q };
        if piles {
            for k in ["image", "video", "audio", "pdf", "document", "code", "archive", "app"] { let l: Vec<usize> = ix.iter().copied().filter(|i| self.desk.list[*i].kind == k).collect(); if l.is_empty() { continue; } let (c, r) = next(); if l.len() == 1 { at.push((l[0], self.desk_cell(c, r), None)); continue; } let q = self.desk_cell(c, r); heaps.push((k, q, l.len())); let open = self.desk.open.contains(k); for (j, i) in l.into_iter().enumerate() { if open { let (c, r) = next(); at.push((i, self.desk_cell(c, r), None)); } else { at.push((i, q, Some(j))); } } }
            for i in ix.iter().copied().filter(|i| self.desk.list[*i].kind == "folder") { let (c, r) = next(); at.push((i, self.desk_cell(c, r), None)); }
        } else if sort != "none" { for i in ix { let (c, r) = next(); at.push((i, self.desk_cell(c, r), None)); } }
        else {
            // each where it was put; new ones where there is room, from the top right
            let mut full: BTreeSet<[i32; 2]> = BTreeSet::new(); let mut later = vec![]; for i in ix { match self.desk.spots.get(&self.desk.list[i].name).copied() { Some(s) if s[0] < cols && s[1] < rows && s[0] >= 0 && s[1] >= 0 && full.insert(s) => at.push((i, self.desk_cell(s[0], s[1]), None)), s => later.push((i, s.is_some())) } }
            let mut ch = false; for (i, had) in later { let mut k = 0; let s = loop { let s = [k / rows, k % rows]; if full.insert(s) { break s; } k += 1; }; if !had { ch = true; self.desk.spots.insert(self.desk.list[i].name.clone(), s); } at.push((i, self.desk_cell(s[0], s[1]), None)); }
            let there: BTreeSet<&String> = self.desk.list.iter().filter(|t| !t.gone).map(|t| &t.name).collect(); let old: Vec<String> = self.desk.spots.keys().filter(|k| !there.contains(k)).cloned().collect(); if old.len() > 200 { for o in old { self.desk.spots.remove(&o); } ch = true; } if ch { self.desk.keep(); }
        }
        for (i, r, deep) in at { let t = &mut self.desk.list[i]; t.deep = deep; let to = match deep { None => [r.x, r.y, 1.0, 1.0], Some(d) => { let d = d.min(3) as f32; [r.x + d * 4.0 - 4.0, r.y - d * 4.0 + 4.0, if d < 3.0 { 1.0 } else { 0.0 }, 0.0] } }; if t.at.x[0].is_nan() { t.at.jump([to[0], to[1], 0.0, 0.0]); } t.at.go_with(to, Spring::new(0.4, 0.82)); }
        // (freely: those that were put somewhere by hand lie just there)
        if !piles && sort == "none" && self.conf.desk_free { let (a, ..) = self.desk_grid(); for t in self.desk.list.iter_mut().filter(|t| !t.gone) { if let Some(p) = self.desk.loose.get(&t.name) { let to = [(a.right() - p[0]).clamp(a.x, a.right() - CW).round(), (a.y + p[1]).clamp(a.y, a.bottom() - CH).round(), 1.0, 1.0]; t.at.go_with(to, Spring::new(0.4, 0.82)); } } }
        self.desk.piles = heaps; self.dirty = true;
    }
    /// The chosen shape of a thing: the part that is pressed.
    fn desk_body(&self, at: [f32; 4]) -> Rect { rect(at[0] + 10.0, at[1] + 2.0, CW - 20.0, CH - 8.0) }
    fn desk_at(&self, x: f32, y: f32) -> Option<On> {
        if !self.conf.desk_icons { return None; } if let Some(p) = self.desk.piles.iter().find(|p| p.1.inset(8.0).has(x, y)) { return Some(On::Pile(p.0)); }
        self.desk.list.iter().position(|t| !t.gone && t.deep.is_none() && self.desk_body(t.at.to).has(x, y)).map(On::Thing)
    }
    /// The pointer goes over the desktop with something in the hand (`what`), or without.
    pub fn desk_over(&mut self, x: f32, y: f32) { let o = match self.desk_at(x, y) { Some(On::Thing(i)) if self.desk.list[i].dir && !self.desk.sel.contains(&self.desk.list[i].path) => Some(i), _ => None }; if o != self.desk.over { self.desk.over = o; self.dirty = true; } }
    /// The keys are for the desktop now, or no more.
    pub fn desk_focus(&mut self, on: bool) { if self.desk.on != on { self.desk.on = on; if !on { self.desk_named(false); self.desk.sel.clear(); } self.refocus(); } }
    /// true: that was for what lies here
    pub fn desk_down(&mut self, x: f32, y: f32, b: u8) -> bool {
        if self.desk.writes() { if self.desk.pane.has(x, y) { let r = self.desk.pane.r; let sh = self.mods[3]; self.desk.pane.ui.down(x - r.x, y - r.y, b, sh); self.grab = Grab::Top(Z::Desk); return true; } self.desk_named(true); }
        self.desk_focus(true); let more = self.mods[0] || self.mods[3]; let hit = self.desk_at(x, y); self.dirty = true;
        match hit {
            Some(On::Pile(k)) => { if b == 0 { if !self.desk.open.remove(k) { self.desk.open.insert(k); } self.desk.sel.clear(); self.desk_lay(); return true; } if b == 1 { let mut a = Acts::default(); let open = self.desk.open.contains(k); let v = vec![item(&t(if open { "Close Stack" } else { "Open Stack" }), a.on(Msg::Desk(D::Pile(k)))).sym("stack"), line(), self.desk_sorts(&mut a)]; self.shell_menu(v, a, rect(x, y, 0.0, 0.0), true); } true }
            Some(On::Thing(i)) => {
                let p = self.desk.list[i].path.clone(); if b == 1 { if !self.desk.sel.contains(&p) { self.desk.sel = [p].into(); } let mut a = Acts::default(); let v = self.desk_items(&mut a); self.shell_menu(v, a, rect(x, y, 0.0, 0.0), true); return true; } if b != 0 { return true; }
                if more { if !self.desk.sel.remove(&p) { self.desk.sel.insert(p.clone()); } } else if !self.desk.sel.contains(&p) { self.desk.sel = [p.clone()].into(); }
                let twice = !more && self.now - self.desk.last.0 < 0.42 && self.desk.last.1 == p; self.desk.last = (if twice { -9.0 } else { self.now }, p.clone()); if twice { self.desk_do(D::Open); return true; } self.desk.press = Some((p, [x, y], more)); self.grab = Grab::Desk; true
            }
            None => { if b != 0 { if !more { self.desk.sel.clear(); } return false; } if !more { self.desk.sel.clear(); } self.desk.band = Some(([x, y], [x, y], self.desk.sel.clone())); self.grab = Grab::Desk; true }
        }
    }
    pub fn desk_drag(&mut self, x: f32, y: f32) {
        self.dirty = true; if let Some((p, from, _)) = &self.desk.press {
            if (x - from[0]).hypot(y - from[1]) < 5.0 { return; } let l = self.desk.chosen(); if l.is_empty() { return; } let r = self.desk.list.iter().find(|t| t.path == *p).map_or(rect(x, y, 1.0, 1.0), |t| rect(t.at.x[0] + (CW - ICON) / 2.0, t.at.x[1] + 8.0, ICON, ICON)); let mut m = Motion::new(r.arr()).with(Spring::new(0.3, 0.7)).eps(0.05); m.go([x - 28.0, y - 28.0, 56.0, 56.0]); self.desk.drag = Some(*from); self.desk.press = None; self.item = Some((l.join("\n"), m, None)); self.carried = false; self.grab = Grab::Item; return;
        }
        if let Some((a, b, base)) = &mut self.desk.band { *b = [x, y]; let r = rect(a[0].min(x), a[1].min(y), (x - a[0]).abs(), (y - a[1]).abs()); let mut s = base.clone(); for t in self.desk.list.iter().filter(|t| !t.gone && t.deep.is_none()) { let q = rect(t.at.to[0] + 20.0, t.at.to[1] + 8.0, CW - 40.0, CH - 24.0); if q.x < r.right() && q.right() > r.x && q.y < r.bottom() && q.bottom() > r.y { s.insert(t.path.clone()); } } self.desk.sel = s; }
    }
    /// What was carried is somewhere now.
    pub fn desk_dropped(&mut self) { if self.desk.drag.take().is_some() { self.desk.soon(self.now); } self.desk.over = None; self.dirty = true; }
    /// The files that were copied, if it was files.
    fn clip_files(&self) -> Vec<String> { crate::goods::files(&self.clip) }
    pub fn desk_up(&mut self) { if let Some((p, _, more)) = self.desk.press.take() { if !more { self.desk.sel = [p].into(); } } self.desk.band = None; self.dirty = true; }
    /// What takes its time is copied by Files, which tells how far it is.
    fn large(&mut self, l: Vec<PathBuf>, to: &Path, cut: bool) -> bool {
        use std::os::unix::fs::MetadataExt; let on = std::fs::metadata(to).map(|m| m.dev()).ok(); let mut n = 0u64; for p in &l { if let Ok(m) = std::fs::metadata(p) { if cut && Some(m.dev()) == on { continue; } n += if m.is_dir() { 1 << 26 } else { m.len() }; } } if n < 1 << 26 { return false; }
        self.start_with("files", &format!("carry:{}", serde_json::json!({ "l": l, "to": to, "cut": cut }))); true
    }
    /// Something was let go over the desktop: a thing of ours finds another place, one from elsewhere comes to lie here.
    pub fn desk_drop(&mut self, x: f32, y: f32, what: &str) {
        let from = self.desk.drag.take(); let into = self.desk.over.take().and_then(|i| self.desk.list.get(i)).map(|t| PathBuf::from(&t.path)); if !self.conf.desk_icons { return; } let (a, cols, rows) = self.desk_grid(); let cell = |x: f32, y: f32| [((a.right() - x) / CW).floor().clamp(0.0, (cols - 1) as f32) as i32, ((y - a.y) / CH).floor().clamp(0.0, (rows - 1) as f32) as i32]; let copy = self.mods[0] || self.foreign;
        let l: Vec<PathBuf> = what.lines().filter(|l| l.starts_with('/')).map(PathBuf::from).collect(); if l.is_empty() { return; } self.desk_focus(true); self.dirty = true;
        if let (Some(f), None) = (from, &into) {
            if self.conf.desk_piles || self.conf.desk_sort != "none" { return; } if self.conf.desk_free { for t in self.desk.list.iter().filter(|t| !t.gone && l.iter().any(|p| p.as_os_str() == t.path.as_str())) { let at = [(t.at.to[0] + x - f[0]).clamp(a.x, a.right() - CW), (t.at.to[1] + y - f[1]).clamp(a.y, a.bottom() - CH)]; self.desk.loose.insert(t.name.clone(), [a.right() - at[0], at[1] - a.y]); } self.desk.keep(); self.desk_lay(); return; }
            let (q, w) = (cell(f[0], f[1]), cell(x, y)); let by = [w[0] - q[0], w[1] - q[1]]; let mine: Vec<String> = l.iter().filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).collect();
            let mut full: BTreeSet<[i32; 2]> = self.desk.list.iter().filter(|t| !t.gone && !mine.contains(&t.name)).filter_map(|t| self.desk.spots.get(&t.name).copied()).collect();
            for n in mine { let o = self.desk.spots.get(&n).copied().unwrap_or([0, 0]); let to = [(o[0] + by[0]).clamp(0, cols - 1), (o[1] + by[1]).clamp(0, rows - 1)]; let s = near(to, cols, rows, &full); full.insert(s); self.desk.spots.insert(n, s); } self.desk.keep(); self.desk_lay(); return;
        }
        // (files come to where they were let go)
        let d = into.clone().unwrap_or_else(folder); let mut full: BTreeSet<[i32; 2]> = self.desk.list.iter().filter(|t| !t.gone).filter_map(|t| self.desk.spots.get(&t.name).copied()).collect(); let mut go = vec![]; for p in l { if p.parent() == Some(&d) || p == d || d.starts_with(&p) { continue; } let to = free(&d, &p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()); if into.is_none() { let s = near(cell(x, y), cols, rows, &full); full.insert(s); if let Some(n) = to.file_name() { self.desk.spots.insert(n.to_string_lossy().into_owned(), s); } } go.push((p, to)); }
        if go.is_empty() { return; } self.desk.keep(); self.desk.sel = go.iter().map(|g| g.1.display().to_string()).collect(); self.desk.soon(self.now); if self.large(go.iter().map(|g| g.0.clone()).collect(), &d, !copy) { return; } self.host.job(move || for (p, to) in go { bring(&p, &to, copy); });
    }

    pub fn desk_soon(&mut self) { let n = self.now; self.desk.soon(n); }
    fn desk_sorts(&self, a: &mut Acts) -> Item { let now = self.conf.desk_sort.clone(); let mut one = |k: &str, n: &str| item(&t(n), a.on(Msg::Conf("desk_sort".into(), k.into()))).on(now == k); let v = vec![one("none", "None"), line(), one("name", "Name"), one("kind", "Kind"), one("date", "Date"), one("size", "Size")]; item(&t("Sort By"), 0).sym("sort-ascending").sub(v) }
    /// The desktop as a whole: for its menu.
    pub fn desk_ways(&self, a: &mut Acts) -> Vec<Item> {
        let mut v = vec![]; let n = self.clip_files().len(); if n > 0 { v.push(item(&if n == 1 { t("Paste") } else { tf("Paste {} Items", &n.to_string()) }, a.on(Msg::Desk(D::Paste))).sym("clipboard").keys("cmd+v")); }
        let (on, pl) = (self.conf.desk_icons, self.conf.desk_piles); if on { v.push(item(&t("Use Stacks"), a.on(Msg::Conf("desk_piles".into(), (!pl).into()))).sym("stack").on(pl)); v.push(self.desk_sorts(a)); if !pl && self.conf.desk_sort == "none" { v.push(item(&t("Place Freely"), a.on(Msg::Conf("desk_free".into(), (!self.conf.desk_free).into()))).sym("arrows-out-cardinal").on(self.conf.desk_free)); v.push(item(&t("Clean Up"), a.on(Msg::Desk(D::Tidy))).sym("squares-four")); } }
        if !self.conf.widget_at.is_empty() { v.push(item(&t("Line Up Widgets"), a.on(Msg::Conf("widget_at".into(), serde_json::json!({})))).sym("columns")); }
        v.push(item(&t("Show Files Here"), a.on(Msg::Conf("desk_icons".into(), (!on).into()))).sym("eye").on(on)); v
    }
    fn desk_items(&self, a: &mut Acts) -> Vec<Item> {
        let l = self.desk.chosen(); let one = l.len() == 1; let dir = one && Path::new(&l[0]).is_dir(); let d = |a: &mut Acts, s: &str, x: D| item(&t(s), a.on(Msg::Desk(x))); let mut v = vec![d(a, "Open", D::Open).sym("arrow-square-out")];
        if !dir { let e: Vec<String> = l.iter().map(|p| p.rsplit('.').next().unwrap_or("").to_lowercase()).collect(); let mut apps: Vec<(bool, String, String)> = self.apps.all.iter().filter(|x| !x.hidden && !x.opens.is_empty()).map(|x| (!e.iter().all(|e| x.opens.iter().any(|o| o == e)), x.name.clone(), x.id.clone())).collect(); apps.sort(); let n = apps.iter().filter(|x| !x.0).count(); let mut k = vec![]; for (i, (_, n2, id)) in apps.into_iter().enumerate() { if i == n && n > 0 { k.push(line()); } k.push(item(&n2, a.on(Msg::Desk(D::With(id))))); } v.push(item(&t("Open With"), 0).sym("app-window").sub(k)); }
        if one { v.push(d(a, "Preview", D::Look).sym("eye").keys("space")); v.push(d(a, "Get Info", D::Info).sym("info").keys("cmd+i")); } v.push(line()); if one { v.push(d(a, "Rename", D::Name).sym("pencil-simple").keys("f2")); }
        v.push(d(a, "Copy", D::Copy).sym("copy").keys("cmd+c")); v.push(d(a, "Duplicate", D::Twin).sym("copy-simple").keys("cmd+d")); v.push(d(a, "Compress", D::Pack).sym("file-zip")); v.push(d(a, "Send with PetalDrop", D::Petal).sym("flower-lotus")); v.push(line()); v.push(d(a, "Move to Trash", D::Trash).sym("trash").keys("cmd+backspace").red()); v
    }
    pub fn desk_do(&mut self, d: D) {
        let l = self.desk.chosen(); let now = self.now;
        match d {
            D::Open => for p in l.into_iter().take(12) { self.open_file(&p); }, D::With(id) => if let Some(a) = self.apps.get(&id).cloned() { if let Some(c) = self.clients.by_app(&id) { self.clients.send(c, &wire::ToApp::Files(l)); self.open_app(&id); } else { self.dock.bounce(&id); self.clients.launch(&a, &l, &self.conf); } },
            D::Look | D::Info => if let Some(p) = l.first() { self.start_with("files", &format!("{}:{p}", if d == D::Look { "look" } else { "info" })); },
            D::Name => if let Some(p) = l.first() { let n = p.rsplit('/').next().unwrap_or("").to_string(); self.desk.naming = Some((p.clone(), n)); self.desk.pane.show(true); self.desk_view(); let stem = if Path::new(p).is_dir() { p.rsplit('/').next().unwrap_or("").len() } else { let n = p.rsplit('/').next().unwrap_or(""); n.rfind('.').filter(|i| *i > 0).unwrap_or(n.len()) }; self.desk.pane.ui.mark(0, stem); }
            D::Says(s) => if let Some(n) = &mut self.desk.naming { n.1 = s; }, D::Named => self.desk_named(true),
            D::Twin => { let g: Vec<(PathBuf, PathBuf)> = l.iter().map(|p| (PathBuf::from(p), free(&folder(), p.rsplit('/').next().unwrap_or("")))).collect(); self.desk.sel = g.iter().map(|g| g.1.display().to_string()).collect(); self.desk.soon(now); self.host.job(move || for (p, to) in g { bring(&p, &to, true); }); }
            D::Pack => { let n: Vec<String> = l.iter().filter_map(|p| p.rsplit('/').next().map(String::from)).collect(); if n.is_empty() { return; } let base = if n.len() == 1 { Path::new(&n[0]).file_stem().map_or(n[0].clone(), |s| s.to_string_lossy().into_owned()) } else { t("Archive") }; let to = free(&folder(), &format!("{base}.zip")); self.desk.soon(now); self.host.job(move || { let _ = std::process::Command::new("zip").args(["-r", "-q"]).arg(&to).arg("--").args(&n).current_dir(folder()).output(); }); }
            D::Trash => { let mut k = 0; for p in &l { k += crate::host::trash(p) as usize; } if k > 0 { crate::sound::play("trash"); } self.desk.sel.clear(); self.desk.soon(now); self.desk.next = 0.0; self.desk_look(); }
            D::Bin(p) => { if crate::host::trash(&p) { crate::sound::play("trash"); } self.fold.pane.show(false); }
            D::Petal => self.petal_open(l), D::Copy => if !l.is_empty() { self.copy(l.join("\n")); },
            D::Paste if { let l: Vec<PathBuf> = self.clip_files().iter().map(PathBuf::from).collect(); self.large(l, &folder(), false) } => {}
            D::Paste => { let g: Vec<(PathBuf, PathBuf)> = self.clip_files().iter().map(|p| (PathBuf::from(p), free(&folder(), p.rsplit('/').next().unwrap_or("")))).collect(); self.desk.sel = g.iter().map(|g| g.1.display().to_string()).collect(); self.desk.soon(now); self.host.job(move || for (p, to) in g { bring(&p, &to, true); }); }
            D::Tidy => { self.desk.loose.clear(); let _ = std::fs::remove_file(frees()); let mut l: Vec<&Thing> = self.desk.list.iter().filter(|t| !t.gone).collect(); l.sort_by(|a, b| (a.at.to[0] as i32, b.at.to[1] as i32).cmp(&(b.at.to[0] as i32, a.at.to[1] as i32)).reverse()); let rows = self.desk_grid().2; self.desk.spots = l.iter().enumerate().map(|(i, t)| (t.name.clone(), [i as i32 / rows, i as i32 % rows])).collect(); self.desk.keep(); self.desk_lay(); }
            D::Pile(k) => { if !self.desk.open.remove(k) { self.desk.open.insert(k); } self.desk_lay(); }
            D::New => { if !self.conf.desk_icons { let p = free(&folder(), &t("New Folder")); let _ = std::fs::create_dir_all(&p); self.open_file(&folder().display().to_string()); return; } let p = free(&folder(), &t("New Folder")); if std::fs::create_dir_all(&p).is_err() { return; } let p = p.display().to_string(); self.desk_focus(true); self.desk.sel = [p].into(); self.desk.next = 0.0; self.desk.stamp = (0, 0); self.desk_look(); self.desk_do(D::Name); }
        }
        self.stale = true; self.dirty = true;
    }
    /// The new name stands, or it was not meant.
    fn desk_named(&mut self, yes: bool) {
        let Some((p, n)) = self.desk.naming.take() else { return }; self.desk.pane.show(false); self.dirty = true; let n = n.trim().to_string(); let old = p.rsplit('/').next().unwrap_or("").to_string(); if !yes || n.is_empty() || n == old { return; }
        if n.contains('/') || n.starts_with('.') || n.len() > 250 { return self.notify_own("warning-circle.fill", &t("This name cannot be used"), &n); } let to = folder().join(&n); if to.symlink_metadata().is_ok() && n.to_lowercase() != old.to_lowercase() { return self.notify_own("warning-circle.fill", &t("This name already exists"), &n); }
        if std::fs::rename(&p, &to).is_err() { return self.notify_own("warning-circle.fill", &t("It could not be renamed"), &old); } if let Some(s) = self.desk.spots.remove(&old) { self.desk.spots.insert(n.clone(), s); self.desk.keep(); }
        let to = to.display().to_string(); if let Some(t) = self.desk.list.iter_mut().find(|t| t.path == p) { t.kind = kind_of(&n, t.dir); t.path = to.clone(); t.name = n; } self.desk.sel = [to].into(); self.desk_lay();
    }
    /// The field in which a name is written.
    pub fn desk_view(&mut self) {
        let Some((p, n)) = self.desk.naming.clone() else { return }; let Some(at) = self.desk.list.iter().find(|t| t.path == p).map(|t| t.at.to) else { return }; let w = CW + 36.0; let r = rect((at[0] + CW / 2.0 - w / 2.0).min(self.w - w - 6.0), at[1] + ICON + 10.0, w, 30.0);
        self.desk.pane.view(r, |a| { let mut f = ui::field(n, "", a.text(|s| Msg::Desk(D::Says(s)))).fill_w().focus().key("name"); if let ui::Kind::Field { done, size, center, .. } = &mut f.kind { *done = a.on(Msg::Desk(D::Named)); *size = 12.5; *center = true; } ui::column().fill().align(ui::Side::Fill).round(9.0).bg(Tone::Window).border(1.5, Tone::Accent).add(f.h(30.0)) });
    }
    /// true: that was for the desktop
    pub fn desk_key(&mut self, k: &Key, c: &str) -> bool {
        if self.desk.writes() { if k.name == "escape" { self.desk_named(false); } else { self.desk.pane.ui.key(k); } self.stale = true; return true; } if !self.conf.desk_icons { return false; } self.dirty = true; let some = !self.desk.sel.is_empty();
        match c {
            "escape" => self.desk.sel.clear(), "enter" | "return" | "cmd+down" | "cmd+o" if some => self.desk_do(D::Open), "f2" if some => self.desk_do(D::Name), "space" | " " if some => self.desk_do(D::Look), "cmd+i" if some => self.desk_do(D::Info), "delete" | "cmd+backspace" if some => self.desk_do(D::Trash), "cmd+c" if some => self.desk_do(D::Copy), "cmd+d" if some => self.desk_do(D::Twin), "cmd+v" if !self.clip_files().is_empty() => self.desk_do(D::Paste), "cmd+shift+n" => self.desk_do(D::New),
            "cmd+a" => self.desk.sel = self.desk.list.iter().filter(|t| !t.gone && t.deep.is_none()).map(|t| t.path.clone()).collect(),
            "menu" | "shift+f10" => { if some { let at = self.desk.list.iter().find(|t| self.desk.sel.contains(&t.path)).map_or([0.0; 4], |t| t.at.to); let mut a = Acts::default(); let v = self.desk_items(&mut a); self.shell_menu(v, a, rect(at[0] + 20.0, at[1] + 8.0, ICON, ICON), false); } else { self.desk_menu(); } }
            "left" | "right" | "up" | "down" => {
                let l: Vec<&Thing> = self.desk.list.iter().filter(|t| !t.gone && t.deep.is_none()).collect(); let Some(o) = l.iter().find(|t| self.desk.sel.contains(&t.path)).map(|t| t.at.to) else { let f = l.iter().max_by(|a, b| (a.at.to[0], -a.at.to[1]).partial_cmp(&(b.at.to[0], -b.at.to[1])).unwrap()).map(|t| t.path.clone()); self.desk.sel = f.into_iter().collect(); return true };
                let far = |t: &Thing| { let (dx, dy) = (t.at.to[0] - o[0], t.at.to[1] - o[1]); let (a, b) = match c { "left" => (-dx, dy), "right" => (dx, dy), "up" => (-dy, dx), _ => (dy, dx) }; (a > 10.0).then_some(a + b.abs() * 3.0) }; if let Some(p) = l.iter().filter_map(|t| far(t).map(|f| (f, &t.path))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1.clone()) { self.desk.sel = [p].into(); }
            }
            _ => { let s = k.text.to_lowercase(); if k.cmd || k.ctrl || k.alt || s.trim().is_empty() || s.chars().any(|c| c.is_control()) { return false; } let y = &mut self.desk.typed; if self.now - y.0 > 1.0 { y.1.clear(); } y.0 = self.now; y.1 += &s; let q = y.1.clone(); let mut l: Vec<(&String, &String)> = self.desk.list.iter().filter(|t| !t.gone && t.deep.is_none()).map(|t| (&t.name, &t.path)).collect(); l.sort(); if let Some(p) = l.into_iter().find(|x| x.0.to_lowercase().starts_with(&q)).map(|x| x.1.clone()) { self.desk.sel = [p].into(); } }
        }
        true
    }

    pub fn desk_draw(&mut self, c: &mut Rec) {
        if !self.conf.desk_icons { return; } let th = self.theme; let taken = self.desk.drag.is_some(); let st = Style::new(12.5, 500); let lay = Lay { width: CW - 6.0, align: Align::Center, lines: 2 }; let (wall, k0) = (self.wall_soft.clone(), self.wall_soft.w as f32 / self.w);
        // (dark words where the wallpaper is light)
        let light = move |x: f32, y: f32| { let p = wall.px(); let mut l = 0.0; for (i, j) in [(0.15, 0.2), (0.5, 0.2), (0.85, 0.2), (0.15, 0.8), (0.5, 0.8), (0.85, 0.8)] { let (a, b) = ((((x + i * CW) * k0) as i32).clamp(0, wall.w - 1), (((y + j * 28.0) * k0) as i32).clamp(0, wall.h - 1)); let v = p.get((b * wall.w + a) as usize).copied().unwrap_or(0); l += 0.299 * (v >> 16 & 255) as f32 + 0.587 * (v >> 8 & 255) as f32 + 0.114 * (v & 255) as f32; } l / 6.0 / 255.0 > 0.66 };
        let words = |c: &mut Rec, s: &str, x: f32, y: f32, k: f32, on: bool| { let t = gfx::text(s, &st, &lay); let x = x + 3.0; if on { c.fill(rect(x + (CW - 6.0 - t.w) / 2.0 - 6.0, y - 2.0, t.w + 12.0, t.h + 4.0), 7.0, th.accent.fade(k)); c.text(&t, x, y, th.accent.ink().fade(k)); } else if light(x, y) { c.text(&t, x, y + 1.0, white(0.5 * k)); c.text(&t, x, y + 0.5, white(0.3 * k)); c.text(&t, x, y, gfx::hex(0x17171b).fade(k)); } else { c.text(&t, x, y + 1.0, black(0.55 * k)); c.text(&t, x, y + 0.5, black(0.35 * k)); c.text(&t, x, y, white(k)); } };
        // (of a pile the lowest is drawn first)
        let mut ix: Vec<usize> = (0..self.desk.list.len()).collect(); ix.sort_by_key(|i| std::cmp::Reverse(self.desk.list[*i].deep.unwrap_or(0))); let naming = self.desk.naming.as_ref().map(|n| n.0.clone());
        for i in ix {
            let t = &self.desk.list[i]; let [x, y, a, n] = t.at.x; if a < 0.01 || x.is_nan() { continue; } let a = a.min(1.0) * if taken && self.desk.sel.contains(&t.path) { 0.4 } else { 1.0 }; let sel = self.desk.sel.contains(&t.path); let q = rect(x + (CW - ICON) / 2.0, y + 7.0, ICON, ICON); let (f, own) = face(self, t); let over = self.desk.over == Some(i);
            let keep = c.fluid; c.fluid |= t.at.moving; if sel || over { c.fill(q.inset(-6.0), 14.0, if over { th.accent.fade(0.45) } else { white(0.2) }); c.ring(q.inset(-6.0), 14.0, 1.0, white(0.16)); }
            c.with(|c| { c.fade(a); match gfx::assets::fetch(&f, 128.0) {
                Ok(i) if own => { let k = ((ICON + 6.0) / i.w as f32).min(ICON / i.h as f32); let r = q.mid((i.w as f32 * k).round().max(8.0), (i.h as f32 * k).round().max(8.0)); c.shadow(r, 5.0, 7.0, 2.0, black(0.32), true); c.image(&i, None, r, 5.0, None); c.ring(r, 5.0, 1.0, white(0.75)); }
                Ok(i) => c.image(&i, None, q, 0.0, None), Err(wait) => if !wait || own { if let Ok(i) = gfx::assets::fetch(if own { "doc-image" } else { "document" }, 128.0) { c.image(&i, None, q, 0.0, None); } } } });
            if n > 0.01 && naming.as_ref() != Some(&t.path) { words(c, t.app.as_ref().map_or(&t.name, |a| &a.1), x, y + ICON + 12.0, n.min(1.0) * a, sel); } c.fluid = keep;
        }
        for (k, r, n) in &self.desk.piles { let q = rect(r.x + (CW - ICON) / 2.0, r.y + 7.0, ICON, ICON); if self.desk.open.contains(k) { let g = q.mid(46.0, 46.0); c.fill(g, 23.0, black(0.28)); c.ring(g, 23.0, 1.0, white(0.35)); c.symbol("caret-down.bold", g.mid(20.0, 20.0), white(1.0)); } else if *n > 1 { let s = gfx::text(&n.to_string(), &Style::new(11.5, 650), &Lay::default()); let w = (s.w + 11.0).max(20.0); let b = rect(q.right() - w * 0.55, q.y - 5.0, w, 20.0); c.fill(b, 10.0, black(0.62)); c.ring(b, 10.0, 1.0, white(0.25)); c.text(&s, b.cx() - s.w / 2.0, b.cy() - s.h / 2.0, white(1.0)); } words(c, &t(kind_name(k)), r.x, r.y + ICON + 12.0, 1.0, false); }
        if let Some((a, b, _)) = &self.desk.band { let r = rect(a[0].min(b[0]), a[1].min(b[1]), (b[0] - a[0]).abs(), (b[1] - a[1]).abs()); if r.w + r.h > 3.0 { let keep = c.fluid; c.fluid = true; c.fill(r, 3.0, white(0.16)); c.ring(r, 3.0, 1.0, white(0.6)); c.fluid = keep; } }
        self.desk.pane.draw(c);
    }
}
/// The free place that is nearest to this one.
fn near(to: [i32; 2], cols: i32, rows: i32, full: &BTreeSet<[i32; 2]>) -> [i32; 2] { let mut l: Vec<[i32; 2]> = (0..cols).flat_map(|c| (0..rows).map(move |r| [c, r])).filter(|s| !full.contains(s)).collect(); l.sort_by_key(|s| ((s[0] - to[0]).pow(2) + (s[1] - to[1]).pow(2), s[0], s[1])); l.first().copied().unwrap_or(to) }
/// A file comes into a folder, under a name that is free there.
pub fn into(f: &str, d: &Path) { let p = Path::new(f); if p.parent() == Some(d) || d.starts_with(p) { return; } if let Some(n) = p.file_name() { bring(p, &free(d, &n.to_string_lossy()), false); } }
/// A file or a folder to another place; to another disk it is copied first.
fn bring(p: &Path, to: &Path, copy: bool) { if !copy && std::fs::rename(p, to).is_ok() { return; } let (p, to) = (p.display().to_string(), to.display().to_string()); if copy { crate::host::ok("cp", &["-a", "--", &p, &to]); } else { crate::host::ok("mv", &["--", &p, &to]); } }
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn the_nearest_free_place() { let mut f = BTreeSet::new(); assert_eq!(near([3, 2], 6, 5, &f), [3, 2]); f.insert([3, 2]); assert_ne!(near([3, 2], 6, 5, &f), [3, 2]); assert_eq!(near([90, 90], 6, 5, &f), [5, 4]); for c in 0..6 { for r in 0..5 { f.insert([c, r]); } } assert_eq!(near([1, 1], 6, 5, &f), [1, 1]); }
    #[test] fn kinds() { assert_eq!(kind_of("a.PNG", false), "image"); assert_eq!(kind_of("a.png", true), "folder"); assert_eq!(kind_of("read me", false), "document"); assert_eq!(kind_of("x.deb", false), "app"); }
    #[test] fn names_that_are_free() { let d = std::env::temp_dir().join(format!("astra-desk-{}", std::process::id())); std::fs::create_dir_all(d.join("Folder.d")).unwrap(); std::fs::write(d.join("a.txt"), "1").unwrap(); assert_eq!(free(&d, "a.txt").file_name().unwrap(), "a 2.txt"); assert_eq!(free(&d, "b.txt").file_name().unwrap(), "b.txt"); assert_eq!(free(&d, "Folder.d").file_name().unwrap(), "Folder.d 2"); std::fs::write(d.join("b.txt"), "2").unwrap(); into(&d.join("b.txt").to_string_lossy(), &d.join("Folder.d")); assert!(d.join("Folder.d/b.txt").exists() && !d.join("b.txt").exists()); into(&d.join("Folder.d").to_string_lossy(), &d.join("Folder.d")); assert!(d.join("Folder.d").exists()); std::fs::remove_dir_all(&d).unwrap(); }
}

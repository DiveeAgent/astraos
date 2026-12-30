//! Where on a disk astraOS goes when there is something on it: all of the disk,
//! beside the other system, or on a partition that the person makes room for.
//! astrad looks (`disk.plan`) and does the work; here is what is asked.
use super::*;

/// Less than this is no room for astraOS (astrad says the same).
pub const LEAST: u64 = 20_000_000_000;
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Way { #[default] None, All, Beside, Part }
#[derive(Default)]
pub struct Room { /// what astrad says of the disk; nothing while it looks
    pub plan: Option<Result<Value, String>>, pub way: Way, /// what astraOS gets of another partition
    pub bytes: u64, /// the row that is chosen, by where it begins
    pub row: Option<u64>, /// what is done with it: "new", "size", "remove"
    pub act: &'static str, pub kind: &'static str, pub want: u64 }
/// Where the room beside another system comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum From { Free { at: u64, size: u64 }, Give { part: String, name: String, size: u64, least: u64 } }
impl From { pub fn most(&self) -> u64 { match self { From::Free { size, .. } => *size, From::Give { size, least, .. } => size - least } } }
/// A partition, or a place where there is none.
#[derive(Clone, Debug, PartialEq)]
pub struct Row { pub at: u64, pub size: u64, pub part: Value, /// the smallest it can be, or why it stays as it is
    pub least: Result<u64, String>, /// room behind it
    pub after: u64 }
impl Row {
    pub fn free(&self) -> bool { self.part.is_null() }
    /// Another system starts from it, or Windows repairs itself with it.
    pub fn needed(&self) -> bool { matches!(self.part["role"].as_str(), Some("efi" | "msr" | "bios" | "recovery")) }
    pub fn name(&self) -> String { match (self.part["name"].as_str().unwrap_or(""), self.part["role"].as_str().unwrap_or("")) { _ if self.free() => t("Free space"), (_, "efi") => t("Startup (EFI)"), (_, "msr" | "bios") => t("Reserved"), (_, "recovery") => t("Recovery"), ("", _) => t("Partition"), (n, _) => n.into() } }
}
fn u(v: &Value) -> u64 { v.as_u64().unwrap_or(0) }
pub fn from(plan: &Value) -> Option<From> {
    if plan["why"].as_str().is_some_and(|w| !w.is_empty()) { return None; }
    // (two parts are made; the older table has only four places)
    let free = plan["rooms"].as_array().filter(|_| places(plan) >= 2).into_iter().flatten().map(|r| From::Free { at: u(&r["at"]), size: u(&r["size"]) }).filter(|r| r.most() >= LEAST).max_by_key(|r| r.most());
    let give = plan["give"].as_array().into_iter().flatten().filter(|g| u(&g["least"]) > 0 && u(&g["size"]) > u(&g["least"])).map(|g| From::Give { part: g["part"].as_str().unwrap_or("").into(), name: g["name"].as_str().unwrap_or("").into(), size: u(&g["size"]), least: u(&g["least"]) }).filter(|g| g.most() >= LEAST).max_by_key(|g| g.most());
    // (what is free already costs nobody anything, unless it is next to nothing)
    match (free, give) { (Some(f), Some(g)) => Some(if f.most() >= 80_000_000_000 || f.most() * 2 >= g.most() { f } else { g }), (f, g) => f.or(g) }
}
fn places(plan: &Value) -> u64 { plan["slots"].as_u64().unwrap_or(9) }
/// A part inside another one, in the older table: it stays.
fn inner(plan: &Value, r: &Row) -> bool { plan["table"] == "mbr" && u(&r.part["num"]) > 4 }
const FOUR: &str = "This disk uses an older partition layout (MBR) with at most four partitions, and there is no place left for astraOS.";
/// How much astraOS gets before anybody chooses: half of what can be had, but
/// enough for games where there is enough.
pub fn first(f: &From) -> u64 { match f { From::Free { size, .. } => *size, From::Give { .. } => (f.most() / 2).max(100_000_000_000.min(f.most() * 4 / 5)).max(LEAST).min(f.most()) } }
/// Why nothing goes beside: the reason that is the person's to change comes first.
pub fn why(plan: &Value) -> String {
    let w = plan["why"].as_str().unwrap_or(""); if !w.is_empty() { return t(w); }
    if plan["table"] == "mbr" { return t(if places(plan) < 2 { FOUR } else { "On a disk with the older partition layout (MBR) astraOS needs free space or a partition of its own: choose “Manage partitions”." }); }
    plan["give"].as_array().into_iter().flatten().find_map(|g| g["why"].as_str()).map_or_else(|| t("There is not enough free space: astraOS needs at least 20 GB."), known)
}
fn others(plan: &Value) -> Vec<&str> { plan["systems"].as_array().into_iter().flatten().filter_map(|s| s["name"].as_str()).filter(|n| *n != "astraOS").collect() }
/// "Install beside Windows"; with nobody there, `none`.
fn beside(plan: &Value, none: &str) -> String { match others(plan)[..] { [] => t(none), [a] => tf("Install beside {}", a), _ => t("Install beside the other systems") } }
pub fn rows(d: &Value, plan: &Value) -> Vec<Row> {
    let mut v: Vec<Row> = d["parts"].as_array().into_iter().flatten().map(|p| { let g = plan["give"].as_array().into_iter().flatten().find(|g| g["part"] == p["dev"]); let least = match g { Some(g) if u(&g["least"]) > 0 => Ok(u(&g["least"])), Some(g) => Err(known(g["why"].as_str().unwrap_or(""))), None => Err(String::new()) }; let mut p = p.clone(); if let Some(s) = plan["systems"].as_array().into_iter().flatten().find(|s| s["part"] == p["dev"]) { p["name"] = s["name"].clone(); } Row { at: u(&p["start"]), size: u(&p["size"]), part: p, least, after: 0 } }).collect();
    v.extend(plan["rooms"].as_array().into_iter().flatten().filter(|r| u(&r["size"]) >= 100_000_000).map(|r| Row { at: u(&r["at"]), size: u(&r["size"]), part: Value::Null, least: Err(String::new()), after: 0 })); v.sort_by_key(|r| r.at);
    for i in 1..v.len() { if v[i].free() && !v[i - 1].free() { v[i - 1].after = v[i].size; } } v
}
/// The sizes a partition can get.
pub fn range(r: &Row) -> (u64, u64) { if r.free() { (1_000_000_000.min(r.size), r.size) } else { (r.least.clone().unwrap_or(r.size).min(r.size), r.size + r.after) } }
fn at(k: f64, (a, b): (u64, u64)) -> u64 { a + ((b - a) as f64 * k.clamp(0.0, 1.0)) as u64 }
fn part_of(x: u64, (a, b): (u64, u64)) -> f32 { if b > a { (x.saturating_sub(a) as f64 / (b - a) as f64).clamp(0.0, 1.0) as f32 } else { 1.0 } }

impl Rescue {
    pub(super) fn disk(&self) -> Value { self.disks().get(self.pick).map_or(Value::Null, |d| (*d).clone()) }
    /// Is there something on the disk that one may want to keep?
    pub(super) fn full(&self) -> bool { self.disk()["parts"].as_array().is_some_and(|l| !l.is_empty()) }
    fn plan(&self) -> Value { self.room.plan.as_ref().and_then(|p| p.as_ref().ok()).cloned().unwrap_or_default() }
    fn row(&self) -> Option<Row> { let at = self.room.row?; rows(&self.disk(), &self.plan()).into_iter().find(|r| r.at == at) }
    pub(super) fn how_ok(&self) -> bool { match self.room.way { Way::None => false, Way::All => true, Way::Beside => from(&self.plan()).is_some(), Way::Part => matches!(self.room.plan, Some(Ok(_))) } }
    pub(super) fn row_ok(&self) -> bool { self.busy.is_empty() && self.room.act.is_empty() && self.row().is_some_and(|r| { let p = self.plan(); r.size >= LEAST && !r.needed() && !inner(&p, &r) && places(&p) >= if r.free() { 2 } else { 1 } }) }
    /// What was chosen is lost afterwards, or may be?
    pub(super) fn risk(&self) -> bool { match self.room.way { Way::Beside => matches!(from(&self.plan()), Some(From::Give { .. })), Way::Part => self.row().is_none_or(|r| !r.free()), _ => true } }
    /// For `disk.install`.
    pub(super) fn way(&self) -> Option<Value> {
        match self.room.way {
            Way::Beside => Some(match from(&self.plan())? { From::Free { at, size } => json!({ "at": at, "size": size }), From::Give { part, .. } => json!({ "part": part, "bytes": self.room.bytes }) }),
            Way::Part => { let r = self.row()?; Some(if r.free() { json!({ "at": r.at, "size": r.size }) } else { json!({ "onto": r.part["dev"] }) }) }
            _ => None,
        }
    }
    pub(super) fn planned(&mut self, r: Result<Value, String>) {
        if let Ok(p) = &r { if self.room.way == Way::None { self.room.way = if from(p).is_some() && !others(p).is_empty() { Way::Beside } else { Way::None }; } if let Some(f) = from(p) { self.room.bytes = first(&f); } }
        self.room.plan = Some(r);
    }
    pub(super) fn slide(&mut self, k: f64) {
        if self.at() == P::How { if let Some(f @ From::Give { .. }) = from(&self.plan()) { self.room.bytes = at(k, (LEAST, f.most())); } return; }
        if let Some(r) = self.row() { self.room.want = at(k, range(&r)); }
    }
    pub(super) fn act(&mut self, a: &'static str) { let Some(r) = self.row() else { return }; self.room.act = a; self.said.clear(); self.room.want = r.size; }
    /// The work on a single partition: what astrad is told.
    pub(super) fn part_job(&self) -> Option<(&'static str, Value)> {
        let r = self.row()?; let w = self.room.want;
        Some(match self.room.act { "new" if r.free() => ("disk.part.add", json!({ "disk": self.disk()["dev"], "at": r.at, "size": w.min(r.size), "fs": if self.room.kind.is_empty() { "exfat" } else { self.room.kind }, "name": "" })), "size" if !r.free() && w != r.size => ("disk.part.size", json!({ "part": r.part["dev"], "size": w })), "remove" if !r.free() && !r.needed() => ("disk.part.remove", json!({ "part": r.part["dev"] })), _ => return None })
    }
}

/// The disk as a strip: every piece as wide as it is large, the small ones wide enough to be seen.
fn strip(l: &[(u64, Col, String, bool)], w: f32) -> View {
    let all: f64 = l.iter().map(|x| x.0 as f64).sum::<f64>().max(1.0); let gaps = 3.0 * (l.len().max(1) - 1) as f32; let few = 7.0f32; let mut ws: Vec<f32> = l.iter().map(|x| ((x.0 as f64 / all) as f32 * (w - gaps)).max(few)).collect();
    // (what the small ones got too much, the largest gives)
    let over = ws.iter().sum::<f32>() - (w - gaps); if let Some(m) = (0..ws.len()).max_by(|a, b| ws[*a].total_cmp(&ws[*b])) { ws[m] = (ws[m] - over).max(few); }
    row().gap(3.0).size(w, 36.0).round(8.0).clip().kids(l.iter().zip(ws).enumerate().map(|(i, ((_, c, n, on), w))| pile().size(w, 36.0).round(3.0).bg(*c).key(("st", i)).add_if(w > 70.0, || text(n.clone(), 12.0).weight(600).lines(1).col(if *on { Tone::White } else { Tone::Text }).max_w(w - 14.0))))
}
fn line(id: (&str, u64), on: bool, left: View, name: String, sub: String, act: u32) -> View {
    row().gap(12.0).fill_w().pad2(13.0, 9.0).min_h(50.0).round(7.0).hover(Tone::Hover).press(0.985).tap(act).key(id).bg(if on { Tone::Press.into() } else { NONE }).add(left)
        .add(column().gap(1.0).fill_w().add(text(name, 14.0).weight(500).lines(1)).kids((!sub.is_empty()).then(|| text(sub, 12.5).lead(1.4).col(Tone::Text2).lines(3)))).kids(on.then(|| symbol("check.bold", 16.0).trans(Trans::Zoom).key("on")))
}
fn card(v: Vec<View>) -> View { column().gap(11.0).align(Side::Fill).fill_w().pad(16.0).round(10.0).bg(Tone::Card).border(1.0, Tone::Line).kids(v) }
/// Two sizes under the strip: what the other keeps, and what is ours.
fn two(name: &str, keep: u64, ours: u64) -> View { let one = |c: Col, n: String, b: u64| row().gap(8.0).add(pile().size(10.0, 10.0).round(5.0).bg(c)).add(text(n, 13.0).weight(500).lines(1)).add(text(size(b as f64), 13.0).col(Tone::Text2).digits()); row().fill_w().add(one(Tone::Bright.into(), "astraOS".into(), ours)).add(gap()).add(one(Tone::Gray.into(), name.into(), keep)) }
fn shares(name: &str, keep: u64, ours: u64, w: f32) -> [View; 2] { /* (ours first: strip and slider grow the same way) */ [strip(&[(ours, Tone::Bright.into(), "astraOS".into(), true), (keep, Col::T(Tone::Gray, 0.45), name.into(), false)], w), two(name, keep, ours)] }
fn slides(k: f64) -> Msg { Msg::Set(S::Res(R::Slide(k))) }

/// All of the disk, beside, or by hand.
pub(super) fn how(s: &Rescue, a: &mut Acts, w: f32, warn: &dyn Fn(String) -> View) -> View {
    let set = |a: &mut Acts, m: R| a.on(Msg::Set(S::Res(m))); let plan = match &s.room.plan { None => return row().gap(12.0).pad(20.0).add(ring(None, 20.0)).add(text(t("Looking at what is on this disk…"), 14.0).col(Tone::Text2)), Some(Err(e)) => return warn(known(e)), Some(Ok(p)) => p };
    let f = from(plan); let mut v = vec![]; let r = &s.room;
    let name = beside(plan, "Keep what is on the disk"); let sub = match &f { None => why(plan), Some(_) if !others(plan).is_empty() => t("Both systems stay on this computer. You choose one when it starts."), Some(_) => t("astraOS gets its own partition. Your files stay.") };
    let x = line(("w", 1), r.way == Way::Beside && f.is_some(), mark("columns", 22.0), name, sub, if f.is_some() { set(a, R::Way(Way::Beside)) } else { 0 }); v.push(if f.is_some() { x } else { x.alpha(0.55) });
    v.push(line(("w", 2), r.way == Way::All, mark("eraser.fill", 22.0), t("Erase the disk"), t("astraOS uses the entire disk. Everything on it is deleted."), set(a, R::Way(Way::All))));
    let hand = plan["why"].as_str().is_none_or(|w| w.is_empty()); if hand { v.push(line(("w", 3), r.way == Way::Part, mark("sliders-horizontal", 22.0), t("Manage partitions"), t("Create, resize and delete partitions, and choose the one for astraOS."), set(a, R::Way(Way::Part)))); }
    let mut c = column().gap(12.0).align(Side::Fill).fill().add(column().gap(2.0).align(Side::Fill).fill_w().pad(6.0).round(10.0).bg(Tone::Card).border(1.0, Tone::Line).kids(v));
    if r.way == Way::Beside { match f {
        Some(From::Give { name, size, least, .. }) => { let [x, y] = shares(&name, size - r.bytes, r.bytes, w - 34.0); let mut l = vec![x, y]; if size - least > LEAST { l.push(slider(part_of(r.bytes, (LEAST, size - least)), a.num(slides)).fill_w().key("sl")); } c = c.add(card(l).key("room").trans(Trans::Fade)); }
        Some(From::Free { size: b, .. }) => c = c.add(card(vec![row().gap(10.0).fill_w().add(pile().size(10.0, 10.0).round(5.0).bg(Tone::Bright)).add(text(t("astraOS uses the free space on this disk"), 13.0).weight(500).fill_w()).add(text(size(b as f64), 13.0).col(Tone::Text2).digits())]).key("free").trans(Trans::Fade)),
        None => {}
    } }
    c
}

/// Partitions by hand.
pub(super) fn parts(s: &Rescue, a: &mut Acts, w: f32) -> View {
    let set = |a: &mut Acts, m: R| a.on(Msg::Set(S::Res(m))); let wait = |x: String| row().gap(12.0).pad(20.0).add(ring(None, 20.0)).add(text(x, 14.0).col(Tone::Text2)); if s.room.plan.is_none() { return wait(t("Looking at what is on this disk…")); }
    let l = rows(&s.disk(), &s.plan()); let cols = [Tone::Blue, Tone::Purple, Tone::Orange, Tone::Green, Tone::Cyan, Tone::Yellow, Tone::Pink]; let mut n = 0; let hue: Vec<Col> = l.iter().map(|r| if r.free() { Col::T(Tone::Gray, 0.28) } else if r.needed() { Col::T(Tone::Gray, 0.7) } else { n += 1; cols[(n - 1) % cols.len()].into() }).collect();
    let pic = strip(&l.iter().zip(&hue).map(|(r, c)| (r.size, *c, r.name(), !r.free())).collect::<Vec<_>>(), w); let quiet = !s.busy.is_empty();
    let list = scroll(column().gap(1.0).align(Side::Fill).fill_w().pad(5.0).kids(l.iter().zip(&hue).map(|(r, c)| { let fs = match r.part["fs"].as_str().unwrap_or("") { "ntfs" => "NTFS", "exfat" => "exFAT", "fat" => "FAT", "bitlocker" => "BitLocker", x => x }; let on = s.room.row == Some(r.at);
        row().gap(11.0).fill_w().pad2(12.0, 7.0).min_h(36.0).round(7.0).hover(Tone::Hover).press(0.985).tap(if quiet { 0 } else { set(a, R::Row(r.at)) }).key(("r", r.at)).bg(if on { Tone::Press.into() } else { NONE }).add(pile().size(11.0, 11.0).round(5.5).bg(*c)).add(text(r.name(), 13.5).weight(500).lines(1).fill_w()).add(text(if fs.is_empty() { size(r.size as f64) } else { format!("{fs} · {}", size(r.size as f64)) }, 12.5).col(Tone::Text2)) })))
        .fill().round(10.0).bg(Tone::Card).border(1.0, Tone::Line);
    let note = |x: String, c: Tone| text(x, 12.5).lead(1.4).col(c).fill_w(); let foot = match s.row() {
        _ if quiet => row().gap(12.0).fill_w().add(ring(None, 18.0)).add(note(t("The partition is being changed. Do not turn off the computer."), Tone::Text2)),
        None => note(if s.said.is_empty() { t("Select a partition or free space.") } else { s.said.clone() }, Tone::Text2),
        Some(r) => { let (lo, hi) = range(&r); let bar = |a: &mut Acts| row().gap(12.0).fill_w().add(slider(part_of(s.room.want, (lo, hi)), a.num(slides)).fill_w().key("sz")).add(text(size(s.room.want as f64), 13.0).weight(600).digits().w(74.0).align(Side::End)); let two = |a: &mut Acts, n: String, l: Look, on: bool| row().gap(8.0).fill_w().add(gap()).add(button(&t("Cancel"), Look::Soft, set(a, R::Act("")))).add(button(&n, l, set(a, R::Part)).off(!on));
            match s.room.act {
                "new" => column().gap(11.0).align(Side::Fill).fill_w().add(segment(&KINDS.map(|k| k.1), KINDS.iter().position(|k| k.0 == s.room.kind).unwrap_or(0), a.num(|k| Msg::Set(S::Res(R::Kind(KINDS[(k as usize).min(2)].0)))))).add(bar(a)).add(two(a, t("Create"), Look::Main, true)),
                "size" => column().gap(11.0).align(Side::Fill).fill_w().add(bar(a)).add(note(t("Your files stay. Back up important files first."), Tone::Text2)).add(two(a, t("Change Size"), Look::Main, s.room.want != r.size)),
                "remove" => column().gap(11.0).align(Side::Fill).fill_w().add(note(tf("“{}” and everything on it will be permanently deleted.", &r.name()), Tone::Alarm)).add(two(a, t("Delete"), Look::Red, true)),
                _ => { let why = if !s.said.is_empty() { s.said.clone() } else if r.needed() { t("Another system needs this partition.") } else if r.size < LEAST { t("Too small for astraOS: 20 GB are needed.") } else if inner(&s.plan(), &r) { t("This partition lies inside another one and stays as it is.") } else if places(&s.plan()) < if r.free() { 2 } else { 1 } { t(FOUR) } else if r.free() { t("astraOS can use this space.") } else if let Err(e) = &r.least { if e.is_empty() { about(&r.part).map(|a| tf("On it now: {}", &a)).unwrap_or_default() } else { e.clone() } } else { about(&r.part).map(|a| tf("On it now: {}", &a)).unwrap_or_default() };
                    let mut x = row().gap(8.0).fill_w().add(note(why, Tone::Text2)); if r.free() { x = x.add(button(&t("New Partition…"), Look::Soft, set(a, R::Act("new")))); } else if !r.needed() && !inner(&s.plan(), &r) { if hi > lo && matches!(r.part["fs"].as_str(), Some("ntfs" | "ext4" | "ext3" | "ext2")) { x = x.add(button(&t("Change Size…"), Look::Soft, set(a, R::Act("size")))); } x = x.add(button(&t("Delete…"), Look::Soft, set(a, R::Act("remove")))); } x }
            } }
    };
    column().gap(12.0).align(Side::Fill).fill().add(pic).add(list).add(column().align(Side::Fill).fill_w().min_h(34.0).add(foot.key(("ft", s.room.act, quiet))))
}

/// Before it begins: (title, what follows, what is seen, what one agrees to).
pub(super) fn sure(s: &Rescue, w: f32) -> Option<(String, String, View, &'static str)> {
    let plan = s.plan(); let title = beside(&plan, "Install astraOS"); let stays = t("Your files and the other systems are not deleted.");
    Some(match (s.room.way, s.row()) {
        (Way::Beside, _) => match from(&plan)? {
            From::Give { name, size, .. } => { let [x, y] = shares(&name, size - s.room.bytes, s.room.bytes, w - 34.0); (title, stays, card(vec![x, y, text(tf("“{}” becomes smaller to make room for astraOS.", &name), 13.0).lead(1.45).col(Tone::Text2).fill_w()]), "I have a copy of my important files") }
            From::Free { size: b, .. } => (title, stays, card(vec![text(tf("astraOS uses {} of free space. No partition is changed.", &size(b as f64)), 14.0).lead(1.45).fill_w()]), ""),
        },
        (Way::Part, Some(r)) if r.free() => (title, stays, card(vec![text(tf("astraOS uses {} of free space. No partition is changed.", &size(r.size as f64)), 14.0).lead(1.45).fill_w()]), ""),
        (Way::Part, Some(r)) => (tf("“{}” will be erased", &r.name()), t("Files stored only there will be permanently deleted. The other partitions are not changed."), card(vec![row().gap(12.0).fill_w().add(mark("hard-drive.fill", 26.0)).add(column().gap(1.0).fill_w().add(text(r.name(), 16.0).weight(600).lines(1)).add(text(format!("{} · {}", size(r.size as f64), tell(&s.disk())), 13.0).col(Tone::Text2)).kids(about(&r.part).map(|a| text(tf("On it now: {}", &a), 13.0).col(Tone::Text2))))]), "I know that everything on this partition will be erased"),
        _ => return None,
    })
}
/// What to know before two systems share a computer.
pub(super) fn notes(s: &Rescue) -> Vec<String> {
    let p = s.plan(); if p["table"] == "mbr" { return vec![t("This disk uses an older partition layout (MBR). Its startup code and the other partitions are not changed, but a few computers cannot start astraOS from such a disk.")]; } let gone = if s.room.way == Way::Part { s.row().map(|r| r.part["dev"].clone()) } else { None }; if !p["systems"].as_array().into_iter().flatten().any(|x| x["icon"] == "windows" && Some(&x["part"]) != gone.as_ref()) { return vec![]; }
    if s.disk()["parts"].as_array().into_iter().flatten().any(|x| x["fs"] == "bitlocker") { return vec![t("Windows is encrypted with BitLocker. It may ask for the recovery key once: have it ready before you continue.")]; }
    if s.room.way == Way::Beside && matches!(from(&p), Some(From::Give { .. })) { vec![t("Windows checks its disk when it starts the next time. Let it finish.")] } else { vec![] }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plan(rooms: &[(u64, u64)], give: &[(u64, u64)]) -> Value { json!({ "why": "", "systems": [{ "part": "/dev/a1", "name": "Windows", "icon": "windows" }], "rooms": rooms.iter().map(|r| json!({ "at": r.0, "size": r.1 })).collect::<Vec<_>>(), "give": give.iter().map(|g| json!({ "part": "/dev/a1", "name": "Windows", "size": g.0, "least": g.1 })).collect::<Vec<_>>() }) }
    const G: u64 = 1_000_000_000;
    #[test] fn room_beside() {
        assert_eq!(from(&plan(&[], &[])), None); assert_eq!(from(&plan(&[(5, 19 * G)], &[(100 * G, 90 * G)])), None);
        // a good piece that is free is taken before Windows has to give something away
        assert_eq!(from(&plan(&[(5, 90 * G)], &[(900 * G, 100 * G)])), Some(From::Free { at: 5, size: 90 * G }));
        let f = from(&plan(&[(5, 21 * G)], &[(500 * G, 100 * G)])).unwrap(); assert_eq!(f.most(), 400 * G); assert_eq!(first(&f), 200 * G);
        for (size, least) in [(500, 100), (130, 60), (60, 38), (41, 20)] { let f = from(&plan(&[], &[(size * G, least * G)])).unwrap(); let k = first(&f); assert!(k >= LEAST && size * G - k >= least * G, "{size} {least}: {k}"); }
    }
    #[test] fn rows_in_order() {
        let d = json!({ "parts": [{ "dev": "/dev/a2", "start": 60 * G, "size": 40 * G, "role": "recovery" }, { "dev": "/dev/a1", "start": G, "size": 30 * G, "role": "data", "name": "x" }] }); let mut p = plan(&[(31 * G, 29 * G)], &[(30 * G, 10 * G)]); let l = rows(&d, &p);
        assert_eq!(l.iter().map(|r| r.at / G).collect::<Vec<_>>(), [1, 31, 60]); assert_eq!(l[0].name(), "Windows"); assert_eq!(range(&l[0]), (10 * G, 59 * G)); assert!(l[1].free() && l[2].needed());
        p["give"] = json!([]); assert_eq!(range(&rows(&d, &p)[0]), (30 * G, 59 * G));
    }
}

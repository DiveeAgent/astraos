//! PetalDrop: a sign in the bar and the window under it. It is always at work
//! as long as it is switched on; there is no app to open for it.
use crate::{board::*, lang::{t, tf}, pane::{Acts, Pane}};
use gfx::{black, hex, white};
use serde_json::{json, Value};
use sysanim::Spring;
use ui::*; use ui::kit::pane::{button, button_with, icon_button, section, toggle};

#[derive(Clone, Debug, PartialEq)]
pub enum D { On(bool), Who(f64), Pick(String), Back, Unpack, Files(String), Give(String, String), Page(u8), Write(String), SendText, Number(String), Meet, Leave, Copied(String), Link, Forget }
pub struct Drops { pub pane: Pane, /// 0: who is there, 1: what for this one, 2: a text, 3: a number, 4: devices without astraOS
    page: u8, /// files that wait for somebody
    pub bag: Vec<String>, to: Value, text: String, number: String }
impl Drops { pub fn new(th: Theme) -> Drops { Drops { pane: Pane::new(th).grow(0.86, 1.0, 0.0).spring(Spring::new(0.36, 0.78)), page: 0, bag: vec![], to: Value::Null, text: String::new(), number: String::new() } } }
fn s<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
fn over(d: &Value) -> bool { matches!(s(d, "go"), "done" | "no" | "stop" | "away" | "bad") }
fn name(f: &str) -> &str { f.trim_end_matches('/').rsplit('/').next().unwrap_or(f) }
fn part(d: &Value) -> Option<f32> { let n = d["size"].as_f64().filter(|n| *n > 0.0)?; (s(d, "go") == "moving").then(|| (d["at"].as_f64().unwrap_or(0.0) / n) as f32) }
fn sign(k: &str) -> &'static str { match k { "phone" => "device-mobile.fill", "tablet" => "device-tablet.fill", "browser" => "globe.bold", _ => "laptop.fill" } }
fn address() -> String { let b = home::site(); b.replacen("://", "://petal.", 1) }

impl Board {
    /// What the sign in the bar shows: whether it is on, whether somebody waits for an answer, and how far it is.
    pub fn petal_sign(&self) -> (bool, bool, i32) { let l = &self.near.drops; let far = l.iter().filter_map(part).fold(None, |a: Option<f32>, b| Some(a.map_or(b, |a| a.min(b)))); (self.conf.petal != "never", l.iter().any(|d| s(d, "go") == "asked" && d["mine"] != true), far.map_or(-1, |f| (f * 100.0) as i32)) }
    /// Its window, with files that somebody is to get.
    pub fn petal_open(&mut self, files: Vec<String>) { let l: Vec<String> = files.into_iter().filter(|f| f.starts_with('/')).collect(); if !self.petal.pane.shown { self.alone(); self.petal.page = 0; self.petal.bag.clear(); self.notes.hush(); self.petal.pane.show(true); } if !l.is_empty() { self.petal.page = 0; for f in l { if !self.petal.bag.contains(&f) { self.petal.bag.push(f); } } } self.stale = true; }
    fn petal_give(&mut self, to: &str, files: Vec<String>, text: &str) { if files.is_empty() && text.trim().is_empty() { return; } self.link_do("petal.send", json!({ "to": to, "files": files, "text": text })); self.petal.bag.clear(); self.petal.page = 0; }
    pub fn petal_do(&mut self, d: D) {
        self.stale = true; match d {
            D::On(on) => { self.conf.petal = if on { "always" } else { "never" }.into(); self.apply("petal"); self.petal.page = 0; }
            D::Who(n) => { self.conf.petal = if n < 0.5 { "always" } else { "own" }.into(); self.apply("petal"); }
            D::Pick(id) => { if !self.petal.bag.is_empty() { let l = std::mem::take(&mut self.petal.bag); self.petal_give(&id, l, ""); return; } let Some(p) = self.near.all.as_array().into_iter().flatten().find(|p| p["id"] == id.as_str()).cloned() else { return }; self.petal.to = p; self.petal.text.clear(); self.petal.page = 1; }
            D::Back => self.petal.page = if self.petal.page == 2 { 1 } else { 0 }, D::Page(n) => { if n == 3 { self.petal.number = self.near.room.clone(); } self.petal.page = n; }
            D::Unpack => self.petal.bag.clear(),
            // (an app of ours without a sign of its own shows the files to choose from)
            D::Files(id) => { let n = s(&self.petal.to, "name").to_string(); self.close_panels(); if let Some(a) = self.apps.get("petal").cloned() { self.clients.launch(&a, &[format!("to:{id}"), n], &self.conf); } }
            D::Give(id, what) => { let l = what.lines().filter(|l| l.starts_with('/')).map(Into::into).collect(); self.petal_give(&id, l, ""); }
            D::Write(t) => self.petal.text = t, D::SendText => { let (to, x) = (s(&self.petal.to, "id").to_string(), std::mem::take(&mut self.petal.text)); self.petal_give(&to, vec![], &x); }
            D::Copied(id) => { let c = self.clip.clone(); self.petal_give(&id, vec![], &c); }
            D::Number(t) => self.petal.number = t.chars().filter(|c| c.is_ascii_alphanumeric()).take(12).collect(), D::Meet => { self.near.room = self.petal.number.clone(); self.near_open(true); self.petal.page = 0; } D::Leave => { self.near.room.clear(); self.near_open(true); self.petal.page = 0; }
            D::Link => self.copy(address()), D::Forget => self.near.drops.retain(|d| !over(d)),
        }
    }
    pub fn petal_view(&mut self) {
        let w = 348.0; let mode = self.conf.petal.clone(); let on = mode != "never"; let all: Vec<Value> = self.near.all.as_array().cloned().unwrap_or_default(); let drops: Vec<Value> = self.near.drops.iter().take(5).cloned().collect(); let me = self.host.sys.name.clone(); let room = self.near.room.clone(); let there = self.link.state["on"] == true || self.near.around || self.host.demo; let clip = !self.clip.trim().is_empty();
        // (the device that was chosen has gone)
        if matches!(self.petal.page, 1 | 2) && !all.iter().any(|p| p["id"] == self.petal.to["id"]) { self.petal.page = 0; } let p = &self.petal; let (page, bag, to, words, number) = (p.page, p.bag.clone(), p.to.clone(), p.text.clone(), p.number.clone());
        let build = |a: &mut Acts| -> View { let do_ = |a: &mut Acts, d: D| a.on(Msg::Drop(d));
            let top = |a: &mut Acts, title: &str| row().gap(8.0).fill_w().add(icon_button("caret-left.bold", a.on(Msg::Drop(D::Back)))).add(text(title, 16.0).weight(600).lines(1).fill_w());
            let line = |sym: &str, title: String, act: u32| row().gap(11.0).fill_w().pad2(9.0, 6.0).min_h(46.0).round(14.0).hover(Tone::Hover).press(0.98).tap(act).key(("line", sym)).add(pile().size(32.0, 32.0).round(12.0).bg(Tone::Press).add(symbol(sym, 17.0))).add(text(title, 13.5).weight(500).lines(1).fill_w()).add(symbol("caret-right.bold", 12.0).col(Tone::Text3));
            let body = match page {
                1 => { let id = s(&to, "id").to_string(); let mut c = column().gap(4.0).align(Side::Fill).fill_w().key("what").add(top(a, s(&to, "name"))).add(line("files", t("Files…"), do_(a, D::Files(id.clone())))).add(line("text-aa", t("A text…"), do_(a, D::Page(2)))); if clip { c = c.add(line("clipboard-text", t("What was copied"), do_(a, D::Copied(id)))); } c }
                2 => { let mut f = field(words.clone(), t("Enter a description"), a.text(|t| Msg::Drop(D::Write(t)))).fill_w().focus(); if let Kind::Field { done, .. } = &mut f.kind { *done = a.on(Msg::Drop(D::SendText)); } column().gap(12.0).align(Side::Fill).fill_w().key("text").add(top(a, &tf("A text for {}", s(&to, "name")))).add(f).add(button_with("paper-plane-right.fill", &t("Send"), Look::Main, do_(a, D::SendText)).fill_w().off(words.trim().is_empty())) }
                3 => { let mut f = field(number.clone(), t("For example 4821"), a.text(|t| Msg::Drop(D::Number(t)))).fill_w().focus(); if let Kind::Field { done, .. } = &mut f.kind { *done = a.on(Msg::Drop(D::Meet)); } let mut r = row().gap(8.0).fill_w(); if !room.is_empty() { r = r.add(button(&t("Leave"), Look::Soft, do_(a, D::Leave)).fill_w()); } column().gap(12.0).align(Side::Fill).fill_w().key("number").add(top(a, &t("Meet with a number"))).add(text(t("Type the same number on two devices, and they find each other even when they are in different places."), 12.5).col(Tone::Text2)).add(f).add(r.add(button(&t("Meet"), Look::Main, do_(a, D::Meet)).fill_w().off(number.is_empty()))) }
                4 => { let u = address(); let short = u.split("://").last().unwrap_or("").to_string(); column().gap(12.0).align(Side::Center).fill_w().key("web").add(top(a, &t("Devices without astraOS"))).add(ui::qr::view(&u, 170.0)).add(text(tf("Every phone and every computer can take part in its browser, at {}. Nothing is installed.", &short), 12.5).col(Tone::Text2).center()).add(button(&t("Copy Address"), Look::Soft, do_(a, D::Link))) }
                _ => {
                    let sub = match mode.as_str() { "never" => t("Off"), "own" => t("Only your own devices"), _ => t("Everyone nearby") };
                    let mut m = column().gap(12.0).align(Side::Fill).fill_w().key("main").add(row().gap(11.0).fill_w().add(pile().size(36.0, 36.0).round(13.0).bg(if on { Fill::Down(hex(0xff5db0).into(), hex(0xe60077).into()) } else { Tone::Press.into() }).add(symbol("flower-lotus.fill", 20.0).col(if on { Col::from(white(1.0)) } else { Tone::Text2.into() }))).add(column().gap(0.0).fill_w().add(text("PetalDrop", 15.0).weight(600)).add(text(sub, 12.0).col(Tone::Text2).lines(1))).add(toggle(on, a.flag(|b| Msg::Drop(D::On(b))))));
                    if !on { return m.add(text(t("Nobody sees this computer now, and nothing arrives."), 12.5).col(Tone::Text2).pad4(2.0, 0.0, 2.0, 4.0)); }
                    if !bag.is_empty() { m = m.add(row().gap(9.0).fill_w().pad4(12.0, 7.0, 6.0, 7.0).round(16.0).bg(Tone::Field).border(1.0, Tone::Line).key("bag").trans(Trans::Zoom).add(symbol("files.fill", 17.0).col(Tone::Accent)).add(column().gap(0.0).fill_w().add(text(if bag.len() == 1 { name(&bag[0]).to_string() } else { tf("{} files", &bag.len().to_string()) }, 13.0).weight(600).lines(1)).add(text(t("Choose who gets them"), 11.5).col(Tone::Text2).lines(1))).add(icon_button("x", do_(a, D::Unpack)).tip(t("Cancel")))); }
                    if all.is_empty() { m = m.add(column().gap(5.0).align(Side::Center).fill_w().pad4(8.0, 14.0, 8.0, 12.0).key("none").add(symbol("broadcast", 30.0).col(Tone::Accent)).add(text(t(if there { "Nobody is here yet" } else { "No connection to astraos.it" }), 14.0).weight(600)).add(text(t(if there { "Your phone with MyAstra and other computers appear here by themselves." } else { "Retrying automatically. Check the network if this continues." }), 12.0).col(Tone::Text2).center())); }
                    else { let mut g = columns(3).gap(8.0).fill_w().key("all"); for p in all.iter().take(9) { let id = s(p, "id").to_string(); let own = p["own"] == true; let far = drops.iter().find(|d| d["who"]["id"] == p["id"] && !over(d)); let c = Fill::Down(hex(if own { 0xff5db0 } else { 0x8f7bff }).into(), hex(if own { 0xe60077 } else { 0x5a3ff0 }).into());
                        let mut o = pile().size(66.0, 66.0); if let Some(d) = far { o = o.add(ring(part(d), 64.0)); } o = o.add(pile().size(54.0, 54.0).round(27.0).bg(c).add(symbol(sign(s(p, "kind")), 25.0).col(white(1.0))));
                        let act = far.map_or(D::Pick(id.clone()), |_| D::Pick(id.clone())); let mut v = column().gap(3.0).align(Side::Center).fill_w().pad2(4.0, 6.0).round(18.0).hover(Tone::Hover).press(0.94).key(("who", &id)).trans(Trans::Zoom).tap(do_(a, act)).add(o).add(text(s(p, "name"), 12.0).weight(600).lines(1).center().fill_w()).add(text(match far { Some(d) => match s(d, "go") { "moving" => t("On its way"), "asked" if !s(d, "digits").is_empty() => tf("Number {}", s(d, "digits")), _ => t("Asking…") }, None if own => t("Your device"), None => t(match s(p, "kind") { "phone" => "Phone", "tablet" => "Tablet", "browser" => "Browser", _ => "Computer" }) }, 11.0).col(if far.is_some() { Tone::Accent } else { Tone::Text2 }).lines(1).center().fill_w());
                        v.m.drop = a.text_of(&id, |k, v| Msg::Drop(D::Give(k, v))); g = g.add(v); } m = m.add(g); }
                    if !drops.is_empty() { let mut l = column().gap(2.0).align(Side::Fill).fill_w().key("drops"); if drops.iter().any(over) { l = l.add(row().fill_w().add(section(t("Transfers"))).add(gap()).add(icon_button("broom", do_(a, D::Forget)).tip(t("Clear")))); } else { l = l.add(section(t("Transfers"))); } for d in &drops { l = l.add(one(d, a)); } m = m.add(l); }
                    m = m.add(segment(&[&t("Everyone nearby"), &t("My devices")], (mode == "own") as usize, a.num(|n| Msg::Drop(D::Who(n)))).fill_w());
                    m.add(row().gap(8.0).fill_w().add(text(if room.is_empty() { tf("Seen as {}", &me) } else { tf("Meeting at {}", &room) }, 11.5).col(if room.is_empty() { Tone::Text3 } else { Tone::Accent }).lines(1).fill_w().pad4(4.0, 0.0, 0.0, 0.0)).add(icon_button("hash", do_(a, D::Page(3))).tip(t("Meet with a number"))).add(icon_button("qr-code", do_(a, D::Page(4))).tip(t("Devices without astraOS"))))
                }
            };
            body.enter(if page == 0 { Trans::Left } else { Trans::Right }).exit(Trans::Fade)
        };
        let mut a = Acts::default(); let v = build(&mut a); let v = column().gap(0.0).align(Side::Fill).w(w).pad(14.0).round(30.0).glass(Glass::Panel).shadow(50.0, 18.0, black(0.4)).border(1.0, Tone::Line).clip().add(v); let h = self.measure(&v, w).min(self.h - 60.0);
        // under its sign, as far as there is room
        let at = self.bar.items.iter().find(|i| matches!(i.0, crate::bar::B::Petal(..))).map_or(self.w - 200.0, |i| i.1.cx()); let x = (at - w / 2.0).clamp(10.0, self.w - w - 10.0).round(); self.petal.pane.pivot = [((at - x) / w).clamp(0.0, 1.0), 0.0]; self.petal.pane.view(gfx::rect(x, crate::bar::H + 8.0, w, h), |o| { *o = a; v });
    }
}
/// Something that is on its way, or was.
fn one(d: &Value, a: &mut Acts) -> View {
    use crate::near::N; let x = s(d, "x").to_string(); let l = d["files"].as_array().map_or(0, |l| l.len()); let mine = d["mine"] == true; let who = s(&d["who"], "name"); let go = s(d, "go"); let n = |a: &mut Acts, n: N| a.on(Msg::Near(n)); let size = |k: &str| crate::control::size(d[k].as_f64().unwrap_or(0.0));
    let how = match go { "moving" => format!("{} / {}", size("at"), size("size")), "asked" if mine => t("Waiting for the answer"), "asked" => tf("Number {}", s(d, "digits")), "ring" => t("Asking…"), "done" => if l == 0 { s(d, "text").chars().take(80).collect() } else { size("size") }, "no" => t("Not wanted"), "stop" => t("Cancelled"), _ => t("Did not arrive") };
    let title = if l == 0 { t("Text") } else if l == 1 { s(&d["files"][0], "name").to_string() } else { tf("{} files", &l.to_string()) }; let mut c = column().gap(1.0).align(Side::Fill).fill_w().add(text(title, 12.5).weight(600).lines(1)).add(text(format!("{} · {how}", if mine { tf("To {}", who) } else { tf("From {}", who) }), 11.5).col(Tone::Text2).lines(1)); if let Some(k) = part(d) { c = c.add(progress(Some(k)).fill_w().pad4(0.0, 3.0, 0.0, 0.0)); }
    let mut r = row().gap(10.0).fill_w().pad2(7.0, 6.0).round(14.0).key(("drop", &x)).enter(Trans::Zoom).exit(Trans::Fade).add(pile().size(32.0, 32.0).round(12.0).bg(hex(if mine { 0x8f7bff } else { 0xff3d9e })).add(symbol(if l == 0 { "text-aa.bold" } else if l > 1 { "files.fill" } else { "file.fill" }, 16.0).col(white(1.0)))).add(c);
    if go == "asked" && !mine { r = r.add(icon_button("x", n(a, N::No(x.clone()))).tip(t("Decline"))).add(icon_button("check.bold", n(a, N::Yes(x))).col(Tone::Accent).tip(t("Accept"))); } else if !over(d) { r = r.add(icon_button("x", n(a, N::Stop(x))).tip(t("Cancel"))); } else if go == "done" && !mine && l > 0 { r = r.tap(n(a, N::Open(x.clone()))).hover(Tone::Hover).press(0.98).add(icon_button("folder-open", n(a, N::Show(x))).tip(t("Show in Files"))); } else if go == "done" && !mine { r = r.add(icon_button("copy", n(a, N::Copy(x))).tip(t("Copy"))); }
    r
}
#[cfg(test)]
mod tests {
    use crate::{board::{Board, In, Msg, P}, conf::Conf};
    fn go(b: &mut Board, s: f32) { for _ in 0..(s * 60.0) as usize { b.tick(1.0 / 60.0); } }
    /// The switch at the top right of the window, pressed as people do.
    #[test] fn its_switch_is_heard() {
        let mut b = Board::new(1440, 900, 1.0, Conf { done: true, petal: "always".into(), ..Default::default() }, true); b.setup = None; go(&mut b, 0.5); b.handle(Msg::Panel(P::Petal)); go(&mut b, 1.0); assert!(b.petal.pane.shown);
        let r = b.petal.pane.r; b.input(In::Move(r.right() - 38.0, r.y + 32.0)); b.input(In::Button(0, true)); b.input(In::Button(0, false)); go(&mut b, 0.5); assert_eq!(b.conf.petal, "never"); assert!(b.petal.pane.shown, "it stays open");
        b.input(In::Move(200.0, 700.0)); b.input(In::Button(0, true)); b.input(In::Button(0, false)); go(&mut b, 0.5); assert!(!b.petal.pane.shown);
    }
}

//! The pieces all apps are made of. That is why they look like one family.
use crate::view::*;
use gfx::{black, hex, white, Color};

pub fn title(s: impl Into<String>) -> View { text(s, 24.0).weight(600).lead(1.25) }
pub fn heading(s: impl Into<String>) -> View { text(s, 17.0).weight(600).lead(1.3) }
pub fn label(s: impl Into<String>) -> View { text(s, 13.0).weight(500) }
pub fn body(s: impl Into<String>) -> View { text(s, 13.0) }
pub fn small(s: impl Into<String>) -> View { text(s, 12.0).col(Tone::Text2) }
pub fn section(s: impl Into<String>) -> View { text(s, 11.5).weight(500).col(Tone::Text2).pad4(12.0, 8.0, 0.0, 3.0) }

/// How high everything is that stands side by side in the bar of a window: buttons, search, choices. The middle of that bar is the middle of the three round buttons.
pub const HIGH: f32 = 28.0;
/// How round things are: what is pressed, what holds others, what lies on top of a window. What is inside something round is less round than it.
pub const SMALL: f32 = 7.0; pub const CARD: f32 = 10.0; pub const SHEET: f32 = 14.0;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look { Main, Soft, Plain, Red, Glass, Tint }
/// A button. The most important one of a window is `Main`.
pub fn button(s: &str, l: Look, act: Act) -> View { button_with("", s, l, act) }
pub fn button_with(sym: &str, s: &str, l: Look, act: Act) -> View {
    let ink: Col = match l { Look::Main => Tone::OnAccent.into(), Look::Red => white(1.0).into(), Look::Plain | Look::Tint => Tone::Accent.into(), _ => Tone::Text.into() };
    let mut v = row().gap(6.0).pad2(if s.is_empty() { 7.0 } else { 14.0 }, 3.0).min_h(HIGH).round(SMALL).spread(Spread::Center).press(0.965).tap(act);
    if !sym.is_empty() { v = v.add(symbol(sym, 15.0).col(ink)); } if !s.is_empty() { v = v.add(text(s, 13.0).weight(500).col(ink).lines(1)); }
    match l { Look::Main => v.bg(Tone::Accent).hover(white(0.10)), Look::Red => v.bg(Tone::Red).hover(white(0.10)), Look::Soft => v.bg(Tone::Press).hover(Tone::Hover), Look::Tint => v.bg(Col::T(Tone::Accent, 0.14)).hover(Tone::Hover), Look::Glass => v.glass(Glass::Thin), Look::Plain => v.hover(Tone::Hover) }
}
/// Only a symbol; what it lies on is seen when the pointer is there.
pub fn icon_button(sym: &str, act: Act) -> View { pile().add(symbol(sym, 16.0)).size(HIGH, HIGH).round(SMALL).hover(Tone::Hover).press(0.94).tap(act) }
/// Several of those that belong together.
pub fn tools(v: Vec<View>) -> View { row().gap(2.0).h(HIGH).kids(v.into_iter().map(|mut k| { k.m.pad[1] = 0.0; k.m.pad[3] = 0.0; k.m.min[1] = 0.0; k.h(HIGH).round(SMALL) })) }
/// The fine line around something.
fn edge() -> Fill { Fill::One(Col::T(Tone::Line, 0.62)) }
pub fn card(v: View) -> View { v.bg(Tone::Card).round(CARD).border(1.0, edge()) }
/// A small coloured tile with a white symbol.
pub fn tile(sym: &str, c: Color, size: f32) -> View { pile().add(symbol(sym, size * 0.58).col(white(1.0))).size(size, size).round(size * 0.24).bg(Fill::Down(c.lighter(0.07).into(), c.darker(0.05).into())) }
/// The icon of an app.
pub fn app_icon(name: &str, size: f32) -> View { image(name).size(size, size) }
/// A line in the bar at the side of a window.
pub fn side_item(sym: View, s: &str, on: bool, act: Act) -> View {
    let mut v = row().gap(9.0).pad4(8.0, 4.0, 9.0, 4.0).min_h(HIGH + 1.0).round(SMALL).fill_w().add(sym).add(text(s, 13.0).weight(if on { 500 } else { 400 }).fits().col(Tone::Text)).press(0.99).tap(act).key(("side", s));
    v = if on { v.bg(Tone::Press) } else { v.hover(Tone::Hover) }; v.m.sel = on; v
}
/// The bar at the side: glass through which one sees what is behind.
pub fn sidebar(v: Vec<View>) -> View { scroll(column().gap(1.0).align(Side::Fill).pad4(10.0, 52.0, 10.0, 12.0).kids(v)).w(216.0).fill_h().glass(Glass::Side) }
/// Window with a bar at the side and its content.
pub fn split(side: Vec<View>, main: View) -> View { row().gap(0.0).align(Side::Fill).fill().add(sidebar(side)).add(View::new(Kind::Rule).w(1.0).bg(Tone::Window)).add(main.fill().bg(Tone::Window)) }
/// The top of a window's content: its name, and things to do.
pub fn header(s: &str, right: Vec<View>) -> View { row().gap(8.0).h(52.0).fill_w().pad2(20.0, 0.0).add(text(s, 15.0).weight(600).lines(1)).add(gap()).kids(right) }
/// One line of settings: what it is, and how it is changed.
pub fn setting(sym: Option<View>, s: &str, sub: &str, right: View) -> View {
    let mut t = column().gap(1.0).add(text(s, 13.0)); if !sub.is_empty() { t = t.add(text(sub, 11.5).col(Tone::Text2)); }
    row().gap(11.0).pad2(12.0, if sub.is_empty() { 6.0 } else { 8.0 }).min_h(41.0).fill_w().kids(sym).add(t.fill_w()).add(right)
}
/// Lines in one card, with fine lines between them.
pub fn group(v: Vec<View>) -> View { let mut c = column().gap(0.0).align(Side::Fill); let n = v.len(); for (i, x) in v.into_iter().enumerate() { let k = x.m.key; c = c.add(x); if i + 1 < n { c = c.add(row().pad2(12.0, 0.0).h(1.0).fill_w().add(rule().fill_w()).key(("line", k, i))); } } card(c).fill_w() }
pub fn search_field(v: &str, hint: &str, act: Act) -> View { let mut f = field(v, hint, act).fill_w(); if let Kind::Field { bare, size, .. } = &mut f.kind { *bare = true; *size = 13.0; } row().gap(6.0).pad2(8.0, 0.0).h(HIGH).round(SMALL).bg(Tone::Field).add(symbol("magnifying-glass", 14.0).col(Tone::Text2)).add(f) }
/// Shows a choice and opens the others.
pub fn picker(now: &str, items: Vec<Item>) -> View { row().gap(5.0).pad4(10.0, 0.0, 6.0, 0.0).h(26.0).round(6.0).bg(Tone::Press).hover(Tone::Hover).press(0.98).menu(items).add(text(now, 13.0).lines(1)).add(symbol("caret-up-down", 12.0).col(Tone::Text2)) }
pub fn item(s: &str, act: Act) -> Item { Item { title: s.into(), act, ..Default::default() } }
impl Item {
    pub fn sym(mut self, s: &str) -> Item { self.symbol = s.into(); self } pub fn keys(mut self, s: &str) -> Item { self.keys = s.into(); self } pub fn on(mut self, o: bool) -> Item { self.on = o; self } pub fn off(mut self, o: bool) -> Item { self.off = o; self } pub fn red(mut self) -> Item { self.red = true; self } pub fn sub(mut self, k: Vec<Item>) -> Item { self.kids = k; self }
}
pub fn line() -> Item { Item { line: true, ..Default::default() } }
/// Nothing is here yet: a word about it instead of emptiness.
pub fn nothing(sym: &str, s: &str, sub: &str) -> View { column().gap(8.0).align(Side::Center).spread(Spread::Center).fill().pad(30.0).add(symbol(sym, 40.0).col(Tone::Text3)).add(text(s, 15.0).weight(600).center()).add(text(sub, 13.0).col(Tone::Text2).center().max_w(320.0)) }
pub fn badge(s: &str) -> View { pile().pad2(6.0, 1.0).min_w(18.0).round(9.0).bg(Tone::Accent).add(text(s, 11.0).weight(600).col(Tone::OnAccent)) }
pub fn avatar(src: &str, size: f32) -> View { if src.is_empty() { pile().size(size, size).round(size / 2.0).bg(Fill::Down(hex(0xa3a3ab).into(), hex(0x7b7b84).into())).add(symbol("user.fill", size * 0.55).col(white(1.0))) } else { cover(src).size(size, size).round(size / 2.0) } }
/// A question or a task on top of the window; what is below steps back.
pub fn sheet(v: View, close: Act) -> View { pile().fill().key("sheet").add(pile().fill().bg(black(0.34)).tap(close).trans(Trans::Fade).key("veil")).add(v.bg(Tone::Window).round(SHEET).border(1.0, Tone::Line).shadow(36.0, 14.0, black(0.42)).trans(Trans::Sheet).key("body")).trans(Trans::Fade) }
/// What the panels of glass over the desktop are made of (control centre,
/// notifications, PetalDrop, search): larger and rounder than in windows.
pub mod pane {
    use super::*;
    pub const HIGH: f32 = 32.0;
    pub fn body(s: impl Into<String>) -> View { text(s, 14.0) }
    pub fn section(s: impl Into<String>) -> View { text(s, 11.5).weight(600).col(Tone::Text3).pad4(9.0, 10.0, 0.0, 2.0) }
    pub fn card(v: View) -> View { v.bg(Tone::Card).round(16.0).border(1.0, Tone::Line) }
    pub fn nothing(sym: &str, s: &str, sub: &str) -> View { column().gap(8.0).align(Side::Center).spread(Spread::Center).fill().pad(30.0).add(symbol(sym, 52.0).col(Tone::Text3)).add(text(s, 17.0).weight(600).center()).add(text(sub, 13.5).col(Tone::Text2).center().max_w(320.0)) }
    pub fn avatar(src: &str, size: f32) -> View { if src.is_empty() { pile().size(size, size).round(size / 2.0).bg(Fill::Down(hex(0xff5fae).into(), hex(0x8b3dff).into())).add(symbol("user.fill", size * 0.55).col(white(1.0))) } else { cover(src).size(size, size).round(size / 2.0) } }
    pub fn button(s: &str, l: Look, act: Act) -> View { button_with("", s, l, act) }
    pub fn button_with(sym: &str, s: &str, l: Look, act: Act) -> View {
        let ink: Col = match l { Look::Main => Tone::OnAccent.into(), Look::Red => white(1.0).into(), Look::Plain | Look::Tint => Tone::Accent.into(), _ => Tone::Text.into() };
        let mut v = row().gap(7.0).pad2(if s.is_empty() { 9.0 } else { 16.0 }, 4.0).min_h(HIGH).round(11.0).spread(Spread::Center).press(0.92).light().tap(act);
        if !sym.is_empty() { v = v.add(symbol(sym, 17.0).col(ink)); } if !s.is_empty() { v = v.add(text(s, 13.5).weight(600).col(ink).lines(1)); }
        match l { Look::Main => v.bg(Tone::Accent).border(1.0, Fill::Down(white(0.30).into(), white(0.05).into())), Look::Red => v.bg(Tone::Red).border(1.0, Fill::Down(white(0.30).into(), white(0.05).into())), Look::Soft => v.bg(Tone::Press), Look::Tint => v.bg(Col::T(Tone::Accent, 0.16)), Look::Glass => v.glass(Glass::Thin), Look::Plain => v.hover(Tone::Hover) }
    }
    pub fn icon_button(sym: &str, act: Act) -> View { pile().add(symbol(sym, 17.0)).size(HIGH, HIGH).round(10.0).hover(Tone::Hover).press(0.86).tap(act) }
    pub fn tile(sym: &str, c: Color, size: f32) -> View { pile().add(symbol(sym, size * 0.62).col(white(1.0))).size(size, size).round(size * 0.31).bg(Fill::Down(c.lighter(0.16).into(), c.darker(0.06).into())) }
    pub fn toggle(on: bool, act: Act) -> View { crate::toggle(on, act).size(46.0, 26.0) }
}

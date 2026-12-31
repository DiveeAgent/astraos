//! MeChat as the desktop sees it: notices of what was said, with an answer
//! right there, and the number on the icon, also while the app is closed.
use crate::{board::*, lang::{t, tf}};
use serde_json::{json, Value};
use ui::Item;
use wire::{Note, ToApp};

pub const APP: &str = "mechat";
pub const CHESS: &str = "chess";
pub const REPLY: u32 = 100;
pub const READ: u32 = 101;
fn s<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
pub fn num(x: &str) -> u32 { x.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)) | 1 << 30 }
/// The number on the icon.
pub fn mark(n: usize) -> String { match n { 0 => String::new(), 1..=99 => n.to_string(), _ => "99+".into() } }
/// One line for something that was said.
pub fn gist(v: &Value) -> String {
    let (m, x) = (&v["msg"], |k: &str| s(&v["msg"], k).to_string()); let or = |a: String, b: &str| if a.is_empty() { t(b) } else { a };
    if s(v, "came") == "react" { return tf("Reacted {} to your message", &x("emoji")); } if s(v, "came") == "move" { return t("It’s your turn"); }
    match s(m, "t") {
        "text" if s(m, "effect") == "ink" => t("Sent with invisible ink"), "text" => x("text"),
        "pic" => { let n = m["files"].as_u64().unwrap_or(1); if !x("text").is_empty() { x("text") } else if n > 1 { tf("{} photos", &n.to_string()) } else { t(if m["video"] == true { "Video" } else { "Photo" }) } }
        "file" => or(x("text"), "File"), "voice" => t("Voice message"), "sticker" => or(x("emoji"), "Sticker"), "draw" => t("Drawing"), "poll" => format!("{}: {}", t("Poll"), x("title")), "game" => t("Wants to play with you"),
        "card" => { let k = t(match s(m, "kind") { "event" => "Event", "contact" => "Contact", "song" => "Song", "note" => "Note", "weather" => "Weather", "place" => "Place", "task" => "Reminder", "app" => "App", _ => "Card" }); if x("title").is_empty() { k } else { format!("{k}: {}", x("title")) } }
        "named" => tf("Named the group “{}”", &x("title")), _ => t("New message"),
    }
}
impl Board {
    /// Once a second: whether somebody is at this computer, for those one talks with.
    pub fn chat_here(&mut self) {
        if self.setup.is_some() || !self.link.state["me"].is_object() { self.near.at_it = None; self.near.mechat = false; return; }
        let on = !(self.lock.on || self.rest.on || self.saver.on || self.idle > 180.0 && !(self.host.sys.awake || crate::portal::held())); if self.near.at_it != Some(on) { self.near.at_it = Some(on); self.link_do("chat.here", json!({ "on": on })); }
    }
    pub fn chat_says(&mut self, v: Value) {
        self.near.mechat = true;
        let chat = s(&v, "chat").to_string(); match s(&v, "do") {
            "note" => {
                let (name, title) = (s(&v, "name").to_string(), s(&v, "title").to_string()); let asked = v["asked"] == true; let more = v["more"].as_u64().unwrap_or(0);
                let head = if asked { t("Message request") } else if v["group"] != true { name.clone() } else if title.is_empty() { name.clone() } else { title }; let mut text = if asked { tf("{} wants to write to you", &name) } else { gist(&v) }; if v["group"] == true && !asked { text = format!("{name}: {text}"); } if more > 0 { text += &format!("\n{}", if more == 1 { t("and one more message") } else { tf("and {} more messages", &more.to_string()) }); }
                let b = |t: String, on: bool, act: u32| Item { title: t, on, act, ..Default::default() }; let buttons = if asked { vec![] } else { vec![b(t("Reply"), true, REPLY), b(t("Mark as Read"), false, READ)] };
                let id = num(&chat); self.near.chats.insert(id, chat); self.add_note(None, APP, Note { id, title: head, text, image: s(&v, "face").into(), buttons, tap: 9, ..Default::default() });
            }
            // (read here or on another device)
            "read" => { self.drop_note_of(APP, num(&chat)); }
            // chess: to be asked for a game, and in a game without a clock that it is one's turn
            "chess" => { if let Some(c) = self.clients.by_app(CHESS) { self.clients.send(c, &ToApp::News(format!("chess {v}"))); }
                let look = |a: &str| self.active().is_some_and(|w| w.app == a); let seen = look(CHESS) || look(APP); let item = |id: &str, title: String, text: String, image: &str| Note { id: num(id), title, text, image: image.into(), tap: 9, ..Default::default() };
                match s(&v, "what") {
                    "ask" if !seen => { let (w, i) = (&v["wish"], s(&v["wish"], "id").to_string()); let n = item(&i, tf("{} wants to play chess", s(&w["who"], "name")), clock_of(w), s(&w["who"], "face")); self.near.chats.insert(n.id, "page:play".into()); self.add_note(None, CHESS, n); }
                    "no" | "back" => self.drop_note_of(CHESS, num(s(&v, "id"))),
                    "game" if !seen && s(&v["game"], "over").is_empty() => { let g = &v["game"]; let mine = s(g, "mine"); let n = g["moves"].as_array().map_or(0, |m| m.len()); let turn = mine == if n % 2 == 0 { "w" } else { "b" }; let o = if mine == "w" { &g["black"] } else { &g["white"] };
                        if !mine.is_empty() && (n == 0 || turn && g["base"] == 0) { let i = s(g, "id").to_string(); let n = item(&i, s(o, "name").to_string(), t(if turn { "It is your turn" } else { "The game begins" }), s(o, "face")); self.near.chats.insert(n.id, format!("game:{i}")); self.add_note(None, CHESS, n); } }
                    _ => {}
                } }
            "count" => { self.near.unread = v["n"].as_u64().unwrap_or(0) as usize; } _ => {}
        }
        if s(&v, "do") != "note" { if let Some(c) = self.clients.by_app(APP) { self.clients.send(c, &ToApp::News(format!("chat {v}"))); } } self.stale = true;
    }
    fn drop_note_of(&mut self, app: &str, n: u32) { let l: Vec<u64> = self.notes.list.iter().filter(|e| e.app == app && e.n.id == n).map(|e| e.id).collect(); for i in l { if self.near.reply.as_ref().is_some_and(|r| r.0 == i) { continue; } self.notes.close(i); } }
    pub fn chess_tap(&mut self, id: u64, n: u32) { let w = self.near.chats.get(&n).cloned().unwrap_or_default(); self.notes.close(id); self.start_with(CHESS, &w); }
    pub fn chat_tap(&mut self, id: u64, n: u32, act: u32) {
        let Some(chat) = self.near.chats.get(&n).cloned() else { self.notes.close(id); self.open_app(APP); return }; match act {
            REPLY => { self.near.reply = Some((id, String::new())); if let Some(t) = self.notes.toasts.iter_mut().find(|t| t.id == id) { t.left = 3600.0; } }
            READ => { self.link_do("chat.seen", json!({ "chat": chat, "only": true })); self.notes.close(id); }
            _ => { self.notes.close(id); self.start_with(APP, &format!("chat:{chat}")); }
        }
    }
    pub fn chat_send(&mut self, id: u64, n: u32, text: &str) { if let Some(chat) = self.near.chats.get(&n).cloned() { self.link_do("chat.send", json!({ "chat": chat, "body": { "t": "text", "text": text.trim() } })); self.link_do("chat.seen", json!({ "chat": chat, "only": true })); } self.notes.close(id); }
}
/// How long a game is to be: "5 min", "3 | 2".
fn clock_of(w: &Value) -> String { let (b, i) = (w["base"].as_u64().unwrap_or(0), w["inc"].as_u64().unwrap_or(0)); if b == 0 { t("No clock") } else if i == 0 { tf("{} min", &(b / 60).to_string()) } else { format!("{} | {i}", b / 60) } }
#[cfg(test)]
mod tests { use super::*;
    #[test] fn in_one_line() { let g = |v: Value| gist(&v); assert_eq!(g(json!({ "msg": { "t": "text", "text": "Ciao" } })), "Ciao"); assert!(!g(json!({ "msg": { "t": "text", "text": "segreto", "effect": "ink" } })).contains("segreto")); assert_eq!(g(json!({ "msg": { "t": "pic", "files": 3 } })), "3 photos"); assert_eq!(g(json!({ "came": "react", "msg": { "emoji": "❤️" } })), "Reacted ❤️ to your message"); }
}

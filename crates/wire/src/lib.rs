//! Programs and SysBoard talk over a socket: a length (four bytes, little
//! end first) and a message in JSON. A program says what its windows show;
//! SysBoard draws, moves and scrolls, and tells what the user did.
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
pub use serde_json::{json, Value};
use ui::{Event, Item, View};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Spec { pub title: String, pub w: f32, pub h: f32, pub min_w: f32, pub min_h: f32, /// fixed in size
    pub fixed: bool, /// without a frame of its own (Miria, panels)
    pub bare: bool, /// one tab of a window with several
    pub remember: bool, /// by which name its place and size are kept; empty: they are not
    #[serde(default)] pub key: String }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Menu { pub title: String, pub items: Vec<Item> }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Note { pub id: u32, pub title: String, pub text: String, pub symbol: String, pub image: String, pub buttons: Vec<Item>, pub tap: u32, pub quiet: bool }

/// From a program.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ToBoard {
    Hello { app: String, pid: u32, /// for one that is not installed, while it is being written
        #[serde(default)] name: String, #[serde(default)] icon: String }, Open { win: u32, spec: Spec }, /// `gen` comes back with what the user does, so that the program knows which picture it was done to
    Show { win: u32, view: View, gen: u32 }, Title { win: u32, title: String }, Resize { win: u32, w: f32, h: f32 }, Close { win: u32 }, Raise { win: u32 }, /// over the whole screen, or back
    Full { win: u32 }, /// over the others, on every desktop
    Above { win: u32, on: bool }, /// as large as this and in the corner; 0 and 0: as it was
    Little { win: u32, w: f32, h: f32 },
    Menus(Vec<Menu>), Notify(Note), Badge(String), Copy(String), /// words for the place where one writes, as if they were typed
    Type { win: u32, text: String }, /// ask the system for something; the answer has the same number
    Ask { id: u32, what: String, with: Value }, Focus { win: u32, key: u64 }, Launch { app: String, files: Vec<String> }, /// live state for the bar ("Now playing", a timer)
    Live(Option<Live>), Bye,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Live { pub kind: String, pub title: String, pub sub: String, pub image: String, pub on: bool, pub at: f64, pub of: f64, pub act: u32 }
/// To a program.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ToApp {
    /// `mods`: 1 cmd, 2 shift, 4 alt
    Event { win: u32, ev: Event, gen: u32, mods: u8 }, Command { act: u32 }, Size { win: u32, w: f32, h: f32 }, Active { win: u32, on: bool }, Closing { win: u32 }, Look { dark: bool, accent: String, lang: String, h24: bool, us: bool }, Answer { id: u32, ok: bool, with: Value }, Files(Vec<String>), Reopen, Quit, /// what the person keeps ("contacts", "notes") was changed from outside
    News(String),
}

pub fn socket() -> std::path::PathBuf { std::env::var_os("ASTRA_SOCKET").map(Into::into).unwrap_or_else(|| std::path::PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or("/tmp".into())).join("astra.sock")) }
pub fn pack<T: Serialize>(m: &T) -> Vec<u8> { let b = serde_json::to_vec(m).unwrap_or_default(); let mut o = Vec::with_capacity(b.len() + 4); o.extend((b.len() as u32).to_le_bytes()); o.extend(b); o }
pub fn send<T: Serialize>(s: &mut impl Write, m: &T) -> std::io::Result<()> { s.write_all(&pack(m)) }
/// One message; waits for it. None: the other side is gone, or talks nonsense.
pub fn recv<T: for<'a> Deserialize<'a>>(s: &mut impl Read) -> Option<T> { let mut n = [0u8; 4]; s.read_exact(&mut n).ok()?; let n = u32::from_le_bytes(n) as usize; if n > 64 << 20 { return None; } let mut b = vec![0; n]; s.read_exact(&mut b).ok()?; serde_json::from_slice(&b).ok() }

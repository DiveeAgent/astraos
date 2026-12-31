//! Every window has the same three buttons, at the same place: its top left.
//! Who draws them differs. Our apps leave room for them, and so do ours that
//! are made with another's engine; Chromium and Firefox put theirs there,
//! which ours then cover; a program without a frame, or with one that is
//! drawn in its own way, gets a bar of ours above it. GTK draws them itself,
//! dressed by us (kin.rs), because it keeps other things beside them.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Frame { /// the program's, all of it
    #[default] Own, /// a bar of ours above the window
    Bar, /// our buttons in the bar of the program: how far down their middle is, and how much of the bar, from the left, is painted over because its own are there
    Over { line: f32, hide: f32 } }

/// What is known about a window when it appears.
#[derive(Clone, Copy, Default)]
pub struct Ask<'a> { /// the name it gives itself, and the program behind it: its file, and what it has loaded
    pub name: &'a str, pub exe: &'a str, pub maps: &'a str, /// it is our browser, or an app that is a page in it
    pub ours: bool, /// what it said about a frame: draw one for me, I draw my own, nothing
    pub server: Option<bool>, /// it belongs to another window, cannot be sized, fills the screen, floats with a video or is a game
    pub plain: bool, /// there is little room for a bar of ours
    pub small: bool }

/// An app made for astraOS says with its name that it has left room: "discord-for-astraos.astra-lights-18".
pub const MARK: &str = ".astra-lights-";
pub fn name(n: &str) -> (&str, Option<f32>) { match n.rsplit_once(MARK) { Some((a, l)) => (a, l.parse().ok().filter(|l| (10.0..60.0).contains(l))), None => (n, None) } }

const CHROMIUM: [&str; 12] = ["chrome", "chromium", "chromium-browser", "google-chrome", "brave", "brave-browser", "msedge", "microsoft-edge", "vivaldi-bin", "vivaldi", "thorium", "ungoogled-chromium"];
/// VS Code and what is made of it: made with Electron, which draws the buttons of the settings of GTK over the bar.
const CODE: [&str; 9] = ["code", "code-insiders", "code-oss", "codium", "codium-insiders", "vscodium", "cursor", "windsurf", "positron"];
pub fn of(a: &Ask) -> Frame {
    if a.server == Some(true) { return Frame::Bar; } if let (_, Some(line)) = name(a.name) { return Frame::Over { line, hide: 0.0 }; } if a.ours { return Frame::Over { line: 26.0, hide: 0.0 }; }
    // (its bar is one with its menus: it puts its buttons where the settings of GTK say)
    if a.name == "photocraft-for-astraos" { return Frame::Over { line: 16.0, hide: 114.0 }; }
    if a.plain { return Frame::Own; } let exe = a.exe.rsplit('/').next().unwrap_or("").trim_end_matches(" (deleted)"); if CHROMIUM.contains(&exe) { return Frame::Over { line: 20.0, hide: 98.0 }; } if CODE.contains(&exe.rsplit('.').next().unwrap_or(exe)) && electron(a.maps) { return Frame::Over { line: 17.5, hide: 98.0 }; } if a.maps.contains("/libxul.so") { return Frame::Over { line: 22.0, hide: 114.0 }; }
    if ["/libgtk-3.so", "/libgtk-4.so", "/libgtk-x11-2.0.so"].iter().any(|l| a.maps.contains(l)) && !electron(a.maps) || a.small { return Frame::Own; }
    // (it says that it draws its own bar: Discord, Steam, Obsidian … a second one would only double the buttons)
    if a.server == Some(false) { return Frame::Own; } Frame::Bar
}
/// Electron loads GTK too, but its windows are its own.
fn electron(maps: &str) -> bool { maps.contains("/icudtl.dat") || maps.contains("/v8_context_snapshot") }
/// The name of the Flatpak a program runs in.
pub fn room(pid: i32) -> Option<String> { if pid <= 1 { return None; } if let Some(g) = std::fs::read_link(format!("/proc/{pid}/exe")).ok().and_then(|p| p.to_str()?.split_once("/astra/guests/")?.1.split_once("/root/").map(|g| g.0.to_string())) { return Some(g); } let t = std::fs::read_to_string(format!("/proc/{pid}/root/.flatpak-info")).ok()?; t.lines().skip_while(|l| *l != "[Application]").find_map(|l| l.strip_prefix("name=")).map(|n| n.trim().to_string()).filter(|n| !n.is_empty()) }
/// The program behind a window: its file, and what it has loaded.
pub fn behind(pid: i32) -> (String, String) { if pid <= 1 { return Default::default(); } (std::fs::read_link(format!("/proc/{pid}/exe")).map(|p| p.display().to_string()).unwrap_or_default(), std::fs::read(format!("/proc/{pid}/maps")).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()) }

#[test]
fn whose() {
    let a = Ask { exe: "/usr/bin/foot", ..Default::default() }; assert_eq!(of(&a), Frame::Bar); assert_eq!(of(&Ask { plain: true, ..a }), Frame::Own); assert_eq!(of(&Ask { plain: true, server: Some(true), ..a }), Frame::Bar); assert_eq!(of(&Ask { ours: true, ..a }), Frame::Over { line: 26.0, hide: 0.0 });
    let d = Ask { name: "discord-for-astraos.astra-lights-18", ..a }; assert_eq!(of(&d), Frame::Over { line: 18.0, hide: 0.0 }); assert_eq!(of(&Ask { server: Some(true), ..d }), Frame::Bar); assert_eq!(name("org.x.y"), ("org.x.y", None)); assert_eq!(name("a.astra-lights-18"), ("a", Some(18.0))); assert_eq!(name("a.astra-lights-900").1, None);
    let g = Ask { maps: "7f /usr/lib/libgtk-4.so.1\n", ..a }; assert_eq!(of(&g), Frame::Own); assert_eq!(of(&Ask { maps: "7f /usr/lib/libgtk-3.so.0\n7f /app/x/icudtl.dat\n", ..a }), Frame::Bar); assert!(matches!(of(&Ask { maps: "7f /app/lib/firefox/libxul.so\n7f /usr/lib/libgtk-3.so.0\n", ..a }), Frame::Over { hide, .. } if hide > 0.0));
    let c = Ask { exe: "/app/chromium/chrome", server: Some(false), ..a }; assert!(matches!(of(&c), Frame::Over { hide, .. } if hide > 0.0)); assert_eq!(of(&Ask { small: true, ..c }), of(&c)); assert_eq!(of(&Ask { plain: true, ..c }), Frame::Own); assert_eq!(of(&Ask { small: true, ..a }), Frame::Own); assert_eq!(of(&Ask { server: Some(true), ..c }), Frame::Bar);
    let v = Ask { exe: "/app/share/codium/com.vscodium.codium", maps: "7f /app/share/codium/v8_context_snapshot.arm64.bin\n7f /usr/lib/libgtk-3.so.0\n", ..a }; assert!(matches!(of(&v), Frame::Over { hide, .. } if hide > 0.0)); assert_eq!(of(&Ask { maps: "", ..v }), Frame::Bar); assert_eq!(of(&Ask { exe: "/app/discord/Discord", maps: "7f /app/x/icudtl.dat\n", server: Some(false), ..a }), Frame::Own);
}

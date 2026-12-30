//! What the keys of a keyboard mean. Reads the layouts in `assets/keys`.
use std::collections::HashMap;
use ui::Key;

const SHIFT: u8 = 1; const LOCK: u8 = 2; const CTRL: u8 = 4; const ALT: u8 = 8; const NUM: u8 = 16; const L3: u8 = 32; const SUPER: u8 = 64; const L5: u8 = 128;
struct Type { mask: u8, map: Vec<(u8, usize)> }
struct Sym { kind: String, levels: Vec<String>, /// what it is on the American keyboard that comes with one of other letters: shortcuts go by that
    latin: String }
pub struct Keymap { pub text: String, keys: HashMap<u32, Sym>, types: HashMap<String, Type>, chars: HashMap<String, char>, dead: HashMap<String, (char, Vec<(char, char)>)>, held: HashMap<u32, u8>, lock: u8, waits: Option<String>, pub repeats: bool, /// Shift and its like may be pressed one after the other: for the next key, or (pressed twice) until they are pressed again
    pub sticky: bool, next: u8, stay: u8, alone: Option<u32>, /// Num Lock changes the letters here (Neo): it does not start pressed
    neo: bool }

fn mask(s: &str) -> u8 { s.split('+').map(|m| match m.trim() { "Shift" => SHIFT, "Lock" => LOCK, "Control" => CTRL, "Mod1" | "Alt" | "Meta" => ALT, "NumLock" | "Mod2" => NUM, "LevelThree" | "Mod5" => L3, "Super" | "Mod4" => SUPER, "LevelFive" | "Mod3" => L5, _ => 0 }).fold(0, |a, b| a | b) }
fn between<'a>(s: &'a str, a: &str, b: &str) -> &'a str { let Some(i) = s.find(a) else { return "" }; let r = &s[i + a.len()..]; &r[..r.find(b).unwrap_or(r.len())] }

impl Keymap {
    pub fn load(name: &str) -> Keymap { let d = gfx::assets::dir().join("keys"); let rd = |n: &str| std::fs::read_to_string(d.join(n)); let t = rd(&format!("{}.xkb", crate::places::layout(name))).or_else(|_| rd("us.xkb")).unwrap_or_default(); Keymap::parse(t, &rd("names.txt").unwrap_or_default(), &rd("compose.txt").unwrap_or_default()) }
    pub fn parse(text: String, names: &str, compose: &str) -> Keymap {
        let mut codes: HashMap<&str, u32> = HashMap::new(); let mut types = HashMap::new(); let mut keys = HashMap::new(); let part = |n: &str| text.find(n).map_or("", |i| &text[i..]);
        let kc = part("xkb_keycodes"); for l in kc[..kc.find("xkb_types").unwrap_or(kc.len())].lines() { let l = l.trim(); if l.starts_with('<') { if let Some((n, c)) = l.split_once('=') { codes.insert(n.trim(), c.trim().trim_end_matches(';').trim().parse().unwrap_or(0)); } } }
        let ty = part("xkb_types"); let ty = &ty[..ty.find("xkb_compat").unwrap_or(ty.len())];
        for b in ty.split("\ttype \"").skip(1) { let (n, b) = b.split_once('"').unwrap_or((b, "")); let mut t = Type { mask: 0, map: vec![] }; for l in b.lines().map(str::trim) { if let Some(m) = l.strip_prefix("modifiers=") { t.mask = mask(m.trim().trim_end_matches(';')); } else if l.starts_with("map[") { let m = between(l, "[", "]"); let v = l.split_once("]=").map_or("1", |v| v.1).trim().trim_end_matches(';').trim_start_matches("Level"); t.map.push((mask(m), v.parse().unwrap_or(1))); } else if l == "};" { break; } } types.insert(n.to_string(), t); }
        for b in part("xkb_symbols").split("\tkey ").skip(1) {
            let (n, b) = b.split_once('{').unwrap_or((b, "")); let b = &b[..b.find("};").unwrap_or(b.len())]; let Some(&c) = codes.get(n.trim()) else { continue }; let mut kind = between(b, "type= \"", "\"").to_string(); if kind.is_empty() { kind = between(b, "type[Group1]= \"", "\"").to_string(); }
            let list = b.find("symbols[Group1]= [").map(|i| &b[i + 18..]).or_else(|| b.trim_start().strip_prefix('[')).unwrap_or(""); let levels: Vec<String> = list[..list.find(']').unwrap_or(0)].split(',').map(|s| s.trim().to_string()).collect();
            if kind.is_empty() { kind = guess(&levels).into(); } let latin = b.find("symbols[Group2]= [").map(|i| &b[i + 18..]).and_then(|l| l.split([',', ']']).next()).map_or(String::new(), |s| s.trim().to_string()); keys.insert(c, Sym { kind, levels, latin });
        }
        let chars = names.lines().filter_map(|l| { let (n, c) = l.split_once(' ')?; Some((n.to_string(), char::from_u32(u32::from_str_radix(c, 16).ok()?)?)) }).collect();
        let dead = compose.lines().filter_map(|l| { let mut w = l.split(' '); let n = format!("dead_{}", w.next()?); let own = w.next()?.chars().next()?; Some((n, (own, w.filter_map(|p| { let mut c = p.chars(); Some((c.next()?, c.next()?)) }).collect()))) }).collect();
        let neo = keys.get(&38).and_then(|k: &Sym| types.get(&k.kind)).is_some_and(|t: &Type| t.mask & NUM != 0);
        Keymap { text, keys, types, chars, dead, neo, held: HashMap::new(), lock: if neo { 0 } else { NUM }, waits: None, repeats: true, sticky: false, next: 0, stay: 0, alone: None }
    }
    /// The sign of a name: written out, or by its number ("U0906", "0x1000906").
    fn sign(&self, s: &str) -> Option<char> { if let Some(c) = self.chars.get(s) { return Some(*c); } let h = match s.strip_prefix('U') { Some(h) if h.len() >= 4 => u32::from_str_radix(h, 16).ok()?, _ => u32::from_str_radix(s.strip_prefix("0x")?, 16).ok()?.checked_sub(0x100_0000)? }; char::from_u32(h) }
    fn mods(&self) -> u8 { self.held.values().fold(self.lock | self.next | self.stay, |a, b| a | b) }
    /// Which of Shift, Ctrl, Alt and Super are held by themselves: 1 for the next key, 2 until they are pressed again.
    pub fn stuck(&self) -> [u8; 4] { [SHIFT, CTRL, ALT, SUPER].map(|m| if self.stay & m != 0 { 2 } else { (self.next & m != 0) as u8 }) }
    /// They were for something else than a key.
    pub fn used(&mut self) { self.next = 0; self.alone = None; }
    pub fn stick(&mut self, on: bool) { if on != self.sticky { self.sticky = on; (self.next, self.stay, self.alone) = (0, 0, None); } }
    fn sym(&self, code: u32, m: u8) -> &str { let Some(k) = self.keys.get(&code) else { return "" }; let l = self.types.get(&k.kind).map_or(1, |t| t.map.iter().find(|x| x.0 == m & t.mask).map_or(1, |x| x.1)); k.levels.get(l - 1).or(k.levels.first()).map_or("", |s| s) }
    /// What Wayland wants to know: pressed, latched, locked.
    pub fn state(&self) -> (u32, u32, u32) { let x = |m: u8| (m & SHIFT != 0) as u32 | ((m & LOCK != 0) as u32) << 1 | ((m & CTRL != 0) as u32) << 2 | ((m & ALT != 0) as u32) << 3 | ((m & NUM != 0) as u32) << 4 | ((m & L5 != 0) as u32) << 5 | ((m & SUPER != 0) as u32) << 6 | ((m & L3 != 0) as u32) << 7; (x(self.held.values().fold(0, |a, b| a | b)), x(self.next), x(self.lock | self.stay)) }
    pub fn caps(&self) -> bool { self.lock & LOCK != 0 }
    pub fn num(&self) -> bool { self.lock & NUM != 0 }
    /// Nothing is held any more (the machine slept, the screen was away).
    pub fn clear(&mut self) { self.held.clear(); self.waits = None; self.used(); self.stay = 0; }
    pub fn carry(&mut self, o: &Keymap) { self.lock = if self.neo { o.lock & !NUM } else if o.neo { o.lock | NUM } else { o.lock }; self.held = o.held.clone(); self.sticky = o.sticky; }
    /// A key goes down or up; `code` as in evdev.
    pub fn press(&mut self, code: u32, down: bool, repeat: bool) -> Key {
        let c = code + 8; let c_ = c; let base = self.sym(c, if self.neo { 0 } else { NUM }).to_string(); let m = match base.as_str() { "Shift_L" | "Shift_R" => SHIFT, "Control_L" | "Control_R" => CTRL, "Alt_L" | "Alt_R" | "Meta_L" => ALT, "Super_L" | "Super_R" => SUPER, "ISO_Level3_Shift" => L3, "ISO_Level5_Shift" => L5, _ => 0 };
        if m != 0 { if down { if self.sticky && !repeat { self.alone = Some(c); } self.held.insert(c, m); } else { self.held.remove(&c); if self.sticky && self.alone.take() == Some(c) { if self.stay & m != 0 { self.stay &= !m; } else if self.next & m != 0 { self.next &= !m; self.stay |= m; } else { self.next |= m; } } } } else if down { self.alone = None; } if down && !repeat { if base == "Caps_Lock" { self.lock ^= LOCK; } if base == "Num_Lock" { self.lock ^= NUM; } }
        let now = self.mods(); let s = self.sym(c, now).to_string(); let plain = now & (CTRL | ALT | SUPER) == 0; let mut k = Key { ctrl: now & CTRL != 0, alt: now & ALT != 0, shift: now & SHIFT != 0, cmd: now & (CTRL | SUPER) != 0, repeat, ..Default::default() }; if m == 0 && down { self.next = 0; }
        k.name = match base.as_str() { "Return" | "KP_Enter" | "ISO_Enter" => "enter", "Escape" => "escape", "BackSpace" => "backspace", "Tab" | "ISO_Left_Tab" => "tab", "space" => "space", "Left" => "left", "Right" => "right", "Up" => "up", "Down" => "down", "Home" => "home", "End" => "end", "Prior" => "pageup", "Next" => "pagedown", "Delete" => "delete", "Insert" => "insert", "Shift_L" | "Shift_R" => "shift", "Control_L" | "Control_R" => "ctrl", "Alt_L" | "Alt_R" | "Meta_L" => "alt", "Super_L" | "Super_R" => "super", "ISO_Level3_Shift" => "altgr", "Caps_Lock" => "capslock", "Num_Lock" => "numlock", "Print" => "print", "Menu" => "menu",
            "XF86AudioRaiseVolume" => "volup", "XF86AudioLowerVolume" => "voldown", "XF86AudioMute" => "mute", "XF86AudioMicMute" => "micmute", "XF86AudioPlay" | "XF86AudioPause" => "playpause", "XF86AudioNext" => "next", "XF86AudioPrev" => "prev", "XF86MonBrightnessUp" => "lightup", "XF86MonBrightnessDown" => "lightdown", "XF86KbdBrightnessUp" => "kbdup", "XF86KbdBrightnessDown" => "kbddown", "XF86KbdLightOnOff" => "kbdlight", "XF86PowerOff" => "power", "XF86Sleep" | "XF86Suspend" => "sleep", "XF86Calculator" => "calculator", "XF86Mail" => "mail", "XF86HomePage" | "XF86WWW" => "browser", "XF86Search" => "search", "XF86TouchpadToggle" => "touchpad", "XF86Dictate" => "dictate", "XF86Assistant" => "assistant", "XF86WLAN" | "XF86RFKill" => "airplane", "XF86Display" => "display", "XF86ScreenSaver" => "lock", "XF86Launch1" | "XF86Launch3" => "launch", _ => "" }.into();
        if k.name.is_empty() { k.name = if base.starts_with("KP_") { match self.sym(c, now) { "KP_Home" => "home", "KP_End" => "end", "KP_Up" => "up", "KP_Down" => "down", "KP_Left" => "left", "KP_Right" => "right", "KP_Prior" => "pageup", "KP_Next" => "pagedown", "KP_Delete" => "delete", "KP_Insert" => "insert", s => return self.typed(k, s.to_string(), plain, down) }.into() } else if base.starts_with('F') && base[1..].parse::<u8>().is_ok() { base.to_lowercase() } else { let c = self.sign(&base); let l = self.keys.get(&c_).map_or("", |k| &k.latin); let c = if c.is_some_and(|c| c.is_ascii()) || l.is_empty() { c } else { self.sign(l).or(c) }; c.map(|c| c.to_lowercase().to_string()).unwrap_or(base.to_lowercase()) }; }
        self.typed(k, s, plain, down)
    }
    fn typed(&mut self, mut k: Key, s: String, plain: bool, down: bool) -> Key {
        if k.name.is_empty() { k.name = self.sign(&s).map(|c| c.to_string()).unwrap_or(s.to_lowercase()); } if !down || !plain { return k; }
        if s.starts_with("dead_") { k.name = "dead".into(); if let Some(w) = self.waits.take() { if w == s { k.text = self.dead.get(&s).map(|d| d.0.to_string()).unwrap_or_default(); return k; } } self.waits = Some(s); return k; }
        let c = match self.sign(&s) { Some(c) if c >= ' ' && c != '\u{7f}' => c, _ => return k };
        k.text = match self.waits.take().and_then(|w| self.dead.get(&w)) { Some((own, v)) => if c == ' ' { own.to_string() } else { v.iter().find(|p| p.0 == c).map(|p| p.1.to_string()).unwrap_or(format!("{own}{c}")) }, None => c.to_string() }; k
    }
    pub fn repeat_ok(&self, code: u32) -> bool { let s = self.sym(code + 8, NUM); !(s.ends_with("_L") || s.ends_with("_R") || s.starts_with("ISO_") && s != "ISO_Left_Tab" || s.ends_with("_Lock") || s.starts_with("XF86") && !s.contains("Volume") && !s.contains("Brightness") || s.is_empty() || s == "Print") }
}
/// The type of a key that does not name one, as xkbcommon works it out.
fn guess(l: &[String]) -> &'static str {
    let ch = |i: usize| l.get(i).map_or("", |s| s.as_str()); let one = |i: usize| { let s = ch(i); s.chars().count() == 1 || s.len() > 1 && !s.starts_with("dead") && s.chars().next().is_some_and(char::is_alphabetic) && ["grave", "acute", "circumflex", "tilde", "diaeresis", "cedilla", "ring", "slash", "caron", "ae", "AE", "oe", "OE", "eth", "ETH", "thorn", "THORN", "stroke"].iter().any(|e| s.len() > e.len() && s.ends_with(e) || s == *e) };
    let pair = |i: usize| one(i) && one(i + 1) && ch(i) != ch(i + 1) && ch(i).to_lowercase() == ch(i + 1).to_lowercase() && ch(i).chars().next().is_some_and(char::is_lowercase); let kp = ch(0).starts_with("KP_") || ch(1).starts_with("KP_");
    match l.len() { 0 | 1 => "ONE_LEVEL", 2 => if pair(0) { "ALPHABETIC" } else if kp { "KEYPAD" } else { "TWO_LEVEL" }, _ => if pair(0) { if pair(2) { "FOUR_LEVEL_ALPHABETIC" } else { "FOUR_LEVEL_SEMIALPHABETIC" } } else if kp { "FOUR_LEVEL_KEYPAD" } else { "FOUR_LEVEL" } }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn ty(m: &mut Keymap, v: &[u32]) -> String { let mut o = String::new(); for c in v { if *c > 1000 { m.press(c - 1000, true, false); } else if *c > 500 { m.press(c - 500, false, false); } else { o += &m.press(*c, true, false).text; m.press(*c, false, false); } } o }
    /// Every layout that can be chosen is there and writes; the one of Poland with the right Alt (evdev 100).
    #[test] fn poland() { for (k, ..) in crate::places::KEYS { assert!(gfx::assets::dir().join("keys").join(format!("{}.xkb", crate::places::layout(k))).exists(), "{k}"); } let mut m = Keymap::load("pl"); assert_eq!(ty(&mut m, &[1100, 30, 46, 18, 38, 49, 24, 31, 45, 44, 600, 30, 44]), "ąćęłńóśźżaz"); assert_eq!(ty(&mut m, &[1042, 1100, 38, 44, 600, 542]), "ŁŻ"); }
    /// Letters that are not Latin are written, and the shortcuts are where they are on the American keyboard.
    #[test] fn others() {
        let mut m = Keymap::load("ru"); assert_eq!(ty(&mut m, &[34, 35, 23, 19, 18, 20, 1042, 34, 542]), "пршкуеП"); let c = { m.press(29, true, false); m.press(46, true, false) }; assert_eq!((c.combo().as_str(), c.name.as_str()), ("cmd+c", "c"));
        let mut u = Keymap::load("ua"); assert_eq!(ty(&mut u, &[31, 27, 40]), "ії\u{454}"); let mut g = Keymap::load("gr"); assert_eq!(ty(&mut g, &[30, 39, 30, 39, 18]), "αάέ"); let mut h = Keymap::load("hin"); assert!(ty(&mut h, &[30]).chars().all(|c| ('\u{900}'..'\u{97f}').contains(&c)));
        for (k, w, t) in [("ja", "ja", "a"), ("ko", "ko", "a"), ("zh", "zh", "a"), ("zhuyin", "tw", "a")] { assert_eq!(crate::places::writer(k), w); assert_eq!(ty(&mut Keymap::load(k), &[30]), t); }
        // none without Latin letters is taken for one that has them
        let mut bad = vec![]; for (k, ..) in crate::places::KEYS { let t = ty(&mut Keymap::load(k), &[30, 31, 32]); if t.chars().any(|c| c.is_ascii_alphabetic()) != crate::places::alone(k) { bad.push((*k, t)); } } assert!(bad.is_empty(), "{bad:?}");
    }
    #[test]
    fn layouts() {
        let mut m = Keymap::load("it"); assert_eq!(ty(&mut m, &[16, 1042, 16, 542, 40, 12, 1100, 39, 600]), "qQà'@"); m.press(58, true, false); m.press(58, false, false); assert_eq!(ty(&mut m, &[16, 40, 2]), "Qà1"); m.press(58, true, false); assert_eq!(ty(&mut m, &[71, 83]), "7."); m.press(69, true, false); assert_eq!(m.press(71, true, false).name, "home");
        let k = { m.press(29, true, false); m.press(46, true, false) }; assert_eq!(k.combo(), "cmd+c"); let mut f = Keymap::load("fr"); assert_eq!(ty(&mut f, &[26, 18, 26, 57, 16, 3, 1042, 3, 542]), "ê^aé2"); let mut d = Keymap::load("de"); assert_eq!(ty(&mut d, &[21, 44, 13, 30, 12, 1100, 18, 600]), "zyáß€");
        // one after the other: for one key, and pressed twice until it is pressed again
        let mut s = Keymap::load("us"); s.stick(true); let tap = |s: &mut Keymap, c: u32| { let k = s.press(c, true, false); s.press(c, false, false); k }; tap(&mut s, 29); assert_eq!(s.stuck(), [0, 1, 0, 0]); assert_eq!(tap(&mut s, 46).combo(), "cmd+c"); assert_eq!(tap(&mut s, 46).text, "c"); tap(&mut s, 42); tap(&mut s, 42); assert_eq!(tap(&mut s, 46).text, "C"); assert_eq!(tap(&mut s, 46).text, "C"); tap(&mut s, 42); assert_eq!(tap(&mut s, 46).text, "c");
        s.press(42, true, false); assert_eq!(tap(&mut s, 46).text, "C"); s.press(42, false, false); assert_eq!((tap(&mut s, 46).text.as_str(), s.stuck()), ("c", [0; 4]));
        let mut bad = vec![]; for l in crate::places::KEYS { let mut m = Keymap::load(l.0); assert!(m.keys.len() > 100, "{}", l.0); let t = ty(&mut m, &[30, 2, 57]); if t.chars().count() != 3 { bad.push((l.0, t)); } } assert!(bad.is_empty(), "{bad:?}");
    }
}

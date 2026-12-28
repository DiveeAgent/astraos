//! Which programs there are.
use std::path::{Path, PathBuf};

#[derive(Clone, PartialEq, Debug, Default)]
pub struct App { pub id: String, pub name: String, pub icon: String, pub path: PathBuf, pub cat: String, pub words: String, /// not one of ours: a command to run
    pub exec: String, pub hidden: bool, pub system: bool, pub developer: bool, pub opens: Vec<String>, pub term: bool, pub wm: String, /// the person put it into Applications
    pub linked: bool, pub version: String }
#[derive(Default)]
pub struct Apps { pub all: Vec<App>, /// running, but not installed
    pub guests: Vec<App>, /// tools of Linux, only shown to developers
    rest: Vec<App>, stamp: Vec<Option<std::time::SystemTime>> }

fn dirs() -> Vec<PathBuf> { let mut v = vec![PathBuf::from("/System/Applications"), crate::conf::home().join("Applications")]; if let Some(d) = std::env::var_os("ASTRA_APPS") { v = vec![d.into()]; } v }
fn desktops() -> Vec<PathBuf> { let h = crate::conf::home(); vec!["/usr/share/applications".into(), "/var/lib/flatpak/exports/share/applications".into(), h.join(".local/share/flatpak/exports/share/applications"), h.join(".local/share/applications")] }

impl Apps {
    /// Look again if a folder has changed. true: something is new.
    pub fn refresh(&mut self, developer: bool, lang: &str) -> bool {
        let all: Vec<PathBuf> = dirs().into_iter().chain(desktops()).collect(); let stamp: Vec<_> = all.iter().map(|d| std::fs::metadata(d).and_then(|m| m.modified()).ok()).chain([Some(std::time::UNIX_EPOCH + std::time::Duration::from_secs(developer as u64))]).collect(); if stamp == self.stamp { return false; } self.stamp = stamp;
        let mut v: Vec<App> = vec![];
        for d in dirs() { let system = d.starts_with("/System") || std::env::var_os("ASTRA_APPS").is_some(); for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.extension().is_some_and(|x| x == "apkg") { if let Some(a) = ours(&p, lang, system) { if !v.iter().any(|o| o.id == a.id) { v.push(a); } } } } }
        // a program of the system that has a place in Applications came through the Market
        let linked: Vec<PathBuf> = std::fs::read_dir(crate::conf::home().join("Applications")).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "desktop")).filter_map(|e| std::fs::read_link(e.path()).ok()).collect();
        for d in desktops() { for e in std::fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if p.extension().is_some_and(|x| x == "desktop") && !engine(&p) { if let Some(mut a) = desktop(&p, lang) { if linked.contains(&p) { a.developer = false; a.linked = true; } if !v.iter().any(|o| o.id == a.id) { v.push(a); } } } } }
        // (what the person added themself lies somewhere else, and is only known from there)
        for p in &linked { if let Some(mut a) = desktop(p, lang) { a.developer = false; a.linked = true; if !v.iter().any(|o| o.id == a.id) { v.push(a); } } }
        (v, self.rest) = v.into_iter().partition(|a| developer || !a.developer && (a.system || a.exec.is_empty() || a.linked || a.path.to_string_lossy().contains("flatpak"))); v.sort_by_key(|a| a.name.to_lowercase()); gfx::assets::warm(v.iter().filter(|a| !a.hidden).map(|a| a.icon.clone()).collect(), 256.0); self.all = v; true
    }
    pub fn get(&self, id: &str) -> Option<&App> { self.all.iter().chain(&self.guests).find(|a| a.id == id) }
    pub fn guest(&mut self, id: &str, mut name: String, mut icon: String) {
        // (a tool that is not among the apps still has a name and a picture of its own)
        let l = id.to_lowercase(); if let Some(r) = self.rest.iter().find(|a| a.id.to_lowercase() == l || a.wm.to_lowercase() == l || a.id.rsplit('.').next().is_some_and(|x| x.to_lowercase() == l)) { if icon.is_empty() { icon = r.icon.clone(); } if name.is_empty() || name == id { name = r.name.clone(); } }
        self.guests.retain(|g| g.id != id); self.guests.push(App { id: id.into(), name: if name.is_empty() { crate::lang::cap(id) } else { name }, icon: if icon.is_empty() { "app".into() } else { icon }, hidden: true, ..Default::default() }); }
    /// Look at all of them again the next time.
    pub fn forget(&mut self) { self.stamp.clear(); }
    /// The program a window belongs to, from the name it gives itself.
    pub fn by_wm(&self, n: &str) -> String {
        let l = n.to_lowercase(); if l.is_empty() { return l; } if l.contains("firefox") || l == "org.mozilla.browser" { return "browser".into(); } if self.get(n).is_some() { return n.into(); } let last = |s: &str| s.rsplit('.').next().unwrap_or(s).to_lowercase();
        self.all.iter().find(|a| !a.exec.is_empty() && (a.id.to_lowercase() == l || a.wm.to_lowercase() == l)).or_else(|| self.all.iter().find(|a| !a.exec.is_empty() && last(&a.id) == last(&l))).map_or(n.into(), |a| a.id.clone())
    }
    pub fn icon(&self, id: &str) -> String { self.get(id).map_or("app".into(), |a| a.icon.clone()) }
    pub fn name(&self, id: &str) -> String { self.get(id).map_or_else(|| crate::lang::cap(id), |a| a.name.clone()) }
}
/// What our own programs are driven by is no program for people: the browser is
/// Firefox inside, the player has its films from mpv.
fn engine(p: &Path) -> bool { p.starts_with("/usr/share/applications") && matches!(p.file_stem().and_then(|s| s.to_str()), Some("firefox" | "mpv" | "umpv" | "freetnu-tpkg" | "org.freedesktop.Xwayland" | "xdg-desktop-portal-gtk" | "astra-open")) }
fn ours(p: &Path, lang: &str, system: bool) -> Option<App> {
    let a = apkg::Apkg::open(p).ok()?; let m = &a.manifest; let name = m.names.get(lang).or(m.names.get("en")).cloned().unwrap_or(m.name.clone());
    Some(App { id: m.id.clone(), name, icon: a.icon_file().map(|f| if system { f } else { format!("shape:{f}") }).unwrap_or_else(|| m.icon.clone()), path: p.into(), cat: apkg::kind(&m.category).into(), words: m.words.join(" "), exec: if system { m.run.clone() } else { String::new() }, hidden: m.hidden, system, developer: m.developer, opens: m.opens.clone(), version: m.version.clone(), ..Default::default() })
}
fn desktop(p: &Path, lang: &str) -> Option<App> {
    let t = std::fs::read_to_string(p).ok()?; let sec = t.split("\n[").next()?; let g = |k: &str| sec.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).map(|s| s.trim().to_string());
    if g("NoDisplay").as_deref() == Some("true") || g("Hidden").as_deref() == Some("true") || g("Type").as_deref() != Some("Application") { return None; }
    let icon = icon_file(&g("Icon").unwrap_or_default()); let icon = if icon == "app" { icon } else { format!("plate:{icon}") }; let c = g("Categories").unwrap_or_default(); let cat = [("Game", "games"), ("Graphics", "create"), ("AudioVideo", "media"), ("Office", "work"), ("Network", "internet"), ("Development", "develop"), ("Education", "learn")].iter().find(|x| c.contains(x.0)).map_or("tools", |x| x.1);
    Some(App { id: p.file_stem()?.to_string_lossy().into(), name: g(&format!("Name[{lang}]")).or(g("Name"))?, icon, path: p.into(), cat: cat.into(), words: g("Keywords").unwrap_or_default(), exec: g("Exec")?, opens: g("MimeType").unwrap_or_default().split(';').map(Into::into).collect(), developer: !p.to_string_lossy().contains("flatpak"), term: g("Terminal").as_deref() == Some("true"), wm: g("StartupWMClass").unwrap_or_default(), ..Default::default() })
}
fn icon_file(n: &str) -> String {
    if n.starts_with('/') { return n.into(); } let h = crate::conf::home().join(".local/share/flatpak/exports/share/icons"); let roots = [h, crate::conf::home().join(".local/share/icons"), "/var/lib/flatpak/exports/share/icons".into(), "/usr/share/icons".into()];
    for r in &roots { for s in ["512x512", "256x256", "192x192", "128x128", "96x96", "64x64", "48x48", "32x32"] { let p = r.join(format!("hicolor/{s}/apps/{n}.png")); if p.exists() { return p.display().to_string(); } } let p = r.join(format!("hicolor/scalable/apps/{n}.svg")); if p.exists() { return p.display().to_string(); } } let p = format!("/usr/share/pixmaps/{n}.png"); if Path::new(&p).exists() { p } else { "app".into() }
}

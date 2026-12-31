//! A folder of the dock opens where it lies: its last files, to open or to take out.
use crate::board::*;
use crate::lang::{t, tf};
use crate::pane::{Acts, Pane};
use gfx::rect;
use sysanim::Spring;
use ui::*; use ui::kit::pane::{button};

pub struct Fold { pub pane: Pane, list: Vec<(String, String, bool, u64)>, more: usize, dir: String, /// this very press has closed it
    pub shut: bool }
impl Fold { pub fn new(th: Theme) -> Fold { Fold { pane: Pane::new(th).grow(0.3, 0.5, 1.0).spring(Spring::new(0.38, 0.78)), list: vec![], more: 0, dir: String::new(), shut: false } } }

impl Board {
    pub fn fold_open(&mut self, dir: String) {
        let mut l: Vec<(String, String, bool, u64)> = std::fs::read_dir(&dir).into_iter().flatten().flatten().filter_map(|e| { let n = e.file_name().into_string().ok()?; if n.starts_with('.') { return None; } let m = std::fs::metadata(e.path()).ok()?; let at = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs(); Some((e.path().to_str()?.to_string(), n, m.is_dir(), at)) }).collect();
        if l.is_empty() { return self.handle(Msg::OpenFile(dir)); } l.sort_by(|a, b| b.3.cmp(&a.3).then_with(|| a.1.cmp(&b.1))); let n = l.len(); l.truncate(12); self.close_panels(); self.fold.more = n - l.len(); self.fold.list = l; self.fold.dir = dir; self.fold.pane.show(true); self.stale = true;
    }
    pub fn fold_view(&mut self) {
        let mut a = Acts::default(); let n = self.fold.list.len(); let cols = n.clamp(3, 4) as f32; let rows = (n as f32 / cols).ceil(); let (cw, ch) = (112.0, 116.0); let w = cols * cw + 28.0; let h = rows * ch + 62.0; let mut g = grid(cw - 1.0).fill_w().gap(0.0);
        for (i, (p, name, dir, time)) in self.fold.list.iter().enumerate() {
            let (f, own) = crate::desk::picture(self, p, name, *dir, *time); let img = if own { image(f).size(68.0, 62.0).round(5.0) } else { app_icon(&f, 62.0) };
            let m = vec![item(&t("Open"), a.on(Msg::OpenFile(p.clone()))).sym("arrow-square-out"), item(&t("Get Info"), a.on(Msg::Start("files".into(), format!("info:{p}")))).sym("info"), item(&t("Show in Files"), a.on(Msg::Start("files".into(), p.clone()))).sym("folder-open"), item(&t("Send with PetalDrop"), a.on(Msg::Start("petal".into(), p.clone()))).sym("flower-lotus"), line(), item(&t("Move to Trash"), a.on(Msg::Desk(crate::desk::D::Bin(p.clone())))).sym("trash").red()];
            let mut v = column().gap(6.0).align(Side::Center).fill_w().h(ch).pad2(5.0, 8.0).round(12.0).press(0.93).light().tap(a.on(Msg::OpenFile(p.clone()))).ctx(m).key(("f", p)).enter(Trans::Zoom).wait(0.012 * i as f32).add(row().size(68.0, 62.0).align(Side::Center).spread(Spread::Center).add(img)).add(text(name.clone(), 12.0).weight(500).lines(2).center()); v.m.drag = Some(p.clone()); g = g.add(v);
        }
        let end = row().gap(8.0).fill_w().align(Side::Center).pad4(8.0, 4.0, 6.0, 0.0).add(text(if self.fold.more > 0 { tf("{} more", &self.fold.more.to_string()) } else { t("Downloads") }, 12.5).weight(500).col(Tone::Text2)).add(gap()).add(button(&t("Open in Files"), Look::Soft, a.on(Msg::OpenFile(self.fold.dir.clone()))));
        let v = column().fill().align(Side::Fill).gap(0.0).pad4(14.0, 12.0, 14.0, 12.0).round(24.0).glass(Glass::Panel).border(1.0, Tone::Line).add(g).add(gap()).add(end);
        let r = self.dock.items.iter().find(|i| i.kind == crate::dock::Kind::Folder).map_or(rect(self.w / 2.0, self.h - 60.0, 50.0, 50.0), |i| i.r); let [gl, gr, gb] = self.dock.gaps(&self.conf);
        let (x, y) = if gb > 0.0 { ((r.cx() - w / 2.0).clamp(10.0, self.w - w - 10.0).round(), (self.h - gb - h - 8.0).round().max(crate::bar::H + 6.0)) } else { (if gl > 0.0 { gl + 8.0 } else { self.w - gr - w - 8.0 }, (r.cy() - h / 2.0).clamp(crate::bar::H + 6.0, self.h - h - 10.0).round()) };
        self.fold.pane.pivot = if gb > 0.0 { [((r.cx() - x) / w).clamp(0.0, 1.0), 1.04] } else { [if gl > 0.0 { -0.04 } else { 1.04 }, ((r.cy() - y) / h).clamp(0.0, 1.0)] }; self.fold.pane.view(rect(x, y, w, h), |o| { *o = a; v });
    }
}

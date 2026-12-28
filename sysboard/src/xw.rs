//! Programs made for X11 (games, Steam, Wine): Xwayland starts when the first
//! of them looks for a screen, and this is its window manager, on a thread of
//! its own so that a slow answer never holds up the picture. What it finds
//! out goes to the board as `In`; what the board wants comes as `Out`.
use std::collections::HashMap;
use std::os::fd::{AsRawFd, RawFd};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::sync::{atomic::{AtomicI32, Ordering::SeqCst}, mpsc};
use x11rb::connection::Connection;
use x11rb::protocol::{composite::{ConnectionExt as _, Redirect}, render::{self, ConnectionExt as _}, xfixes::{self, ConnectionExt as _}, xproto::*, Event};
use x11rb::rust_connection::{DefaultStream, RustConnection};
use x11rb::wrapper::ConnectionExt as _;
use x11rb::{CURRENT_TIME, NONE};

type R4 = (i32, i32, i32, i32);
/// What a window says about itself.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Info { pub title: String, pub class: String, /// a menu, a hint: it has its own place and no frame
    pub loose: bool, /// draws its frame itself
    pub bare: bool, pub of: u32, pub min: (i32, i32), pub fixed: bool, pub full: bool, pub all: bool, pub pid: u32, pub r: R4 }
pub type Pic = (i32, i32, Vec<u32>);
pub enum In { New { w: u32, serial: (u32, u32), info: Info, icon: Option<Pic> }, Info { w: u32, info: Info }, Gone(u32), At(u32, R4), /// 0 all, 1 full, 2 away; 0 no, 1 yes, 2 the other
    State(u32, u8, u32), Raise(u32), /// 1 left, 2 right, 4 top, 8 bottom; 0 moves
    Grab(u32, u8), Move(u32, i32, i32), Clip(String), /// the window under what is dragged would take it; it has, or has not
    Takes(bool), Dropped(bool), /// one kind of what a program of Wayland drags, to be written there
    Fetch(String, i32), End }
pub enum Out { Place { w: u32, r: R4, full: bool, all: bool }, /// with the name of its program, if that lives in a room of its own
    Focus(u32, Option<String>), Close(u32), Kill(u32), Clip(String), /// something is dragged, in these kinds (words: ours, else a program of Wayland has it)
    Carry { kinds: Vec<String>, text: Option<String> }, Over { w: u32, x: i32, y: i32, boxed: Option<String> }, /// true: let go here
    CarryEnd(bool), Look { w: i32, h: i32, scale: f32, arrow: Pic, hot: (i32, i32) } }

x11rb::atom_manager! { pub Atoms: AtomsCookie {
    WM_PROTOCOLS, WM_DELETE_WINDOW, WM_TAKE_FOCUS, WM_STATE, WM_CHANGE_STATE, WM_S0, WL_SURFACE_SERIAL, UTF8_STRING, CLIPBOARD, TARGETS, INCR, TEXT, MIME: b"text/plain;charset=utf-8", PLAIN: b"text/plain", ASTRA_CLIP, XdndSelection, XdndAware, XdndProxy, XdndEnter, XdndPosition, XdndStatus, XdndTypeList, XdndActionCopy, XdndDrop, XdndFinished, XdndLeave,
    _NET_SUPPORTED, _NET_SUPPORTING_WM_CHECK, _NET_WM_CM_S0, _NET_WM_NAME, _NET_WM_STATE, _NET_WM_STATE_FULLSCREEN, _NET_WM_STATE_MAXIMIZED_VERT, _NET_WM_STATE_MAXIMIZED_HORZ, _NET_WM_STATE_HIDDEN, _NET_WM_STATE_FOCUSED, _NET_ACTIVE_WINDOW, _NET_CLOSE_WINDOW, _NET_WM_MOVERESIZE, _NET_WM_ICON, _NET_WM_PID, _NET_CLIENT_LIST, _NET_WORKAREA, _NET_NUMBER_OF_DESKTOPS, _NET_CURRENT_DESKTOP, _NET_DESKTOP_GEOMETRY, _NET_FRAME_EXTENTS, _MOTIF_WM_HINTS,
    _NET_WM_WINDOW_TYPE, _NET_WM_WINDOW_TYPE_NORMAL, _NET_WM_WINDOW_TYPE_DIALOG, _NET_WM_WINDOW_TYPE_SPLASH, _NET_WM_WINDOW_TYPE_MENU, _NET_WM_WINDOW_TYPE_DROPDOWN_MENU, _NET_WM_WINDOW_TYPE_POPUP_MENU, _NET_WM_WINDOW_TYPE_TOOLTIP, _NET_WM_WINDOW_TYPE_COMBO, _NET_WM_WINDOW_TYPE_NOTIFICATION, _NET_WM_WINDOW_TYPE_UTILITY,
} }

/// Where X programs knock. Nothing runs until one does.
pub struct Door { pub n: u32, socks: Vec<UnixListener>, tx: Option<Sender>, rx: Option<mpsc::Receiver<In>> }
#[derive(Clone)]
pub struct Sender { tx: mpsc::Sender<Out>, bell: RawFd }
impl Sender { pub fn send(&self, o: Out) { let _ = self.tx.send(o); unsafe { libc::write(self.bell, [1u8].as_ptr() as _, 1); } } }
impl Door {
    pub fn open() -> Option<Door> {
        let dir = "/tmp/.X11-unix"; let _ = std::fs::create_dir(dir).map(|_| { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o1777)) });
        for n in 0..32 {
            let lock = format!("/tmp/.X{n}-lock"); let sock = format!("{dir}/X{n}"); if let Ok(t) = std::fs::read_to_string(&lock) { let p: i32 = t.trim().parse().unwrap_or(0); if p > 0 && p != std::process::id() as i32 && unsafe { libc::kill(p, 0) } == 0 { continue; } let _ = std::fs::remove_file(&lock); }
            if UnixStream::connect(&sock).is_ok() { continue; } let _ = std::fs::remove_file(&sock); let Ok(a) = UnixListener::bind(&sock) else { continue }; let _ = std::fs::write(&lock, format!("{:>10}\n", std::process::id()));
            let mut socks = vec![a]; if let Ok(b) = SocketAddr::from_abstract_name(&sock).and_then(|a| UnixListener::bind_addr(&a)) { socks.push(b); } crate::log(&format!("x11: :{n}")); return Some(Door { n, socks, tx: None, rx: None });
        } None
    }
    /// Only until Xwayland itself listens.
    pub fn fds(&self) -> Vec<i32> { if self.tx.is_some() { vec![] } else { self.socks.iter().map(|s| s.as_raw_fd()).collect() } }
    pub fn knocked(&self) -> bool { self.tx.is_none() && self.socks.iter().any(|s| { let mut p = libc::pollfd { fd: s.as_raw_fd(), events: libc::POLLIN, revents: 0 }; unsafe { libc::poll(&mut p, 1, 0) > 0 && p.revents & libc::POLLIN != 0 } }) }
    /// Starts it. Gives back its line as a program of ours.
    pub fn start(&mut self) -> Option<UnixStream> {
        let (wl, wl2) = UnixStream::pair().ok()?; let (wm, wm2) = UnixStream::pair().ok()?; let mut p = [0i32; 2]; if unsafe { libc::pipe2(p.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) } != 0 { return None; }
        let mut c = std::process::Command::new("Xwayland"); if crate::egl::LAME.load(std::sync::atomic::Ordering::Relaxed) { c.env("LIBGL_ALWAYS_SOFTWARE", "1").arg("-shm"); } c.arg(format!(":{}", self.n)).args(["-rootless", "-core", "-noreset", "-wm"]).arg(wm2.as_raw_fd().to_string()); let mut keep = vec![wl2.as_raw_fd(), wm2.as_raw_fd()]; for s in &self.socks { c.arg("-listenfd").arg(s.as_raw_fd().to_string()); keep.push(s.as_raw_fd()); }
        c.env("WAYLAND_SOCKET", wl2.as_raw_fd().to_string()).env_remove("WAYLAND_DISPLAY").env_remove("DISPLAY").stdin(std::process::Stdio::null()); let log = std::env::var("ASTRA_LOG").ok().filter(|l| l.contains('/')).and_then(|l| std::fs::File::create(format!("{l}.x11")).ok()); match log { Some(f) => { if let Ok(g) = f.try_clone() { c.stdout(g); } c.stderr(f); } None => { c.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()); } }
        unsafe { c.pre_exec(move || { for f in &keep { libc::fcntl(*f, libc::F_SETFD, 0); } Ok(()) }); }
        let mut k = match c.spawn() { Ok(k) => k, Err(e) => { crate::log(&format!("Xwayland: {e}")); return None; } }; let (otx, orx) = mpsc::channel(); let (itx, irx) = mpsc::channel(); self.tx = Some(Sender { tx: otx, bell: p[1] }); self.rx = Some(irx);
        std::thread::spawn(move || { let r = Man::new(wm, itx.clone(), orx, p[0]).and_then(|mut m| m.run()); crate::log(&format!("x11 ended: {r:?}")); let _ = k.kill(); let _ = k.wait(); let _ = itx.send(In::End); crate::wake(); });
        let _ = wl.set_nonblocking(true); Some(wl)
    }
    pub fn tx(&self) -> Option<&Sender> { self.tx.as_ref() }
    pub fn news(&self) -> Vec<In> { self.rx.as_ref().map_or(vec![], |r| r.try_iter().collect()) }
    /// It has ended; the next one who knocks starts it again.
    pub fn over(&mut self) { if let Some(t) = self.tx.take() { unsafe { libc::close(t.bell); } } self.rx = None; }
}
impl Drop for Door { fn drop(&mut self) { let _ = std::fs::remove_file(format!("/tmp/.X{}-lock", self.n)); let _ = std::fs::remove_file(format!("/tmp/.X11-unix/X{}", self.n)); } }
/// The screen X programs find, for those that are started. -1: none.
pub static SCREEN: AtomicI32 = AtomicI32::new(-1);
pub fn display() -> Option<String> { let n = SCREEN.load(SeqCst); (n >= 0).then(|| format!(":{n}")) }

type Res<T> = Result<T, Box<dyn std::error::Error>>;
#[derive(Default)]
struct Win { loose: bool, mapped: bool, serial: Option<(u32, u32)>, told: bool, info: Info, takes: bool, wants: bool, dies: bool, r: R4, said: (bool, bool) }
struct Man { c: RustConnection, a: Atoms, root: u32, me: u32, tx: mpsc::Sender<In>, rx: mpsc::Receiver<Out>, bell: RawFd, all: HashMap<u32, Win>, order: Vec<u32>, front: u32, clip: String, mine: bool, coming: Option<Vec<u8>>, /// which kind was asked for; what goes out in pieces: window, property, kind, what is left
    asked: u32, going: Vec<(u32, u32, u32, Vec<u8>)>, boxed: Option<String>, names: HashMap<u32, String>, carry: Option<Carry> }
/// On its way with the pointer. `ver`: how the window under it speaks (0: it takes nothing); `wait`: it has not answered yet.
#[derive(Default)]
struct Carry { kinds: Vec<String>, text: Option<String>, boxed: Option<String>, over: u32, to: u32, ver: u32, ok: bool, wait: bool, next: Option<(i32, i32)>, done: bool }

impl Man {
    fn new(s: UnixStream, tx: mpsc::Sender<In>, rx: mpsc::Receiver<Out>, bell: RawFd) -> Res<Man> {
        let (s, _) = DefaultStream::from_unix_stream(s)?; let c = RustConnection::connect_to_stream(s, 0)?; let a = Atoms::new(&c)?.reply()?; let root = c.setup().roots[0].root;
        c.change_window_attributes(root, &ChangeWindowAttributesAux::new().event_mask(EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT | EventMask::PROPERTY_CHANGE))?.check()?;
        c.composite_query_version(0, 4)?.reply()?; c.composite_redirect_subwindows(root, Redirect::MANUAL)?; c.xfixes_query_version(5, 0)?.reply()?;
        let me = c.generate_id()?; c.create_window(0, me, root, -10, -10, 1, 1, 0, WindowClass::INPUT_OUTPUT, 0, &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE).override_redirect(1))?;
        for w in [root, me] { c.change_property32(PropMode::REPLACE, w, a._NET_SUPPORTING_WM_CHECK, AtomEnum::WINDOW, &[me])?; } c.change_property8(PropMode::REPLACE, me, a._NET_WM_NAME, a.UTF8_STRING, b"SysBoard")?;
        let can = [a._NET_WM_NAME, a._NET_WM_STATE, a._NET_WM_STATE_FULLSCREEN, a._NET_WM_STATE_MAXIMIZED_VERT, a._NET_WM_STATE_MAXIMIZED_HORZ, a._NET_WM_STATE_HIDDEN, a._NET_WM_STATE_FOCUSED, a._NET_ACTIVE_WINDOW, a._NET_CLOSE_WINDOW, a._NET_WM_MOVERESIZE, a._NET_WM_ICON, a._NET_CLIENT_LIST, a._NET_WORKAREA, a._NET_FRAME_EXTENTS, a._NET_WM_WINDOW_TYPE]; c.change_property32(PropMode::REPLACE, root, a._NET_SUPPORTED, AtomEnum::ATOM, &can)?;
        c.change_property32(PropMode::REPLACE, root, a._NET_NUMBER_OF_DESKTOPS, AtomEnum::CARDINAL, &[1])?; c.change_property32(PropMode::REPLACE, root, a._NET_CURRENT_DESKTOP, AtomEnum::CARDINAL, &[0])?; c.change_property32(PropMode::REPLACE, root, a._NET_ACTIVE_WINDOW, AtomEnum::WINDOW, &[0])?;
        c.xfixes_select_selection_input(me, a.CLIPBOARD, xfixes::SelectionEventMask::SET_SELECTION_OWNER)?;
        // (from now on Xwayland lets programs in)
        c.set_selection_owner(me, a._NET_WM_CM_S0, CURRENT_TIME)?; c.set_selection_owner(me, a.WM_S0, CURRENT_TIME)?; c.flush()?;
        Ok(Man { c, a, root, me, tx, rx, bell, all: HashMap::new(), order: vec![], front: 0, clip: String::new(), mine: false, coming: None, asked: 0, going: vec![], boxed: None, names: HashMap::new(), carry: None })
    }
    fn say(&self, m: In) { let _ = self.tx.send(m); crate::wake(); }
    fn run(&mut self) -> Res<()> {
        loop {
            while let Some(e) = self.c.poll_for_event()? { self.event(e)?; }
            while let Ok(o) = self.rx.try_recv() { self.order_(o)?; } self.c.flush()?; if let Some(e) = self.c.poll_for_event()? { self.event(e)?; continue; }
            let mut p = [libc::pollfd { fd: self.c.stream().as_raw_fd(), events: libc::POLLIN, revents: 0 }, libc::pollfd { fd: self.bell, events: libc::POLLIN, revents: 0 }]; unsafe { libc::poll(p.as_mut_ptr(), 2, -1); } if p[1].revents & libc::POLLIN != 0 { let mut b = [0u8; 64]; while unsafe { libc::read(self.bell, b.as_mut_ptr() as _, 64) } > 0 {} } if p[1].revents & (libc::POLLHUP | libc::POLLERR) != 0 { return Ok(()); }
        }
    }
    fn prop(&self, w: u32, p: u32, n: u32) -> Option<GetPropertyReply> { self.c.get_property(false, w, p, AtomEnum::ANY, 0, n).ok()?.reply().ok().filter(|r| r.type_ != NONE) }
    fn p32(&self, w: u32, p: u32, n: u32) -> Vec<u32> { self.prop(w, p, n).and_then(|r| r.value32().map(|v| v.collect())).unwrap_or_default() }
    fn text(&self, w: u32, p: u32) -> String { self.prop(w, p, 1024).map(|r| String::from_utf8(r.value.clone()).unwrap_or_else(|_| r.value.iter().map(|b| *b as char).collect())).unwrap_or_default() }
    /// Everything a window says about itself.
    fn look(&mut self, w: u32) {
        let a = &self.a; let title = { let t = self.text(w, a._NET_WM_NAME); if t.is_empty() { self.text(w, AtomEnum::WM_NAME.into()) } else { t } }; let class = { let t = self.text(w, AtomEnum::WM_CLASS.into()); let v: Vec<&str> = t.split('\0').filter(|s| !s.is_empty()).collect(); v.get(1).or(v.first()).unwrap_or(&"").to_string() };
        let of = self.p32(w, AtomEnum::WM_TRANSIENT_FOR.into(), 1).first().copied().filter(|p| *p != self.root && *p != w).unwrap_or(0); let kinds = self.p32(w, a._NET_WM_WINDOW_TYPE, 8); let small = [a._NET_WM_WINDOW_TYPE_MENU, a._NET_WM_WINDOW_TYPE_DROPDOWN_MENU, a._NET_WM_WINDOW_TYPE_POPUP_MENU, a._NET_WM_WINDOW_TYPE_TOOLTIP, a._NET_WM_WINDOW_TYPE_COMBO, a._NET_WM_WINDOW_TYPE_NOTIFICATION];
        let st = self.p32(w, a._NET_WM_STATE, 32); let motif = self.p32(w, a._MOTIF_WM_HINTS, 5); let bare = motif.len() > 2 && motif[0] & 2 != 0 && motif[2] == 0 || kinds.contains(&a._NET_WM_WINDOW_TYPE_SPLASH);
        // WM_NORMAL_HINTS: 0x10 the least, 0x20 the most
        let h = self.p32(w, AtomEnum::WM_NORMAL_HINTS.into(), 18); let g = |f: u32, i: usize| if h.first().is_some_and(|x| x & f != 0) { (h.get(i).copied().unwrap_or(0) as i32, h.get(i + 1).copied().unwrap_or(0) as i32) } else { (0, 0) }; let (min, max) = (g(0x10, 5), g(0x20, 7));
        let prot = self.p32(w, a.WM_PROTOCOLS, 16); let wants = self.p32(w, AtomEnum::WM_HINTS.into(), 9); let (takes, dies) = (prot.contains(&a.WM_TAKE_FOCUS), prot.contains(&a.WM_DELETE_WINDOW)); let input = wants.first().is_none_or(|f| f & 1 == 0) || wants.get(1) == Some(&1);
        let pid = self.p32(w, a._NET_WM_PID, 1).first().copied().unwrap_or(0); let max_all = st.contains(&a._NET_WM_STATE_MAXIMIZED_VERT) && st.contains(&a._NET_WM_STATE_MAXIMIZED_HORZ); let full = st.contains(&a._NET_WM_STATE_FULLSCREEN);
        let Some(x) = self.all.get_mut(&w) else { return }; x.takes = takes; x.dies = dies; x.wants = input; x.info = Info { title, class, loose: x.loose || kinds.first().is_some_and(|k| small.contains(k)), bare, of, min, fixed: max.0 > 0 && max == min, full, all: max_all, pid, r: x.r };
    }
    /// The largest of its pictures, up to 256 points.
    fn icon(&self, w: u32) -> Option<Pic> {
        let v = self.p32(w, self.a._NET_WM_ICON, 1 << 20); let mut i = 0; let mut best: Option<(usize, i32, i32)> = None; while i + 2 < v.len() { let (x, y) = (v[i] as usize, v[i + 1] as usize); if x == 0 || y == 0 || x > 1024 || y > 1024 || i + 2 + x * y > v.len() { break; } if best.is_none_or(|b| x as i32 > b.1 && b.1 < 256) { best = Some((i + 2, x as i32, y as i32)); } i += 2 + x * y; }
        let (at, x, y) = best?; Some((x, y, v[at..at + (x * y) as usize].iter().map(|p| { let a = p >> 24; let m = |c: u32| ((c & 255) * a + 127) / 255; a << 24 | m(p >> 16) << 16 | m(p >> 8) << 8 | m(*p) }).collect()))
    }
    fn tell(&mut self, w: u32) { let Some(x) = self.all.get(&w) else { return }; if !x.mapped || x.told { return; } let Some(serial) = x.serial else { return }; self.look(w); let icon = if self.all[&w].loose { None } else { self.icon(w) }; let x = self.all.get_mut(&w).unwrap(); x.told = true; let info = x.info.clone(); self.say(In::New { w, serial, info, icon }); }
    fn untell(&mut self, w: u32) { if let Some(x) = self.all.get_mut(&w) { x.mapped = false; x.serial = None; if std::mem::take(&mut x.told) { self.say(In::Gone(w)); } } if self.front == w { self.front = 0; } }
    fn list(&mut self) -> Res<()> { let v: Vec<u32> = self.order.iter().copied().filter(|w| self.all.get(w).is_some_and(|x| x.mapped && !x.loose)).collect(); self.c.change_property32(PropMode::REPLACE, self.root, self.a._NET_CLIENT_LIST, AtomEnum::WINDOW, &v)?; Ok(()) }
    /// The state others may read on a window.
    fn state(&mut self, w: u32) -> Res<()> { let Some(x) = self.all.get(&w) else { return Ok(()) }; let a = &self.a; let mut v = vec![]; if x.said.0 { v.push(a._NET_WM_STATE_FULLSCREEN); } if x.said.1 { v.extend([a._NET_WM_STATE_MAXIMIZED_VERT, a._NET_WM_STATE_MAXIMIZED_HORZ]); } if self.front == w { v.push(a._NET_WM_STATE_FOCUSED); } self.c.change_property32(PropMode::REPLACE, w, a._NET_WM_STATE, AtomEnum::ATOM, &v)?; Ok(()) }
    fn said_size(&self, w: u32, r: R4) -> Res<()> { let e = ConfigureNotifyEvent { response_type: CONFIGURE_NOTIFY_EVENT, sequence: 0, event: w, window: w, above_sibling: NONE, x: r.0 as i16, y: r.1 as i16, width: r.2 as u16, height: r.3 as u16, border_width: 0, override_redirect: false }; self.c.send_event(false, w, EventMask::STRUCTURE_NOTIFY, e)?; Ok(()) }

    fn event(&mut self, e: Event) -> Res<()> {
        match e {
            Event::CreateNotify(e) if e.window != self.me => { self.all.insert(e.window, Win { loose: e.override_redirect, r: (e.x as i32, e.y as i32, e.width as i32, e.height as i32), ..Default::default() }); self.order.push(e.window); self.c.change_window_attributes(e.window, &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE | EventMask::FOCUS_CHANGE))?; }
            Event::DestroyNotify(e) => { self.untell(e.window); self.all.remove(&e.window); self.order.retain(|w| *w != e.window); self.list()?; }
            Event::MapRequest(e) => { self.c.change_property32(PropMode::REPLACE, e.window, self.a.WM_STATE, self.a.WM_STATE, &[1, 0])?; self.c.change_property32(PropMode::REPLACE, e.window, self.a._NET_FRAME_EXTENTS, AtomEnum::CARDINAL, &[0, 0, 0, 0])?; self.c.configure_window(e.window, &ConfigureWindowAux::new().border_width(0).stack_mode(StackMode::ABOVE))?; self.c.map_window(e.window)?; }
            Event::MapNotify(e) => { if let Some(x) = self.all.get_mut(&e.window) { x.mapped = true; x.loose = e.override_redirect; } self.tell(e.window); self.list()?; }
            Event::UnmapNotify(e) => { let loose = self.all.get(&e.window).is_none_or(|x| x.loose); self.untell(e.window); if !loose { self.c.change_property32(PropMode::REPLACE, e.window, self.a.WM_STATE, self.a.WM_STATE, &[0, 0])?; } self.list()?; }
            Event::ConfigureRequest(e) => { let Some(x) = self.all.get(&e.window) else { return Ok(()) }; let m = e.value_mask; let has = |f: ConfigWindow| m.contains(f); let mut r = x.r; let told = x.told; if has(ConfigWindow::WIDTH) { r.2 = e.width as i32; } if has(ConfigWindow::HEIGHT) { r.3 = e.height as i32; } let to = (if has(ConfigWindow::X) { e.x as i32 } else { r.0 }, if has(ConfigWindow::Y) { e.y as i32 } else { r.1 });
                if !told { (r.0, r.1) = to; } else if to != (x.r.0, x.r.1) { self.say(In::Move(e.window, to.0, to.1)); } let busy = x.said.0 || x.said.1; if busy { r = x.r; } self.c.configure_window(e.window, &ConfigureWindowAux::new().x(r.0).y(r.1).width(r.2.max(1) as u32).height(r.3.max(1) as u32).border_width(0))?; if r == x.r { self.said_size(e.window, r)?; } }
            Event::ConfigureNotify(e) => if let Some(x) = self.all.get_mut(&e.window) { let r = (e.x as i32, e.y as i32, e.width as i32, e.height as i32); if r != x.r { x.r = r; x.info.r = r; if x.told { self.say(In::At(e.window, r)); } } },
            Event::PropertyNotify(e) if e.window == self.me => if e.atom == self.a.ASTRA_CLIP && e.state == Property::NEW_VALUE && self.coming.is_some() { let r = self.c.get_property(true, self.me, self.a.ASTRA_CLIP, AtomEnum::ANY, 0, 1 << 22)?.reply()?; if r.value.is_empty() { let v = self.coming.take().unwrap_or_default(); self.copied(v); } else if let Some(v) = &mut self.coming { v.extend(r.value); if v.len() > 96 << 20 { self.coming = None; } } },
            Event::PropertyNotify(e) if e.state == Property::DELETE && self.going.iter().any(|g| g.0 == e.window && g.1 == e.atom) => self.more(e.window, e.atom)?,
            Event::PropertyNotify(e) if self.all.get(&e.window).is_some_and(|x| x.told) => { let a = &self.a; let std: [u32; 5] = [AtomEnum::WM_NAME.into(), AtomEnum::WM_CLASS.into(), AtomEnum::WM_NORMAL_HINTS.into(), AtomEnum::WM_TRANSIENT_FOR.into(), AtomEnum::WM_HINTS.into()]; if std.contains(&e.atom) || [a._NET_WM_NAME, a._MOTIF_WM_HINTS, a.WM_PROTOCOLS].contains(&e.atom) { let old = self.all[&e.window].info.clone(); self.look(e.window); let info = self.all[&e.window].info.clone(); if info != old { self.say(In::Info { w: e.window, info }); } } }
            Event::ClientMessage(e) if e.window == self.me => self.heard(e.type_, e.data.as_data32())?,
            Event::ClientMessage(e) => { let d = e.data.as_data32(); let a = &self.a; let w = e.window;
                if e.type_ == a.WL_SURFACE_SERIAL { if let Some(x) = self.all.get_mut(&w) { if x.told { x.told = false; self.say(In::Gone(w)); } } if let Some(x) = self.all.get_mut(&w) { x.serial = Some((d[0], d[1])); } self.tell(w); }
                else if e.type_ == a._NET_WM_STATE { for p in [d[1], d[2]] { let k = if p == a._NET_WM_STATE_FULLSCREEN { 1 } else if p == a._NET_WM_STATE_MAXIMIZED_VERT { 0 } else if p == a._NET_WM_STATE_HIDDEN { 2 } else { continue }; if self.all.get(&w).is_some_and(|x| x.told) { self.say(In::State(w, k, d[0])); } else if k == 1 && d[0] == 1 { self.c.change_property32(PropMode::APPEND, w, a._NET_WM_STATE, AtomEnum::ATOM, &[p])?; } } }
                else if e.type_ == a._NET_ACTIVE_WINDOW { self.say(In::Raise(w)); } else if e.type_ == a._NET_CLOSE_WINDOW { self.close(w)?; } else if e.type_ == a.WM_CHANGE_STATE && d[0] == 3 { self.say(In::State(w, 2, 1)); }
                else if e.type_ == a._NET_WM_MOVERESIZE { if let Some(k) = match d[2] { 0 => Some(5), 1 => Some(4), 2 => Some(6), 3 => Some(2), 4 => Some(10), 5 => Some(8), 6 => Some(9), 7 => Some(1), 8 => Some(0), _ => None } { self.say(In::Grab(w, k)); } } }
            Event::XfixesSelectionNotify(e) if e.selection == self.a.CLIPBOARD => { self.mine = e.owner == self.me; if !self.mine && e.owner != NONE { self.want(self.a.TARGETS)?; } }
            Event::SelectionNotify(e) if e.requestor == self.me && e.property == NONE => if self.asked == self.a.TARGETS { self.want(self.a.UTF8_STRING)?; },
            Event::SelectionNotify(e) if e.requestor == self.me && self.asked == self.a.TARGETS => { let l: Vec<u32> = self.c.get_property(true, self.me, self.a.ASTRA_CLIP, AtomEnum::ANY, 0, 1024)?.reply()?.value32().map(|v| v.collect()).unwrap_or_default(); let (list, png, gnome) = (self.atom(crate::goods::LIST)?, self.atom(crate::goods::PNG)?, self.atom("x-special/gnome-copied-files")?); let text = [self.a.UTF8_STRING, self.a.MIME, self.a.PLAIN, AtomEnum::STRING.into()].into_iter().find(|t| l.contains(t)); self.want(if l.contains(&list) && (l.contains(&gnome) || text.is_none()) { list } else if let Some(t) = text { t } else if l.contains(&png) { png } else { self.a.UTF8_STRING })?; }
            Event::SelectionNotify(e) if e.requestor == self.me => { let r = self.c.get_property(true, self.me, self.a.ASTRA_CLIP, AtomEnum::ANY, 0, 1 << 22)?.reply()?; if r.type_ == self.a.INCR { self.coming = Some(vec![]); } else { self.copied(r.value); } }
            Event::SelectionRequest(e) => { let p = if e.property == NONE { e.target } else { e.property }; let mut ok = p; let clip = e.selection == self.a.CLIPBOARD; let (text, boxed) = if clip { (Some(self.clip.clone()), self.boxed.clone()) } else { self.carry.as_ref().map_or((None, None), |c| (c.text.clone(), c.boxed.clone())) };
                let kinds = if clip || text.is_some() { crate::goods::kinds(text.as_deref().unwrap_or(""), boxed.is_some()) } else if e.selection == self.a.XdndSelection { self.carry.as_ref().map_or(vec![], |c| c.kinds.clone()) } else { vec![] }; let k = self.name(e.target);
                if kinds.is_empty() { ok = NONE; } else if e.target == self.a.TARGETS { let mut l = vec![self.a.TARGETS]; for k in &kinds { l.push(self.atom(k)?); } self.c.change_property32(PropMode::REPLACE, e.requestor, p, AtomEnum::ATOM, &l)?; } else if kinds.contains(&k) {
                    let v = match &text { Some(t) => crate::goods::bytes(t, &k, boxed.as_deref()), None => { let mut f = [-1i32; 2]; unsafe { libc::pipe2(f.as_mut_ptr(), libc::O_CLOEXEC); } self.say(In::Fetch(k, f[1])); crate::way::drain(f[0], 96 << 20) } }; let t = if e.target == self.a.TEXT { self.a.UTF8_STRING } else { e.target };
                    if v.len() < 1 << 18 { self.c.change_property8(PropMode::REPLACE, e.requestor, p, t, &v)?; } else { let w = e.requestor; if !self.all.contains_key(&w) { self.c.change_window_attributes(w, &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE))?; } self.c.change_property32(PropMode::REPLACE, w, p, self.a.INCR, &[v.len() as u32])?; self.going.retain(|g| (g.0, g.1) != (w, p)); self.going.push((w, p, t, v)); } } else { ok = NONE; }
                self.c.send_event(false, e.requestor, EventMask::NO_EVENT, SelectionNotifyEvent { response_type: SELECTION_NOTIFY_EVENT, sequence: 0, time: e.time, requestor: e.requestor, selection: e.selection, target: e.target, property: ok })?; }
            _ => {}
        } Ok(())
    }
    fn copied(&mut self, v: Vec<u8>) { let s = match self.name(self.asked).as_str() { crate::goods::LIST => crate::goods::from_list(&v).join("\n"), crate::goods::PNG => crate::goods::keep(&v).unwrap_or_default(), _ => String::from_utf8_lossy(&v).into_owned() }; if !s.is_empty() { self.clip = s.clone(); self.say(In::Clip(s)); } }
    fn want(&mut self, kind: u32) -> Res<()> { self.asked = kind; self.c.convert_selection(self.me, self.a.CLIPBOARD, kind, self.a.ASTRA_CLIP, CURRENT_TIME)?; Ok(()) }
    fn atom(&mut self, n: &str) -> Res<u32> { if let Some(a) = self.names.iter().find(|x| x.1 == n) { return Ok(*a.0); } let a = self.c.intern_atom(false, n.as_bytes())?.reply()?.atom; self.names.insert(a, n.into()); Ok(a) }
    fn name(&mut self, a: u32) -> String { if let Some(n) = self.names.get(&a) { return n.clone(); } let n = self.c.get_atom_name(a).ok().and_then(|c| c.reply().ok()).map_or(String::new(), |r| String::from_utf8_lossy(&r.name).into_owned()); if !n.is_empty() { self.names.insert(a, n.clone()); } n }
    /// The next piece of something large; the last one is empty.
    fn more(&mut self, w: u32, p: u32) -> Res<()> { let Some(i) = self.going.iter().position(|g| g.0 == w && g.1 == p) else { return Ok(()) }; let g = &mut self.going[i]; let n = g.3.len().min(1 << 18); let v: Vec<u8> = g.3.drain(..n).collect(); let t = g.2; if n == 0 { self.going.remove(i); } self.c.change_property8(PropMode::REPLACE, w, p, t, &v)?; Ok(()) }

    // ---- things that are dragged here from outside (the protocol is XDND)
    fn over(&mut self, w: u32, x: i32, y: i32, boxed: Option<String>) -> Res<()> {
        let Some(old) = self.carry.as_ref().map(|c| (c.over, c.to, c.ver)) else { return Ok(()) };
        if old.0 != w { if old.2 > 0 { self.message(old.1, self.a.XdndLeave, [self.me, 0, 0, 0, 0])?; } let to = self.p32(w.max(1), self.a.XdndProxy, 1).first().copied().filter(|p| w != 0 && *p != 0).unwrap_or(w); let ver = if w == 0 { 0 } else { self.p32(to, self.a.XdndAware, 1).first().copied().unwrap_or(0).min(5) }; let kinds = match self.carry.as_ref().and_then(|c| c.text.clone()) { Some(t) => crate::goods::kinds(&t, boxed.is_some()), None => self.carry.as_ref().map_or(vec![], |c| c.kinds.clone()) }; let mut l = vec![]; for k in &kinds { l.push(self.atom(k)?); }
            if ver > 0 { self.c.change_property32(PropMode::REPLACE, self.me, self.a.XdndTypeList, AtomEnum::ATOM, &l)?; let g = |i: usize| l.get(i).copied().unwrap_or(0); self.message(to, self.a.XdndEnter, [self.me, ver << 24 | (l.len() > 3) as u32, g(0), g(1), g(2)])?; } if let Some(c) = &mut self.carry { (c.over, c.to, c.ver, c.ok, c.wait, c.next, c.boxed) = (w, to, ver, false, false, None, boxed); } if old.0 != 0 { self.say(In::Takes(false)); } }
        let Some(c) = &mut self.carry else { return Ok(()) }; if c.ver == 0 { return Ok(()); } if c.wait { c.next = Some((x, y)); return Ok(()); } c.wait = true; let to = c.to; self.at(to, x, y)
    }
    fn at(&self, w: u32, x: i32, y: i32) -> Res<()> { self.message(w, self.a.XdndPosition, [self.me, 0, (x.max(0) as u32) << 16 | y.max(0) as u32 & 0xffff, CURRENT_TIME, self.a.XdndActionCopy]) }
    fn let_go(&mut self) -> Res<()> { let Some(c) = &self.carry else { return Ok(()) }; let (to, ver, ok) = (c.to, c.ver, c.ok); if ok { return self.message(to, self.a.XdndDrop, [self.me, 0, CURRENT_TIME, 0, 0]); } if ver > 0 { self.message(to, self.a.XdndLeave, [self.me, 0, 0, 0, 0])?; } self.carry = None; self.say(In::Dropped(false)); Ok(()) }
    fn heard(&mut self, kind: u32, d: [u32; 5]) -> Res<()> {
        let Some(c) = &mut self.carry else { return Ok(()) }; if d[0] != c.over && d[0] != c.to { return Ok(()); }
        if kind == self.a.XdndStatus { let ok = d[1] & 1 != 0; let new = ok != c.ok; c.ok = ok; c.wait = false; let (done, next, to) = (c.done, c.next.take(), c.to); if new { self.say(In::Takes(ok)); } if let Some((x, y)) = next { if let Some(c) = &mut self.carry { c.wait = true; } return self.at(to, x, y); } if done { return self.let_go(); } }
        else if kind == self.a.XdndFinished && c.done { self.carry = None; self.say(In::Dropped(true)); } Ok(())
    }
    fn message(&self, w: u32, kind: u32, d: [u32; 5]) -> Res<()> { self.c.send_event(false, w, EventMask::NO_EVENT, ClientMessageEvent::new(32, w, kind, d))?; Ok(()) }
    fn close(&self, w: u32) -> Res<()> { if self.all.get(&w).is_some_and(|x| x.dies) { self.message(w, self.a.WM_PROTOCOLS, [self.a.WM_DELETE_WINDOW, CURRENT_TIME, 0, 0, 0]) } else { self.c.kill_client(w)?; Ok(()) } }

    fn order_(&mut self, o: Out) -> Res<()> {
        match o {
            Out::Place { w, r, full, all } => { let Some(x) = self.all.get_mut(&w) else { return Ok(()) }; let st = x.said != (full, all); x.said = (full, all); let old = x.r; let same = (old.2, old.3) == (r.2, r.3); self.c.configure_window(w, &ConfigureWindowAux::new().x(r.0).y(r.1).width(r.2.max(1) as u32).height(r.3.max(1) as u32).border_width(0))?; if same { self.said_size(w, r)?; } if st { self.state(w)?; } }
            Out::Focus(w, boxed) => { if w != 0 { self.boxed = boxed; } let old = std::mem::replace(&mut self.front, w); if old != w && old != 0 { let _ = self.state(old); } if w == 0 { self.c.set_input_focus(InputFocus::POINTER_ROOT, NONE, CURRENT_TIME)?; } else if let Some(x) = self.all.get(&w) { if x.wants { self.c.set_input_focus(InputFocus::POINTER_ROOT, w, CURRENT_TIME)?; } if x.takes { self.message(w, self.a.WM_PROTOCOLS, [self.a.WM_TAKE_FOCUS, CURRENT_TIME, 0, 0, 0])?; } self.c.configure_window(w, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE))?; self.state(w)?; } self.c.change_property32(PropMode::REPLACE, self.root, self.a._NET_ACTIVE_WINDOW, AtomEnum::WINDOW, &[w])?; }
            Out::Close(w) => self.close(w)?, Out::Kill(w) => { self.c.kill_client(w)?; }
            Out::Clip(s) => if s != self.clip || self.mine { self.clip = s; self.c.set_selection_owner(self.me, self.a.CLIPBOARD, CURRENT_TIME)?; },
            Out::Carry { kinds, text } => { let mut l = vec![]; for k in &kinds { l.push(self.atom(k)?); } self.c.set_selection_owner(self.me, self.a.XdndSelection, CURRENT_TIME)?; self.c.change_property32(PropMode::REPLACE, self.me, self.a.XdndTypeList, AtomEnum::ATOM, &l)?; self.carry = Some(Carry { kinds, text, ..Default::default() }); }
            Out::Over { w, x, y, boxed } => self.over(w, x, y, boxed)?,
            Out::CarryEnd(on) => { let Some(c) = &mut self.carry else { return Ok(()) }; if !on { return self.over(0, 0, 0, None).map(|_| self.carry = None); } c.done = true; if !c.wait { self.let_go()?; } }
            Out::Look { w, h, scale, arrow, hot } => {
                self.c.change_property32(PropMode::REPLACE, self.root, self.a._NET_WORKAREA, AtomEnum::CARDINAL, &[0, (32.0 * scale) as u32, w as u32, (h as f32 - 32.0 * scale) as u32])?; self.c.change_property32(PropMode::REPLACE, self.root, self.a._NET_DESKTOP_GEOMETRY, AtomEnum::CARDINAL, &[w as u32, h as u32])?;
                // letters as large as everywhere else
                self.c.change_property8(PropMode::REPLACE, self.root, AtomEnum::RESOURCE_MANAGER, AtomEnum::STRING, format!("Xft.dpi:\t{}\nXft.antialias:\t1\nXft.hinting:\t1\nXft.hintstyle:\thintslight\nXcursor.size:\t{}\n", (96.0 * scale).round(), (24.0 * scale).round()).as_bytes())?;
                self.pointer(&arrow, hot)?; }
        } Ok(())
    }
    /// What the pointer looks like where a program says nothing.
    fn pointer(&self, p: &Pic, hot: (i32, i32)) -> Res<()> {
        let f = self.c.render_query_pict_formats()?.reply()?; let Some(f) = f.formats.iter().find(|f| f.depth == 32 && f.type_ == render::PictType::DIRECT && f.direct.alpha_shift == 24 && f.direct.red_shift == 16) else { return Ok(()) }; let (w, h) = (p.0 as u16, p.1 as u16); if w == 0 || h == 0 { return Ok(()); }
        let pix = self.c.generate_id()?; self.c.create_pixmap(32, pix, self.root, w, h)?; let gc = self.c.generate_id()?; self.c.create_gc(gc, pix, &CreateGCAux::new())?; let b: Vec<u8> = p.2.iter().flat_map(|v| v.to_le_bytes()).collect(); self.c.put_image(ImageFormat::Z_PIXMAP, pix, gc, w, h, 0, 0, 0, 32, &b)?;
        let pic = self.c.generate_id()?; self.c.render_create_picture(pic, pix, f.id, &Default::default())?; let cur = self.c.generate_id()?; self.c.render_create_cursor(cur, pic, hot.0 as u16, hot.1 as u16)?; self.c.change_window_attributes(self.root, &ChangeWindowAttributesAux::new().cursor(cur))?; self.c.free_cursor(cur)?; self.c.render_free_picture(pic)?; self.c.free_gc(gc)?; self.c.free_pixmap(pix)?; Ok(())
    }
}

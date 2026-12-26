#!/usr/bin/env python3
"""Tries a package of Astra Code out on the system it is for: first with nobody
there (a script, pictures of the windows), then in real windows, with a mouse and
keys, and pictures of the screen.

    python3 crates/stage/try.py PACKAGE PICTURES
"""
import ctypes, glob, os, shutil, subprocess, sys, tarfile, tempfile, time
HERE = os.path.dirname(os.path.abspath(__file__)); WIN = os.name == "nt"; MAC = sys.platform == "darwin"
def sh(*a, **k): return subprocess.run(a, check=True, capture_output=True, text=True, **k).stdout.strip()
def step(s): print("--", s, flush=True)

def unpack(p, t):
    # (the installer wants the folder as the last word, without quotation marks)
    if WIN: subprocess.run(f'"{p}" /S /D={t}\\Astra Code', check=True); return t + "\\Astra Code\\Astra Code.exe"
    if MAC: sh("hdiutil", "attach", "-nobrowse", "-mountpoint", t + "/disk", p); shutil.copytree(t + "/disk/Astra Code.app", t + "/Astra Code.app", symlinks=True); sh("hdiutil", "detach", t + "/disk"); return t + "/Astra Code.app/Contents/MacOS/Astra Code"
    tarfile.open(p).extractall(t); return glob.glob(t + "/*/bin/astra-code")[0]
def dry(prog, out, env):
    r = subprocess.run([prog], env={**env, "ASTRA_SCRIPT": HERE + "/tests/project.s", "ASTRA_CHILD_SCRIPT": HERE + "/tests/child.s", "ASTRA_OUT": out, "ASTRA_SCALE": "1", "ASTRA_BAR": "1"}, capture_output=True, text=True, timeout=120, encoding="utf-8")
    print(r.stdout[-1500:], r.stderr[-1500:]); assert r.returncode == 0 and "ended: Some(None)" in r.stdout, r.returncode
    for n in ("project", "hints", "fault", "menu2", "run", "console", "child"): assert os.path.getsize(f"{out}/{n}.png") > 3000, n

class X:
    """A screen of Linux with nobody before it."""
    def __init__(s): os.environ["DISPLAY"] = ":77"; s.p = [subprocess.Popen(["Xvfb", ":77", "-screen", "0", "1440x900x24"], stderr=subprocess.DEVNULL)]; time.sleep(2); s.p.append(subprocess.Popen(["openbox"], stderr=subprocess.DEVNULL)); time.sleep(1)
    # (xdotool knows only plain letters)
    def find(s, title): r = subprocess.run(["xdotool", "search", "--onlyvisible", "--name", title.replace("—", ".*")], capture_output=True, text=True).stdout.split(); return r[-1] if r else None
    def place(s, w): return [int(l.split("=")[1]) for l in sh("xdotool", "getwindowgeometry", "--shell", w).split("\n") if l.split("=")[0] in ("X", "Y", "WIDTH", "HEIGHT")]
    def to(s, x, y): sh("xdotool", "mousemove", str(x), str(y))
    def click(s): sh("xdotool", "click", "1")
    def type(s, t): sh("xdotool", "type", "--delay", "40", t)
    def key(s, k): sh("xdotool", "key", k)
    def shot(s, f): sh("import", "-window", "root", f)
    def close(s, w): sh("xdotool", "key", "ctrl+q")
class W:
    def __init__(s): s.u = ctypes.windll.user32; s.u.SetProcessDPIAware(); sh("powershell", "-c", "(New-Object -ComObject Shell.Application).MinimizeAll()"); time.sleep(1)
    def find(s, title):
        got = []; P = ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_void_p)
        def one(h, _): b = ctypes.create_unicode_buffer(300); s.u.GetWindowTextW(ctypes.c_void_p(h), b, 300); s.u.IsWindowVisible(ctypes.c_void_p(h)) and title in b.value and got.append(h); return True
        s.u.EnumWindows(P(one), None); return got[0] if got else None
    def place(s, w): r = (ctypes.c_long * 4)(); s.u.GetWindowRect(ctypes.c_void_p(w), r); return [r[0], r[1], r[2] - r[0], r[3] - r[1]]
    def to(s, x, y): s.u.SetCursorPos(int(x), int(y))
    def click(s): s.u.mouse_event(2, 0, 0, 0, 0); time.sleep(0.05); s.u.mouse_event(4, 0, 0, 0, 0)
    def type(s, t):
        for c in t: v = s.u.VkKeyScanW(ord(c)); sh_ = v >> 8 & 1; sh_ and s.u.keybd_event(16, 0, 0, 0); s.u.keybd_event(v & 255, 0, 0, 0); s.u.keybd_event(v & 255, 0, 2, 0); sh_ and s.u.keybd_event(16, 0, 2, 0); time.sleep(0.04)
    def key(s, k):
        v = [{"ctrl": 17, "shift": 16, "alt": 18, "Return": 13, "Escape": 27, "F10": 121}.get(p) or s.u.VkKeyScanW(ord(p)) & 255 for p in k.split("+")]
        for x in v: s.u.keybd_event(x, 0, 0, 0)
        for x in v[::-1]: s.u.keybd_event(x, 0, 2, 0)
    def shot(s, f): sh("powershell", "-c", "Add-Type -A System.Windows.Forms,System.Drawing; $b=[Windows.Forms.Screen]::PrimaryScreen.Bounds; $i=New-Object Drawing.Bitmap $b.Width,$b.Height; [Drawing.Graphics]::FromImage($i).CopyFromScreen(0,0,0,0,$i.Size); $i.Save('%s')" % f)
    def close(s, w): s.u.PostMessageW(ctypes.c_void_p(w), 16, 0, 0)
class M:
    """On macOS nobody lets a script click: the window is only looked at."""
    def find(s, title): return title
    def shot(s, f): sh("screencapture", "-x", f)

def real(prog, out, env):
    d = W() if WIN else M() if MAC else X(); env = {**env, "RUST_BACKTRACE": "1"}
    if not WIN and not MAC: env["DISPLAY"] = os.environ["DISPLAY"]; env.pop("WAYLAND_DISPLAY", None)
    log = open(out + "/log.txt", "w"); p = subprocess.Popen([prog], env=env, stdout=log, stderr=log)
    def wait(title, secs=20):
        for _ in range(secs * 5):
            w = d.find(title)
            if w: time.sleep(1.2); return w
            assert p.poll() is None, f"it ended with {p.returncode}"; time.sleep(0.2)
        d.shot(f"{out}/lost.png"); raise SystemExit(f"no window “{title}”")
    if MAC: time.sleep(6); d.shot(out + "/screen-1.png"); assert p.poll() is None; p.terminate(); return
    try:
        w = wait("Welcome to Astra Code"); x, y, ww, wh = d.place(w); print("window", x, y, ww, wh); d.shot(out + "/screen-1.png")
        d.to(x + 190, y + 330); time.sleep(0.4); d.click(); w = wait("New Project"); d.type("Prova"); time.sleep(0.5); d.shot(out + "/screen-2.png"); d.key("Return"); time.sleep(2.5)
        w = wait("Prova — Astra Code"); x, y, ww, wh = d.place(w); print("window", x, y, ww, wh); d.shot(out + "/screen-3.png")
        # moved by its upper edge
        g = x + int(ww * 0.82); d.to(g, y + 20); time.sleep(0.3)
        (sh("xdotool", "mousedown", "1") if not WIN else d.u.mouse_event(2, 0, 0, 0, 0)); time.sleep(0.3)
        for i in range(20): d.to(g - i * 3, y + 20 + i * 3); time.sleep(0.06)
        (sh("xdotool", "mouseup", "1") if not WIN else d.u.mouse_event(4, 0, 0, 0, 0)); time.sleep(0.8); n = d.place(w); print("moved to", n); assert n[:2] != [x, y], "the window did not move"
        d.key("ctrl+r"); time.sleep(4); d.shot(out + "/screen-4.png"); d.key("F10"); time.sleep(1); d.shot(out + "/screen-5.png"); d.key("Escape"); time.sleep(0.5)
        d.close(d.find("Prova — Astra Code") or w)
        for _ in range(50):
            if p.poll() is not None: break
            time.sleep(0.2)
        d.shot(out + "/screen-6.png"); print("ended with", p.poll())
    finally:
        if p.poll() is None: p.kill()
        log.close(); print(open(out + "/log.txt", errors="replace").read()[-2500:])
def often(prog, env, n=6):
    """Does the window come every time? (Linux)"""
    d = X(); env = {**env, "DISPLAY": os.environ["DISPLAY"], "ASTRA_SAY": "1"}; env.pop("WAYLAND_DISPLAY", None); bad = 0
    for k in range(n):
        t = time.time(); p = subprocess.Popen([prog], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True); w = None
        while time.time() - t < 8 and p.poll() is None:
            w = d.find("Welcome to Astra Code")
            if w: break
            time.sleep(0.1)
        print(f"start {k + 1}: {time.time() - t:.1f} s" if w else f"start {k + 1}: no window, {p.poll()}", flush=True)
        if not w:
            bad += 1
            for f in sorted(glob.glob(f"/proc/{p.pid}/task/*")):
                try: print(open(f + "/comm").read().strip(), open(f + "/wchan").read(), open(f + "/syscall").read().split()[0])
                except OSError: pass
        p.kill(); o = p.communicate()[0]
        if not w: print(o[-1500:])
    for q in d.p[::-1]: q.kill()
    time.sleep(1); return bad
def main():
    pack, out = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2]); os.makedirs(out, exist_ok=True); t = tempfile.mkdtemp(); step("unpack"); prog = unpack(pack, t); home = t + ("\\home" if WIN else "/home"); os.makedirs(home + "/Documents"); env = {**os.environ, "HOME": home, "USERPROFILE": home}
    step("nobody there"); dry(prog, out, env); shutil.rmtree(home); os.makedirs(home + "/Documents"); 
    if not WIN and not MAC: step("often"); print("without a window:", often(prog, env))
    step("real windows"); real(prog, out, env); step("good")
if __name__ == "__main__": main()

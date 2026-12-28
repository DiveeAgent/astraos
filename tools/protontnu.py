#!/usr/bin/env python3
"""ProtonTNU as a package of Debian: games made for Windows, in Steam and without
it. Its files are those of the package in universev2 (made from GE-Proton, see
https://github.com/tnuproject/protontnu); here they get the places that Steam
looks at on every Linux, and the command without the parts of FreeTNU.

    python3 tools/protontnu.py [OUT]        build/protontnu/protontnu_V_amd64.deb
"""
import hashlib, os, shutil, subprocess, sys, tarfile, urllib.request
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
VERSION, REV = "11.19.1", "1"
URL = "https://github.com/tnuproject/universev2/releases/download/stable-x86_64-2/protontnu_11.19.1-r0_x86_64.tpkg"
SUM = "302fdeb19b4bc2a1658d772c312b7ef7fbf3a0207a40d2ddbf572c908de6897c"
AT = "usr/share/steam/compatibilitytools.d/protontnu"
COMMAND = [("P=/opt/protontnu", "P=/" + AT), ('"$HOME/.local/share/Steam"', '"$HOME/.steam/steam"'), ("exec glibc-run /usr/bin/python3 ", "exec python3 ")]

def get(to):
    if os.path.exists(to) and hashlib.file_digest(open(to, "rb"), "sha256").hexdigest() == SUM: return
    h = hashlib.sha256()
    with urllib.request.urlopen(urllib.request.Request(URL, headers={"User-Agent": "astraos-build"}), timeout=60) as r, open(to, "wb") as f:
        while b := r.read(1 << 20): h.update(b); f.write(b)
    if h.hexdigest() != SUM: os.remove(to); sys.exit("protontnu: this is not the file it should be")

def main():
    out = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else ROOT + "/build/protontnu"); os.makedirs(out, exist_ok=True)
    src = os.environ.get("PROTONTNU") or out + "/" + os.path.basename(URL); get(src); d = out + "/deb"; shutil.rmtree(d, ignore_errors=True); os.makedirs(d + "/DEBIAN"); n = 0
    with tarfile.open(src) as t:
        for m in t:
            if not m.name.startswith("files/"): continue
            p = m.name[6:]; p = AT + p[len("opt/protontnu"):] if p.startswith("opt/protontnu") else p
            if p == "opt" or ".." in p.split("/"): continue
            to = f"{d}/{p}"
            if m.isdir(): os.makedirs(to, exist_ok=True); continue
            os.makedirs(os.path.dirname(to), exist_ok=True)
            if m.issym(): os.symlink(m.linkname, to)
            elif m.isfile():
                with open(to, "wb") as f: shutil.copyfileobj(t.extractfile(m), f)
                os.chmod(to, 0o755 if m.mode & 0o100 else 0o644); n += m.size
            else: sys.exit(f"protontnu: what is {m.name}?")
    p = d + "/usr/bin/protontnu"; s = open(p).read()
    for a, b in COMMAND:
        if s.count(a) != 1: sys.exit(f"protontnu: the command has changed ({a})")
        s = s.replace(a, b)
    open(p, "w").write(s)
    open(d + "/usr/share/doc/protontnu/copyright", "w").write(open(d + "/usr/share/doc/protontnu/README").read() + "\nLicences: BSD-3-Clause (Proton), LGPL-2.1-or-later (Wine), and those of the parts beside them in /" + AT + "\n")
    open(d + "/DEBIAN/control", "w").write(f"""Package: protontnu
Version: {VERSION}-{REV}
Architecture: amd64
Maintainer: astraOS <https://github.com/tnuproject/astraos>
Section: games
Priority: optional
Installed-Size: {n >> 10}
Depends: python3
Enhances: steam-installer
Homepage: https://github.com/tnuproject/protontnu
Description: ProtonTNU: Windows games and programs, in Steam or without it
""")
    to = f"{out}/protontnu_{VERSION}-{REV}_amd64.deb"; subprocess.run(["dpkg-deb", "--root-owner-group", "-Zzstd", "-z" + os.environ.get("LEVEL", "19"), "--build", d, to], check=True, stdout=subprocess.DEVNULL); shutil.rmtree(d); print(f"{to} ({os.path.getsize(to) >> 20} MiB)")
main()

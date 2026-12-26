#!/usr/bin/env python3
"""Puts Astra Code for another system together: the program, the letters and
signs it draws with, and the app itself.

    python3 tools/code.py PROGRAM SYSTEM OUT      SYSTEM as in server/src/tools.rs
    python3 tools/code.py --icons PROGRAM         makes crates/stage/icon.ico anew
"""
import io, json, os, re, shutil, struct, subprocess, sys, tarfile, tempfile
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
VERSION = re.search(r'(?m)^version = "([\d.]+)"', open(ROOT + "/Cargo.toml", encoding="utf-8").read())[1]
SHOWN = VERSION[:-2] if VERSION.endswith(".0") else VERSION

def run(*a, **k): subprocess.run(a, check=True, **k)
def licences():
    d = json.load(open(ROOT + "/assets/licences.json", encoding="utf-8")); out = ["Astra Code is part of astraOS. It is made with the work of others, under these licences.\n"]
    for part in ("ours", "art"):
        for n, v, l, home, texts in d[part]: out.append(f"{n} {v}\n{l}\n{home}\n" + ("Texts: " + ", ".join(str(t + 1) for t in texts) + "\n" if texts else ""))
    used = sorted({t for part in ("ours", "art") for x in d[part] for t in x[4]})
    return "\n".join(out) + "".join(f"\n\n{'=' * 72}\nText {t + 1}\n{'=' * 72}\n\n{d['texts'][t]}\n" for t in used)
def things(d):
    """What the program reads while it runs."""
    a = d + "/assets"; os.makedirs(a + "/icons"); skip = shutil.ignore_patterns(".DS_Store")
    shutil.copytree(ROOT + "/assets/fonts", a + "/fonts", ignore=shutil.ignore_patterns(".DS_Store", "*.ttc")); shutil.copytree(ROOT + "/assets/icons/png", a + "/icons/png", ignore=skip)
    for f in ("symbols.txt", "symbols-LICENSE"): shutil.copy(ROOT + "/assets/" + f, a)
    if os.path.isdir(ROOT + "/assets/lang"): shutil.copytree(ROOT + "/assets/lang", a + "/lang", ignore=skip)
    shutil.copytree(ROOT + "/apps/code", d + "/code", ignore=shutil.ignore_patterns(".DS_Store", ".versions", "*.apkg")); open(d + "/Licences.txt", "w", encoding="utf-8").write(licences())
def icon(prog, size, room, to): run(os.path.abspath(prog), "--icon", to, str(size), str(room), env={**os.environ, "ASTRA_ASSETS": ROOT + "/assets"})

def mac(prog, out, t):
    app = t + "/disk/Astra Code.app"; c = app + "/Contents"; os.makedirs(c + "/MacOS"); os.makedirs(c + "/Resources"); shutil.copy(prog, c + "/MacOS/Astra Code"); run("strip", "-x", c + "/MacOS/Astra Code"); things(c + "/Resources")
    s = t + "/icon.iconset"; os.makedirs(s)
    # (macOS leaves a tenth of the icon free on every side)
    for n in (16, 32, 128, 256, 512): icon(prog, n, 0.098, f"{s}/icon_{n}x{n}.png"); icon(prog, n * 2, 0.098, f"{s}/icon_{n}x{n}@2x.png")
    run("iconutil", "-c", "icns", s, "-o", c + "/Resources/icon.icns")
    import plistlib
    plistlib.dump({"CFBundleName": "Astra Code", "CFBundleDisplayName": "Astra Code", "CFBundleIdentifier": "it.astraos.code", "CFBundleExecutable": "Astra Code", "CFBundleIconFile": "icon", "CFBundlePackageType": "APPL", "CFBundleShortVersionString": SHOWN, "CFBundleVersion": VERSION, "LSMinimumSystemVersion": "11.0", "NSHighResolutionCapable": True, "LSApplicationCategoryType": "public.app-category.developer-tools", "NSHumanReadableCopyright": open(ROOT + "/assets/rights.txt", encoding="utf-8").read().strip(), "CFBundleDevelopmentRegion": "en"}, open(c + "/Info.plist", "wb"))
    run("codesign", "--force", "--sign", "-", "--timestamp=none", app); run("codesign", "--verify", "--strict", app); os.symlink("/Applications", t + "/disk/Applications")
    to = f"{out}/AstraCode-{SHOWN}-macos-arm64.dmg"; run("hdiutil", "create", "-quiet", "-ov", "-volname", "Astra Code", "-srcfolder", t + "/disk", "-fs", "HFS+", "-format", "ULFO", to); return to
def linux(prog, system, out, t):
    n = f"AstraCode-{SHOWN}-{system}"; d = f"{t}/{n}"; os.makedirs(d + "/bin"); shutil.copy(prog, d + "/bin/astra-code"); os.chmod(d + "/bin/astra-code", 0o755); things(d + "/share/astra-code")
    i = d + "/share/icons/hicolor/512x512/apps"; os.makedirs(i); shutil.copy(ROOT + "/assets/icons/png/code.png", i + "/it.astraos.code.png"); os.makedirs(d + "/share/applications")
    open(d + "/share/applications/it.astraos.code.desktop", "w").write("[Desktop Entry]\nType=Application\nName=Astra Code\nComment=Write apps for astraOS\nExec=astra-code %F\nIcon=it.astraos.code\nTerminal=false\nCategories=Development;IDE;\nStartupWMClass=astra-code\n")
    open(d + "/install.sh", "w").write(INSTALL); os.chmod(d + "/install.sh", 0o755); open(d + "/Read me.txt", "w").write("Start bin/astra-code, or put Astra Code among your apps with ./install.sh\n(it goes to ~/.local, and ./install.sh --remove takes it away again).\n\nUnder X11 it needs libxkbcommon-x11, which nearly every desktop has.\n")
    to = f"{out}/{n}.tar.gz"
    def mine(x): x.uid = x.gid = 0; x.uname = x.gname = ""; return x
    with tarfile.open(to, "w:gz") as z: z.add(d, n, filter=mine)
    return to
INSTALL = r"""#!/bin/sh
# Puts Astra Code among the apps of the person who starts this, or takes it away.
set -e
here=$(cd "$(dirname "$0")" && pwd); data=${XDG_DATA_HOME:-$HOME/.local/share}; bin=$HOME/.local/bin
rm -rf "$data/astra-code"; rm -f "$bin/astra-code" "$data/applications/it.astraos.code.desktop" "$data/icons/hicolor/512x512/apps/it.astraos.code.png"
if [ "$1" = --remove ]; then echo "Astra Code is gone. Your projects are still there."; exit 0; fi
mkdir -p "$data/astra-code" "$bin" "$data/applications" "$data/icons/hicolor/512x512/apps"
cp -R "$here/bin" "$here/share" "$data/astra-code/"; ln -s "$data/astra-code/bin/astra-code" "$bin/astra-code"
cp "$here/share/icons/hicolor/512x512/apps/it.astraos.code.png" "$data/icons/hicolor/512x512/apps/"
sed "s|^Exec=.*|Exec=\"$data/astra-code/bin/astra-code\" %F|" "$here/share/applications/it.astraos.code.desktop" > "$data/applications/it.astraos.code.desktop"
update-desktop-database "$data/applications" 2>/dev/null || true
echo "Astra Code is among your apps now."
"""
def windows(prog, system, out, t):
    d = t + "/Astra Code"; os.makedirs(d); shutil.copy(prog, d + "/Astra Code.exe"); things(d + "/things"); shutil.move(d + "/things/Licences.txt", d); shutil.copy(ROOT + "/crates/stage/icon.ico", t + "/icon.ico")
    to = os.path.abspath(f"{out}/AstraCode-{SHOWN}-{system}.exe"); s = t + "/setup.nsi"; open(s, "w", encoding="utf-8-sig").write(NSIS.replace("@OUT@", to).replace("@VERSION@", SHOWN).replace("@FROM@", os.path.abspath(d)).replace("@ICON@", os.path.abspath(t + "/icon.ico")))
    m = shutil.which("makensis") or next((p for p in (r"C:\Program Files (x86)\NSIS\makensis.exe", r"C:\Program Files\NSIS\makensis.exe") if os.path.exists(p)), None)
    if not m: sys.exit("makensis is needed")
    run(m, "-V2", s); return to
NSIS = r"""Unicode true
!include MUI2.nsh
Name "Astra Code"
OutFile "@OUT@"
InstallDir "$LOCALAPPDATA\Programs\Astra Code"
RequestExecutionLevel user
SetCompressor /SOLID lzma
BrandingText "astraOS @VERSION@"
!define MUI_ICON "@ICON@"
!define MUI_UNICON "@ICON@"
!define MUI_FINISHPAGE_RUN "$INSTDIR\Astra Code.exe"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\AstraCode"
Section
  ; (only what an older version has put there goes away)
  RMDir /r "$INSTDIR\things"
  SetOutPath "$INSTDIR"
  File /r "@FROM@\*"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Astra Code.lnk" "$INSTDIR\Astra Code.exe"
  WriteRegStr HKCU "${KEY}" "DisplayName" "Astra Code"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "@VERSION@"
  WriteRegStr HKCU "${KEY}" "Publisher" "astraOS"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\Astra Code.exe"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
SectionEnd
Section Uninstall
  RMDir /r "$INSTDIR\things"
  Delete "$INSTDIR\Astra Code.exe"
  Delete "$INSTDIR\Licences.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Astra Code.lnk"
  DeleteRegKey HKCU "${KEY}"
SectionEnd
"""
def ico(prog):
    with tempfile.TemporaryDirectory() as t:
        p = []
        for n in (16, 24, 32, 48, 64, 128, 256): icon(prog, n, 0.0 if n < 48 else 0.03, f"{t}/{n}.png"); p.append((n, open(f"{t}/{n}.png", "rb").read()))
    b = struct.pack("<HHH", 0, 1, len(p)); at = 6 + 16 * len(p)
    for n, d in p: b += struct.pack("<BBBBHHII", n % 256, n % 256, 0, 0, 1, 32, len(d), at); at += len(d)
    open(ROOT + "/crates/stage/icon.ico", "wb").write(b + b"".join(d for _, d in p))
def main():
    if len(sys.argv) == 3 and sys.argv[1] == "--icons": return ico(sys.argv[2])
    if len(sys.argv) != 4: sys.exit(__doc__)
    prog, system, out = sys.argv[1:]; os.makedirs(out, exist_ok=True)
    with tempfile.TemporaryDirectory() as t: to = mac(prog, out, t) if system.startswith("macos") else windows(prog, system, out, t) if system.startswith("windows") else linux(prog, system, out, t)
    print(to, os.path.getsize(to))
if __name__ == "__main__": main()

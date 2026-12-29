#!/usr/bin/env python3
"""keys.py FOLDER SYMS: puts keyboard layouts into assets/keys.

FOLDER holds layouts as `xkbcli compile-keymap --rules evdev --model pc105 --layout XX` writes them
(on a computer with xkeyboard-config; layouts without Latin letters as "XX,us", so that Ctrl+C is found),
SYMS is xkbcommon-keysyms.h. What each sign is called there goes into names.txt, if a layout has it."""
import os, re, sys
src, syms = sys.argv[1:3]; to = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets", "keys")
code = {m[1]: m[2].lstrip("0").lower() for m in re.finditer(r"XKB_KEY_(\w+)\s+0x\w+\s*/\*[ (]*U\+(\w+)", open(syms).read())}
for f in sorted(os.listdir(src)):
    if not f.endswith(".xkb"): continue
    t = open(os.path.join(src, f)).read(); assert "xkb_symbols" in t, f
    open(os.path.join(to, f), "w").write(t)
names = os.path.join(to, "names.txt"); lines = open(names).read().splitlines(); have = {l.split(" ")[0] for l in lines if l}; used = set()
for f in sorted(os.listdir(to)):
    if f.endswith(".xkb"):
        t = open(os.path.join(to, f)).read()
        for m in re.finditer(r"\[([^\]]*)\]", t[t.index("xkb_symbols"):]): used |= {w.strip() for w in m[1].split(",")}
new = sorted(u for u in used if u in code and u not in have); open(names, "w").write("\n".join(lines + [f"{n} {code[n]}" for n in new]) + "\n")
print(len(new), "new names;", "unknown:", sorted(u for u in used if u not in code and u not in have and not re.match(r"U[0-9A-F]{4,6}$|0x|XF86|KP_|F\d+$|ISO_|dead_|\w+_[LR]$|NoSymbol|Group", u)))

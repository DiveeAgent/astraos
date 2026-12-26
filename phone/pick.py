#!/usr/bin/env python3
"""Takes from assets/ what the app shows too: the letters, the symbols it uses
and the languages. Runs before every build."""
import os, re, shutil
HERE = os.path.dirname(os.path.abspath(__file__)); ROOT = os.path.dirname(HERE); MAIN = HERE + "/app/src/main"
font, put = MAIN + "/res/font", MAIN + "/assets"
for d in (font, put): shutil.rmtree(d, ignore_errors=True); os.makedirs(d)
shutil.copyfile(f"{ROOT}/assets/fonts/Inter.ttf", f"{font}/inter.ttf")
code = "".join(open(os.path.join(d, f)).read() for d, _, fs in os.walk(MAIN + "/kotlin") for f in fs)
used = set(re.findall(r'"([a-z][a-z0-9-]*(?:\.fill|\.bold)?)"', code)); had = set()
with open(put + "/symbols.txt", "w") as o:
    for l in open(ROOT + "/assets/symbols.txt"):
        n, w, p = l.rstrip("\n").split("\t"); full = n + {"r": "", "f": ".fill", "b": ".bold"}[w]
        if full in used: o.write(f"{full}\t{p}\n"); had.add(full)
for m in set(re.findall(r'(?:Sym|sym = )\(?"([a-z0-9.-]+)"', code)) - had: raise SystemExit(f"there is no symbol {m}")
shutil.copytree(HERE + "/lang", put + "/lang"); os.makedirs(put + "/apps")
for a in "activity books browser calculator calendar camera chess clock code contacts drawing email filemanager games maps market miria music notes phone photos reminders settings videos voice weather translate".split(): shutil.copyfile(f"{ROOT}/assets/icons/png/{a}.png", f"{put}/apps/{a}.png")
print(f"{len(had)} symbols, {len(os.listdir(put + '/lang'))} languages")

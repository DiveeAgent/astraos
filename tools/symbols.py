#!/usr/bin/env python3
"""tools/symbols.py: names of symbols in the apps and in the board that do not exist."""
import re, pathlib
root = pathlib.Path(__file__).resolve().parent.parent
KINDS = {'r': '', 'f': '.fill', 'b': '.bold'}
names = {l.split()[0] + KINDS[l.split()[1]] for l in (root / "assets/symbols.txt").read_text().splitlines() if l.strip()}
pat = re.compile(r'(?:symbol(?:: *|\()|iconButton\(|tile\(|nothing\(|drawSymbol\(|sym(?:bol)?\()"([a-z0-9.-]+)"')
bad = 0
for f in sorted([*root.glob("apps/*/src/*.lyra"), *root.glob("crates/lyra/src/*.lyra"), *root.glob("sysboard/src/*.rs")]):
    for i, l in enumerate(f.read_text().splitlines(), 1):
        for n in pat.findall(l):
            if n not in names: print(f"{f.relative_to(root)}:{i}: {n}"); bad += 1
raise SystemExit(bad > 0)

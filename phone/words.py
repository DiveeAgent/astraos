#!/usr/bin/env python3
"""Is everything that MyAstra says there in every language?

    python3 phone/words.py          what is missing, and what nobody says any more
    python3 phone/words.py FILE     puts lines in: "English = it | es | fr | de | pt | ru | uk | ja | ko | zh | tr" """
import glob, os, re, sys
HERE = os.path.dirname(os.path.abspath(__file__)); L = ["it", "es", "fr", "de", "pt", "ru", "uk", "ja", "ko", "zh", "tr"]
code = "".join(open(f).read() for f in glob.glob(HERE + "/app/src/main/kotlin/**/*.kt", recursive=True)); said = {s for s in re.findall(r'"((?:[^"\\]|\\.)*)"', code)}; used = {s for s in re.findall(r'\bt\("((?:[^"\\]|\\.)*)"', code)} | {s for m in re.findall(r"\bt\(if \([^\n]*?\) \"([^\"]*)\" else \"([^\"]*)\"", code) for s in m} | set(re.findall(r'Triple\("[a-z]+", "([^"]+)", Notif', code))
used = {s.replace('\\"', '"') for s in used}; said = {s.replace('\\"', '"') for s in said}; used -= {"PetalDrop"}
def read(l): return dict(x.split(" = ", 1) for x in open(f"{HERE}/lang/{l}.txt").read().split("\n") if " = " in x and not x.startswith("#"))
names = {l: open(f"{HERE}/lang/{l}.txt").readline().strip() for l in L}; bad = 0
new = [x.split(" = ", 1) for x in open(sys.argv[1]).read().split("\n") if " = " in x] if len(sys.argv) > 1 else []
for i, l in enumerate(L):
    d = read(l); d.update({k: v.split(" | ")[i] for k, v in new})
    # (what the server answers is not in the code)
    keep = {k: v for k, v in d.items() if k in said or k in used or "not right" in k}
    if new: open(f"{HERE}/lang/{l}.txt", "w").write(names[l] + "\n" + "".join(f"{k} = {v}\n" for k, v in sorted(keep.items(), key=lambda x: x[0].lower())))
    miss = sorted(used - set(keep)); bad += len(miss); print(l, len(keep), "missing:", miss if l == "it" else len(miss), "of no use:", len(d) - len(keep))
sys.exit(1 if bad else 0)

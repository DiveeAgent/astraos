#!/usr/bin/env python3
"""Is everything that MeChat says on a phone there in every language?

    python3 phone/mechat/words.py          what is missing
    python3 phone/mechat/words.py FILE     puts lines in: "English = it | es | fr | de | pt | ru | uk | ja | ko | zh | tr"

Most words are those of the computer (assets/lang) and of MyAstra (phone/lang);
only what neither of them says is in phone/mechat/lang."""
import glob, os, re, sys
HERE = os.path.dirname(os.path.abspath(__file__)); ROOT = os.path.dirname(os.path.dirname(HERE)); L = ["it", "es", "fr", "de", "pt", "ru", "uk", "ja", "ko", "zh", "tr"]
def read(p): return dict(x.split(" = ", 1) for x in open(p).read().split("\n") if " = " in x and not x.startswith("#")) if os.path.exists(p) else {}
code = "".join(open(f).read() for f in sorted(glob.glob(HERE + "/src/main/kotlin/**/*.kt", recursive=True)))
used = {s.replace('\\"', '"') for s in re.findall(r'\b(?:t|Oops)\("((?:[^"\\]|\\.)*)"', code)} - {"code", "mail"}
# what the engine and the server answer when something does not work
rust = "".join(open(ROOT + p).read() for p in ("/crates/link/src/chat.rs", "/crates/link/src/net.rs", "/phone/engine/src/lib.rs"))
answers = {s for s in re.findall(r'(?:Err|ok_or|map_err\(\|_\|)\(?\s*"([A-Z][^"{}]{8,})"', rust)}
def words(l):
    own = read(f"{HERE}/lang/{l}.txt"); far = {**read(f"{ROOT}/assets/lang/{l}.txt"), **read(f"{ROOT}/phone/lang/{l}.txt"), **own}
    return {k: far[k] for k in sorted(used | answers | {k for k in far if "not right" in k or k in OFTEN}, key=str.lower) if k in far}
OFTEN = {"There is no connection to the internet", "The server does not answer", "Something went wrong here"}
if __name__ == "__main__":
    new = [x.split(" = ", 1) for x in open(sys.argv[1]).read().split("\n") if " = " in x] if len(sys.argv) > 1 else []; bad = 0
    for i, l in enumerate(L):
        if new: d = read(f"{HERE}/lang/{l}.txt"); d.update({k: v.split(" | ")[i] for k, v in new}); os.makedirs(HERE + "/lang", exist_ok=True); open(f"{HERE}/lang/{l}.txt", "w").write("".join(f"{k} = {v}\n" for k, v in sorted(d.items(), key=lambda x: x[0].lower()) if k in used | answers))
        miss = sorted((used | {"Something went wrong here"}) - set(words(l))); bad += len(miss); print(l, len(words(l)), "missing:", miss if l == "it" else len(miss)); 
        if l == "it": print("the engine:", sorted(answers - set(words(l))))
    sys.exit(1 if bad else 0)

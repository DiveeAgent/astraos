#!/usr/bin/env python3
"""Fetches the packages of universev2 that astraOS is made of (image/packages.txt
and what they need) into the checkout of FreeTNU, and puts the two libraries that
the desktop is linked with into build/libs.

    python3 tools/universe.py [--libs]      --libs: only those two
"""
import io, gzip, os, sys, tarfile
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FREETNU = os.path.abspath(os.environ.get("FREETNU") or ROOT + "/freetnu")
if not os.path.isdir(FREETNU + "/tools"): sys.exit("there is no FreeTNU in " + FREETNU + " (docs/building.md)")
sys.path.insert(0, FREETNU + "/tools"); os.environ["FREETNU_EDITION"] = "minimal"
import build_rootfs as base, fetch_universe

LIBS = {"musl": "lib/ld-musl-x86_64.so.1", "libgcc": "usr/lib/libgcc_s.so.1"}
def words(p): return [n for l in open(p) for n in l.split("#")[0].split()]
def libs():
    idx = base.universe_index()
    for n, f in LIBS.items():
        d = open(os.path.join(base.UNIVERSE_OUT, idx[n]["Filename"]), "rb").read()
        with tarfile.open(fileobj=io.BytesIO(gzip.decompress(d) if d[:2] == b"\x1f\x8b" else d)) as t:
            m = t.getmember("files/" + f)
            while m.issym(): m = t.getmember(os.path.normpath(os.path.join(os.path.dirname(m.name), m.linkname)))
            to = f"{ROOT}/build/libs/{f}"; os.makedirs(os.path.dirname(to), exist_ok=True); open(to, "wb").write(t.extractfile(m).read()); print(to)

if __name__ == "__main__":
    # (protontnu lies beside the system on the stick: image/build.py, BESIDE)
    base.BASE_PKGS, base.OFFLINE_PKGS, base.SERVER_PKGS, base.LIVE_DESKTOP_PKGS = base.BASE_PKGS + list(LIBS), [], [], []
    base.DESKTOP_PKGS = [] if "--libs" in sys.argv else words(ROOT + "/image/packages.txt") + ["protontnu"]
    fetch_universe.main(); libs()

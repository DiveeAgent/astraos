#!/usr/bin/env python3
"""Fetches the packages of universev2 that astraOS is made of (image/packages.txt
and what they need) into the checkout of FreeTNU, and puts the two libraries that
the desktop is linked with into build/libs.

    python3 tools/universe.py [--libs]      --libs: only those two

ASTRA_ARCH=aarch64: those for 64-bit ARM, and the two into build/libs-aarch64.
"""
import io, gzip, os, sys, tarfile
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FREETNU = os.path.abspath(os.environ.get("FREETNU") or ROOT + "/freetnu")
if not os.path.isdir(FREETNU + "/tools"): sys.exit("there is no FreeTNU in " + FREETNU + " (docs/building.md)")
ARCH = os.environ.get("ASTRA_ARCH", "x86_64"); SUFFIX = "" if ARCH == "x86_64" else "-" + ARCH
sys.path[:0] = [FREETNU + "/tools", ROOT + "/image"]; os.environ.update(FREETNU_EDITION="minimal", FREETNU_ARCH=ARCH)
import build_rootfs as base, fetch_universe, packs

LIBS = {"musl": f"lib/ld-musl-{ARCH}.so.1", "libgcc": "usr/lib/libgcc_s.so.1"}
def libs():
    idx = base.universe_index()
    for n, f in LIBS.items():
        d = open(os.path.join(base.UNIVERSE_OUT, idx[n]["Filename"]), "rb").read()
        with tarfile.open(fileobj=io.BytesIO(gzip.decompress(d) if d[:2] == b"\x1f\x8b" else d)) as t:
            m = t.getmember("files/" + f)
            while m.issym(): m = t.getmember(os.path.normpath(os.path.join(os.path.dirname(m.name), m.linkname)))
            to = f"{ROOT}/build/libs{SUFFIX}/{f}"; os.makedirs(os.path.dirname(to), exist_ok=True); open(to, "wb").write(t.extractfile(m).read()); print(to)

if __name__ == "__main__":
    base.BASE_PKGS, base.OFFLINE_PKGS, base.SERVER_PKGS, base.LIVE_DESKTOP_PKGS = base.BASE_PKGS + list(LIBS), [], [], []
    base.DESKTOP_PKGS = [] if "--libs" in sys.argv else packs.names(ARCH) + packs.beside(ARCH)
    fetch_universe.main(); libs()

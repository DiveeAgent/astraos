#!/usr/bin/env python3
"""Starts astraOS from a stick that Ventoy has made, as many people do it.

    tools/ventoystick.sh FILE.iso STICK.img
    tools/tryventoy.py STICK.img PICTURES [--bios]

There is a picture every 15 seconds, and the serial line is left beside them. It ends
well only if the first page of the installer is there, with its button on the right.
"""
import os, shutil, sys, tempfile, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import tryiso

def page(p):
    """Is there the pink button of the first page?"""
    w, h, px = p
    if w < 700 or h < 600: return False # (Ventoy's own screens may be small)
    o = (int(h / 2 + 300 - 24 - 17) * w + int(w / 2 + 350 - 38 - 8)) * 3; r, g, b = px[o:o + 3]
    return r > 180 and g < 60 and b > 70

def main():
    a = sys.argv[1:]; stick, out = a[0], a[1]; os.makedirs(out, exist_ok=True); d = tempfile.mkdtemp(prefix="tryventoy")
    m = tryiso.Machine(d, ["-drive", f"if=none,id=v,file={stick},format=raw,snapshot=on", "-device", "usb-storage,drive=v,removable=on,bootindex=0"], None if "--bios" in a else tryiso.firmware()); there = False
    try:
        for n in range(1, 17):
            time.sleep(15)
            if m.p.poll() is not None: print("the machine has stopped"); break
            p = m.look(); print(f"{n:02}: {tryiso.save(p, f'{out}/{n:02}.png') >> 10} KiB", flush=True); there = page(p)
            if there: break
    finally: m.stop(); shutil.copyfile(d + "/serial.txt", out + "/serial.txt"); shutil.rmtree(d, ignore_errors=True)
    if not there: print(open(out + "/serial.txt", errors="replace").read()[-4000:]); sys.exit("it does not reach the installer: look at the last picture")
    print("the installer is there")

if __name__ == "__main__": main()

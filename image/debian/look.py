#!/usr/bin/env python3
"""Starts an image in a virtual machine and looks at it: look.py FILE.iso FOLDER [seconds]"""
import json, os, socket, subprocess, sys, time
iso, out = sys.argv[1:3]; secs = int(sys.argv[3]) if len(sys.argv) > 3 else 120; os.makedirs(out, exist_ok=True); q = out + "/q"
arm = os.uname().machine != "x86_64"; kvm = os.access("/dev/kvm", os.W_OK)
c = ["qemu-system-aarch64", "-machine", "virt", "-bios", "/usr/share/qemu-efi-aarch64/QEMU_EFI.fd", "-device", "virtio-gpu-pci", "-device", "qemu-xhci", "-device", "usb-kbd", "-device", "usb-tablet"] if arm else ["qemu-system-x86_64", "-machine", "q35", "-bios", "/usr/share/ovmf/OVMF.fd", "-vga", "std", "-device", "qemu-xhci", "-device", "usb-tablet"]
c += ["-cpu", "host" if kvm else "max", *(["-enable-kvm"] if kvm else []), "-smp", "4", "-m", "6G", "-display", "none", "-serial", f"file:{out}/serial.txt", "-qmp", f"unix:{q},server,nowait", "-drive", f"file={iso},format=raw,if=none,id=s,readonly=on", "-device", "usb-storage,drive=s,bootindex=1", "-nic", "user,model=virtio-net-pci"]
p = subprocess.Popen(c); t0 = time.time()
while not os.path.exists(q) and time.time() - t0 < 10: time.sleep(0.2)
s = socket.socket(socket.AF_UNIX); s.connect(q); f = s.makefile("rw")
def ask(x, **a):
    f.write(json.dumps({"execute": x, "arguments": a}) + "\n"); f.flush()
    while True:
        r = json.loads(f.readline())
        if "return" in r or "error" in r: return r
f.readline(); ask("qmp_capabilities"); last = 0
for at in [4, 7, 10, 14, 18, 22, 27, 33, 40, 50, 60, 80, 100, 120, 150, 200]:
    if at > secs: break
    time.sleep(max(0, t0 + at - time.time())); n = f"{out}/{at:03}.png"; ask("screendump", filename=os.path.abspath(n), format="png"); time.sleep(0.4); print(n, os.path.getsize(n) if os.path.exists(n) else "-", flush=True)
ask("quit"); p.wait(20); os.remove(q) if os.path.exists(q) else None
print(open(out + "/serial.txt", errors="replace").read()[-6000:])

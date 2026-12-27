#!/usr/bin/env python3
"""The disk of a computer with Windows, for tests: its partitions, an NTFS one
with files on it, and something that paints the screen blue in place of Windows.

    tools/windisk.py make DISK [GB]     a new disk image
    tools/windisk.py check DISK         are all files still there, and what they were?

Needs Linux, sudo, ntfs-3g, dosfstools and zig. The sums are kept in DISK.sums.
"""
import glob, hashlib, os, random, shutil, struct, subprocess, sys, tempfile, uuid, zlib
HERE = os.path.dirname(os.path.abspath(__file__)); MIB = 2048
def sh(*a, **k): return subprocess.run(a, check=True, stdin=subprocess.DEVNULL, **k)

def table(to, gb):
    n = gb * 10**9 // 512; last = n - 34; rec = 700 * MIB; r0 = (last - rec) // MIB * MIB; g = lambda s: uuid.UUID(s).bytes_le
    parts = [("c12a7328-f81f-11d2-ba4b-00a0c93ec93b", MIB, 100 * MIB, "EFI system partition", 1 << 63), ("e3c9e316-0b5c-4db8-817d-f92df00215ae", 101 * MIB, 16 * MIB, "Microsoft reserved partition", 1 << 63),
             ("ebd0a0a2-b9e5-4433-87c0-68b6b72699c7", 117 * MIB, r0 - 117 * MIB, "Basic data partition", 0), ("de94bba4-06d1-4d40-a16a-bfd50179d6ac", r0, rec, "", 1 << 63 | 1)]
    t = b"".join(g(k) + uuid.uuid4().bytes_le + struct.pack("<QQQ", a, a + l - 1, at) + nm.encode("utf-16-le").ljust(72, b"\0") for k, a, l, nm, at in parts).ljust(128 * 128, b"\0"); d = uuid.uuid4().bytes_le
    def head(me, other, tab): b = struct.pack("<8sIIIIQQQQ16sQIII", b"EFI PART", 0x10000, 92, 0, 0, me, other, 34, last, d, tab, 128, 128, zlib.crc32(t)); return (b[:16] + struct.pack("<I", zlib.crc32(b)) + b[20:]).ljust(512, b"\0")
    m = bytearray(512); m[446:462] = struct.pack("<8BII", 0, 0, 2, 0, 0xee, 255, 255, 255, 1, min(n - 1, 2**32 - 1)); m[510:] = b"\x55\xaa"
    with open(to, "wb") as f: f.truncate(n * 512); f.write(m); f.write(head(1, n - 1, 2)); f.write(t); f.seek((n - 33) * 512); f.write(t); f.write(head(n - 1, 1, n - 33))

class Open:
    """The partitions of an image as devices, and one of them as a folder."""
    def __init__(self, disk, part=None, how="rw"): self.disk, self.part, self.how = disk, part, how
    def __enter__(self):
        self.dev = sh("sudo", "losetup", "-fP", "--show", self.disk, capture_output=True, text=True).stdout.strip(); sh("sudo", "udevadm", "settle"); self.at = None
        if self.part: self.at = tempfile.mkdtemp(); sh("sudo", "mount", "-o", f"{self.how},uid={os.getuid()},gid={os.getgid()}", self.dev + self.part, self.at)
        return self
    def __exit__(self, *a):
        if self.at: sh("sudo", "umount", self.at); os.rmdir(self.at)
        sh("sudo", "losetup", "-d", self.dev)

def sums(at):
    o = {}
    for d, _, l in os.walk(at):
        for f in l: p = os.path.join(d, f); o[os.path.relpath(p, at)] = hashlib.sha256(open(p, "rb").read()).hexdigest()
    return o

def make(disk, gb):
    table(disk, gb)
    with Open(disk) as o: sh("sudo", "mkfs.vfat", "-F32", "-n", "SYSTEM", o.dev + "p1", stdout=subprocess.DEVNULL); [sh("sudo", "mkntfs", "-Q", "-F", "-L", n, o.dev + p, stdout=subprocess.DEVNULL) for p, n in (("p3", "Windows"), ("p4", "Recovery"))]
    efi = tempfile.mkdtemp(); f = efi + "/bootmgfw.efi"; sh("zig", "cc", "-target", "x86_64-uefi", "-O2", "-ffreestanding", "-fno-stack-protector", "-mno-red-zone", "-nostdlib", "-Wl,-e,EfiMain", "-o", f, HERE + "/windisk.c")
    with Open(disk, "p1") as o: b = o.at + "/EFI/Microsoft/Boot"; os.makedirs(b); shutil.copyfile(f, b + "/bootmgfw.efi"); os.makedirs(o.at + "/EFI/Boot"); shutil.copyfile(f, o.at + "/EFI/Boot/bootx64.efi"); a = sums(o.at)
    shutil.rmtree(efi); r = random.Random(7)
    with Open(disk, "p3") as o:
        s = o.at + "/Windows/System32"; os.makedirs(s); open(s + "/ntoskrnl.exe", "wb").write(r.randbytes(9 << 20))
        for i in range(400): d = f"{o.at}/Users/Someone/Folder {i % 20}"; os.makedirs(d, exist_ok=True); open(f"{d}/File {i} è.bin", "wb").write(r.randbytes(r.choice([0, 300, 5000, 70000, 3 << 20])))
        c = sums(o.at)
    open(disk + ".sums", "w").write("".join(f"{h} {p} {n}\n" for p, l in (("p1", a), ("p3", c)) for n, h in l.items())); print(f"{len(a) + len(c)} files")

def check(disk):
    want = {}; [want.setdefault(p, {}).__setitem__(n, h) for h, p, n in (l.rstrip("\n").split(" ", 2) for l in open(disk + ".sums"))]; bad = 0
    for p, l in want.items():
        with Open(disk, p, "ro") as o: have = sums(o.at)
        wrong = [n for n, h in l.items() if have.get(n) != h]; bad += len(wrong) + len(have.keys() - l.keys()); print(f"{p}: {len(l) - len(wrong)} of {len(l)} files as they were, {len(have.keys() - l.keys())} new", *wrong[:5])
    return bad
if __name__ == "__main__":
    if len(sys.argv) < 3: sys.exit(__doc__)
    if sys.argv[1] == "make": make(sys.argv[2], int((sys.argv[3:] or [80])[0]))
    else: sys.exit(1 if check(sys.argv[2]) else 0)

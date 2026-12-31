#!/usr/bin/env python3
"""Signs MyAstra or MeChat for Android as it comes from the runners (unsigned) and checks it.

    python3 tools/phone.py UNSIGNED.apk OUT
    python3 tools/phone.py UNSIGNED.aab OUT      for the Play Store

The one from the site (…-web-…) must not ask for what Play Protect blocks in
apps from a browser: then it is not signed. The full one is MyAstra-full-V.apk. MeChat is
known by its name inside, and never asks for any of it.
"""
import glob, os, re, subprocess, sys, zipfile
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); HOME = os.path.expanduser("~"); KEYS = os.environ.get("ASTRA_KEYS") or ROOT + "/keys"
def newest(p): l = sorted(glob.glob(p)); return l[-1] if l else sys.exit("not here: " + p)
def main():
    if len(sys.argv) != 3: sys.exit(__doc__)
    apk, out = sys.argv[1:]
    if apk.endswith(".aab"): return bundle(apk, out)
    t = newest(HOME + "/Library/Android/sdk/build-tools/*"); env = {**os.environ, "JAVA_HOME": os.environ.get("JAVA_HOME") or newest(HOME + "/Library/Java/JavaVirtualMachines/jdk-17*") + "/Contents/Home"}
    b = subprocess.run([t + "/aapt2", "dump", "badging", apk], check=True, capture_output=True, text=True).stdout; chat = "name='it.astraos.mechat'" in b.split("\n")[0]
    if "application-debuggable" in b: sys.exit("this one is only for trying out")
    v = open(ROOT + ("/phone/mechat" if chat else "/phone") + "/version.txt").read().strip(); os.makedirs(out, exist_ok=True); web = chat or "-web-" in os.path.basename(apk)
    if f"versionName='{v}'" not in b: sys.exit("this is not version " + v)
    if not web and "-full-" not in os.path.basename(apk): sys.exit("which of the two is it?")
    x = subprocess.run([t + "/aapt2", "dump", "xmltree", "--file", "AndroidManifest.xml", apk], check=True, capture_output=True, text=True).stdout; bad = sorted(set(re.findall(r"BIND_NOTIFICATION_LISTENER_SERVICE|BIND_ACCESSIBILITY_SERVICE|(?:READ|RECEIVE)_SMS", x)))
    if not chat and "it.astraos.my" not in x: sys.exit("this is not MyAstra")
    if chat and b"MIT OR Apache-2.0" not in zipfile.ZipFile(apk).read("assets/licences.txt"): sys.exit("the licences of the engine are missing")
    if web and bad: sys.exit("Play Protect would block it: " + ", ".join(bad))
    if not web and len(bad) != 2: sys.exit("the full one is not full")
    to = f"{out}/MeChat-{v}.apk" if chat else f"{out}/MyAstra-{'' if web else 'full-'}{v}.apk"; mid = to + ".aligned"
    subprocess.run([t + "/zipalign", "-f", "-P", "16", "4", apk, mid], check=True)
    subprocess.run([t + "/apksigner", "sign", "--ks", KEYS + "/astraos-android.jks", "--ks-key-alias", "myastra", "--ks-pass", "file:" + KEYS + "/astraos-android-pass.key", "--out", to, mid], check=True, env=env); os.remove(mid)
    r = subprocess.run([t + "/apksigner", "verify", "--verbose", "--print-certs", to], check=True, env=env, capture_output=True, text=True).stdout
    for l in r.split("\n"):
        if re.search(r"^Verifies|v[23] scheme|SHA-256 digest", l): print(l)
    b = subprocess.run([t + "/aapt2", "dump", "badging", to], capture_output=True, text=True).stdout; print(b.split("\n")[0]); print(to, os.path.getsize(to)); [os.remove(p) for p in glob.glob(to + ".idsig")]
def bundle(aab, out):
    """For the Play Store: looked at, and signed with the same key (jarsigner: a bundle has no other kind)."""
    j = os.environ.get("JAVA_HOME") or newest(HOME + "/Library/Java/JavaVirtualMachines/jdk-17*") + "/Contents/Home"; z = zipfile.ZipFile(aab); m = z.read("base/manifest/AndroidManifest.xml"); chat = b"it.astraos.mechat" in m; os.makedirs(out, exist_ok=True)
    v = open(ROOT + ("/phone/mechat" if chat else "/phone") + "/version.txt").read().strip(); bad = [x for x in ("REQUEST_INSTALL_PACKAGES", "REQUEST_IGNORE_BATTERY_OPTIMIZATIONS", "READ_CALL_LOG", "QUERY_ALL_PACKAGES", "BIND_ACCESSIBILITY_SERVICE", "_SMS") if x.encode() in m]
    if v.encode() not in m: sys.exit("this is not version " + v)
    if bad: sys.exit("the store would refuse it: " + ", ".join(bad))
    for n in z.namelist():
        if n.endswith(".so"):
            b = z.read(n); w = b[4] == 2; at = int.from_bytes(b[32:40] if w else b[28:32], "little"); size, many = (int.from_bytes(b[i:i + 2], "little") for i in ((54, 56) if w else (42, 44)))
            if any(int.from_bytes(b[at + i * size:at + i * size + 4], "little") == 1 and int.from_bytes(b[at + i * size + (48 if w else 28):at + i * size + (56 if w else 32)], "little") < 16384 for i in range(many)) and w: sys.exit(n + " is not laid out for pages of 16 KB")
    to = f"{out}/{'MeChat' if chat else 'MyAstra'}-{v}.aab"
    subprocess.run([j + "/bin/jarsigner", "-keystore", KEYS + "/astraos-android.jks", "-storepass:file", KEYS + "/astraos-android-pass.key", "-sigalg", "SHA256withRSA", "-digestalg", "SHA-256", "-signedjar", to, aab, "myastra"], check=True, stdout=subprocess.DEVNULL)
    r = subprocess.run([j + "/bin/jarsigner", "-verify", to], capture_output=True, text=True).stdout
    if "jar verified" not in r: sys.exit(r)
    print("verified", to, os.path.getsize(to))
if __name__ == "__main__": main()

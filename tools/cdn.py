#!/usr/bin/env python3
"""Puts the files of a version on the mirror too (assets/mirror.txt, a Zipline server).

    tools/cdn.py FILE...            every file under its own name; what is there already is left alone
    tools/cdn.py --there FILE...    only look

Computers ask GitHub what is new and believe only what is signed. The bundle itself they
take from the mirror when it has one of the right length, and go on from GitHub when the
mirror stops (astrad/src/update.rs). So the mirror can be late, slow or gone.

The token is made by the owner of the account (Zipline: the menu with one's name, "Copy
token"). It is read from CDN_TOKEN (a secret of the repository: .github/workflows/mirror.yml)
or, on a Mac, from the keychain, and is never shown:

    security add-generic-password -s astraos-cdn -a astraos -w
"""
import hashlib, http.client, json, os, subprocess, sys, time, urllib.parse
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RAW = os.environ.get("CDN_RAW") or open(ROOT + "/assets/mirror.txt").read().strip()
AT = urllib.parse.urlsplit(RAW)
PART = int(os.environ.get("CDN_PART") or 25_000_000)  # what the server and the network before it take at once
WHO = {"User-Agent": "astraOS-mirror"}

def line(): return (http.client.HTTPSConnection if AT.scheme == "https" else http.client.HTTPConnection)(AT.netloc, timeout=300)
def token():
    t = os.environ.get("CDN_TOKEN", "").strip()
    if not t and sys.platform == "darwin": t = subprocess.run(["security", "find-generic-password", "-s", "astraos-cdn", "-w"], capture_output=True, text=True).stdout.strip()
    return t or sys.exit("There is no token: see the beginning of tools/cdn.py")
def there(name):
    """How long the file is over there; None if it is not."""
    c = line(); c.request("GET", f"{AT.path}/{urllib.parse.quote(name)}", headers={**WHO, "Range": "bytes=0-0"}); r = c.getresponse(); n = r.getheader("Content-Range", ""); c.close()
    if r.status == 206 and n.rsplit("/", 1)[-1].isdigit(): return int(n.rsplit("/", 1)[-1])
    if r.status in (200, 404): return None if r.status == 404 else -1
    raise OSError(f"{AT.netloc} answered {r.status}")
def total(f):
    h = hashlib.sha256()
    for b in iter(lambda: f.read(1 << 20), b""): h.update(b)
    return h.hexdigest()
def same(path, name):
    c = line(); c.request("GET", f"{AT.path}/{urllib.parse.quote(name)}", headers=WHO); r = c.getresponse(); a = total(r); c.close()
    with open(path, "rb") as f: return r.status == 200 and a == total(f)
def send(path, name, size, key):
    """One part after the other; each answer has the word for the next."""
    word = {}; edge = "astraos" + os.urandom(12).hex()
    head = f'--{edge}\r\nContent-Disposition: form-data; name="file"; filename="{name}"\r\nContent-Type: application/octet-stream\r\n\r\n'.encode(); tail = f"\r\n--{edge}--\r\n".encode()
    with open(path, "rb") as f:
        for a in range(0, size, PART):
            b = f.read(PART); last = a + len(b) == size
            c = line(); c.request("POST", "/api/upload/partial", head + b + tail, {**WHO, "Authorization": key, "Content-Type": f"multipart/form-data; boundary={edge}", "Content-Range": f"bytes {a}-{a + len(b) - 1}/{size}",
                "x-zipline-format": "name", "x-zipline-deletes-at": "never", "x-zipline-p-filename": urllib.parse.quote(name), "x-zipline-p-content-type": "application/octet-stream", "x-zipline-p-lastchunk": "true" if last else "false", "x-zipline-p-content-length": str(size), **word})
            r = c.getresponse(); t = r.read(); c.close()
            try: j = json.loads(t)
            except ValueError: j = {}
            if r.status != 200: raise OSError(f"{r.status} {j.get('error') or ''}".strip())
            # (older servers call the word an identifier)
            if j.get("partialToken"): word = {"x-zipline-p-token": j["partialToken"]}
            elif j.get("partialIdentifier"): word = {"x-zipline-p-identifier": j["partialIdentifier"]}
            elif not last: raise OSError("the server does not say how to go on")
            print(f"\r{name}: {(a + len(b)) * 100 // size} %", end="" if sys.stdout.isatty() and not last else "\n", flush=True)
def put(path):
    name = os.path.basename(path); size = os.path.getsize(path); n = there(name)
    if n is not None:
        print(f"{name}: is there already" if n == size else f"{name}: another one is there, of {n} bytes instead of {size}: delete it on the server first"); return n == size
    key = token()
    for again in range(3):
        try: send(path, name, size, key); break
        except (OSError, http.client.HTTPException) as e:
            print(f"{name}: {e}")
            if again == 2 or str(e).startswith(("401", "403")): return False
            time.sleep(20 * (again + 1))
    # the parts are put together after the last one has come
    for _ in range(120):
        if there(name) == size: break
        time.sleep(5)
    else: print(f"{name}: sent, but it does not appear"); return False
    ok = same(path, name); print(f"{name}: {'is there' if ok else 'is there, but it is not the same file: delete it on the server'}"); return ok
def main():
    a = sys.argv[1:]
    if not a or a[0] in ("-h", "--help"): print(__doc__); return
    if a[0] == "--there":
        for p in a[1:]: print(f"{os.path.basename(p)}: {there(os.path.basename(p))}")
        return
    sys.exit(not all([put(p) for p in a]))
if __name__ == "__main__": main()

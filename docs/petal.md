# PetalDrop, on the wire

Files and words from one device to another. The same everywhere: on the web
(`petal.astraos.it`), in the system and on the phone.

## Finding each other

A line (WebSocket) to `petal.<domain>/api/petal?name=…&kind=…&key=…[&room=123456]`.
`kind` is `computer`, `phone`, `tablet` or `web`; `key` is a P-256 public key made for
this line (raw, 65 bytes, base64url). Whoever is behind the same address is together;
with a `room` of six digits, those who typed the same ones. A person's own devices also
meet on `/api/live`, with the same messages.

The server says `{"t":"who","me":ID,"now":MS,"all":[{id,name,kind,key}]}` each time somebody comes
or goes. What is sent as `{"to":ID,…}` arrives as `{"from":ID,…}`. `{"t":"away","who":ID}`:
there is nobody of that name any more.

## Keys

`s = ECDH(mine, theirs)`. For a drop named `x` (8 bytes, hex) from A to B:

    key = HKDF-SHA256(ikm s, salt 32 zeros, info "petal " + x + " " + A.key + " " + B.key, 32 bytes)

AES-256-GCM. The labels (additional data) are below.

## A drop

| from | message | meaning |
|---|---|---|
| A | `offer {x, hide, what}` | `hide` = SHA-256 of 16 random bytes `a`; `what` = nonce(12) + sealed JSON, label `what`: `{files:[{name,size,type}], text}` |
| B | `ring {x, n}` | it rings; `n` = 16 random bytes `b` |
| A | `say {x, n}` | `n` = `a`: B checks it against `hide` |
| B | `yes {x}` or `no {x}` | |
| A | bytes | see below |
| B | `got {x, n}` | so many bytes have come (at least every MiB) |
| B | `done {x}` | everything is here |
| both | `stop {x}` | it ends here |

**The number.** Both show the same four digits: the first 4 bytes (big endian) of
SHA-256(`"petal number"` + A.key + B.key + a + b), modulo 10000. If a server in the middle
had put its own keys there, the numbers would differ: since `a` is promised before `b` is
known, and `b` is chosen before `a` is shown, it has one try in ten thousand.

**Bytes.** To the server: 16 bytes with the name of the receiver (from the server: of the
sender), then the frame: `x` (8), file (u32), piece (u64), sealed piece of at most 64 KiB.
Numbers are big endian; nonce = file + piece, label `file`. An empty file has no pieces.
A never has more than 8 MiB on the way that B has not confirmed.

**Directly.** If both can, the frames (without the 16 bytes) go from device to device and
not through us: `rtc {x, sdp}` / `rtc {x, ice}` (sealed like `what`, label `rtc`) open a
WebRTC channel named `petal`. No other server is asked. If it is not open after 2.5
seconds, the frames take the line.

**In the same house.** Computers with astraOS and phones with MyAstra do it without WebRTC:
`yes` also has `near`, sealed like `what` with the label `near`: `{addrs, port}`, where B
listens. A connects to one of them (only addresses of a house's own network), sends `x`
(8 bytes) and HMAC-SHA256(key, "here") (32 bytes), and then the frames without `x`, each
after its length (u32). If that does not work within 1.5 seconds, the frames take the line.

**One's own devices.** On `/api/live` the `offer` also has `sign` = HMAC-SHA256(P,
x + " " + A.key + " " + B.key) with P = HKDF(the account's key, "astra petal"). The server
does not have that key: so it is really one's own device, and B takes the drop without
asking. `/api/live?key=…` says a key made for this line; without it, the one the device
gave when it signed in is used.

## By link

`POST /api/drop?hours=24` with a closed file, answer `{id, end}`. The link is
`https://petal.<domain>/#ID.KEY`: what follows `#` is not sent by browsers, so the server
never has the key. Contents: `PETAL1`, u32 length, sealed JSON as in `what` (label `what`), then the
pieces, each u32 length + sealed (nonce file + piece, label `file`). KEY = 32 bytes, base64url;
the JSON's nonce is 12 bytes of 0xff.

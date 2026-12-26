#!/usr/bin/env python3
"""A small mail server for trying things: IMAP and SMTP on this computer only.
server.py IMAP_PORT SMTP_PORT [CERT KEY]   (with a certificate: IMAP is TLS from
the first letter, SMTP by STARTTLS). Everyone enters with the password "prova"."""
import base64, os, re, socketserver, ssl, sys, threading, time
from email import message_from_bytes, policy
from email.message import EmailMessage
from email.utils import format_datetime
import datetime
CTX = None
if len(sys.argv) > 4: CTX = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER); CTX.load_cert_chain(sys.argv[3], sys.argv[4])
BOX = {k: [] for k in ['INBOX', 'Drafts', 'Sent', 'Trash', 'Spam', 'Citt&AOA-', 'Lavoro', 'Lavoro/Fatture']}; NEXT = [1]; LOCK = threading.Lock()
FLAG = {'Drafts': '\\Drafts', 'Sent': '\\Sent', 'Trash': '\\Trash', 'Spam': '\\Junk'}
def put(box, raw, flags=(), when=None):
    BOX[box].append({'uid': NEXT[0], 'flags': set(flags), 'raw': raw, 'when': when or time.time()}); NEXT[0] += 1
def mail(frm, subj, text, html=None, files=(), ago=0, flags=(), box='INBOX', to='Alex <alex@prova.test>'):
    m = EmailMessage(policy=policy.SMTP); m['From'] = frm; m['To'] = to; m['Subject'] = subj; t = time.time() - ago; m['Date'] = format_datetime(datetime.datetime.fromtimestamp(t, datetime.timezone.utc)); m['Message-ID'] = f'<{NEXT[0]}@prova.test>'; m.set_content(text)
    if html: m.add_alternative(html, subtype='html')
    for n, k, d in files: a, b = k.split('/'); m.add_attachment(d, maintype=a, subtype=b, filename=n)
    put(box, m.as_bytes(), flags, t)
PNG = base64.b64decode('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==')
mail('Biblioteca Comunale <avvisi@biblioteca.test>', 'Il prestito scade venerdì', 'Il libro «Il barone rampante» scade venerdì.\n\nPer rinnovarlo: https://biblioteca.test/rinnova?id=4.\n\nGrazie!', ago=86400 * 3, flags=['\\Seen'])
mail('"Rossi, Anna" <anna@prova.test>', 'Foto del weekend 🌊', 'Ecco le foto! Che bella giornata al mare.\nCi sentiamo stasera?\n\nAnna\n\n> Le hai poi scaricate?\n> Fammi sapere', files=[('Città al tramonto.png', 'image/png', PNG), ('programma.pdf', 'application/pdf', b'%PDF-1.4 prova')], ago=86400 + 900)
mail('Teatro Verdi <newsletter@teatro.test>', 'La nuova stagione è qui', 'Apri nel browser', '<html><head><style>p{color:red}</style><title>x</title></head><body><div style="display:none">nascosto</div><h1>La nuova stagione &egrave; qui</h1><p>Sette spettacoli, <b>due prime</b> e un <a href="https://teatro.test/cartellone">cartellone</a> pieno di sorprese.</p><img src="https://teatro.test/locandina.jpg" width="600" height="300" alt="Locandina"><ul><li>Il giardino dei ciliegi</li><li>Le nozze di Figaro</li></ul><blockquote>Un teatro per tutti</blockquote><hr><img src="https://spia.test/p.gif" width="1" height="1"><p>Se non vuoi pi&ugrave; riceverla, <a href="https://teatro.test/via">esci dalla lista</a>.</p></body></html>', ago=7200)
mail('Marco Bianchi <marco@prova.test>', 'Cena sabato?', 'Ciao! Sabato alle 20 da me?\nPorta il dolce :)\n\nMarco', ago=600)
mail('Alex <alex@prova.test>', 'Re: Orario del treno', 'Arrivo alle 18:42.', box='Sent', to='marco@prova.test', ago=90000, flags=['\\Seen'])
class Imap(socketserver.StreamRequestHandler):
    def setup(self):
        if CTX: self.request = CTX.wrap_socket(self.request, server_side=True)
        super().setup()
    def out(self, s): self.wfile.write(s if isinstance(s, bytes) else (s + '\r\n').encode())
    def pick(self, s, uid):
        b = BOX[self.box]; top = (b[-1]['uid'] if uid else len(b)) if b else 0; o = []
        for i, m in enumerate(b):
            k = m['uid'] if uid else i + 1
            for r in s.split(','):
                a, _, z = r.partition(':'); a = top if a == '*' else int(a); z = a if not _ else top if z == '*' else int(z)
                if min(a, z) <= k <= max(a, z): o.append((i + 1, m)); break
        return o
    def handle(self):
        self.box = None; self.out('* OK pronto'); ok = False
        while True:
            l = self.rfile.readline()
            if not l: return
            l = l.rstrip(b'\r\n'); lit = None
            m = re.search(rb'\{(\d+)\}$', l)
            if m: self.out('+ avanti'); lit = self.rfile.read(int(m[1])); self.rfile.readline(); l = l[:m.start()].rstrip()
            t, _, c = l.decode('utf-8', 'replace').partition(' '); w = c.split(' '); k = w[0].upper(); uid = k == 'UID'
            if uid: w = w[1:]; k = w[0].upper()
            arg = [a or b for a, b in re.findall(r'"((?:[^"\\]|\\.)*)"|([^\s"]+)', c)][1:]
            with LOCK:
                if k == 'CAPABILITY': self.out('* CAPABILITY IMAP4rev1 AUTH=PLAIN SASL-IR UIDPLUS MOVE')
                elif k == 'LOGOUT': self.out('* BYE ciao'); self.out(f'{t} OK'); return
                elif k == 'AUTHENTICATE':
                    _, u, p = base64.b64decode(w[2]).decode().split('\0')
                    if p != 'prova': self.out(f'{t} NO [AUTHENTICATIONFAILED] Authentication failed.'); continue
                    ok = True
                elif k == 'NOOP': pass
                elif not ok: self.out(f'{t} NO prima entra'); continue
                elif k == 'LIST':
                    for b in BOX: self.out(f'* LIST (\\HasNoChildren{" " + FLAG[b] if b in FLAG else ""}) "/" "{b}"')
                elif k == 'STATUS': self.out(f'* STATUS "{arg[0]}" (UNSEEN {sum(1 for m in BOX[arg[0]] if chr(92) + "Seen" not in m["flags"])})')
                elif k == 'SELECT':
                    if arg[0] not in BOX: self.out(f'{t} NO [NONEXISTENT] Mailbox non trovata'); continue
                    self.box = arg[0]; self.out(f'* {len(BOX[self.box])} EXISTS'); self.out(f'* OK [UIDVALIDITY 7] ok'); self.out(f'* OK [UIDNEXT {NEXT[0]}] ok')
                elif k == 'FETCH':
                    for i, m in self.pick(w[1], uid):
                        self.out(f'* {i} FETCH (UID {m["uid"]} FLAGS ({" ".join(sorted(m["flags"]))}) RFC822.SIZE {len(m["raw"])} INTERNALDATE "{time.strftime("%d-%b-%Y %H:%M:%S +0000", time.gmtime(m["when"]))}"'.encode())
                        if 'BODY.PEEK[]' in c: self.out(b' BODY[] {%d}\r\n' % len(m['raw']) + m['raw'])
                        elif 'HEADER.FIELDS' in c:
                            h, _, b = m['raw'].partition(b'\r\n\r\n'); keep = []; on = False
                            for x in h.split(b'\r\n'):
                                if not x[:1].isspace(): on = x.split(b':')[0].decode().upper() in c.upper()
                                if on: keep.append(x)
                            h = b'\r\n'.join(keep) + b'\r\n\r\n'; b = b[:2500]; self.out(b' BODY[HEADER.FIELDS (FROM TO)] {%d}\r\n' % len(h) + h + b' BODY[TEXT]<0> {%d}\r\n' % len(b) + b)
                        self.out(')')
                elif k == 'STORE':
                    f = set(re.findall(r'\\\w+', c))
                    for i, m in self.pick(w[1], uid): m['flags'] = m['flags'] | f if '+FLAGS' in c else m['flags'] - f
                elif k in ('MOVE', 'COPY'):
                    to = arg[-1]
                    if to not in BOX: self.out(f'{t} NO [TRYCREATE] non esiste'); continue
                    for i, m in self.pick(w[1], uid): put(to, m['raw'], m['flags'], m['when']); k == 'MOVE' and BOX[self.box].remove(m)
                elif k == 'EXPUNGE': BOX[self.box] = [m for m in BOX[self.box] if '\\Deleted' not in m['flags']]
                elif k == 'SEARCH': q = (lit.decode() if lit else arg[-1]).lower(); self.out('* SEARCH ' + ' '.join(str(m['uid']) for m in BOX[self.box] if q in str(message_from_bytes(m['raw'], policy=policy.default)['subject']).lower() + str(message_from_bytes(m['raw'], policy=policy.default).get_body(('plain',)).get_content()).lower()))
                elif k == 'APPEND': put(arg[0], lit, re.findall(r'\\\w+', c))
                elif k == 'CREATE': BOX[arg[0]] = []
                else: self.out(f'{t} BAD cosa?'); continue
            self.out(f'{t} OK fatto')
class Smtp(socketserver.StreamRequestHandler):
    def out(self, s): self.wfile.write((s + '\r\n').encode()); self.wfile.flush()
    def handle(self):
        self.out('220 prova'); ok = False; to = []
        while True:
            l = self.rfile.readline().decode('utf-8', 'replace').strip()
            if not l: return
            u = l.upper()
            if u.startswith('EHLO'): self.out('250-prova'); (CTX and not isinstance(self.request, ssl.SSLSocket)) and self.out('250-STARTTLS'); self.out('250-SIZE 30000000'); self.out('250 AUTH PLAIN LOGIN')
            elif u == 'STARTTLS': self.out('220 vai'); self.request = CTX.wrap_socket(self.request, server_side=True); self.rfile = self.request.makefile('rb'); self.wfile = self.request.makefile('wb')
            elif u.startswith('AUTH PLAIN'): ok = base64.b64decode(l.split()[2]).decode().split('\0')[2] == 'prova'; self.out('235 bene' if ok else '535 5.7.8 Username and Password not accepted')
            elif not ok: self.out('530 prima entra')
            elif u.startswith('MAIL'): to = []; self.out('250 ok')
            elif u.startswith('RCPT'): a = re.search('<(.*)>', l)[1]; to.append(a); self.out('550 nessuno con questo nome' if a.startswith('nessuno') else '250 ok')
            elif u == 'DATA':
                self.out('354 dimmi'); d = b''
                while True:
                    x = self.rfile.readline()
                    if x == b'.\r\n': break
                    d += x[1:] if x.startswith(b'.') else x
                with LOCK: put('INBOX', d)
                self.out('250 preso')
            elif u == 'QUIT': self.out('221 ciao'); return
            else: self.out('500 cosa?')
class S(socketserver.ThreadingTCPServer): allow_reuse_address = True; daemon_threads = True
S.handle_error = lambda *a: None
threading.Thread(target=S(('127.0.0.1', int(sys.argv[2])), Smtp).serve_forever, daemon=True).start()
print('pronto', flush=True); S(('127.0.0.1', int(sys.argv[1])), Imap).serve_forever()

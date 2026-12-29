import math, os, sys
OUT=sys.argv[1]
G='<linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop stop-color="white" stop-opacity="0.98"/><stop offset="1" stop-color="white" stop-opacity="0.66"/></linearGradient>'
H='<linearGradient id="h" x1="0" y1="0" x2="0" y2="1"><stop stop-color="white" stop-opacity="0.62"/><stop offset="1" stop-color="white" stop-opacity="0.34"/></linearGradient>'
# How large the drawing is on its tile. The pack keeps to 65-76 % of the
# width; what is drawn wider than that is brought back, each by its own.
SIZE=dict(app=.93,archive=.89,books=.89,chess=.88,code=.88,disks=.87,drawing=.89,editor=.91,feedback=.88,fonts=.88,games=.84,home=.88,keys=.89,
  preview=.90,reminders=.90,stickies=.93,screenshot=.88,translate=.87,update=.89,voice=.90,miria=.92)
def svg(name,bg,body,defs=''):
    k=SIZE.get(name,1)
    if k!=1: body=f'<g transform="translate({171.52*(1-k):.2f} {171.52*(1-k):.2f}) scale({k})">{body}</g>'
    b=f'<rect width="343.04" height="343.04" rx="120" fill="{bg}"/>'
    open(f'{OUT}/{name}.svg','w').write(f'<svg width="344" height="344" viewBox="0 0 344 344" fill="none" xmlns="http://www.w3.org/2000/svg">\n{b}\n{body}\n<defs>\n{G}\n{H}\n{defs}\n</defs>\n</svg>\n')
def rr(x,y,w,h,r,f='url(#g)',extra=''): return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" fill="{f}" {extra}/>'
def ci(x,y,r,f='url(#g)',extra=''): return f'<circle cx="{x}" cy="{y}" r="{r}" fill="{f}" {extra}/>'
def pa(d,f='url(#g)',extra=''): return f'<path d="{d}" fill="{f}" {extra}/>'
def st(d,w,c='white',extra=''): return f'<path d="{d}" stroke="{c}" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round" {extra}/>'
U='gradientUnits="userSpaceOnUse"'
def lg(i,y0,y1,a=0.98,b=0.66,x0=0,x1=0): return f'<linearGradient id="{i}" x1="{x0}" y1="{y0}" x2="{x1}" y2="{y1}" {U}><stop stop-color="white" stop-opacity="{a}"/><stop offset="1" stop-color="white" stop-opacity="{b}"/></linearGradient>'

# activity: a heartbeat from edge to edge over its own past
svg('activity','#0FC765',
  st('M-10 214 L70 214 L108 150 L150 262 L204 176 L228 214 L354 214',26,'url(#p2)')+
  st('M56 178 H100 L138 92 L194 256 L230 178 H287',29,'url(#p1)'), lg('p1',70,280)+lg('p2',140,270,0.34,0.2))
# app: a box one sees from above
svg('app','#8B95B0',
  pa('M171.5 46 L281 104 Q290 109 281 114 L180 168 Q171.5 172.500 163 168 L62 114 Q53 109 62 104 Z','white','stroke="white" stroke-width="14" stroke-linejoin="round"')+
  pa('M54 136 L154 189 Q162 193.500 162 203 V296 Q162 303 155 299 L62 249 Q52 243.500 52 232 V139 Z','white','fill-opacity="0.78" stroke="white" stroke-opacity="0" ')+
  pa('M289 136 L189 189 Q181 193.500 181 203 V296 Q181 303 188 299 L281 249 Q291 243.500 291 232 V139 Z','white','fill-opacity="0.56"'))
# archive: a box with its lid
svg('archive','#BC8A4E', rr(62,120,219,166,30)+rr(40,64,263,76,26,'white')+rr(127,170,89,28,14,'#BC8A4E'))
# books: open, one page in the light
svg('books','#FF5A47',
  pa('M171.5 96 C146 72 108 64 60 66 Q38 67 38 90 V238 Q38 260 60 260 C106 259 146 268 171.5 288 Z','white')+
  pa('M171.5 96 C197 72 235 64 283 66 Q305 67 305 90 V238 Q305 260 283 260 C237 259 197 268 171.5 288 Z','url(#r)'), lg('r',70,288,0.8,0.5))
# chess: a pawn, and the one behind it
def pawn(x,y,k,f):
    t=f'transform="translate({x} {y}) scale({k})"'
    return f'<g {t} {f}><circle cx="0" cy="-86" r="50"/><rect x="-58" y="-44" width="116" height="30" rx="15"/><path d="M-32 -6 H32 C36 44 52 72 76 92 Q86 100 80 108 H-80 Q-86 100 -76 92 C-52 72 -36 44 -32 -6 Z"/><rect x="-98" y="100" width="196" height="42" rx="20"/></g>'
svg('chess','#3E4A61', pawn(236,176,0.80,'fill="white" fill-opacity="0.38"')+'<g fill="url(#cp)">'+pawn(142,172,0.92,'')+'</g>', lg('cp',-140,150,1,0.72))
# code: thick brackets, the stroke in between in front
svg('code','url(#bg)', st('M104 98 L36 171.500 L104 245',36,'url(#c1)')+st('M239 98 L307 171.500 L239 245',36,'url(#c1)')+st('M200 68 L143 275',36,'white'),
  '<linearGradient id="bg" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#7B6BFF"/><stop offset="1" stop-color="#5A46F5"/></linearGradient>'+lg('c1',90,255,0.95,0.6))
# disks: the drive, opened
svg('disks','#66738F', rr(56,34,231,276,42)+ci(171.5,146,88,'#66738F','fill-opacity="0.55"')+ci(171.5,146,30,'white')+ci(171.5,146,11,'#66738F')+st('M250 266 L196 178',22,'white')+ci(250,266,20,'white')+rr(82,268,86,16,8,'#66738F','fill-opacity="0.6"'))
# drawing: a pencil and what it has drawn
svg('drawing','#CB3BFF', st('M44 262 C78 196 118 306 158 262 S222 224 300 282',24,'white','stroke-opacity="0.42"')+
  '<g transform="translate(186 150) rotate(45)">'+rr(-34,-150,68,52,18,'white')+pa('M-34 -88 H34 V74 H-34 Z')+pa('M-34 82 H34 L9 134 Q0 150 -9 134 Z','white')+'</g>')
# editor: letters and where one writes
F='font-family="Poppins" font-weight="600"'
svg('editor','#141416', '<text x="34" y="238" font-size="190" letter-spacing="-9" fill="url(#t)" '+F+'>Aa</text>'+rr(288,78,17,188,8.5,'#FF0084'), lg('t',90,250,1,0.7))
# feedback: a word, large
svg('feedback','#8A55F7', pa('M120 58 H224 Q312 58 312 146 V156 Q312 244 224 244 H166 L104 292 Q88 304 88 284 V238 Q32 222 32 156 V146 Q32 58 120 58 Z')+''.join(ci(x,151,19,'#8A55F7') for x in (109,172,235)))
# fonts
svg('fonts','white', '<text x="30" y="262" font-size="262" letter-spacing="-8" fill="#111" '+F+'>F</text><text x="180" y="262" font-size="262" fill="#FF0084" '+F+'>f</text>')
# games: a pad that fills the hands
svg('games','#FF3F87', pa('M104 88 H239 C288 88 306 130 316 186 C326 242 312 272 282 272 C252 272 240 226 214 226 H129 C103 226 91 272 61 272 C31 272 17 242 27 186 C37 130 55 88 104 88 Z')+
  rr(68,146,72,24,12,'#FF3F87')+rr(92,122,24,72,12,'#FF3F87')+ci(222,176,15,'#FF3F87')+ci(258,140,15,'#FF3F87'))
# home: roof over the walls
svg('home','#FFA512', pa('M74 150 H269 V250 Q269 288 231 288 H112 Q74 288 74 250 Z')+pa('M152 56 Q171.500 38 191 56 L306 160 Q318 172 308 184 Q297 196 283 184 L171.500 84 L60 184 Q46 196 35 184 Q25 172 37 160 Z','white','stroke="white" stroke-width="10" stroke-linejoin="round"')+pa('M136 288 V226 Q136 192 171.500 192 Q207 192 207 226 V288 Z','#FFA512'))
# keys
svg('keys','#F0AE00', '<g transform="translate(171.500 171.500) rotate(45)">'+pa('M-24 0 H24 V150 Q24 166 8 166 H-8 Q-24 166 -24 150 Z')+rr(8,74,52,28,12)+rr(8,116,42,28,12)+f'<path fill-rule="evenodd" d="M0 -166 A84 84 0 1 1 0 2 A84 84 0 1 1 0 -166 Z M0 -128 A27 27 0 1 0 0 -74 A27 27 0 1 0 0 -128 Z" fill="white"/></g>')
# maps: roads, and the place
svg('maps','#1FC16B', '<g clip-path="url(#c)">'+st('M-20 250 C80 214 150 300 364 190',46,'white','stroke-opacity="0.34"')+st('M96 -20 C70 120 150 180 128 364',34,'white','stroke-opacity="0.22"')+pa('M230 -10 H360 V110 H280 Q230 110 230 60 Z','#5BE0FF','fill-opacity="0.65"')+'</g>'+
  '<path transform="translate(18.87 18.87) scale(0.89)" fill-rule="evenodd" d="M171.500 32 C230 32 272 76 272 130 C272 200 206 246 183 286 Q171.500 304 160 286 C137 246 71 200 71 130 C71 76 113 32 171.500 32 Z M171.500 88 A42 42 0 1 0 171.500 172 A42 42 0 1 0 171.500 88 Z" fill="url(#g)"/>','<clipPath id="c"><rect width="343.04" height="343.04" rx="120"/></clipPath>')
# preview: a picture under the glass
svg('preview','#12A5F0', '<g transform="translate(-2 -10)">'+rr(34,62,240,190,34)+'<g clip-path="url(#f)">'+ci(96,116,22,'#12A5F0','fill-opacity="0.8"')+pa('M34 262 L122 154 Q132 143 143 154 L250 262 Z','#12A5F0','fill-opacity="0.62"')+pa('M150 262 L206 188 Q214 178 223 188 L300 262 Z','#12A5F0','fill-opacity="0.85"')+'</g>'+st('M268 262 L290 286',30,'white')+ci(222,214,60,'#12A5F0','fill-opacity="0.45"')+f'<circle cx="222" cy="214" r="62" stroke="white" stroke-width="22"/>'+'</g>','<clipPath id="f"><rect x="34" y="62" width="240" height="190" rx="34"/></clipPath>')
# reminders: three things, one done
R='#FF7112'
svg('reminders',R, ''.join(rr(128,y,178,34,17,'white',f'fill-opacity="{o}"') for y,o in ((67,1),(154.5,0.8),(242,0.6)))+ci(68,84,34,'white')+st('M52 85 L64 97 L85 73',11,R)+f'<circle cx="68" cy="171.5" r="28" stroke="white" stroke-opacity="0.85" stroke-width="12"/><circle cx="68" cy="259" r="28" stroke="white" stroke-opacity="0.65" stroke-width="12"/>')
# screenshot
svg('screenshot','#00AFC1', ''.join(st(d,30,'url(#s1)') for d in ('M50 118 V92 Q50 50 92 50 H118','M225 50 H251 Q293 50 293 92 V118','M293 225 V251 Q293 293 251 293 H225','M118 293 H92 Q50 293 50 251 V225'))+ci(171.5,171.5,72), lg('s1',50,293,1,0.72))
# stickies: two little sheets, the one in front with a corner that comes off
svg('stickies','#5A54E8', '<g transform="rotate(-11 171.5 171.5)">'+rr(58,58,196,196,34,'#FF8CC3')+'</g><g transform="rotate(5 171.5 171.5)">'+pa('M92 126 Q92 92 126 92 H254 Q288 92 288 126 V216 L216 288 H126 Q92 288 92 254 Z','#FFE169')+pa('M288 216 L216 288 V246 Q216 216 246 216 Z','#F2B91D')+st('M128 142 H250 M128 178 H250 M128 214 H184',15,'#8A6400','stroke-opacity="0.55"')+'</g>')
# translate: two voices
T='#2F6BFF'
svg('translate',T, rr(146,130,170,164,46,'white','fill-opacity="0.45"')+st('M192 186 H272 M232 164 V186 M256 188 C246 226 222 250 192 262 M208 188 C218 226 244 250 272 262',15,'white')+rr(28,44,170,164,46,'white')+f'<text x="66" y="178" font-size="146" fill="{T}" {F}>A</text>')
# update: once around
a=math.radians
def pt(d,r=104): return f'{171.5+r*math.cos(a(d)):.1f} {171.5+r*math.sin(a(d)):.1f}'
svg('update','url(#ub)', f'<path d="M{pt(24,110)} A110 110 0 1 1 {pt(-52,110)}" stroke="url(#u)" stroke-width="34" stroke-linecap="round"/>'+f'<path transform="translate({pt(-46,110)}) rotate(44)" d="M-14 -46 Q-14 -60 -1 -53 L70 -8 Q82 0 70 8 L-1 53 Q-14 60 -14 46 Z" fill="white" stroke="white" stroke-width="6" stroke-linejoin="round"/>'+pa('M171.500 104 Q186 104 186 119 V176 H203 Q221 176 209 190 L182 222 Q171.500 233 161 222 L134 190 Q122 176 140 176 H157 V119 Q157 104 171.500 104 Z','white'),
  lg('u',60,280,1,0.66)+'<linearGradient id="ub" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#3FA2FF"/><stop offset="1" stop-color="#1D5CFF"/></linearGradient>')
# voice: what a voice looks like
hs=[58,118,196,262,168,226,104,52]; w=22; s=(272-w)/(len(hs)-1)
svg('voice','#FF2E55', ''.join(rr(round(35.5+i*s,1),round(171.5-h/2,1),w,h,11,'white' if i in(2,3,4,5) else 'url(#h2)') for i,h in enumerate(hs)), lg('h2',100,240,0.85,0.6))
# miria: her circle
svg('miria','url(#mb)', ci(171.5,171.5,132,'white')+'<g clip-path="url(#mc)">'+''.join(pa(d,c,f'fill-opacity="{o}"') for d,c,o in (
  ('M30 171.500 C70 171.500 84 84 122 84 S178 258 222 258 S276 171.500 316 171.500 C276 171.500 262 118 222 118 S164 224 122 224 S70 171.500 30 171.500 Z','#FF1E90',0.92),
  ('M30 171.500 C66 171.500 92 238 132 238 S184 96 224 96 S282 171.500 316 171.500 C282 171.500 262 212 224 212 S172 128 132 128 S66 171.500 30 171.500 Z','#5B4BFF',0.86),
  ('M30 171.500 C80 171.500 108 118 152 118 S206 226 246 226 S290 171.500 316 171.500 C290 171.500 280 150 246 150 S196 200 152 200 S80 171.500 30 171.500 Z','#19C8FF',0.8)))+'</g>',
  '<clipPath id="mc"><circle cx="171.5" cy="171.5" r="132"/></clipPath><linearGradient id="mb" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#FF2D9B"/><stop offset="1" stop-color="#6A3CFF"/></linearGradient>')
# terminal: a prompt that waits, the one before it behind, and the place where one writes
svg('terminal','url(#tb)', st('M122 104 L190 171.500 L122 239',30,'white','stroke-opacity="0.20"')+st('M62 104 L130 171.500 L62 239',34,'url(#tp)')+rr(196,222,96,34,17,'#3DDC97'),
  lg('tp',88,256,1,0.72)+'<linearGradient id="tb" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#2B303B"/><stop offset="1" stop-color="#1A1D24"/></linearGradient>')
# petal: a cherry flower, and the petal that goes to somebody else
P='M171.500 158 C132 128 124 84 146 46 Q150 39 157 44 L171.500 57 L186 44 Q193 39 197 46 C219 84 211 128 171.500 158 Z'
svg('petal','url(#pb)', ''.join(f'<g transform="rotate({a} 171.500 176)">'+pa(P,'url(#pp)')+'</g>' for a in (0,144,216,288))+'<g transform="translate(20 -8) rotate(80 171.500 176)">'+pa(P,'white')+'</g>'+ci(171.5,176,13,'#FF2E97'),
  lg('pp',40,160,0.9,0.6)+'<linearGradient id="pb" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#FF7DBD"/><stop offset="1" stop-color="#FF1286"/></linearGradient>')
# myastra: the letter of the house, as on the phone
svg('myastra','url(#ab)', '<g transform="translate(74 31.6) scale(0.845)"><path d="M0 164.8C0 142.4 4.4 122.533 13.2 105.2C22.2667 87.8667 34.4 74.5333 49.6 65.2C65.0667 55.8667 82.2667 51.2 101.2 51.2C117.733 51.2 132.133 54.5333 144.4 61.2C156.933 67.8667 166.933 76.2667 174.4 86.4V54.8H230.8V276.4H174.4V244C167.2 254.4 157.2 263.067 144.4 270C131.867 276.667 117.333 280 100.8 280C82.1333 280 65.0667 275.2 49.6 265.6C34.4 256 22.2667 242.533 13.2 225.2C4.4 207.6 0 187.467 0 164.8ZM174.4 165.6C174.4 152 171.733 140.4 166.4 130.8C161.067 120.933 153.867 113.467 144.8 108.4C135.733 103.067 126 100.4 115.6 100.4C105.2 100.4 95.6 102.933 86.8 108C78 113.067 70.8 120.533 65.2 130.4C59.8667 140 57.2 151.467 57.2 164.8C57.2 178.133 59.8667 189.867 65.2 200C70.8 209.867 78 217.467 86.8 222.8C95.8667 228.133 105.467 230.8 115.6 230.8C126 230.8 135.733 228.267 144.8 223.2C153.867 217.867 161.067 210.4 166.4 200.8C171.733 190.933 174.4 179.2 174.4 165.6Z" fill="url(#ap)" fill-rule="evenodd"/></g>',
  lg('ap',50,280,1.0,0.78)+'<linearGradient id="ab" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#FF3D9E"/><stop offset="1" stop-color="#E00074"/></linearGradient>')
# mechat: two who talk to each other
svg('mechat','url(#cb)',
  pa('M196 74 C246 74 284 104 284 144 C284 163 275.500 180 261 192.500 C262 206 269 217 279 224 C282 226.500 280.500 230.500 277 231 C259 233 243 227.500 231 216 C220 212 214 208 196 208 C146 208 108 182 108 141 C108 104 146 74 196 74 Z','white','fill-opacity="0.42"')+
  pa('M144 108 C201 108 244 142 244 187 C244 232 201 266 144 266 C134 266 124.500 265 115.500 263 C101 275 83 281 64 279 C59.500 278.500 58 273.500 61.500 270.500 C72 262 79 250.500 81 238 C59 225 44 207 44 187 C44 142 87 108 144 108 Z','white')+
  ci(98,187,15.5,'#FF4F9A')+ci(144,187,15.5,'#C446D8')+ci(190,187,15.5,'#8A3DFF'),
  '<linearGradient id="cb" x1="0" y1="0" x2="1" y2="1"><stop stop-color="#FF6AA9"/><stop offset="1" stop-color="#7436FF"/></linearGradient>')

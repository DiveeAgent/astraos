#!/usr/bin/env python3
"""Writes assets/signs.txt: what the panel of signs offers, by group, each with
the words it is found by. The English names are those of Unicode (they come
with Python); the others are ours. tools/signs.py"""
import os, unicodedata as U
G = {
 "smile": "😀😃😄😁😆😅🤣😂🙂🙃🫠😉😊😇🥰😍🤩😘😗☺️😚😙🥲😋😛😜🤪😝🤑🤗🤭🫢🫣🤫🤔🫡🤐🤨😐😑😶🫥😏😒🙄😬🤥😌😔😪🤤😴😷🤒🤕🤢🤮🤧🥵🥶🥴😵🤯🤠🥳🥸😎🤓🧐😕🫤😟🙁☹️😮😯😲😳🥺🥹😦😧😨😰😥😢😭😱😖😣😞😓😩😫🥱😤😡😠🤬😈👿💀☠️💩🤡👹👺👻👽👾🤖😺😸😹😻😼😽🙀😿😾🙈🙉🙊",
 "hand": "👋🤚🖐️✋🖖🫱🫲🫳🫴👌🤌🤏✌️🤞🫰🤟🤘🤙👈👉👆👇☝️🫵👍👎✊👊🤛🤜👏🙌🫶👐🤲🤝🙏✍️💅🤳💪🦾🦿🦵🦶👂🦻👃🧠🫀🫁🦷🦴👀👁️👅👄🫦👶🧒👦👧🧑👱👨🧔👩🧓👴👵🙍🙎🙅🙆💁🙋🧏🙇🤦🤷👮🕵️💂🥷👷🫅🤴👸👳👲🧕🤵👰🤰🫄🤱👼🎅🤶🦸🦹🧙🧚🧛🧜🧝🧞🧟🧌💆💇🚶🧍🧎🏃💃🕺👯🧖🧗🤺🏇⛷️🏂🏌️🏄🚣🏊⛹️🏋️🚴🚵🤸🤼🤽🤾🤹🧘🛀🛌👭👫👬💏💑👪🗣️👤👥🫂👣",
 "paw": "🐵🐒🦍🦧🐶🐕🦮🐩🐺🦊🦝🐱🐈🦁🐯🐅🐆🐴🐎🦄🦓🦌🦬🐮🐂🐃🐄🐷🐖🐗🐽🐏🐑🐐🐪🐫🦙🦒🐘🦣🦏🦛🐭🐁🐀🐹🐰🐇🐿️🦫🦔🦇🐻🐨🐼🦥🦦🦨🦘🦡🐾🦃🐔🐓🐣🐤🐥🐦🐧🕊️🦅🦆🦢🦉🦤🪶🦩🦚🦜🐸🐊🐢🦎🐍🐲🐉🦕🦖🐳🐋🐬🦭🐟🐠🐡🦈🐙🐚🪸🐌🦋🐛🐜🐝🪲🐞🦗🪳🕷️🕸️🦂🦟🪰🪱🦠💐🌸💮🪷🏵️🌹🥀🌺🌻🌼🌷🌱🪴🌲🌳🌴🌵🌾🌿☘️🍀🍁🍂🍃🪹🪺🍄🌍🌎🌏🌑🌒🌓🌔🌕🌖🌗🌘🌙🌚🌛🌜🌡️☀️🌝🌞🪐⭐🌟🌠🌌☁️⛅⛈️🌤️🌥️🌦️🌧️🌨️🌩️🌪️🌫️🌬️🌀🌈☂️☔⚡❄️☃️⛄☄️🔥💧🌊",
 "food": "🍇🍈🍉🍊🍋🍌🍍🥭🍎🍏🍐🍑🍒🍓🫐🥝🍅🫒🥥🥑🍆🥔🥕🌽🌶️🫑🥒🥬🥦🧄🧅🥜🫘🌰🍞🥐🥖🫓🥨🥯🥞🧇🧀🍖🍗🥩🥓🍔🍟🍕🌭🥪🌮🌯🫔🥙🧆🥚🍳🥘🍲🫕🥣🥗🍿🧈🧂🥫🍱🍘🍙🍚🍛🍜🍝🍠🍢🍣🍤🍥🥮🍡🥟🥠🥡🦀🦞🦐🦑🦪🍦🍧🍨🍩🍪🎂🍰🧁🥧🍫🍬🍭🍮🍯🍼🥛☕🫖🍵🍶🍾🍷🍸🍹🍺🍻🥂🥃🫗🥤🧋🧃🧉🧊🥢🍽️🍴🥄🔪🫙🏺",
 "ball": "⚽🏀🏈⚾🥎🎾🏐🏉🥏🎱🪀🏓🏸🏒🏑🥍🏏🪃🥅⛳🪁🏹🎣🤿🥊🥋🎽🛹🛼🛷⛸️🥌🎿🎯🔫🎮🕹️🎰🎲🧩🧸🪅🪩🪆♠️♥️♦️♣️♟️🃏🀄🎴🎭🖼️🎨🧵🪡🧶🪢🎃🎄🎆🎇🧨✨🎈🎉🎊🎋🎍🎎🎏🎐🎑🧧🎀🎁🎗️🎟️🎫🎖️🏆🏅🥇🥈🥉🎼🎵🎶🎙️🎚️🎛️🎤🎧📻🎷🪗🎸🎹🎺🎻🪕🥁🪘🎬",
 "car": "🚗🚕🚙🚌🚎🏎️🚓🚑🚒🚐🛻🚚🚛🚜🦯🦽🦼🛴🚲🛵🏍️🛺🚨🚔🚍🚘🚖🚡🚠🚟🚃🚋🚞🚝🚄🚅🚈🚂🚆🚇🚊🚉✈️🛫🛬🛩️💺🛰️🚀🛸🚁🛶⛵🚤🛥️🛳️⛴️🚢⚓🛟🪝⛽🚧🚦🚥🚏🗺️🗿🗽🗼🏰🏯🏟️🎡🎢🎠🛝⛲⛱️🏖️🏝️🏜️🌋⛰️🏔️🗻🏕️⛺🛖🏠🏡🏘️🏚️🏗️🏭🏢🏬🏣🏤🏥🏦🏨🏪🏫🏩💒🏛️⛪🕌🕍🛕🕋⛩️🛤️🛣️🗾🎑🏞️🌅🌄🌇🌆🏙️🌃🌉🌁",
 "bulb": "⌚📱📲💻⌨️🖥️🖨️🖱️🖲️💽💾💿📀🧮🎥🎞️📽️📺📷📸📹📼🔍🔎🕯️💡🔦🏮🪔📔📕📖📗📘📙📚📓📒📃📜📄📰🗞️📑🔖🏷️💰🪙💴💵💶💷💸💳🧾💹✉️📧📨📩📤📥📦📫📪📬📭📮🗳️✏️✒️🖋️🖊️🖌️🖍️📝💼📁📂🗂️📅📆🗒️🗓️📇📈📉📊📋📌📍📎🖇️📏📐✂️🗃️🗄️🗑️🔒🔓🔏🔐🔑🗝️🔨🪓⛏️⚒️🛠️🗡️⚔️🛡️🪚🔧🪛🔩⚙️🗜️⚖️🔗⛓️🧰🧲🪜⚗️🧪🧫🧬🔬🔭📡💉🩸💊🩹🩼🩺🩻🚪🛗🪞🪟🛏️🛋️🪑🚽🪠🚿🛁🪤🪒🧴🧷🧹🧺🧻🪣🧼🫧🪥🧽🧯🛒🚬⚰️🪦⚱️🧿🪬🪧🪪👓🕶️🥽🥼🦺👔👕👖🧣🧤🧥🧦👗👘🥻🩱🩲🩳👙👚👛👜👝🛍️🎒🩴👞👟🥾🥿👠👡🩰👢👑👒🎩🎓🧢🪖⛑️📿💄💍💎🔇🔈🔉🔊📢📣📯🔔🔕⏰⏱️⏲️🕰️⌛⏳🔋🪫🔌",
 "heart": "❤️🧡💛💚💙💜🖤🤍🤎💔❣️💕💞💓💗💖💘💝💟💋💌💯💢💥💫💦💨🕳️💬🗨️🗯️💭💤☮️✝️☪️🕉️☸️✡️🔯🕎☯️☦️🛐⛎♈♉♊♋♌♍♎♏♐♑♒♓🆔⚛️☢️☣️📴📳🈶🈚🈸🈺🈷️✴️🆚🉐㊙️㊗️🈴🈵🈹🈲🅰️🅱️🆎🆑🅾️🆘❌⭕🛑⛔📛🚫♨️🚷🚯🚳🚱🔞📵🚭❗❕❓❔‼️⁉️🔅🔆〽️⚠️🚸🔱⚜️🔰♻️✅🈯💹❇️✳️❎🌐💠Ⓜ️🏧🚾♿🅿️🛂🛃🛄🛅🚹🚺🚼🚻🚮🎦📶🈁🔣ℹ️🔤🔡🔠🆖🆗🆙🆒🆕🆓0️⃣1️⃣2️⃣3️⃣4️⃣5️⃣6️⃣7️⃣8️⃣9️⃣🔟🔢#️⃣*️⃣⏏️▶️⏸️⏯️⏹️⏺️⏭️⏮️⏩⏪⏫⏬◀️🔼🔽➡️⬅️⬆️⬇️↗️↘️↙️↖️↕️↔️↪️↩️⤴️⤵️🔀🔁🔂🔄🔃➕➖➗✖️🟰♾️💲💱™️©️®️🔚🔙🔛🔝🔜✔️☑️🔘🔴🟠🟡🟢🔵🟣⚫⚪🟤🔺🔻🔸🔹🔶🔷🔳🔲▪️▫️◾◽◼️◻️🟥🟧🟨🟩🟦🟪⬛⬜🟫",
 "sign": "→←↑↓↔↕⇒⇐⇔↗↘↙↖↩↪⌘⌥⇧⌃⏎⌫⎋⇥•·…–—‑«»„“”‚‘’‹›¡¿§¶†‡©®™°′″№ªº¹²³⁴⁵⁶⁷⁸⁹⁰₀₁₂₃½⅓⅔¼¾⅛±×÷≠≈≤≥∞√∑∏∫∂∆πΩµ∅∈∉⊂⊃∪∩∧∨¬∀∃€£¥¢₹₽₿ƒ¤αβγδεζηθικλμνξορστυφχψωΓΔΘΛΞΠΣΦΨ✓✗★☆♥♡♪♫☀☁☂☎✉✂✎■□▲△▼▽●○◆◇",
}
FLAGS = "IT EU US GB FR DE ES PT CH AT BE NL LU IE DK SE NO FI IS PL CZ SK HU SI HR BA RS ME MK AL XK GR CY MT RO BG MD UA BY RU LT LV EE TR GE AM AZ KZ UZ KG TJ TM MN CN JP KR KP TW HK MO VN LA KH TH MM MY SG ID PH BN TL IN PK BD LK NP BT MV AF IR IQ SY LB IL PS JO SA YE OM AE QA BH KW EG LY TN DZ MA MR ML NE TD SD SS ER ET DJ SO KE UG RW BI TZ MW ZM ZW MZ MG MU SC KM ZA NA BW LS SZ AO CD CG GA GQ CM CF NG BJ TG GH CI BF LR SL GN GW GM SN CV ST CA MX GT BZ SV HN NI CR PA CU JM HT DO PR BS BB TT CO VE GY SR EC PE BO BR PY UY AR CL AU NZ FJ PG SB VU WS TO TV KI NR PW FM MH VA SM MC AD LI GI UN"
NAMES = {}
for l in open("/usr/share/zoneinfo/iso3166.tab", encoding="utf8"):
    if l[0] != "#": k, n = l.rstrip().split("\t"); NAMES[k] = n
NAMES.update(EU="European Union", UN="United Nations", XK="Kosovo", GB="United Kingdom Britain England")
# (ours: the words people look for, in the languages of the system)
MORE = {
 "😂":"ridere risate lol lachen rire reír rir laughing haha","🤣":"ridere rotolare lol rofl lachen rire","😀":"felice sorriso happy smile glücklich heureux feliz","🙂":"sorriso smile lächeln sourire sonrisa","😊":"sorriso felice arrossire smile blush lieb","😉":"occhiolino wink zwinkern clin guiño","😍":"innamorato amore love verliebt amoureux enamorado","🥰":"amore cuori love liebe amour amor","😘":"bacio kiss kuss bisou beso beijo","😎":"figo occhiali cool","🤔":"pensare pensieroso think denken penser pensar","😐":"neutro","🙄":"occhi al cielo","😴":"dormire sonno sleep schlafen dormir","😭":"piangere triste cry weinen pleurer llorar chorar","😢":"triste lacrima cry sad traurig","😡":"arrabbiato rabbia angry wütend colère enfadado raiva","😱":"paura urlo scared angst peur miedo medo","🥳":"festa compleanno party feier fête fiesta","🤯":"testa esplosa mind blown","😅":"sudore sweat","🥺":"supplica per favore please bitte","🤦":"facepalm","🤷":"boh non so shrug","💀":"teschio morto skull","💩":"cacca poop","👻":"fantasma ghost geist fantôme","🤖":"robot","😇":"angelo angel engel","🤗":"abbraccio hug umarmung câlin abrazo","🤫":"silenzio shh quiet","🤮":"vomito","🤒":"malato febbre sick krank malade enfermo","😷":"mascherina malato mask",
 "👍":"ok bene pollice su like yes gut bien bom","👎":"male pollice giù no dislike","👋":"ciao saluto hello bye hallo salut hola oi wave","🙏":"grazie prego per favore thanks danke merci gracias obrigado pray","👏":"applauso bravo clap","💪":"forza muscolo strong stark","🤝":"accordo mano deal","✌️":"pace vittoria peace","🤞":"dita incrociate fortuna luck","👌":"ok perfetto","🤌":"ma che vuoi italiano pinched","🫶":"cuore mani love","👀":"occhi guarda eyes look","🧠":"cervello","👶":"bambino neonato baby","👨":"uomo mann homme hombre homem","👩":"donna frau femme mujer mulher","👪":"famiglia family familie famille familia",
 "🐶":"cane hund chien perro cachorro","🐱":"gatto katze chat gato","🐭":"topo maus souris ratón","🦊":"volpe fuchs renard zorro","🐻":"orso bär ours oso urso","🐼":"panda","🦁":"leone löwe lion león","🐸":"rana frosch grenouille","🐷":"maiale schwein cochon cerdo","🐴":"cavallo pferd cheval caballo","🦄":"unicorno","🐝":"ape biene abeille abeja","🦋":"farfalla schmetterling papillon mariposa","🐢":"tartaruga","🐍":"serpente","🐬":"delfino","🐟":"pesce fisch poisson pez peixe","🌹":"rosa fiore","🌸":"fiore ciliegio blume fleur flor","🌻":"girasole","🌲":"albero baum arbre árbol","🍀":"quadrifoglio fortuna luck","🌙":"luna notte mond lune","☀️":"sole sonne soleil sol","⭐":"stella stern étoile estrella estrela","🌈":"arcobaleno regenbogen","🔥":"fuoco feuer feu fuego fogo hot","❄️":"neve freddo schnee neige nieve","⚡":"fulmine blitz","☔":"pioggia ombrello regen pluie lluvia","🌊":"onda mare welle","🌍":"mondo terra welt monde mundo",
 "🍕":"pizza","🍝":"pasta spaghetti","🍔":"hamburger panino burger","🍎":"mela apfel pomme manzana","🍌":"banana","🍓":"fragola","🍉":"anguria","🍋":"limone","🍅":"pomodoro","🍞":"pane brot pain pan","🧀":"formaggio käse fromage queso","🍰":"torta dolce kuchen gâteau","🎂":"torta compleanno birthday geburtstag anniversaire cumpleaños","🍦":"gelato eis glace helado","🍪":"biscotto","🍫":"cioccolato","☕":"caffè kaffee café coffee","🍺":"birra bier bière cerveza","🍷":"vino wein vin","🥂":"brindisi cin cin cheers prost santé","🍾":"spumante champagne","🍣":"sushi",
 "⚽":"calcio pallone fußball football fútbol futebol","🏀":"basket pallacanestro","🎾":"tennis","🏆":"coppa trofeo vittoria win pokal","🥇":"oro primo","🎮":"gioco videogioco spiel jeu juego","🎲":"dado gioco","🎵":"musica nota musik musique","🎶":"musica note","🎤":"microfono","🎧":"cuffie","🎸":"chitarra","🎹":"pianoforte","🎬":"film cinema ciak","🎨":"arte pittura","🎉":"festa auguri party congratulazioni","🎁":"regalo geschenk cadeau regalo presente","🎄":"natale weihnachten noël navidad natal christmas","🎃":"halloween zucca","✨":"stelline brillare magic glitzer",
 "🚗":"macchina auto voiture coche carro","🚲":"bici bicicletta fahrrad vélo","🚆":"treno zug train tren","✈️":"aereo viaggio flugzeug avion avión","🚀":"razzo rocket rakete fusée","🚢":"nave schiff","🏠":"casa haus maison hogar","🏫":"scuola schule école escuela","🏥":"ospedale","🏖️":"spiaggia mare vacanza strand plage playa praia","⛰️":"montagna berg montagne","🗺️":"mappa",
 "📱":"telefono cellulare handy téléphone","💻":"computer portatile laptop","📷":"foto fotocamera kamera","💡":"idea lampadina","📚":"libri studio bücher livres","📖":"libro","✏️":"matita scrivere","📝":"appunti nota","📅":"calendario data","📌":"puntina","📎":"graffetta","✂️":"forbici tagliare","🔒":"bloccato lucchetto","🔑":"chiave","🔨":"martello","⚙️":"ingranaggio impostazioni","💊":"medicina pillola","💰":"soldi denaro geld argent dinero","💶":"euro soldi","✉️":"lettera posta mail","📦":"pacco","🔔":"campana notifica","⏰":"sveglia orologio ora wecker","⌛":"tempo clessidra","🔋":"batteria","👑":"corona re","💍":"anello matrimonio","💎":"diamante",
 "❤️":"cuore amore love herz liebe cœur amour corazón amor coração","💔":"cuore spezzato","💯":"cento perfetto","💥":"esplosione boom","💤":"sonno","✅":"fatto ok spunta check done","❌":"no errore sbagliato falsch","⚠️":"attenzione pericolo achtung","❓":"domanda","❗":"importante","♻️":"riciclo","🆗":"ok","➡️":"freccia destra","⬅️":"freccia sinistra","⬆️":"freccia su","⬇️":"freccia giù","⛔":"divieto","🔴":"rosso","🟢":"verde","🔵":"blu","🟡":"giallo","⚫":"nero","⚪":"bianco",
}
def split(s):
    """Into what is seen as one sign."""
    o = []
    for c in s:
        if o and (c in "\ufe0f\u20e3" ): o[-1] += c
        else: o.append(c)
    return o
out = []; seen = set()
for g, s in list(G.items()) + [("flag", None)]:
    if g == "flag": items = [("".join(chr(0x1F1E6 + ord(c) - 65) for c in k), ("flag bandiera " + NAMES.get(k, k)).lower()) for k in FLAGS.split()]
    else: items = [(x, " ".join(dict.fromkeys((U.name(x[0], "").lower().replace("-", " ") + " " + MORE.get(x, "")).split()))) for x in split(s)]
    for x, w in items:
        if (g, x) in seen: continue
        seen.add((g, x)); out.append(f"{g}\t{x}\t{w}")
miss = [k for k in MORE if not any(l.split("\t")[1] == k for l in out)]; assert not miss, miss
p = os.path.join(os.path.dirname(__file__), "..", "assets", "signs.txt"); open(p, "w", encoding="utf8").write("\n".join(out) + "\n"); print(len(out), "signs")

#!/usr/bin/env python3
"""Spanish as it is spoken in Latin America: assets/lang/es-419.txt has only
the lines that are said otherwise there, made from es.txt with these rules.

    python3 tools/spanish.py
"""
import os, re
D = os.path.dirname(os.path.dirname(os.path.abspath(__file__))) + "/assets/lang/"
RULES = [  # the computer is a she there; what is said of it follows
    (r"\b([Dd])el ordenador\b", r"\1e la computadora"), (r"\bal ordenador\b", "a la computadora"), (r"\b([Ee])l ordenador\b", lambda m: ("La" if m[1] == "E" else "la") + " computadora"),
    (r"\b([Ee])ste ordenador\b", r"\1sta computadora"), (r"\bun ordenador nuevo\b", "una computadora nueva"), (r"\bun ordenador\b", "una computadora"), (r"\botros ordenadores\b", "otras computadoras"), (r"\bmuchos ordenadores\b", "muchas computadoras"), (r"\bdemasiados ordenadores\b", "demasiadas computadoras"), (r"\blos ordenadores\b", "las computadoras"),
    (r"\bordenadores\b", "computadoras"), (r"\bordenador\b", "computadora"), (r"\bOrdenador\b", "Computadora"),
    (r"(omputadora(?: \w+)* (?:está|esté|se ha|ha sido|no está|aún no está|no se ha|se ha iniciado))( )(activad|apagad|encendid|conectad|rechazad|bloquead)o\b", r"\1\2\3a"), (r"(la computadora) encendido", r"\1 encendida"),
    (r"\ben cuanto lo hagas\b", "en cuanto lo hagas"), (r"\bapaga y vuelve a encender\b", "apaga y vuelve a encender"),
    (r"\bse ha iniciado\b", "se inició"), (r"\bNo se ha podido\b", "No se pudo"), (r"\bno se ha podido\b", "no se pudo"), (r"\bNo se han podido\b", "No se pudieron"), (r"\bno se han podido\b", "no se pudieron"), (r"\bNo se ha encontrado\b", "No se encontró"), (r"\bNo se han encontrado\b", "No se encontraron"),
    (r"\bmantén pulsad", "mantén presionad"), (r"\bmantener pulsad", "mantener presionad"), (r"\bPúlsalo\b", "Presiónalo"), (r"\bPulsa\b", "Presiona"), (r"\bpulsa\b", "presiona"), (r"\bpulsas\b", "presionas"), (r"\bIntro\b", "Enter"),
    (r"\bVídeo", "Video"), (r"\bvídeo", "video"), (r"\bratón\b", "mouse"), (r"\bRatón\b", "Mouse"), (r"\baltavoces\b", "parlantes"), (r"\baltavoz\b", "parlante"),
    (r"\bAjustes\b", "Configuración"), (r"\blos ajustes\b", "la configuración"), (r"\bajustes\b", "configuración"), (r"\btus configuración\b", "tu configuración"),
    (r"\b([Aa])ñad(ir)", lambda m: ("A" if m[1] == "A" else "a") + "gregar"), (r"\b([Aa])ñadiendo", r"\1gregando"), (r"\b([Aa])ñádel", r"\1grégal"), (r"\b([Aa])ñad(id)", lambda m: ("A" if m[1] == "A" else "a") + "gregad"), (r"\b([Aa])ñad(en?)\b", lambda m: m[1] + "grega" + ("n" if m[2] == "en" else "")), (r"\b([Aa])ñad(as?|an)\b", lambda m: m[1] + "gregue" + m[2][1:]), (r"\b([Aa])ñadió\b", r"\1gregó"), (r"\b([Aa])ñadieron\b", r"\1gregaron"),
    (r"\b([Tt])odos tus computadoras\b", r"\1odas tus computadoras"), (r" %", "%"),
]
def there(s):
    for a, b in RULES: s = re.sub(a, b, s)
    return s
if __name__ == "__main__":
    o = []
    for l in open(D + "es.txt", encoding="utf-8"):
        if " = " in l:
            a, b = l.rstrip("\n").split(" = ", 1); c = there(b)
            if c != b: o.append(a + " = " + c)
    open(D + "es-419.txt", "w", encoding="utf-8").write("\n".join(o) + "\n"); print(len(o), "lines are said otherwise")

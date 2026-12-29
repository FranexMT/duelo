#!/usr/bin/env python3
"""Dibuja los iconos de mejoras, reliquias, armas y consumibles en assets/iconos.
Necesita python3-gi, Rsvg y cairo. Uso: python3 herramientas/iconos.py"""
import os
import gi
gi.require_version("Rsvg", "2.0")
from gi.repository import Rsvg
import cairo

SALIDA = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "assets", "iconos")
B = 'stroke="#1a1020" stroke-width="9" stroke-linejoin="round" stroke-linecap="round"'
F = 'stroke="#1a1020" stroke-width="6" stroke-linejoin="round" stroke-linecap="round"'


def g(n, a, b, giro=90):
    return f'<linearGradient id="{n}" gradientTransform="rotate({giro} .5 .5)"><stop offset="0" stop-color="{a}"/><stop offset="1" stop-color="{b}"/></linearGradient>'


def p(d, relleno, borde=B, extra=""):
    return f'<path d="{d}" fill="{relleno}" {borde} {extra}/>'


def brillo(d, a=0.55, w=8):
    return f'<path d="{d}" fill="none" stroke="#fff" stroke-opacity="{a}" stroke-width="{w}" stroke-linecap="round"/>'


CORAZON = "M128 206 C60 158 44 124 48 96 C53 66 92 54 128 92 C164 54 203 66 208 96 C212 124 196 158 128 206Z"
GOTA = "M128 44 C158 92 180 118 180 150 A52 52 0 0 1 76 150 C76 118 98 92 128 44Z"
LLAMA = "M128 38 C136 74 184 96 184 150 C184 188 158 212 128 212 C98 212 72 188 72 152 C72 128 86 114 94 92 C102 104 106 110 110 116 C122 96 118 66 128 38Z"
RAYO = "M146 34 L74 140 L118 140 L100 222 L184 106 L136 106 Z"
ESCUDO = "M128 42 C152 60 178 66 202 66 C204 136 184 188 128 216 C72 188 52 136 54 66 C78 66 104 60 128 42Z"
GUANTE = "M78 118 C72 88 92 74 112 78 C130 66 176 72 184 100 C194 132 180 154 168 162 L168 178 L96 178 L96 164 C70 160 58 140 62 124 C66 112 76 112 84 120 L104 138"


def estrella(cx, cy, r, r2, n=5, giro=-90):
    from math import cos, sin, radians
    v = []
    for i in range(n * 2):
        k = radians(giro + i * 180 / n)
        q = r if i % 2 == 0 else r2
        v.append(f"{cx + q * cos(k):.1f} {cy + q * sin(k):.1f}")
    return "M" + " L".join(v) + "Z"


def ala(s):
    x = lambda v: 128 + s * v
    return f"M{x(20)} 150 C{x(40)} 110 {x(74)} 84 {x(104)} 78 C{x(102)} 98 {x(96)} 106 {x(88)} 112 C{x(94)} 114 {x(92)} 126 {x(76)} 134 C{x(80)} 140 {x(70)} 152 {x(52)} 154 C{x(44)} 164 {x(30)} 164 {x(20)} 150Z"


# nombre: (color claro y oscuro del fondo, definiciones, dibujo)
MEJORA, RELIQUIA, CONSUMO, ARMA = "#8fa3c8", "#ffc648", "#ffffff", "#ff7a3c"
PUNAL = "M128 18 L150 62 L144 142 L112 142 L106 62Z"
ICONOS = {
    "filo": (MEJORA, "#7d2336", "#2c0d1c", g("a", "#ffffff", "#8fa6c4", 0) + g("b", "#ffd36b", "#a8651c"),
        '<g transform="rotate(45 128 128)">' + p("M128 22 L150 52 L150 156 L106 156 L106 52Z", "url(#a)") + p("M128 32 L128 150", "none", 'stroke="#5d7090" stroke-width="5"')
        + p("M78 154 L178 154 L178 174 L78 174Z", "url(#b)") + p("M116 174 L140 174 L140 212 L116 212Z", "#6b3b22") + f'<circle cx="128" cy="222" r="13" fill="url(#b)" {B}/></g>'),
    "corazon": (MEJORA, "#7a1f4a", "#260a20", g("a", "#ff7a86", "#b3122f"),
        p(CORAZON, "url(#a)") + brillo("M74 96 C78 82 92 78 102 86") + p("M128 112 L128 164 M102 138 L154 138", "none", 'stroke="#fff" stroke-width="16" stroke-linecap="round"')),
    "vampiro": (MEJORA, "#4a1030", "#16040f", g("a", "#ff5a5a", "#7c0618"),
        p(GOTA, "url(#a)") + brillo("M98 150 A32 32 0 0 0 116 178") + p("M100 128 L112 156 L122 130 Z M134 130 L144 156 L156 128 Z", "#fff", F)),
    "oido": (MEJORA, "#1d5a63", "#08222e", g("a", "#ffe3a3", "#e08a2c"),
        p("M104 176 L104 76 L186 56 L186 156", "none", 'stroke="#1a1020" stroke-width="32" stroke-linejoin="round" stroke-linecap="round"')
        + p("M104 176 L104 76 L186 56 L186 156", "none", 'stroke="#ffc35c" stroke-width="15" stroke-linejoin="round" stroke-linecap="round"')
        + f'<ellipse cx="84" cy="180" rx="30" ry="22" fill="url(#a)" {B} transform="rotate(-18 84 180)"/><ellipse cx="166" cy="160" rx="30" ry="22" fill="url(#a)" {B} transform="rotate(-18 166 160)"/>'),
    "viento": (MEJORA, "#2d6f8f", "#0c2740", "",
        "".join(p(d, "none", f'stroke="{c}" stroke-width="{w}" stroke-linecap="round"') for c, w in (("#1a1020", 30), ("#dffaff", 14)) for d in
                ("M46 104 L150 104 C184 104 184 60 154 60 C136 60 130 76 138 86", "M38 138 L184 138 C222 138 216 188 184 184 C168 182 164 168 172 160", "M62 172 L124 172 C148 172 148 206 126 204"))),
    "eco": (MEJORA, "#5b2a86", "#1c0b34", "",
        "".join(f'<circle cx="128" cy="128" r="{r}" fill="none" stroke="#e29bff" stroke-opacity="{o}" stroke-width="{w}"/>' for r, o, w in ((92, .4, 8), (70, .7, 10)))
        + p(estrella(128, 128, 58, 24, 8), "#ffe9ff") + '<circle cx="128" cy="128" r="16" fill="#c04dff"/>'),
    "fuente": (MEJORA, "#1f4d9c", "#0a1a40", g("a", "#9fe6ff", "#1c62e0"),
        p("M128 34 L176 104 L128 222 L80 104Z", "url(#a)") + p("M80 104 L176 104 M128 34 L108 104 L128 222 L148 104Z", "none", 'stroke="#0d2a66" stroke-width="5" stroke-linejoin="round"')
        + brillo("M104 88 L122 60") + p(estrella(192, 70, 20, 6, 4), "#fff", "") + p(estrella(62, 170, 15, 5, 4), "#fff", "")),
    "acero": (MEJORA, "#46566b", "#151c28", g("a", "#e8f1ff", "#71839f"),
        p(ESCUDO, "url(#a)") + p("M128 62 L128 194 M72 104 C104 112 152 112 184 104", "none", 'stroke="#46566b" stroke-width="10"') + f'<circle cx="128" cy="110" r="18" fill="#ffc35c" {F}/>' + brillo("M72 84 C74 120 80 144 94 164")),
    "alas": (RELIQUIA, "#2f7fb8", "#0c2a4a", g("a", "#ffffff", "#a9d4f5") + g("b", "#d98a44", "#7c421c"),
        p(ala(1), "url(#a)") + p(ala(-1), "url(#a)") + p("M100 62 L148 62 L150 140 C176 146 196 160 196 186 L100 186Z", "url(#b)", B, 'transform="translate(-14 14)"')
        + p("M84 74 L136 74 L136 92 L84 92Z", "#ffd36b", F) + p("M84 198 L184 198", "none", 'stroke="#3a1c10" stroke-width="13" stroke-linecap="round"')),
    "fuego": (RELIQUIA, "#8a2a12", "#2a0a08", g("a", "#ffd84d", "#ff3d0d") + g("b", "#ff6b4a", "#a3161c"),
        p("M128 20 C140 60 206 82 204 150 C202 196 170 226 128 226 C86 226 54 196 52 152 C50 118 74 104 82 76 C92 90 96 98 100 104 C114 80 118 50 128 20Z", "url(#a)")
        + p(GUANTE + "Z", "url(#b)", B, 'transform="translate(6 24) scale(.94)"') + p("M96 194 L166 194 L166 212 L96 212Z", "#fff3d0", F) + brillo("M112 104 C128 96 150 98 160 106", .6, 7)),
    "trueno": (RELIQUIA, "#5a4a10", "#1c1430", g("a", "#fffbd0", "#ffc400") + g("b", "#ffe08a", "#a8701c"),
        f'<circle cx="128" cy="150" r="62" fill="none" stroke="#1a1020" stroke-width="34"/><circle cx="128" cy="150" r="62" fill="none" stroke="url(#b)" stroke-width="18"/>' + p(RAYO, "url(#a)", B, 'transform="translate(26 8) scale(.8)"')),
    "hielo": (RELIQUIA, "#2a86b0", "#0a2a4c", g("a", "#ffffff", "#5ccaff"),
        "".join(f'<g transform="rotate({r} 128 128)">' + "".join(p("M128 128 L128 38 M128 66 L106 48 M128 66 L150 48 M128 94 L112 80 M128 94 L144 80", "none", f'stroke="{c}" stroke-width="{w}" stroke-linecap="round"') for c, w in [(col, an)]) + "</g>"
                for col, an in (("#0d2246", 25), ("#e6faff", 11)) for r in range(0, 360, 60)) + p(estrella(128, 128, 26, 15, 6), "url(#a)", F)),
    "cometa": (RELIQUIA, "#7a1f7a", "#1c0830", g("a", "#ff6bd0", "#5a18b8", 0) + g("b", "#fff6c0", "#ff9d2e"),
        p("M30 206 C70 176 90 120 158 72 C178 60 206 82 196 106 C166 152 116 188 30 206Z", "url(#a)") + p("M54 190 C96 166 118 134 160 98", "none", 'stroke="#ffc9f2" stroke-width="9" stroke-linecap="round"')
        + p(estrella(174, 88, 52, 23, 5, -60), "url(#b)")),
    "tornado": (RELIQUIA, "#1f7a5c", "#082a28", g("a", "#eafff4", "#46d69a", 0),
        '<g transform="rotate(38 128 128)">' + p("M128 24 C172 62 176 132 134 190 L128 190 L122 190 C80 132 84 62 128 24Z", "url(#a)") + p("M128 44 L128 226", "none", B) + p("M128 88 L152 70 M128 118 L158 98 M128 148 L152 130 M128 88 L104 70 M128 118 L98 98 M128 148 L104 130", "none", 'stroke="#157a55" stroke-width="7" stroke-linecap="round"') + "</g>"
        + p("M40 170 C48 214 100 232 142 216 M214 92 C212 52 176 32 146 34", "none", 'stroke="#d6ffe9" stroke-width="9" stroke-linecap="round"')),
    "escudo": (RELIQUIA, "#3a4fb0", "#0e1238", g("a", "#c9d8ff", "#4b6cf0") + g("b", "#fffbe0", "#ffd36b"),
        p(ESCUDO, "url(#a)") + p("M150 84 A48 48 0 1 0 172 162 A40 40 0 1 1 150 84Z", "url(#b)", F) + p(estrella(164, 112, 17, 6, 4), "#fff", "") + brillo("M72 84 C74 120 80 144 94 164")),
    "fenix": (RELIQUIA, "#9c3a10", "#2c0a14", g("a", "#fff08a", "#ff4a12") + g("b", "#ffd24a", "#e0301c"),
        p("M128 100 C96 40 48 44 26 62 C46 66 48 74 50 84 C40 84 38 92 42 104 C56 104 58 112 62 120 C54 124 56 134 64 142 C86 150 106 146 128 160 C150 146 170 150 192 142 C200 134 202 124 194 120 C198 112 200 104 214 104 C218 92 216 84 206 84 C208 74 210 66 230 62 C208 44 160 40 128 100Z", "url(#b)")
        + p("M128 60 C146 66 148 84 144 100 C160 140 146 170 158 218 C142 210 138 204 134 196 L128 230 L122 196 C118 204 114 210 98 218 C110 170 96 140 112 100 C108 84 110 66 128 60Z", "url(#a)") + '<circle cx="121" cy="82" r="5" fill="#1a1020"/><circle cx="135" cy="82" r="5" fill="#1a1020"/>' + p("M122 92 L134 92 L128 104Z", "#fff3d0", 'stroke="#1a1020" stroke-width="4"')),
    "espada": (ARMA, "#5b57b8", "#14123c", g("a", "#ffffff", "#a9b4ff", 0) + g("b", "#e9e2ff", "#7d6cd8"),
        p("M206 50 A104 104 0 0 1 70 214 A124 124 0 0 0 206 50Z", "#b9b2ff", "", 'opacity=".75"') + '<g transform="rotate(45 128 128)">' + p("M128 8 L150 40 L150 156 L106 156 L106 40Z", "url(#a)") + p("M128 34 L128 150", "none", 'stroke="#6a63c9" stroke-width="6"')
        + p("M76 154 L180 154 L172 176 L84 176Z", "url(#b)") + p("M117 176 L139 176 L139 214 L117 214Z", "#33285e") + f'<circle cx="128" cy="224" r="13" fill="url(#b)" {B}/></g>'),
    "hacha": (ARMA, "#a1391a", "#2a0a08", g("a", "#ffe08a", "#ff4a12") + g("b", "#9a6238", "#4c2a18"),
        '<g transform="translate(128 128) rotate(40) scale(.88) translate(-128 -128)">' + p("M117 26 L139 26 L139 236 L117 236Z", "url(#b)") + p("M139 52 C168 50 194 34 204 24 C222 66 222 108 204 146 C192 132 168 120 139 118Z", "url(#a)") + p("M117 52 C88 50 62 34 52 24 C34 66 34 108 52 146 C64 132 88 120 117 118Z", "url(#a)") + p("M106 66 L150 66 L150 104 L106 104Z", "#5b2a1c", F) + "</g>"),
    "dagas": (ARMA, "#5f5a1c", "#17142c", g("a", "#ffffff", "#ffe25a") + g("b", "#8a6cff", "#3c2a9c"),
        "".join(f'<g transform="rotate({r} 128 128) translate(0 4)">' + p(PUNAL, "url(#a)") + p("M92 142 L164 142 L164 160 L92 160Z", "url(#b)") + p("M117 160 L139 160 L139 212 L117 212Z", "#2c2058") + "</g>" for r in (-42, 42)) + p(RAYO, "#fff6b0", F, 'transform="translate(78 -6) scale(.42)"')),
    "baculo": (ARMA, "#2a7fb0", "#0a2446", g("a", "#ffffff", "#58c8ff") + g("b", "#a8744a", "#56331f"),
        '<g transform="rotate(35 128 128)">' + p("M118 96 L138 96 L138 240 L118 240Z", "url(#b)") + p("M128 6 L168 58 L128 118 L88 58Z", "url(#a)") + p("M88 58 L168 58 M128 6 L112 58 L128 118 L144 58Z", "none", 'stroke="#1c6aa8" stroke-width="5" stroke-linejoin="round"') + p("M78 70 C80 104 104 122 128 122 C152 122 176 104 178 70", "none", 'stroke="#1a1020" stroke-width="22" stroke-linecap="round"') + p("M78 70 C80 104 104 122 128 122 C152 122 176 104 178 70", "none", 'stroke="#ffd36b" stroke-width="10" stroke-linecap="round"') + "</g>"
        + p(estrella(60, 78, 22, 7, 4), "#e6faff", "")),
    "pocion": (CONSUMO, "#2d7a3c", "#0c2a18", g("a", "#ff8aa0", "#d0183c"),
        p("M106 54 L150 54 L150 98 C188 112 198 146 190 174 C182 204 158 214 128 214 C98 214 74 204 66 174 C58 146 68 112 106 98Z", "#dff4ff") + p("M74 146 C100 134 150 160 184 144 C192 184 168 204 128 204 C88 204 66 184 74 146Z", "url(#a)", "")
        + p("M98 38 L158 38 L158 60 L98 60Z", "#a86a3a", F) + brillo("M84 138 C88 122 96 116 106 112") + '<circle cx="118" cy="176" r="8" fill="#ffd0da"/><circle cx="146" cy="186" r="5" fill="#ffd0da"/>'),
    "estrella": (CONSUMO, "#24589c", "#0a1c44", g("a", "#fffbd0", "#ffb31a"),
        p(estrella(128, 134, 94, 44), "url(#a)") + brillo("M104 108 L118 80") + '<ellipse cx="112" cy="132" rx="6" ry="12" fill="#1a1020"/><ellipse cx="144" cy="132" rx="6" ry="12" fill="#1a1020"/>'),
    "furia": (CONSUMO, "#8f1420", "#28060e", g("a", "#ffe45c", "#ff2d12") + g("b", "#fff8d0", "#ffb02e"), p(LLAMA, "url(#a)", B, 'transform="translate(-20 -22) scale(1.16)"') + p("M128 112 C134 134 158 144 158 172 C158 192 146 204 128 204 C110 204 98 192 98 174 C98 152 122 140 128 112Z", "url(#b)", "")),
}


def svg(marco, claro, oscuro, defs, dibujo):
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256"><defs>
<radialGradient id="fondo" cx=".5" cy=".38" r=".7"><stop offset="0" stop-color="{claro}"/><stop offset="1" stop-color="{oscuro}"/></radialGradient>
<linearGradient id="luz" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".28"/><stop offset=".5" stop-color="#fff" stop-opacity="0"/></linearGradient>{defs}</defs>
<rect x="9" y="9" width="238" height="238" rx="46" fill="#120b18"/><rect x="14" y="14" width="228" height="228" rx="42" fill="{marco}"/>
<rect x="23" y="23" width="210" height="210" rx="34" fill="#120b18"/><rect x="27" y="27" width="202" height="202" rx="31" fill="url(#fondo)"/>
<path d="M58 27 H198 A31 31 0 0 1 229 58 V92 C170 116 86 116 27 92 V58 A31 31 0 0 1 58 27Z" fill="url(#luz)"/>
<g transform="translate(128 128) scale(.8) translate(-128 -128)">{dibujo}</g></svg>'''


def main():
    os.makedirs(SALIDA, exist_ok=True)
    for nombre, datos in ICONOS.items():
        h = Rsvg.Handle.new_from_data(svg(*datos).encode())
        s = cairo.ImageSurface(cairo.FORMAT_ARGB32, 256, 256)
        r = Rsvg.Rectangle()
        r.x, r.y, r.width, r.height = 0, 0, 256, 256
        h.render_document(cairo.Context(s), r)
        s.write_to_png(os.path.join(SALIDA, nombre + ".png"))


if __name__ == "__main__":
    main()

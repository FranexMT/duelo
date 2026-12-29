#!/usr/bin/env python3
"""Cuelga las piezas de Blender del esqueleto de cada personaje y cambia sus colores.
No toca huesos ni animaciones. Necesita numpy y Pillow.
Uso: python3 injertar.py <kael|vharos|morwen> <base.glb> <piezas.glb> <salida.glb>"""
import io
import json
import struct
import sys

import numpy as np
from PIL import Image

TIPOS = {5121: np.uint8, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
ANCHOS = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


def leer(ruta):
    b = open(ruta, "rb").read()
    n = struct.unpack("<I", b[12:16])[0]
    return json.loads(b[20 : 20 + n]), bytearray(b[28 + n :])


def datos(j, bin_, i):
    a = j["accessors"][i]
    v = j["bufferViews"][a["bufferView"]]
    t, n = np.dtype(TIPOS[a["componentType"]]), ANCHOS[a["type"]]
    paso = v.get("byteStride", t.itemsize * n)
    ini = v.get("byteOffset", 0) + a.get("byteOffset", 0)
    return np.ndarray((a["count"], n), t, bytes(bin_), ini, (paso, t.itemsize)).copy()


def anexar(j, bin_, crudo, **extra):
    while len(bin_) % 4:
        bin_.append(0)
    j["bufferViews"].append({"buffer": 0, "byteOffset": len(bin_), "byteLength": len(crudo), **extra})
    bin_ += crudo
    return len(j["bufferViews"]) - 1


def anexar_datos(j, bin_, m, comp, tipo):
    acc = {"bufferView": anexar(j, bin_, m.tobytes()), "componentType": comp, "count": len(m), "type": tipo}
    if tipo == "VEC3":
        acc["min"], acc["max"] = m.min(0).tolist(), m.max(0).tolist()
    j["accessors"].append(acc)
    return len(j["accessors"]) - 1


def islas(pos, tri):
    """A qué trozo suelto pertenece cada vértice."""
    _, igual = np.unique(np.round(pos, 4), axis=0, return_inverse=True)
    igual = igual.reshape(-1)
    padre = np.arange(igual.max() + 1)

    def raiz(i):
        while padre[i] != i:
            padre[i] = padre[padre[i]]
            i = padre[i]
        return i

    for a, b, c in igual[tri]:
        padre[raiz(a)] = raiz(b)
        padre[raiz(b)] = raiz(c)
    return np.array([raiz(i) for i in igual])


def cortar_melena(j, b, nodo, rgb):
    """Recorta el pelo a la altura de la nuca y devuelve la parte que cambia de material."""
    pr = j["meshes"][j["nodes"][nodo["Rogue_Head"]]["mesh"]]["primitives"][0]
    at = pr["attributes"]
    pos, uv = datos(j, b, at["POSITION"]), datos(j, b, at["TEXCOORD_0"])
    tri = datos(j, b, pr["indices"]).reshape(-1, 3).astype(np.uint32)
    alto, ancho = rgb.shape[:2]
    c = uv[tri].mean(1) % 1.0
    col = rgb[(c[:, 1] * alto).astype(int).clip(0, alto - 1), (c[:, 0] * ancho).astype(int).clip(0, ancho - 1)]
    # Más oscuro que la piel y sin ser el negro de los ojos ni el gris del pendiente.
    castano = (col[:, 0] < 0.82) & (col[:, 0] > 0.3) & (col[:, 0] > col[:, 2] * 1.35)
    trozo = islas(pos, tri)
    grande = np.bincount(trozo).argmax()
    melena = castano & (trozo[tri[:, 0]] == grande)
    print("triángulos de pelo", int(melena.sum()), "de", len(tri))
    v = np.unique(tri[melena])
    corte = 1.50
    baja = v[pos[v, 1] < corte]
    cae = np.clip((corte - pos[baja, 1]) / 0.3, 0, 1)
    pos[baja, 1] = corte - (corte - pos[baja, 1]) * 0.12
    pos[baja, 0] *= 1 - 0.10 * cae
    pos[baja, 2] *= 1 - 0.10 * cae
    at["POSITION"] = anexar_datos(j, b, pos, 5126, "VEC3")
    pr["indices"] = anexar_datos(j, b, tri[~castano].reshape(-1, 1), 5125, "SCALAR")
    return {**pr, "attributes": dict(at), "indices": anexar_datos(j, b, tri[castano].reshape(-1, 1), 5125, "SCALAR")}


def tenir(quien, rgb):
    """Cambia los colores de la textura de cada personaje."""
    r, g, az = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    nueva = rgb.copy()
    if quien == "kael":
        # La túnica granate pasa a azul noche.
        m = (r > 0.2) & (r < 0.72) & (g < r * 0.35) & (az < r * 0.45)
        nueva[m] = r[m][:, None] * np.array([0.36, 0.42, 0.72])
    else:
        # Metales y telas se oscurecen; el hueso queda igual.
        gris = (np.abs(r - az) < 0.16) & (rgb.max(-1) < 0.8)
        tinte = {"vharos": [0.42, 0.36, 0.40], "morwen": [0.36, 0.26, 0.52]}[quien]
        nueva[gris] = rgb[gris] * np.array(tinte)
        tela = (g < r * 0.62) & (az > g * 0.95) & ~gris
        nueva[tela] = r[tela][:, None] * np.array({"vharos": [0.72, 0.05, 0.08], "morwen": [0.36, 0.13, 0.62]}[quien])
    return np.clip(nueva, 0, 1)


# Lo que cada uno pierde de su modelo de partida.
QUITA = {
    "kael": [],
    "vharos": ["Skeleton_Warrior_Helmet", "Skeleton_Warrior_Cloak"],
    "morwen": ["Skeleton_Mage_Hat"],
}


def main(quien, base, piezas, salida):
    j, b = leer(base)
    p, pb = leer(piezas)
    nodo = {n.get("name"): i for i, n in enumerate(j["nodes"])}
    for n in QUITA[quien]:
        malla = j["meshes"][j["nodes"][nodo[n]].pop("mesh")]
        # Sin nodo que la use, su atadura a los huesos solo daría avisos.
        for q in malla["primitives"]:
            q["attributes"] = {k: v for k, v in q["attributes"].items() if k not in ("JOINTS_0", "WEIGHTS_0")}
        j["nodes"][nodo[n]].pop("skin", None)

    vista = j["bufferViews"][j["images"][0]["bufferView"]]
    ini = vista.get("byteOffset", 0)
    img = Image.open(io.BytesIO(bytes(b[ini : ini + vista["byteLength"]]))).convert("RGB")
    rgb = np.asarray(img).astype(np.float32) / 255
    nueva = tenir(quien, rgb)
    if quien == "kael":
        pelo = cortar_melena(j, b, nodo, rgb)

    # Piezas: mallas, materiales y nodos nuevos.
    mats0, acc0, vis0, mallas0 = (len(j[k]) for k in ("materials", "accessors", "bufferViews", "meshes"))
    while len(b) % 4:
        b.append(0)
    corre = len(b)
    b += pb
    for x in p["bufferViews"]:
        j["bufferViews"].append({**x, "buffer": 0, "byteOffset": x.get("byteOffset", 0) + corre})
    for x in p["accessors"]:
        j["accessors"].append({**x, "bufferView": x["bufferView"] + vis0})
    j["materials"] += p["materials"]
    for x in p["meshes"]:
        for q in x["primitives"]:
            q["attributes"] = {k: i + acc0 for k, i in q["attributes"].items()}
            q["indices"] += acc0
            q["material"] += mats0
        j["meshes"].append(x)
    j["extensionsUsed"] = sorted(set(j.get("extensionsUsed", [])) | set(p.get("extensionsUsed", [])))
    if quien == "kael":
        pelo["material"] = mats0 + next(i for i, m in enumerate(p["materials"]) if m["name"] == "pelo")
        j["meshes"][j["nodes"][nodo["Rogue_Head"]]["mesh"]]["primitives"].append(pelo)

    piel = j["skins"][0]
    inv = datos(j, b, piel["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
    al_hueso = {h: inv[i] for i, h in enumerate(piel["joints"])}
    lugar = {n["name"].split("@")[0]: np.array(n.get("translation", [0, 0, 0]), float) for n in p["nodes"]}
    for n in p["nodes"]:
        nombre, padre = n["name"].split("@")
        nuevo = {"name": nombre, "mesh": n["mesh"] + mallas0}
        if padre in lugar:
            nuevo["translation"] = (lugar[nombre] - lugar[padre]).tolist()
        else:
            m = np.eye(4)
            m[:3, 3] = lugar[nombre]
            nuevo["matrix"] = (al_hueso[nodo[padre]] @ m).T.reshape(-1).tolist()
        j["nodes"].append(nuevo)
        i = len(j["nodes"]) - 1
        j["nodes"][nodo[padre]].setdefault("children", []).append(i)
        if nombre not in nodo:
            nodo[nombre] = i

    sale = io.BytesIO()
    Image.fromarray((nueva * 255 + 0.5).astype(np.uint8)).save(sale, "PNG", optimize=True)
    j["images"][0]["bufferView"] = anexar(j, b, sale.getvalue())
    j["images"][0]["mimeType"] = "image/png"

    while len(b) % 4:
        b.append(0)
    j["buffers"][0]["byteLength"] = len(b)
    t = json.dumps(j, separators=(",", ":")).encode()
    t += b" " * (-len(t) % 4)
    with open(salida, "wb") as f:
        f.write(struct.pack("<4sIII4s", b"glTF", 2, 28 + len(t) + len(b), len(t), b"JSON") + t)
        f.write(struct.pack("<I4s", len(b), b"BIN\0") + b)


main(*sys.argv[1:5])

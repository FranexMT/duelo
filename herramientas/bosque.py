"""Junta en un solo glb las piezas de KayKit Forest Nature Pack que usa el valle.

Uso: python3 herramientas/bosque.py <carpeta Assets/gltf del paquete> assets/bosque/bosque.glb
El orden de PIEZAS es el índice de cada malla: véase `PIEZAS` en `src/bosque.rs`.
Sin materiales ni texturas: el juego pinta cada zona con su propia paleta.
"""
import json
import struct
import sys
from pathlib import Path

PIEZAS = """Tree_4_A Tree_4_B Tree_4_C
Tree_1_A Tree_1_B Tree_1_C Tree_2_B Tree_2_C Tree_3_B Tree_3_C
Tree_Bare_1_A Tree_Bare_1_B Tree_Bare_1_C Tree_Bare_2_A Tree_Bare_2_B Tree_Bare_2_C
Bush_1_B Bush_1_C Bush_1_E Bush_2_C Bush_2_D Bush_4_C Bush_4_D
Grass_1_B_Singlesided Grass_1_C_Singlesided Grass_1_D_Singlesided
Grass_2_B_Singlesided Grass_2_C_Singlesided Grass_2_D_Singlesided
Rock_1_J Rock_1_K Rock_1_L Rock_1_M Rock_1_N Rock_1_O
Rock_3_G Rock_3_H Rock_3_K Rock_3_M Rock_3_Q
Rock_1_A Rock_1_D Rock_2_B Rock_3_A""".split()

origen, destino = Path(sys.argv[1]), Path(sys.argv[2])
datos, vistas, accesos, mallas = bytearray(), [], [], []
for nombre in PIEZAS:
    j = json.loads((origen / f"{nombre}_Color1.gltf").read_text())
    crudo = (origen / j["buffers"][0]["uri"]).read_bytes()
    (primitiva,) = j["meshes"][0]["primitives"]

    def copiar(indice):
        a = dict(j["accessors"][indice])
        v = j["bufferViews"][a["bufferView"]]
        assert "byteStride" not in v and not a.get("byteOffset")
        datos.extend(b"\0" * (-len(datos) % 4))
        ini = v.get("byteOffset", 0)
        vistas.append({"buffer": 0, "byteOffset": len(datos), "byteLength": v["byteLength"]})
        datos.extend(crudo[ini : ini + v["byteLength"]])
        a["bufferView"] = len(vistas) - 1
        accesos.append(a)
        return len(accesos) - 1

    atributos = {k: copiar(primitiva["attributes"][k]) for k in ("POSITION", "NORMAL", "TEXCOORD_0")}
    mallas.append({"name": nombre, "primitives": [{"attributes": atributos, "indices": copiar(primitiva["indices"])}]})

datos.extend(b"\0" * (-len(datos) % 4))
texto = json.dumps(
    {"asset": {"version": "2.0"}, "buffers": [{"byteLength": len(datos)}], "bufferViews": vistas, "accessors": accesos, "meshes": mallas},
    separators=(",", ":"),
).encode()
texto += b" " * (-len(texto) % 4)
destino.parent.mkdir(parents=True, exist_ok=True)
destino.write_bytes(
    struct.pack("<4sII", b"glTF", 2, 28 + len(texto) + len(datos))
    + struct.pack("<I4s", len(texto), b"JSON") + texto
    + struct.pack("<I4s", len(datos), b"BIN\0") + datos
)
print(len(mallas), "piezas,", destino.stat().st_size // 1024, "KB")

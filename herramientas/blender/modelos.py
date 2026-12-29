"""Modela las armas y las piezas de Kael y de los jefes, y las exporta en glb.
Uso: blender -b --factory-startup -P herramientas/blender/modelos.py -- <carpeta de salida>
Después, herramientas/blender/injertar.py cuelga las piezas de cada esqueleto.
Medidas en metros: Z arriba, el frente mira a -Y, la empuñadura de las armas en el origen."""
import math
import os
import random
import sys

import bmesh
import bpy
from mathutils import Matrix, Vector

SALIDA = sys.argv[sys.argv.index("--") + 1]
bpy.ops.wm.read_factory_settings(use_empty=True)
MATS = {}


def mat(nombre, color, brillo=0.0, metal=0.0, aspero=0.55):
    """Material liso; con brillo, además emite su color."""
    if nombre not in MATS:
        m = bpy.data.materials.new(nombre)
        m.use_nodes = True
        p = m.node_tree.nodes["Principled BSDF"]
        p.inputs["Base Color"].default_value = (*color, 1)
        p.inputs["Metallic"].default_value = metal
        p.inputs["Roughness"].default_value = aspero
        if brillo:
            p.inputs["Emission Color"].default_value = (*color, 1)
            p.inputs["Emission Strength"].default_value = brillo
        MATS[nombre] = m
    return MATS[nombre]


ORO = mat("oro", (0.85, 0.50, 0.10), metal=0.25, aspero=0.35)
ACERO = mat("acero", (0.42, 0.47, 0.56), metal=0.25, aspero=0.35)
CUERO = mat("cuero", (0.16, 0.07, 0.035), aspero=0.8)


class Pieza:
    """Acumula formas en una sola malla con varios materiales."""

    def __init__(self, nombre, pivote=(0, 0, 0)):
        self.nombre, self.pivote = nombre, Vector(pivote)
        self.bm, self.mats = bmesh.new(), []

    def _pinta(self, caras, m):
        if m not in self.mats:
            self.mats.append(m)
        for c in caras:
            c.material_index = self.mats.index(m)

    def _suma(self, bm, m):
        """Mete otra malla en esta."""
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        nuevos = {v: self.bm.verts.new(v.co) for v in bm.verts}
        self._pinta([self.bm.faces.new([nuevos[v] for v in c.verts]) for c in bm.faces], m)
        bm.free()

    def tubo(self, puntos, radios, m, lados=10, aplana=1.0, tapas=True):
        """Tubo que sigue una curva; un radio 0 lo cierra en punta."""
        bm = bmesh.new()
        pts = [Vector(p) for p in puntos]
        ref = None
        anillos = []
        for i, p in enumerate(pts):
            t = (pts[min(i + 1, len(pts) - 1)] - pts[max(i - 1, 0)]).normalized()
            if ref is None:
                ref = Vector((0, 1, 0)) if abs(t.y) < 0.9 else Vector((1, 0, 0))
            ref = (ref - t * ref.dot(t)).normalized()
            lado = t.cross(ref)
            if radios[i] <= 1e-6:
                anillos.append([bm.verts.new(p)])
                continue
            anillos.append([
                bm.verts.new(p + (lado * math.cos(a) + ref * math.sin(a) * aplana) * radios[i])
                for a in (math.tau * k / lados for k in range(lados))
            ])
        for a, b in zip(anillos, anillos[1:]):
            for k in range(lados):
                j = (k + 1) % lados
                q = [a[k % len(a)], a[j % len(a)], b[j % len(b)], b[k % len(b)]]
                bm.faces.new(list(dict.fromkeys(q)))
        if tapas:
            for a in (anillos[0], anillos[-1]):
                if len(a) > 2:
                    bm.faces.new(a)
        self._suma(bm, m)

    def hoja(self, contorno, grosor, m, filo=0.03, y=0.0, bisel=None):
        """Placa plana en XZ con el borde afilado; `bisel` pinta el filo aparte."""
        for lado in (1, -1):
            bm = bmesh.new()
            c = bm.faces.new([bm.verts.new((x, 0, z)) for x, z in contorno])
            bm.normal_update()
            r = bmesh.ops.inset_region(bm, faces=[c], thickness=filo, use_even_offset=True, use_boundary=True)
            for v in c.verts:
                v.co.y = lado * grosor
            for v in bm.verts:
                v.co.y += y
            bmesh.ops.triangulate(bm, faces=[c])
            borde = set(r["faces"])
            nuevos = {v: self.bm.verts.new(v.co) for v in bm.verts}
            for f in bm.faces:
                vs = [nuevos[v] for v in f.verts]
                # Que cada cara mire hacia fuera de la placa.
                f.normal_update()
                n = f.normal
                g = self.bm.faces.new(vs if n.y * lado > 0 else vs[::-1])
                self._pinta([g], bisel if bisel and f in borde else m)
            bm.free()

    def bola(self, centro, radio, m, escala=(1, 1, 1), detalle=2, corta=None, giro=None):
        bm = bmesh.new()
        bmesh.ops.create_icosphere(bm, subdivisions=detalle, radius=radio)
        if corta is not None:
            r = bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=(0, 0, corta * radio), plane_no=(0, 0, 1), clear_inner=True)
            bordes = [e for e in r["geom_cut"] if isinstance(e, bmesh.types.BMEdge)]
            bmesh.ops.contextual_create(bm, geom=bordes)
        for v in bm.verts:
            v.co = Vector((v.co.x * escala[0], v.co.y * escala[1], v.co.z * escala[2]))
            if giro:
                v.co = giro @ v.co
            v.co += Vector(centro)
        self._suma(bm, m)

    def caja(self, centro, medidas, m, bisel=0.02, giro=None):
        bm = bmesh.new()
        bmesh.ops.create_cube(bm, size=1)
        for v in bm.verts:
            v.co = Vector((v.co.x * medidas[0], v.co.y * medidas[1], v.co.z * medidas[2]))
        bmesh.ops.bevel(bm, geom=bm.edges[:], offset=bisel, segments=2, affect="EDGES", profile=0.5)
        for v in bm.verts:
            if giro:
                v.co = giro @ v.co
            v.co += Vector(centro)
        self._suma(bm, m)

    def cristal(self, base, punta, radio, m, lados=6, hombro=0.7):
        a, b = Vector(base), Vector(punta)
        self.tubo([a, a.lerp(b, 0.12), a.lerp(b, hombro), b], [0, radio * 0.75, radio, 0], m, lados)

    def anillo(self, centro, rx, ry, grueso, m, alto=1.0, n=24, lados=8, onda=None):
        """Aro horizontal de sección ovalada."""
        bm = bmesh.new()
        aros = []
        for i in range(n):
            a = math.tau * i / n
            g = grueso * (onda(a) if onda else 1.0)
            aros.append([
                bm.verts.new(Vector(centro) + Vector((
                    math.cos(a) * (rx + math.cos(b) * g),
                    math.sin(a) * (ry + math.cos(b) * g),
                    math.sin(b) * g * alto,
                )))
                for b in (math.tau * k / lados for k in range(lados))
            ])
        for i in range(n):
            for k in range(lados):
                a, b = aros[i], aros[(i + 1) % n]
                bm.faces.new([a[k], b[k], b[(k + 1) % lados], a[(k + 1) % lados]])
        self._suma(bm, m)

    def acaba(self, angulo=38):
        me = bpy.data.meshes.new(self.nombre)
        for v in self.bm.verts:
            v.co -= self.pivote
        self.bm.normal_update()
        self.bm.to_mesh(me)
        self.bm.free()
        for m in self.mats:
            me.materials.append(m)
        me.shade_smooth()
        me.set_sharp_from_angle(angle=math.radians(angulo))
        o = bpy.data.objects.new(self.nombre, me)
        o.location = self.pivote
        bpy.context.scene.collection.objects.link(o)
        return o


def exporta(objetos, archivo):
    bpy.ops.object.select_all(action="DESELECT")
    for o in objetos:
        o.select_set(True)
    bpy.ops.export_scene.gltf(
        filepath=os.path.join(SALIDA, archivo), export_format="GLB", use_selection=True,
        export_yup=True, export_animations=False, export_texcoords=False,
    )


def arco(cx, cz, r, a0, a1, n):
    return [(cx + r * math.cos(math.radians(a0 + (a1 - a0) * i / n)), cz + r * math.sin(math.radians(a0 + (a1 - a0) * i / n))) for i in range(n + 1)]


def empunadura(p, z0, z1, r, m, vueltas):
    """Mango con cuero enrollado."""
    p.tubo([(0, 0, z0), (0, 0, z1)], [r, r], m, 10)
    for i in range(vueltas):
        z = z0 + (z1 - z0) * (i + 0.5) / vueltas
        d = (z1 - z0) / vueltas * 0.36
        p.tubo([(0, 0, z - d), (0, 0, z), (0, 0, z + d)], [r, r * 1.22, r], m, 10, tapas=False)


def espada():
    """Hoja pálida con el filo encendido y una luna creciente por guarda."""
    p = Pieza("EspadaLunar")
    plata = mat("plata_lunar", (0.62, 0.62, 0.86), metal=0.2, aspero=0.3)
    luz = mat("luz_lunar", (0.50, 0.38, 1.0), 5.0)
    noche = mat("noche", (0.07, 0.055, 0.20))
    empunadura(p, -0.24, 0.10, 0.045, noche, 5)
    p.bola((0, 0, -0.30), 0.075, ORO)
    p.bola((0, 0, -0.30), 0.05, luz, (0.8, 1.75, 0.8))
    # Luna creciente con las puntas hacia la hoja.
    luna = arco(0, 0.30, 0.30, 172, 368, 18) + arco(0, 0.385, 0.262, -8, -172, 16)
    p.hoja(luna, 0.055, ORO, 0.022)
    p.bola((0, 0, 0.09), 0.062, luz, (1, 1.25, 1))
    # Hoja algo curva, que se ensancha antes de la punta.
    izq, der = [], []
    for i in range(13):
        t = i / 12
        z = 0.14 + 1.22 * t
        eje = 0.10 * t * t
        ancho = 0.085 + 0.035 * math.sin(math.pi * min(t * 1.15, 1.0))
        izq.append((eje - ancho, z))
        der.append((eje + ancho * (1.0 if t < 0.8 else 1 - (t - 0.8) * 2.2), z))
    p.hoja(der + [(0.20, 1.56)] + izq[::-1], 0.034, plata, 0.036, bisel=luz)
    # Fases de la luna grabadas.
    for i, r in enumerate((0.040, 0.033, 0.026, 0.019)):
        z = 0.52 + i * 0.18
        t = (z - 0.14) / 1.22
        p.bola((0.10 * t * t, 0, z), r, luz, (1, 0.042 / r, 1), 2)
    return p.acaba()


def hacha():
    """Obsidiana agrietada por la lava, con dos hojas desiguales."""
    p = Pieza("HachaVolcanica")
    piedra = mat("obsidiana", (0.060, 0.045, 0.055), aspero=0.45)
    roca = mat("roca", (0.17, 0.11, 0.10), aspero=0.85)
    lava = mat("lava", (1.0, 0.20, 0.02), 6.0)
    madera = mat("madera_quemada", (0.13, 0.055, 0.03), aspero=0.8)
    p.tubo([(0, 0, -0.55), (0.015, 0, -0.1), (-0.015, 0, 0.5), (0, 0, 1.22)], [0.05, 0.045, 0.045, 0.055], madera, 10)
    empunadura(p, -0.20, 0.16, 0.05, CUERO, 5)
    p.tubo([(0, 0, -0.66), (0, 0, -0.60), (0, 0, -0.52)], [0.0, 0.085, 0.06], roca, 6)
    grande = [(0.05, 0.78), (0.20, 0.74), (0.36, 0.55), (0.52, 0.42), (0.62, 0.62), (0.66, 0.86), (0.64, 1.10), (0.55, 1.34), (0.38, 1.20), (0.20, 1.10), (0.05, 1.10)]
    chica = [(-0.05, 1.10), (-0.18, 1.08), (-0.34, 1.20), (-0.44, 1.05), (-0.46, 0.90), (-0.40, 0.70), (-0.20, 0.80), (-0.05, 0.78)]
    p.hoja(grande, 0.075, piedra, 0.05, bisel=lava)
    p.hoja(chica, 0.065, piedra, 0.042, bisel=lava)
    p.caja((0, 0, 0.94), (0.20, 0.23, 0.40), roca, 0.035)
    p.bola((0, 0, 0.94), 0.085, lava, (1, 1.55, 1), 1)
    p.tubo([(0, 0, 1.12), (0, 0, 1.22), (0, 0, 1.44)], [0.075, 0.085, 0], piedra, 5)
    # Grietas: tiras finas que asoman por las dos caras.
    grietas = [
        [(0.12, 0.96), (0.24, 0.90), (0.32, 0.97), (0.43, 0.88), (0.53, 0.90)],
        [(0.32, 0.97), (0.40, 1.08), (0.50, 1.10)],
        [(0.24, 0.90), (0.34, 0.78), (0.44, 0.72), (0.50, 0.62)],
        [(-0.12, 0.95), (-0.22, 0.99), (-0.29, 0.91), (-0.37, 0.93)],
    ]
    for g in grietas:
        for lado in (1, -1):
            y = 0.072 if g[0][0] > 0 else 0.062
            p.tubo([(x, lado * y, z) for x, z in g], [0.020] + [0.015] * (len(g) - 2) + [0.0], lava, 4)
    return p.acaba()


def daga():
    """Hoja en zigzag, como un rayo."""
    p = Pieza("DagaTormenta")
    hierro = mat("hierro_tormenta", (0.10, 0.13, 0.22), metal=0.2, aspero=0.4)
    rayo = mat("rayo", (1.0, 0.80, 0.12), 4.0)
    azul = mat("cuero_azul", (0.05, 0.08, 0.20), aspero=0.8)
    empunadura(p, -0.17, 0.09, 0.042, azul, 4)
    p.tubo([(0, 0, -0.27), (0, 0, -0.21), (0, 0, -0.16)], [0, 0.065, 0.045], ORO, 6)
    # Guarda en dos alas hacia delante.
    p.hoja([(-0.05, 0.07), (0.05, 0.07), (0.22, 0.24), (0.13, 0.21), (0.05, 0.17), (-0.05, 0.17), (-0.13, 0.21), (-0.22, 0.24)], 0.045, ORO, 0.016)
    zig = [(0.075, 0.15), (0.115, 0.42), (0.035, 0.44), (0.125, 0.72), (0.045, 0.73), (0.06, 1.06),
           (-0.055, 0.64), (0.02, 0.62), (-0.095, 0.34), (-0.02, 0.33), (-0.075, 0.15)]
    p.hoja(zig, 0.036, hierro, 0.021, bisel=rayo)
    p.bola((0, 0, 0.13), 0.042, rayo, (1, 1.5, 1), 1)
    return p.acaba()


def baculo():
    """Ramas heladas que sujetan un cristal."""
    p = Pieza("BaculoGlacial")
    palo = mat("madera_helada", (0.16, 0.22, 0.34), aspero=0.6)
    hielo = mat("hielo", (0.30, 0.75, 1.0), 1.6, aspero=0.15)
    nucleo = mat("nucleo_hielo", (0.45, 0.88, 1.0), 4.5)
    nieve = mat("nieve", (0.80, 0.90, 1.0), aspero=0.7)
    p.tubo([(0, 0, -0.95), (0.02, 0, -0.5), (-0.015, 0, 0.0), (0.02, 0, 0.45), (0, 0, 0.82)], [0.038, 0.042, 0.046, 0.05, 0.062], palo, 9)
    empunadura(p, -0.16, 0.16, 0.05, CUERO, 5)
    p.cristal((0, 0, -0.88), (0, 0, -1.10), 0.06, hielo)
    for z, r in ((0.30, 0.066), (0.74, 0.080), (-0.78, 0.058)):
        p.tubo([(0, 0, z - 0.03), (0, 0, z), (0, 0, z + 0.03)], [r * 0.9, r, r * 0.9], ACERO, 10)
    # Garras que abrazan el cristal, a 120 grados.
    for k in range(4):
        a = math.tau * k / 4
        d = Vector((math.cos(a), math.sin(a), 0))
        pts = [d * 0.03 + Vector((0, 0, 0.78)), d * 0.17 + Vector((0, 0, 0.88)), d * 0.225 + Vector((0, 0, 1.03)), d * 0.17 + Vector((0, 0, 1.20)), d * 0.12 + Vector((0, 0, 1.30))]
        p.tubo(pts, [0.05, 0.045, 0.036, 0.024, 0.0], palo, 6)
        p.bola(d * 0.19 + Vector((0, 0, 0.915)), 0.036, nieve, (1.2, 1.2, 0.6), 1)
    p.cristal((0, 0, 0.84), (0, 0, 1.50), 0.115, nucleo, 6, 0.55)
    for k, (h, r) in enumerate(((0.30, 0.05), (0.24, 0.042), (0.27, 0.046))):
        a = math.tau * (k + 0.4) / 3
        d = Vector((math.cos(a), math.sin(a), 0))
        p.cristal(d * 0.07 + Vector((0, 0, 0.86)), d * 0.20 + Vector((0, 0, 0.90 + h * 1.3)), r, hielo, 5)
    return p.acaba(25)


def tela(piezas, nombre, padre, origen, tramos, anchos, paso, m, pico=0.45, curva=0.0):
    """Tela que ondea: cadena de tramos, cada uno con su eje. El juego mueve los nodos Cola*."""
    paso = Vector(paso)
    g = 0.016
    for i in range(tramos):
        a = Vector(origen) + paso * i
        b = a + paso * 1.04
        w0 = anchos[0] + (anchos[1] - anchos[0]) * i / tramos
        w1 = anchos[0] + (anchos[1] - anchos[0]) * (i + 1) / tramos
        q = Pieza(f"{nombre}{i}@{padre}", a)
        bm = bmesh.new()
        aros = [
            [bm.verts.new(c + Vector(v)) for v in ((-w, -g - curva, 0), (0, -g * 1.8, 0), (w, -g - curva, 0), (w, g - curva, 0), (0, g * 0.4, 0), (-w, g - curva, 0))]
            for c, w in ((a, w0), (a.lerp(b, 0.5), (w0 + w1) / 2), (b, w1))
        ]
        if i == tramos - 1:
            # Corte en pico.
            for v in (aros[2][1], aros[2][4]):
                v.co -= paso * pico
        for r, s in zip(aros, aros[1:]):
            for k in range(6):
                bm.faces.new([r[k], r[(k + 1) % 6], s[(k + 1) % 6], s[k]])
        bm.faces.new(aros[0])
        bm.faces.new([aros[2][0], aros[2][1], aros[2][4], aros[2][5]])
        bm.faces.new([aros[2][1], aros[2][2], aros[2][3], aros[2][4]])
        q._suma(bm, m)
        piezas.append(q.acaba(60))
        padre = f"{nombre}{i}"


def calavera(p, c, s, luz, giro=None):
    """Calavera pequeña que mira a -Y."""
    g = giro or Matrix.Identity(3)
    c = Vector(c)
    hueso = mat("hueso", (0.66, 0.52, 0.36), aspero=0.7)
    p.bola(c, 0.5 * s, hueso, (0.92, 1.0, 0.9), 2, giro=g)
    p.caja(c + g @ Vector((0, -0.24, -0.40)) * s, (0.50 * s, 0.42 * s, 0.34 * s), hueso, 0.08 * s, g)
    for x in (-0.19, 0.19):
        p.bola(c + g @ Vector((x, -0.42, -0.02)) * s, 0.13 * s, luz, (1, 0.7, 1.1), 1, giro=g)
    for x in (-0.14, 0.0, 0.14):
        p.caja(c + g @ Vector((x, -0.44, -0.52)) * s, (0.09 * s, 0.07 * s, 0.14 * s), hueso, 0.015 * s, g)


def cuerno(p, puntos, r, m, lados=8):
    """Cuerno que se afila siguiendo una curva suave."""
    pts = [Vector(q) for q in puntos]
    fino = []
    for i in range(len(pts) - 1):
        a, b = pts[max(i - 1, 0)], pts[i]
        c, d = pts[i + 1], pts[min(i + 2, len(pts) - 1)]
        for t in (0, 0.34, 0.67):
            fino.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t ** 3))
    fino.append(pts[-1])
    n = len(fino) - 1
    p.tubo(fino, [r * (1 - (i / n) ** 1.5) for i in range(n)] + [0], m, lados)


def vharos():
    """Rey de los Huesos: corona, cuernos, coraza negra y capa real."""
    piezas = []
    hierro = mat("hierro_negro", (0.055, 0.050, 0.065), metal=0.2, aspero=0.45)
    oro = mat("oro_viejo", (0.72, 0.36, 0.06), metal=0.25, aspero=0.4)
    asta = mat("asta", (0.10, 0.075, 0.07), aspero=0.6)
    manto = mat("manto_real", (0.50, 0.018, 0.035), aspero=0.85)
    piel = mat("pelaje", (0.34, 0.30, 0.27), aspero=0.95)
    ascua = mat("ascua", (1.0, 0.12, 0.04), 4.0)

    p = Pieza("Corona@head")
    p.bola((0, 0.01, 1.82), 0.50, hierro, (0.97, 1.0, 0.92), 3, 0.2)
    p.anillo((0, 0.01, 1.965), 0.470, 0.490, 0.050, oro, 2.0, 28)
    for i in range(9):
        a = math.tau * i / 9 - math.pi / 2
        d = Vector((math.cos(a) * 0.49, math.sin(a) * 0.51, 0))
        h = 0.50 if i == 0 else (0.36 if i % 2 else 0.24)
        b = Vector((0, 0.01, 2.00)) + d
        p.tubo([b, b + d * 0.10 + Vector((0, 0, h * 0.45)), b + d * 0.22 + Vector((0, 0, h))], [0.085, 0.062, 0], oro, 5, 0.6)
        p.bola((d.x * 1.09, 0.01 + d.y * 1.09, 1.965), 0.036 if i else 0.070, ascua, (1, 1, 1.25), 1)
    for s in (1, -1):
        p.tubo([(s * 0.40, 0.06, 1.86), (s * 0.60, 0.06, 1.93)], [0.165, 0.135], oro, 10)
        cuerno(p, [(s * 0.52, 0.06, 1.90), (s * 0.82, 0.08, 1.94), (s * 1.04, 0.02, 2.18), (s * 1.02, -0.12, 2.52), (s * 0.82, -0.26, 2.76)], 0.135, asta)
    piezas.append(p.acaba())

    p = Pieza("Coraza@chest")
    p.bola((0, -0.005, 0.99), 0.44, hierro, (0.98, 0.90, 0.72), 2)
    p.anillo((0, -0.005, 0.80), 0.375, 0.345, 0.030, oro, 1.1, 28)
    for s in (1, -1):
        for k in range(3):
            z = 1.08 - k * 0.095
            p.tubo([(s * 0.05, -0.405 + k * 0.004, z - 0.02), (s * 0.18, -0.375, z + 0.005), (s * 0.30, -0.275, z + 0.045)], [0.024, 0.022, 0.0], oro, 6)
    p.bola((0, -0.385, 1.01), 0.075, ascua, (0.9, 0.7, 1.3), 1)
    # Cuello de piel.
    random.seed(3)
    for capa, (z, r, l) in enumerate(((1.25, 0.27, 0.26), (1.18, 0.33, 0.25))):
        for i in range(15):
            a = math.tau * (i + capa * 0.5) / 15
            d = Vector((math.cos(a), math.sin(a) * 0.95, 0))
            b = d * r * 0.75 + Vector((0, 0, z))
            p.tubo([b, b + d * l * 0.5 + Vector((0, 0, 0.03)), b + d * l * random.uniform(0.9, 1.15) - Vector((0, 0, 0.12))], [0.09, 0.085, 0], piel, 5, 0.7)
    piezas.append(p.acaba())

    # Faldón de placas y paño central.
    p = Pieza("Faldon@hips")
    p.anillo((0, 0.0, 0.60), 0.365, 0.335, 0.045, oro, 1.1, 24)
    for g in (-125, -65, 65, 125, 180):
        a = math.radians(g)
        d = Vector((math.sin(a), -math.cos(a), 0))
        giro = Matrix.Rotation(a, 3, "Z") @ Matrix.Rotation(math.radians(-16), 3, "X")
        c = Vector((d.x * 0.43, d.y * 0.40, 0.44))
        p.caja(c, (0.27, 0.045, 0.32), hierro, 0.018, giro)
        p.caja(c + giro @ Vector((0, -0.012, -0.14)), (0.285, 0.05, 0.04), oro, 0.012, giro)
    p.caja((0, -0.41, 0.41), (0.19, 0.022, 0.40), manto, 0.008, Matrix.Rotation(math.radians(-9), 3, "X"))
    calavera(p, (0, -0.40, 0.62), 0.17, ascua)
    piezas.append(p.acaba())

    tela(piezas, "ColaR", "chest", (0, 0.37, 1.16), 5, (0.30, 0.62), (0, 0.05, -0.205), manto, 0.25, 0.09)

    for lado, s in ((1, "l"), (-1, "r")):
        p = Pieza(f"Hombrera@upperarm.{s}")
        for x, r in ((0.45, 0.190), (0.36, 0.225), (0.26, 0.260)):
            p.bola((lado * x, 0, 1.13), r, hierro, (0.72, 1.0, 1.0), 2, 0.05)
            p.anillo((lado * x, 0, 1.140), r * 0.71, r * 0.99, 0.017, oro, 1.2, 20, 6)
        if lado > 0:
            calavera(p, (0.33, 0, 1.43), 0.30, ascua, Matrix.Rotation(math.radians(25), 3, "Z"))
        else:
            for y, h in ((-0.12, 0.22), (0.0, 0.32), (0.12, 0.22)):
                p.tubo([(-0.28, y, 1.30), (-0.31, y * 1.2, 1.40), (-0.40, y * 1.6, 1.36 + h)], [0.060, 0.050, 0], oro, 6)
        piezas.append(p.acaba())
        p = Pieza(f"Brazal@lowerarm.{s}")
        p.tubo([(lado * x, 0, 1.107) for x in (0.50, 0.53, 0.72, 0.76)], [0.120, 0.135, 0.185, 0.170], hierro, 10)
        p.tubo([(lado * x, 0, 1.107) for x in (0.725, 0.745, 0.765)], [0.178, 0.202, 0.180], oro, 10)
        for x in (0.57, 0.65):
            p.tubo([(lado * x, 0.09, 1.19), (lado * (x - 0.02), 0.16, 1.27), (lado * (x - 0.08), 0.24, 1.34)], [0.04, 0.033, 0], oro, 5)
        piezas.append(p.acaba())
        p = Pieza(f"Greba@lowerleg.{s}")
        p.bola((lado * 0.171, -0.075, 0.33), 0.115, hierro, (1.05, 0.8, 1.0))
        p.tubo([(lado * 0.171, -0.14, 0.34), (lado * 0.171, -0.20, 0.37), (lado * 0.171, -0.25, 0.47)], [0.05, 0.04, 0], oro, 6)
        piezas.append(p.acaba())
    return piezas


def morwen():
    """Nigromante: capucha con astas, halo de esquirlas y túnica que tapa los pies."""
    piezas = []
    tunica = mat("tunica_sombra", (0.060, 0.022, 0.115), aspero=0.9)
    forro = mat("forro", (0.17, 0.035, 0.26), aspero=0.9)
    oro = mat("plata_vieja", (0.42, 0.40, 0.50), metal=0.25, aspero=0.4)
    asta = mat("asta_palida", (0.50, 0.40, 0.30), aspero=0.7)
    pluma = mat("pluma", (0.022, 0.016, 0.040), aspero=0.7)
    alma = mat("alma", (0.55, 0.12, 1.0), 4.0)

    p = Pieza("Capucha@head")
    aros = [(-0.40, 1.70, 0.50), (-0.30, 1.73, 0.565), (-0.05, 1.76, 0.60), (0.22, 1.77, 0.56), (0.45, 1.76, 0.42), (0.62, 1.72, 0.25), (0.80, 1.60, 0.0)]
    p.tubo([(0, y, z) for y, z, _ in aros], [r for *_, r in aros], tunica, 14, tapas=False)
    borde = [(0.50 * math.cos(a), -0.42 - 0.06 * math.sin(a), 1.70 + 0.50 * math.sin(a)) for a in (math.tau * k / 24 for k in range(25))]
    p.tubo(borde, [0.048] * 25, forro, 6, tapas=False)
    p.bola((0, -0.50, 2.17), 0.07, alma, (0.8, 0.6, 1.4), 1)
    for s in (1, -1):
        tronco = [(s * 0.30, 0.0, 2.18), (s * 0.48, 0.04, 2.42), (s * 0.78, 0.06, 2.58), (s * 0.92, 0.0, 2.86), (s * 0.86, -0.08, 3.12)]
        cuerno(p, tronco, 0.080, asta, 7)
        for a, b, c, r in (
            ((0.46, 0.04, 2.40), (0.40, -0.06, 2.62), (0.46, -0.16, 2.82), 0.052),
            ((0.76, 0.06, 2.57), (0.98, 0.0, 2.62), (1.16, -0.08, 2.76), 0.050),
            ((0.90, 0.01, 2.80), (1.04, -0.02, 2.94), (1.10, -0.06, 3.10), 0.036),
        ):
            cuerno(p, [(s * q[0], q[1], q[2]) for q in (a, b, c)], r, asta, 6)
        # Cuentas que cuelgan de las astas.
        for x, z0, l in ((0.80, 2.56, 0.26), (1.02, 2.64, 0.18)):
            p.tubo([(s * x, 0.03, z0), (s * x, 0.03, z0 - l)], [0.008, 0.008], oro, 4)
            p.cristal((s * x, 0.03, z0 - l + 0.03), (s * x, 0.03, z0 - l - 0.13), 0.035, alma, 4)
    piezas.append(p.acaba())

    # Halo que el juego hace girar.
    centro = Vector((0, 0.70, 1.95))
    p = Pieza("Halo@chest", centro)
    aro = [centro + Vector((math.cos(a), 0, math.sin(a))) * 0.74 for a in (math.tau * k / 40 for k in range(41))]
    p.tubo(aro, [0.017] * 41, alma, 5, tapas=False)
    for k in range(8):
        a = math.tau * k / 8
        d = Vector((math.cos(a), 0, math.sin(a)))
        p.cristal(centro + d * 0.66, centro + d * (1.10 if k % 2 == 0 else 0.92), 0.052, oro if k % 2 else alma, 4, 0.35)
    piezas.append(p.acaba())

    # Manto de plumas y amuleto.
    p = Pieza("Manto@chest")
    random.seed(5)
    for z, r, l, n, sube in ((1.12, 0.32, 0.34, 15, -0.26), (1.21, 0.26, 0.32, 13, -0.16)):
        for i in range(n):
            a = math.tau * (i + (0.5 if n == 13 else 0)) / n
            d = Vector((math.cos(a), math.sin(a) * 0.9, 0))
            b = d * r * 0.8 + Vector((0, 0, z))
            p.tubo([b, b + d * l * 0.55 + Vector((0, 0, 0.02)), b + d * l * random.uniform(0.95, 1.2) + Vector((0, 0, sube))], [0.085, 0.080, 0], pluma, 4, 0.45)
    # Gola alta por detrás.
    for i in range(7):
        a = math.radians(-66 + 22 * i)
        d = Vector((math.sin(a), math.cos(a), 0))
        b = d * 0.30 + Vector((0, 0, 1.20))
        p.tubo([b, b + d * 0.24 + Vector((0, 0, 0.20)), b + d * 0.46 + Vector((0, 0, 0.44 + 0.08 * math.cos(a)))], [0.09, 0.085, 0], forro, 4, 0.5)
    p.bola((0, -0.40, 1.00), 0.085, oro, (1, 0.5, 1))
    p.bola((0, -0.43, 1.00), 0.062, alma, (0.9, 0.6, 1.15), 1)
    piezas.append(p.acaba(30))

    # Falda acampanada con el bajo roto.
    p = Pieza("Falda@hips")
    bm = bmesh.new()
    n = 24
    filas = []
    for z, r in ((0.66, 0.37), (0.50, 0.43), (0.28, 0.50), (0.06, 0.60)):
        filas.append([
            bm.verts.new((
                math.cos(math.tau * k / n) * (r + (0.028 if k % 2 else -0.02) * (0.66 - z) * 2),
                math.sin(math.tau * k / n) * (r * 0.94 + (0.028 if k % 2 else -0.02) * (0.66 - z) * 2),
                z + (random.uniform(0.0, 0.13) * (k % 2) if z < 0.1 else 0),
            ))
            for k in range(n)
        ])
    for a, b in zip(filas, filas[1:]):
        for k in range(n):
            bm.faces.new([a[k], a[(k + 1) % n], b[(k + 1) % n], b[k]])
    p._suma(bm, tunica)
    p.anillo((0, 0, 0.63), 0.375, 0.350, 0.040, oro, 1.1, 24)
    for g, t in ((-42, 0.19), (0, 0.22), (42, 0.19)):
        a = math.radians(g)
        calavera(p, (math.sin(a) * 0.42, -math.cos(a) * 0.42, 0.55), t, alma, Matrix.Rotation(a, 3, "Z"))
    piezas.append(p.acaba(30))

    for lado, s in ((1, "l"), (-1, "r")):
        p = Pieza(f"Manga@lowerarm.{s}")
        p.tubo([(lado * 0.46, 0, 1.107), (lado * 0.60, 0, 1.095), (lado * 0.80, 0, 1.06)], [0.145, 0.190, 0.265], tunica, 12, tapas=False)
        p.tubo([(lado * 0.785, 0, 1.063), (lado * 0.805, 0, 1.06), (lado * 0.825, 0, 1.055)], [0.258, 0.280, 0.262], forro, 12, tapas=False)
        piezas.append(p.acaba())
    tela(piezas, "ColaM", "chest", (-0.17, 0.36, 1.10), 5, (0.10, 0.15), (-0.03, 0.06, -0.19), forro, 0.6)
    tela(piezas, "ColaN", "chest", (0.17, 0.36, 1.10), 5, (0.10, 0.15), (0.03, 0.06, -0.19), forro, 0.6)
    return piezas


def espadon():
    """Mandoble del rey: hierro negro con runas al rojo."""
    p = Pieza("EspadonReal")
    hierro = mat("hierro_negro", (0.055, 0.050, 0.065))
    acero = mat("filo_mellado", (0.30, 0.29, 0.33), metal=0.25, aspero=0.35)
    oro, ascua = mat("oro_viejo", (0.72, 0.36, 0.06)), mat("ascua", (1.0, 0.12, 0.04), 4.0)
    empunadura(p, -0.30, 0.12, 0.046, CUERO, 6)
    p.tubo([(0, 0, -0.46), (0, 0, -0.38), (0, 0, -0.29)], [0, 0.085, 0.055], oro, 6)
    for s in (1, -1):
        cuerno(p, [(s * 0.02, 0, 0.14), (s * 0.20, 0, 0.13), (s * 0.34, 0, 0.21), (s * 0.40, 0, 0.36)], 0.070, oro, 6)
    hoja = [(0.10, 0.16), (0.15, 0.30), (0.13, 0.62), (0.165, 0.66), (0.15, 0.98), (0.20, 1.03), (0.19, 1.34), (0.0, 1.66),
            (-0.17, 1.40), (-0.18, 1.12), (-0.14, 1.08), (-0.155, 0.76), (-0.125, 0.72), (-0.15, 0.30), (-0.10, 0.16)]
    p.hoja(hoja, 0.050, hierro, 0.045, bisel=acero)
    for lado in (1, -1):
        y = lado * 0.050
        for z in (0.44, 0.70, 0.96, 1.22):
            p.tubo([(-0.045, y, z - 0.07), (0.035, y, z - 0.02), (-0.035, y, z + 0.03), (0.045, y, z + 0.08)], [0.0, 0.016, 0.016, 0.0], ascua, 4)
    calavera(p, (0, -0.055, 0.20), 0.20, ascua)
    calavera(p, (0, 0.055, 0.20), 0.20, ascua, Matrix.Rotation(math.pi, 3, "Z"))
    return p.acaba()


def escudo():
    """Escudo del rey. La cara mira a -Y, como el del paquete original."""
    p = Pieza("EscudoReal")
    hierro = mat("hierro_negro", (0.055, 0.050, 0.065))
    oro, ascua = mat("oro_viejo", (0.72, 0.36, 0.06)), mat("ascua", (1.0, 0.12, 0.04), 4.0)
    contorno = [(0.0, 0.78), (0.28, 0.66), (0.52, 0.70), (0.55, 0.20), (0.44, -0.24), (0.0, -0.80), (-0.44, -0.24), (-0.55, 0.20), (-0.52, 0.70), (-0.28, 0.66)]
    p.hoja(contorno[::-1], 0.050, hierro, 0.075, y=-0.17, bisel=oro)
    calavera(p, (0, -0.24, 0.14), 0.52, ascua)
    for s in (1, -1):
        cuerno(p, [(s * 0.20, -0.24, 0.26), (s * 0.40, -0.30, 0.30), (s * 0.50, -0.36, 0.50), (s * 0.42, -0.42, 0.66)], 0.075, mat("asta", (0.10, 0.075, 0.07)), 7)
    p.tubo([(0, -0.20, -0.30), (0, -0.30, -0.36), (0, -0.42, -0.46)], [0.09, 0.07, 0], oro, 6)
    p.tubo([(0, -0.14, 0.18), (0, -0.02, 0.12), (0, -0.02, -0.12), (0, -0.14, -0.18)], [0.03] * 4, CUERO, 6)
    return p.acaba()


def guadana():
    """Cayado del nigromante: calavera, alma y hoja de guadaña."""
    p = Pieza("GuadanaAlmas")
    palo = mat("madera_muerta", (0.075, 0.050, 0.065), aspero=0.85)
    acero, alma = mat("plata_vieja", (0.42, 0.40, 0.50), metal=0.25), mat("alma", (0.55, 0.12, 1.0), 4.0)
    p.tubo([(0, 0, -0.95), (0.03, 0, -0.45), (-0.02, 0, 0.0), (0.03, 0, 0.50), (0, 0, 1.08)], [0.034, 0.042, 0.046, 0.044, 0.056], palo, 8)
    empunadura(p, -0.16, 0.16, 0.048, mat("forro", (0.17, 0.035, 0.26)), 5)
    p.tubo([(0, 0, -1.14), (0, 0, -0.98), (0, 0, -0.90)], [0, 0.055, 0.04], acero, 6)
    fuera = [(0.04, 1.16), (0.30, 1.24), (0.56, 1.18), (0.78, 1.00), (0.92, 0.70), (0.94, 0.44)]
    dentro = [(0.78, 0.74), (0.62, 0.90), (0.42, 0.99), (0.22, 1.00), (0.04, 0.96)]
    p.hoja(fuera + dentro, 0.032, acero, 0.030, bisel=alma)
    calavera(p, (0, -0.02, 1.20), 0.34, alma)
    for s in (1, -1):
        cuerno(p, [(s * 0.10, 0, 1.30), (s * 0.24, 0, 1.40), (s * 0.24, 0, 1.58), (s * 0.12, 0, 1.70)], 0.045, mat("asta_palida", (0.50, 0.40, 0.30)), 6)
    p.cristal((0, 0, 1.40), (0, 0, 1.74), 0.075, alma, 6, 0.5)
    return p.acaba()


def kael():
    """Piezas del héroe. El nombre dice de qué hueso cuelgan: Pieza@hueso."""
    random.seed(7)
    piezas = []
    pelo = mat("pelo", (0.70, 0.66, 0.62), aspero=0.7)
    venda = mat("venda", (0.72, 0.62, 0.47), aspero=0.9)
    rojo = mat("panuelo", (0.72, 0.025, 0.03), aspero=0.85)
    brasa = mat("brasa", (1.0, 0.45, 0.08), 4.0)
    piel = mat("piel_nuca", (0.79, 0.45, 0.29), aspero=0.7)

    # Cabeza: mechones de punta echados hacia atrás y cinta.
    p = Pieza("Pelo@head")
    p.bola((0, 0.04, 1.52), 0.40, piel, (0.9, 0.95, 0.9))
    centro = Vector((0, 0.02, 1.72))
    filas = [
        # altura en grados, cuántos, abanico, largo, radio
        (74, 3, 60, 0.42, 0.25),
        (46, 5, 98, 0.46, 0.25),
        (16, 6, 104, 0.40, 0.23),
        (-14, 6, 98, 0.27, 0.20),
    ]
    for alto, n, abanico, largo, radio in filas:
        for i in range(n):
            az = math.radians(-abanico + 2 * abanico * i / (n - 1) + random.uniform(-6, 6))
            el = math.radians(alto + random.uniform(-5, 5))
            d = Vector((math.sin(az) * math.cos(el), math.cos(az) * math.cos(el), math.sin(el)))
            base = centro + Vector((d.x * 0.40, d.y * 0.39, d.z * 0.36))
            cae = Vector((d.x * 0.25, 0.75, 0.42 if alto > 20 else -0.05)).normalized()
            l = largo * random.uniform(0.85, 1.2)
            a, b = base + d * l * 0.45, base + d * l * 0.55 + cae * l * 0.75
            p.tubo([base - d * 0.08, base + d * l * 0.12, a, b], [radio * 0.9, radio, radio * 0.62, 0], pelo, 6, 0.72)
    # Flequillo levantado hacia un lado.
    for x, l, giro in ((-0.25, 0.20, -0.5), (-0.03, 0.32, -0.15), (0.20, 0.24, 0.5)):
        b = Vector((x, -0.36 + abs(x) * 0.25, 1.98))
        p.tubo([b, b + Vector((giro * 0.06, -0.10, 0.10)), b + Vector((giro * 0.2, -0.10, 0.10 + l * 0.6)), b + Vector((giro * 0.42, 0.04, 0.10 + l))], [0.16, 0.17, 0.11, 0], pelo, 6, 0.75)
    piezas.append(p.acaba(30))

    p = Pieza("Cinta@head")
    p.anillo((0, 0.005, 1.865), 0.505, 0.50, 0.045, rojo, 1.5, 32)
    p.bola((0, 0.60, 1.86), 0.07, rojo, (1.2, 0.8, 1))
    piezas.append(p.acaba())

    # Pañuelo al cuello.
    p = Pieza("Panuelo@chest")
    p.anillo((0, 0.0, 1.20), 0.25, 0.23, 0.085, rojo, 0.95, 24, 8, lambda a: 1 + 0.13 * math.sin(a * 5 + 1))
    p.bola((0.05, 0.29, 1.20), 0.085, rojo, (1.2, 0.8, 1))
    piezas.append(p.acaba(60))

    # Puntas que ondean.
    tela(piezas, "ColaA", "chest", (0.00, 0.31, 1.19), 4, (0.051, 0.119), (-0.045, 0.09, -0.175), rojo)
    tela(piezas, "ColaB", "chest", (0.09, 0.31, 1.19), 3, (0.048, 0.096), (0.050, 0.09, -0.170), rojo)
    tela(piezas, "ColaC", "head", (-0.02, 0.64, 1.85), 2, (0.033, 0.055), (-0.040, 0.09, -0.150), rojo)
    tela(piezas, "ColaD", "head", (0.03, 0.64, 1.85), 2, (0.033, 0.055), (0.045, 0.09, -0.130), rojo)

    for lado, s in ((1, "l"), (-1, "r")):
        # Antebrazo vendado y brazal.
        p = Pieza(f"Brazal@lowerarm.{s}")
        for i in range(4):
            x = 0.475 + i * 0.043
            p.tubo([(lado * (x - 0.026), 0, 1.107 + 0.008 * (-1) ** i), (lado * x, 0, 1.107), (lado * (x + 0.026), 0, 1.107 - 0.008 * (-1) ** i)], [0.122, 0.134, 0.122], venda, 12)
        p.tubo([(lado * x, 0, 1.107) for x in (0.625, 0.65, 0.74, 0.765)], [0.140, 0.152, 0.176, 0.160], ACERO, 12)
        p.tubo([(lado * x, 0, 1.107) for x in (0.735, 0.752, 0.770)], [0.170, 0.192, 0.172], ORO, 12)
        p.bola((lado * 0.69, 0, 1.268), 0.04, brasa, (1.3, 1, 0.7), 1)
        piezas.append(p.acaba())
        # Puño blindado con nudillos al rojo.
        p = Pieza(f"Puno@hand.{s}")
        p.caja((lado * 0.885, 0, 1.112), (0.215, 0.275, 0.245), ACERO, 0.055)
        p.caja((lado * 0.875, 0, 1.215), (0.15, 0.20, 0.06), ORO, 0.022)
        for y in (-0.092, 0.0, 0.092):
            p.tubo([(lado * x, y, 1.135) for x in (0.965, 0.995, 1.045)], [0.050, 0.046, 0.016], ORO, 6)
            p.bola((lado * 0.965, y, 1.200), 0.026, brasa, detalle=1)
        piezas.append(p.acaba())
        # Rodillera.
        p = Pieza(f"Rodillera@lowerleg.{s}")
        p.bola((lado * 0.171, -0.085, 0.300), 0.085, ACERO, (1.05, 0.75, 1.0))
        p.bola((lado * 0.171, -0.140, 0.300), 0.034, ORO, (1, 0.7, 1), 1)
        piezas.append(p.acaba())

    # Hombreras: la izquierda, de placas; la derecha, ligera.
    p = Pieza("Hombrera@upperarm.l")
    for x, r in ((0.40, 0.155), (0.33, 0.180), (0.25, 0.205)):
        p.bola((x, 0, 1.125), r, ACERO, (0.72, 1.0, 1.0), 2, 0.05)
        p.anillo((x, 0, 1.133), r * 0.71, r * 0.99, 0.014, ORO, 1.2, 20, 6)
    p.tubo([(0.25, 0, 1.30), (0.27, 0, 1.36), (0.33, 0, 1.47)], [0.055, 0.045, 0], ORO, 6)
    piezas.append(p.acaba())
    p = Pieza("Hombrera@upperarm.r")
    p.bola((-0.28, 0, 1.115), 0.175, CUERO, (0.8, 1.0, 1.0), 2, 0.05)
    p.anillo((-0.28, 0, 1.124), 0.138, 0.172, 0.014, ORO, 1.2, 20, 6)
    piezas.append(p.acaba())
    return piezas


if __name__ == "__main__":
    os.makedirs(SALIDA, exist_ok=True)
    for f, archivo in ((espada, "espada_lunar"), (hacha, "hacha_volcanica"), (daga, "daga_tormenta"), (baculo, "baculo_glacial"), (espadon, "espadon_real"), (escudo, "escudo_real"), (guadana, "guadana_almas")):
        exporta([f()], archivo + ".glb")
    for f in (kael, vharos, morwen):
        # Los nombres se repiten entre personajes: se limpian antes del siguiente.
        for o in list(bpy.data.objects):
            bpy.data.objects.remove(o)
        exporta(f(), f"piezas_{f.__name__}.glb")

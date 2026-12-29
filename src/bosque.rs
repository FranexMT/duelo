//! Naturaleza del Valle del Eclipse: piezas de KayKit Forest, paletas de cada zona,
//! terreno pintado y colinas del borde. Solo dibuja; las reglas están en `mundo`.
use crate::{azar::Azar, mundo::*, prado::{Copa, Huecos}};
use bevy::{
    asset::RenderAssetUsages,
    image::Image,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use std::ops::Range;

pub const PIEZAS: usize = 44;
pub const PINOS: Range<usize> = 0..3;
pub const FRONDOSOS: Range<usize> = 3..10;
pub const SECOS: Range<usize> = 10..16;
pub const MATAS: Range<usize> = 16..23;
pub const HIERBAS: Range<usize> = 23..29;
/// Paredes de piedra del borde.
pub const RISCOS: Range<usize> = 29..35;
pub const ROCAS: Range<usize> = 35..40;
pub const GUIJARROS: Range<usize> = 40..44;

/// Medio lado del terreno dibujado; más allá de `LIMITE` son colinas.
const CONFIN: f32 = 156.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Zona {
    Pradera,
    Pinar,
    Cantera,
    Ermita,
    Trono,
}

impl Zona {
    pub fn de(p: Vec3) -> Self {
        if p.z < -34. && p.x.abs() < 24. {
            Zona::Trono
        } else if p.x > 18. && p.z < 14. {
            Zona::Cantera
        } else if p.z > 22. {
            Zona::Ermita
        } else if p.x < -14. {
            Zona::Pinar
        } else {
            Zona::Pradera
        }
    }

    /// Claro y oscuro de las hojas, la madera y la piedra.
    fn paleta(self) -> [[u32; 2]; 3] {
        match self {
            Zona::Pradera => [[0x9cc653, 0x2c7a45], [0xb9764a, 0x5f3428], [0xa9b4b8, 0x545f69]],
            Zona::Pinar => [[0x5fae62, 0x12493f], [0x9a6248, 0x4a2b2a], [0x93a5a4, 0x3f5254]],
            Zona::Cantera => [[0xc3c06a, 0x76803f], [0x8f6a55, 0x4d3631], [0xe2a884, 0x8a5548]],
            Zona::Ermita => [[0xfcc04e, 0xc2473a], [0x96604a, 0x47292b], [0xb9b1a6, 0x635c62]],
            Zona::Trono => [[0x8a7391, 0x3c3050], [0x6f5a68, 0x2d2436], [0x877f9c, 0x3b3550]],
        }
    }

    /// Color del suelo.
    fn suelo(self) -> u32 {
        match self {
            Zona::Pradera => 0x6f9a48,
            Zona::Pinar => 0x44784a,
            Zona::Cantera => 0xc9ad83,
            Zona::Ermita => 0x8c9447,
            Zona::Trono => 0x5d5468,
        }
    }
}

const ZONAS: [Zona; 5] = [Zona::Pradera, Zona::Pinar, Zona::Cantera, Zona::Ermita, Zona::Trono];

fn color(hex: u32) -> Vec3 {
    Srgba::rgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8).to_vec4().truncate()
}

/// La textura de KayKit es un degradado vertical por material; cada zona trae la suya.
fn textura(zona: Zona) -> Image {
    const ALTO: usize = 512;
    let paleta = zona.paleta();
    let datos = (0..ALTO)
        .flat_map(|y| {
            let banda = (y / (ALTO / 4)).min(2);
            let k = (y % (ALTO / 4)) as f32 / (ALTO / 4) as f32;
            let [claro, oscuro] = paleta[banda].map(color);
            let c = claro.lerp(oscuro, k) * 255.;
            [c.x as u8, c.y as u8, c.z as u8, 255].repeat(4)
        })
        .collect();
    Image::new(
        Extent3d { width: 4, height: ALTO as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        datos,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Mallas y materiales, cargados al arrancar para que el valle aparezca completo.
#[derive(Resource)]
pub struct Bosque {
    piezas: Vec<Handle<Mesh>>,
    materiales: [Handle<StandardMaterial>; 5],
    /// El mismo aspecto, con huecos en la sombra.
    copas: [Handle<Copa>; 5],
    /// Sillares de la cripta para las ruinas.
    pub pilar: Handle<Scene>,
    pub pilar_real: Handle<Scene>,
    pub muros: [Handle<Scene>; 3],
}

impl Bosque {
    /// Un árbol: si tiene hojas, su sombra deja pasar la luz.
    pub fn arbol(&self, r: &mut ChildSpawnerCommands, i: usize, zona: Zona, extra: impl Bundle) {
        if i < SECOS.start {
            r.spawn((Mesh3d(self.piezas[i].clone()), MeshMaterial3d(self.copas[zona as usize].clone()), extra));
        } else {
            r.spawn((self.pieza(i, zona), extra));
        }
    }

    pub fn pieza(&self, i: usize, zona: Zona) -> (Mesh3d, MeshMaterial3d<StandardMaterial>) {
        (Mesh3d(self.piezas[i].clone()), MeshMaterial3d(self.materiales[zona as usize].clone()))
    }
}

pub fn cargar(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut copas: ResMut<Assets<Copa>>,
    mut imagenes: ResMut<Assets<Image>>,
) {
    let escena = |n: &str| assets.load(GltfAssetLabel::Scene(0).from_asset(format!("cripta/{n}.glb")));
    let corteza = ZONAS.map(|z| StandardMaterial {
        base_color_texture: Some(imagenes.add(textura(z))),
        perceptual_roughness: 0.92,
        reflectance: 0.2,
        ..default()
    });
    commands.insert_resource(Bosque {
        // Con recorte, la gráfica consulta el sombreador al dibujar la sombra.
        copas: corteza.clone().map(|m| copas.add(Copa { base: StandardMaterial { alpha_mode: AlphaMode::Mask(0.5), ..m }, extension: Huecos {} })),
        piezas: (0..PIEZAS)
            .map(|mesh| assets.load(GltfAssetLabel::Primitive { mesh, primitive: 0 }.from_asset("bosque/bosque.glb")))
            .collect(),
        materiales: corteza.map(|m| mats.add(m)),
        pilar: escena("pillar"),
        pilar_real: escena("pillar_decorated"),
        muros: ["wall_arched", "wall_archedwindow_gated", "wall_broken"].map(escena),
    });
}

fn azar_en(x: i32, z: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9E37_79B1) ^ (z as u32).wrapping_mul(0x85EB_CA77);
    n = (n ^ (n >> 15)).wrapping_mul(0x2C1B_3C6D);
    n = (n ^ (n >> 12)).wrapping_mul(0x297A_2D39);
    ((n ^ (n >> 15)) >> 8) as f32 / (1u32 << 24) as f32
}

/// Ruido suave entre 0 y 1; `tam` es el tamaño de las manchas en metros.
pub fn ruido(x: f32, z: f32, tam: f32) -> f32 {
    let (x, z) = (x / tam, z / tam);
    let (i, j) = (x.floor(), z.floor());
    let suave = |t: f32| t * t * (3. - 2. * t);
    let (u, v) = (suave(x - i), suave(z - j));
    let (i, j) = (i as i32, j as i32);
    let fila = |j: i32| azar_en(i, j).lerp(azar_en(i + 1, j), u);
    fila(j).lerp(fila(j + 1), v)
}

/// Distancia al centro del camino más cercano; todos salen del cruce central.
pub fn al_camino(p: Vec3) -> f32 {
    SITIOS
        .iter()
        .map(|&(_, c)| p.distance(c * (p.dot(c) / c.length_squared()).clamp(0., 1.)))
        .fold(f32::MAX, f32::min)
}

/// Altura del terreno: llano donde se juega, colinas y cumbres más allá.
pub fn altura(x: f32, z: f32) -> f32 {
    let fuera = x.abs().max(z.abs()) - LIMITE;
    if fuera <= 0. {
        return 0.;
    }
    let sube = (fuera / 60.).min(1.);
    let ladera = fuera.min(12.) * 0.35 + sube * sube * 16.;
    ladera + sube * (ruido(x, z, 34.) * 34. + ruido(x + 90., z, 13.) * 9.)
}

/// Qué parte de cada zona hay en un sitio; suman 1. Las fronteras ondulan y se funden.
pub(crate) fn reparto(p: Vec3) -> [f32; 5] {
    let q = p + Vec3::new(ruido(p.x, p.z, 7.) - 0.5, 0., ruido(p.x + 50., p.z, 7.) - 0.5) * 13.;
    let mut r = [0.; 5];
    for d in [Vec3::ZERO, Vec3::X * 4., Vec3::NEG_X * 4., Vec3::Z * 4., Vec3::NEG_Z * 4.] {
        r[Zona::de(q + d) as usize] += 0.2;
    }
    r
}

pub(crate) fn tono(p: Vec3) -> Vec3 {
    let zonas = reparto(p);
    let mut c: Vec3 = ZONAS.iter().map(|&z| color(z.suelo()) * zonas[z as usize]).sum();
    // Junto al Trono la ceniza se posa a manchas.
    let ceniza = zonas[Zona::Trono as usize] * ((ruido(p.x + 9., p.z, 3.8) - 0.5) / 0.25).clamp(0., 1.);
    c = c.lerp(Vec3::new(0.56, 0.53, 0.58), ceniza * 0.75);
    c *= 0.84 + 0.2 * ruido(p.x, p.z, 11.) + 0.12 * ruido(p.x, p.z, 2.6);
    let h = p.y;
    if h > 0. {
        let piedra = Vec3::new(0.42, 0.40, 0.47) * (0.85 + 0.3 * ruido(p.x, p.z, 9.));
        c = c.lerp(piedra, ((h - 8.) / 14.).clamp(0., 1.));
        return c.lerp(Vec3::new(0.93, 0.92, 0.97), ((h - 35.) / 6.).clamp(0., 1.));
    }
    let tierra = Vec3::new(0.66, 0.50, 0.34) * (0.86 + 0.24 * ruido(p.x, p.z, 1.9));
    let borde = 1.75 + (ruido(p.x, p.z, 2.3) - 0.5) * 1.5;
    let camino = ((borde - al_camino(p)) / 0.7 + 0.5).clamp(0., 1.);
    c.lerp(tierra, camino.max(plaza(p)))
}

/// Cuánta tierra pisada hay alrededor de los altares y del cruce.
fn plaza(p: Vec3) -> f32 {
    let altar = SITIOS.iter().map(|s| p.distance(s.1)).fold(f32::MAX, f32::min).min(p.length() + 4.5);
    ((9.5 + (ruido(p.x, p.z, 3.4) - 0.5) * 5. - altar) / 3.).clamp(0., 1.) * 0.8
}

fn malla(pos: Vec<Vec3>, normales: Vec<Vec3>, indices: Vec<u32>) -> Mesh {
    let colores: Vec<[f32; 4]> = pos
        .iter()
        .map(|&p| {
            let c = tono(p);
            Color::srgb(c.x, c.y, c.z).to_linear().to_f32_array()
        })
        .collect();
    // Para el sombreador del suelo: cuánto detalle lleva y cuánta tierra.
    let uvs: Vec<[f32; 2]> = pos
        .iter()
        .map(|&p| if p.y > 0. { [0.; 2] } else { [1., plaza(p).max(((2.2 - al_camino(p)) / 0.9).clamp(0., 1.)).max(crate::prado::aridez(p))] })
        .collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normales)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colores)
        .with_inserted_indices(Indices::U32(indices))
}

/// Suelo llano del valle, con el color en los vértices.
pub fn llano() -> Mesh {
    const N: u32 = 192;
    let paso = LIMITE * 2. / N as f32;
    let pos: Vec<_> = (0..=N)
        .flat_map(|j| (0..=N).map(move |i| Vec3::new(i as f32 * paso - LIMITE, 0., j as f32 * paso - LIMITE)))
        .collect();
    let indices = (0..N)
        .flat_map(|j| (0..N).map(move |i| j * (N + 1) + i))
        .flat_map(|a| [a, a + N + 1, a + 1, a + 1, a + N + 1, a + N + 2])
        .collect();
    let normales = vec![Vec3::Y; pos.len()];
    malla(pos, normales, indices)
}

/// Colinas facetadas que cierran el valle.
pub fn colinas() -> Mesh {
    const PASO: f32 = 6.;
    let n = (CONFIN / PASO) as i32;
    let punto = |i: i32, j: i32| {
        let (mut x, mut z) = (i as f32 * PASO, j as f32 * PASO);
        // Los vértices pegados al llano no se mueven: la costura queda cerrada.
        if x.abs().max(z.abs()) > LIMITE + 1. {
            x += (azar_en(i, j) - 0.5) * 3.;
            z += (azar_en(i + 777, j) - 0.5) * 3.;
        }
        Vec3::new(x, altura(x, z), z)
    };
    let (mut pos, mut normales) = (Vec::new(), Vec::new());
    for (i, j) in (-n..n).flat_map(|j| (-n..n).map(move |i| (i, j))) {
        let centro = |v: i32| (v as f32 + 0.5) * PASO;
        if centro(i).abs().max(centro(j).abs()) < LIMITE {
            continue;
        }
        let (a, b, c, d) = (punto(i, j), punto(i + 1, j), punto(i, j + 1), punto(i + 1, j + 1));
        for t in [[a, c, b], [b, c, d]] {
            let normal = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or(Vec3::Y);
            pos.extend(t);
            normales.extend([normal; 3]);
        }
    }
    let indices = (0..pos.len() as u32).collect();
    malla(pos, normales, indices)
}

/// Elige una pieza de un grupo.
pub fn una(azar: &mut Azar, grupo: Range<usize>) -> usize {
    grupo.start + (azar.unidad() * grupo.len() as f32) as usize
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_archivo_trae_las_piezas_en_su_orden() {
        let b = std::fs::read("assets/bosque/bosque.glb").unwrap();
        let largo = u32::from_le_bytes(b[12..16].try_into().unwrap()) as usize;
        let j: serde_json::Value = serde_json::from_slice(&b[20..20 + largo]).unwrap();
        let mallas = j["meshes"].as_array().unwrap();
        assert_eq!(mallas.len(), PIEZAS);
        for (grupo, prefijo) in [
            (PINOS, "Tree_4"),
            (FRONDOSOS, "Tree_"),
            (SECOS, "Tree_Bare"),
            (MATAS, "Bush"),
            (HIERBAS, "Grass"),
            (RISCOS, "Rock_1"),
            (ROCAS, "Rock_3"),
            (GUIJARROS, "Rock"),
        ] {
            for i in grupo {
                assert!(mallas[i]["name"].as_str().unwrap().starts_with(prefijo), "{i} no es {prefijo}");
            }
        }
    }

    #[test]
    fn se_juega_en_llano_y_las_colinas_cierran_el_valle() {
        for i in -72..=72 {
            assert_eq!(altura(i as f32, 72.), 0.);
            assert_eq!(altura(i as f32, 0.), 0.);
            assert!(altura(i as f32, 130.) > 12.);
        }
    }
}

//! Aspecto de las arenas: piedra con desgaste y marcas, cielo de cada una, y las gradas
//! con público del uno contra uno. Solo dibuja; muros y columnas son los de siempre.
use crate::{
    azar::Azar,
    bosque::ruido,
    compas::Compas,
    efectos::COLOR_RANGO,
    escenario::{Solo, Tapa},
    partida::{Modo, Partida},
};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    mesh::PrimitiveTopology,
    pbr::{ExtendedMaterial, MaterialExtension},
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::AsBindGroup,
    scene::SceneInstanceReady,
    shader::ShaderRef,
};
use std::f32::consts::{FRAC_PI_2, TAU};

#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
pub struct Lugar {
    /// 1 en el coliseo, sala de la cripta, latido y energía de la música.
    #[uniform(100)]
    datos: Vec4,
    #[uniform(100)]
    runa: Vec4,
}

impl MaterialExtension for Lugar {
    fn fragment_shader() -> ShaderRef {
        "sombreadores/piedra.wgsl".into()
    }
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
pub struct Animo {
    /// Latido y energía de la música.
    #[uniform(100)]
    datos: Vec4,
}

impl MaterialExtension for Animo {
    fn vertex_shader() -> ShaderRef {
        "sombreadores/publico.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "sombreadores/publico.wgsl".into()
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

pub type Piedra = ExtendedMaterial<StandardMaterial, Lugar>;
pub type Publico = ExtendedMaterial<StandardMaterial, Animo>;

/// Materiales de piedra ya convertidos, por el original de cada pieza.
#[derive(Resource, Default)]
struct Piedras {
    hechas: HashMap<AssetId<StandardMaterial>, Handle<Piedra>>,
    /// Los del suelo: solo esos laten.
    suelo: Vec<Handle<Piedra>>,
}

#[derive(Resource)]
struct Gradas(Handle<Publico>);

pub struct ColiseoPlugin;

impl Plugin for ColiseoPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((MaterialPlugin::<Piedra>::default(), MaterialPlugin::<Publico>::default()))
            .init_resource::<Piedras>()
            .add_systems(Startup, levantar)
            .add_systems(Update, latir)
            .add_observer(envejecer);
    }
}

/// Al aparecer cada pieza de la cripta se le cambia el material por la piedra.
fn envejecer(
    ev: On<SceneInstanceReady>,
    mut commands: Commands,
    tapas: Query<&Tapa>,
    hijos: Query<&Children>,
    mallas: Query<&MeshMaterial3d<StandardMaterial>>,
    lisos: Res<Assets<StandardMaterial>>,
    mut piedras: ResMut<Piedras>,
    mut mats: ResMut<Assets<Piedra>>,
) {
    let Ok(tapa) = tapas.get(ev.entity) else { return };
    for e in hijos.iter_descendants(ev.entity) {
        let Ok(viejo) = mallas.get(e) else { continue };
        let nuevo = match piedras.hechas.get(&viejo.id()) {
            Some(h) => h.clone(),
            None => {
                let Some(base) = lisos.get(&viejo.0) else { continue };
                let h = mats.add(Piedra { base: base.clone(), extension: Lugar::default() });
                piedras.hechas.insert(viejo.id(), h.clone());
                if matches!(tapa, Tapa::Suelo) {
                    piedras.suelo.push(h.clone());
                }
                h
            }
        };
        commands.entity(e).remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(nuevo));
    }
}

fn latir(
    p: Res<Partida>,
    compas: Res<Compas>,
    piedras: Res<Piedras>,
    gradas: Res<Gradas>,
    mut mats: ResMut<Assets<Piedra>>,
    mut publico: ResMut<Assets<Publico>>,
    mut antes: Local<(Vec2, usize)>,
) {
    if p.modo == Modo::Mundo {
        return;
    }
    let sitio = Vec2::new((p.modo == Modo::Duelo) as u8 as f32, p.sala as f32);
    let (late, energia) = (compas.latido(), compas.energia);
    let c = if compas.rango() == 0 { [0.35, 0.12, 1.0] } else { COLOR_RANGO[compas.rango()] };
    let ahora = Lugar { datos: sitio.extend(late).extend(energia), runa: Vec4::new(c[0], c[1], c[2], 1.) };
    // Muros y columnas solo cambian al pasar de un sitio a otro.
    let todas = std::mem::replace(&mut *antes, (sitio, piedras.hechas.len())) != (sitio, piedras.hechas.len());
    for h in piedras.hechas.values().filter(|h| todas || piedras.suelo.contains(h)) {
        if let Some(m) = mats.get_mut(h) {
            m.extension = ahora.clone();
        }
    }
    if p.modo == Modo::Duelo
        && let Some(m) = publico.get_mut(&gradas.0)
    {
        m.extension.datos = Vec4::new(late, energia, 0., 0.);
    }
}

/// Triángulos sueltos de caras planas, con color en los vértices.
#[derive(Default)]
struct Facetas {
    pos: Vec<Vec3>,
    normales: Vec<Vec3>,
    colores: Vec<[f32; 4]>,
    uvs: Vec<[f32; 2]>,
}

impl Facetas {
    fn tri(&mut self, t: [Vec3; 3], c: [Vec3; 3], uv: [f32; 2]) {
        let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or(Vec3::Y);
        self.pos.extend(t);
        self.normales.extend([n; 3]);
        self.colores.extend(c.map(|c| [c.x, c.y, c.z, 1.]));
        self.uvs.extend([uv; 3]);
    }
    /// Cuatro esquinas en orden; el color va con cada una.
    fn cara(&mut self, q: [Vec3; 4], c: [Vec3; 4], uv: [f32; 2]) {
        self.tri([q[0], q[1], q[2]], [c[0], c[1], c[2]], uv);
        self.tri([q[0], q[2], q[3]], [c[0], c[2], c[3]], uv);
    }
    fn malla(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normales)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colores)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
    }
}

/// Hacia dónde está el eclipse de la cripta: de frente al empezar.
const ECLIPSE: Vec3 = Vec3::new(-0.30, 0.50, -0.81);
/// De dónde viene la luz del coliseo.
pub(crate) const OCASO: Vec3 = Vec3::new(-13.0, 15.0, -9.0);

fn noche(d: Vec3) -> Vec3 {
    let alto = d.y.max(0.);
    let base = Vec3::new(0.050, 0.030, 0.105).lerp(Vec3::new(0.008, 0.010, 0.034), alto.powf(0.6));
    let nube = ruido(d.x * 9. + 40., d.z * 9. + d.y * 6., 1.7) * ruido(d.x * 20., d.z * 20. - d.y * 9., 1.9);
    let halo = d.dot(ECLIPSE.normalize()).max(0.).powi(14);
    base + Vec3::new(0.045, 0.018, 0.085) * nube + Vec3::new(0.10, 0.035, 0.16) * halo
}

fn ocaso(d: Vec3) -> Vec3 {
    let alto = d.y.max(0.);
    let k = (alto * 1.35).min(1.);
    let bajo = Vec3::new(0.95, 0.36, 0.16).lerp(Vec3::new(0.40, 0.15, 0.26), (k * 2.).min(1.));
    let base = bajo.lerp(Vec3::new(0.07, 0.07, 0.21), (k * 1.6 - 0.45).clamp(0., 1.));
    let sol = OCASO.with_y(5.).normalize();
    // Nubes alargadas que cogen la luz por debajo.
    let banco = ruido(d.x * 5. + 11., d.y * 26. + d.z * 3., 1.6) * ruido(d.x * 11. + d.z * 9., d.y * 40., 2.1);
    base + Vec3::new(0.62, 0.24, 0.12) * banco * (1. - k * 0.7) + Vec3::new(0.95, 0.50, 0.18) * d.dot(sol).max(0.).powi(9)
}

const RADIO_CIELO: f32 = 90.;

fn boveda(color: fn(Vec3) -> Vec3) -> Facetas {
    let (vueltas, pisos) = (96, 30);
    let mut f = Facetas::default();
    let punto = |i: i32, j: i32| {
        let (a, e) = (i as f32 / vueltas as f32 * TAU, (j as f32 / pisos as f32) * 1.72 - 0.15);
        Vec3::new(a.cos() * e.cos(), e.sin(), a.sin() * e.cos())
    };
    for (i, j) in (0..vueltas).flat_map(|i| (0..pisos).map(move |j| (i, j))) {
        let q = [punto(i, j), punto(i + 1, j), punto(i + 1, j + 1), punto(i, j + 1)];
        f.cara(q.map(|p| p * RADIO_CIELO), q.map(color), [0.; 2]);
    }
    f
}

fn estrellas(f: &mut Facetas) {
    let mut azar = Azar::new(31);
    let luna = ECLIPSE.normalize();
    for _ in 0..620 {
        let d = Vec3::new(azar.rango(-1., 1.), azar.rango(0.12, 1.), azar.rango(-1., 1.)).normalize();
        if d.dot(luna) > 0.95 {
            continue;
        }
        let u = d.any_orthonormal_vector();
        let v = d.cross(u);
        let fuerza = azar.unidad().powi(5);
        let tam = 0.0011 + 0.0021 * fuerza;
        let c = Vec3::new(0.75, 0.8, 1.).lerp(Vec3::new(1., 0.8, 0.6), azar.unidad()) * (0.35 + 3. * fuerza);
        let q = [u, v, -u, -v].map(|o| (d + o * tam) * RADIO_CIELO * 0.98);
        f.cara(q, [c; 4], [0.; 2]);
    }
    // El eclipse: disco negro, borde encendido y corona que se funde con el cielo.
    let u = luna.any_orthonormal_vector();
    let v = luna.cross(u);
    let aro = |a: f32, r: f32| (luna + (u * a.cos() + v * a.sin()) * r).normalize();
    let n = 64;
    for i in 0..n {
        let (a, b) = (i as f32 / n as f32 * TAU, (i + 1) as f32 / n as f32 * TAU);
        let rayo = |a: f32| 0.24 + 0.07 * (a * 5.).sin() + 0.04 * (a * 11. + 1.).sin();
        let en = |p: Vec3| p * RADIO_CIELO * 0.97;
        let (vivo, tibio) = (Vec3::new(5.5, 3.4, 6.5), Vec3::new(0.75, 0.28, 1.05));
        f.tri([en(luna), en(aro(a, 0.10)), en(aro(b, 0.10))], [Vec3::splat(0.002); 3], [0.; 2]);
        f.cara([aro(a, 0.10), aro(b, 0.10), aro(b, 0.106), aro(a, 0.106)].map(en), [vivo; 4], [0.; 2]);
        f.cara([aro(a, 0.106), aro(b, 0.106), aro(b, 0.135), aro(a, 0.135)].map(en), [tibio, tibio, tibio * 0.35, tibio * 0.35], [0.; 2]);
        let fuera = [aro(a, 0.135), aro(b, 0.135), aro(b, rayo(b)), aro(a, rayo(a))];
        f.cara(fuera.map(en), [tibio * 0.35, tibio * 0.35, noche(fuera[2]), noche(fuera[3])], [0.; 2]);
    }
}

/// Filas de las gradas, detrás del muro bajo.
const FILAS: usize = 4;
const FONDO: f32 = 1.55;
const SUBE: f32 = 1.05;

/// Un lado de las gradas, mirando al centro desde -Z.
fn escalones() -> Facetas {
    let mut f = Facetas::default();
    for k in 0..=FILAS {
        let (cerca, y) = (17. + k as f32 * FONDO, 3.95 + k as f32 * SUBE);
        let (lejos, bajo) = (cerca + FONDO, y - SUBE);
        // La última fila es un pretil más alto.
        let y = if k == FILAS { y + 0.7 } else { y };
        let tono = Vec3::new(0.36, 0.30, 0.30) * (1. - 0.05 * k as f32);
        // En las esquinas cada lado llega justo hasta el siguiente.
        f.cara([Vec3::new(-cerca, bajo, -cerca), Vec3::new(cerca, bajo, -cerca), Vec3::new(cerca, y, -cerca), Vec3::new(-cerca, y, -cerca)], [tono * 0.55; 4], [0.; 2]);
        f.cara([Vec3::new(-cerca, y, -cerca), Vec3::new(cerca, y, -cerca), Vec3::new(lejos, y, -lejos), Vec3::new(-lejos, y, -lejos)], [tono; 4], [0.; 2]);
    }
    f
}

/// El público de un lado. `giro` dice qué lado es, para saber con quién va cada uno.
fn publico(azar: &mut Azar, giro: f32) -> Facetas {
    const PERFIL: [(f32, f32); 6] = [(0.40, 0.), (0.35, 0.5), (0.21, 0.86), (0.28, 1.02), (0.23, 1.28), (0., 1.52)];
    const TUNICAS: [[f32; 3]; 5] = [[0.16, 0.10, 0.20], [0.24, 0.12, 0.10], [0.10, 0.13, 0.22], [0.20, 0.17, 0.12], [0.12, 0.09, 0.11]];
    let mut f = Facetas::default();
    let q = Quat::from_rotation_y(giro);
    for k in 0..FILAS {
        let z = -(17. + (k as f32 + 0.5) * FONDO);
        let y = 3.95 + k as f32 * SUBE;
        let medio = -z - 1.;
        let mut x = -medio + azar.rango(0., 0.6);
        while x < medio {
            let hueco = azar.prob(0.14);
            let base = Vec3::new(x, y, z + azar.rango(-0.2, 0.2));
            x += azar.rango(0.86, 1.2);
            if hueco {
                continue;
            }
            let fase = azar.unidad();
            let tam = azar.rango(0.85, 1.15);
            let mira = azar.rango(-0.35, 0.35) - base.x * 0.02;
            let tunica = Vec3::from(TUNICAS[(azar.unidad() * 5.) as usize % 5]) * azar.rango(0.8, 1.4);
            let gira = Quat::from_rotation_y(mira);
            const N: usize = 7;
            let punto = |i: usize, (r, h): (f32, f32)| {
                let a = i as f32 / N as f32 * TAU;
                base + gira * Vec3::new(a.cos() * r, h, a.sin() * r) * tam
            };
            for (par, i) in PERFIL.windows(2).flat_map(|p| (0..N).map(move |i| (p, i))) {
                let c = tunica * if par[0].1 > 0.8 { 1.25 } else { 1. };
                f.cara([punto(i + 1, par[0]), punto(i, par[0]), punto(i, par[1]), punto(i + 1, par[1])], [c; 4], [fase, 0.]);
            }
            // Los ojos dicen con quién van: azules a la izquierda, rojos a la derecha.
            let ojo = if (q * base).x + azar.rango(-4., 4.) < 0. { Vec3::new(0.25, 1.5, 2.6) } else { Vec3::new(2.8, 0.45, 0.12) };
            for lado in [-1., 1.] {
                let c = Vec3::new(lado * 0.09, 1.13, 0.29);
                let e = [(-0.035, -0.05), (0.035, -0.05), (0.035, 0.05), (-0.035, 0.05)];
                f.cara(e.map(|(dx, dy)| base + gira * (c + Vec3::new(dx, dy, 0.)) * tam), [ojo; 4], [fase, 1.]);
            }
        }
    }
    f
}

fn levantar(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut lisos: ResMut<Assets<StandardMaterial>>,
    mut piedra: ResMut<Assets<Piedra>>,
    mut gente: ResMut<Assets<Publico>>,
) {
    let cielo = lisos.add(StandardMaterial { unlit: true, fog_enabled: false, cull_mode: None, ..default() });
    let mut estrellada = boveda(noche);
    estrellas(&mut estrellada);
    for (f, donde) in [(estrellada, Solo::Cripta), (boveda(ocaso), Solo::Coliseo)] {
        commands.spawn((Mesh3d(meshes.add(f.malla())), MeshMaterial3d(cielo.clone()), Transform::default(), Tapa::Suelo, donde, NotShadowCaster, NoFrustumCulling));
    }
    let base = StandardMaterial { perceptual_roughness: 0.92, reflectance: 0.2, ..default() };
    let grada = piedra.add(Piedra { base: base.clone(), extension: Lugar { datos: Vec4::X, runa: Vec4::ZERO } });
    let mat = gente.add(Publico { base: StandardMaterial { cull_mode: None, ..base }, extension: Animo::default() });
    let peldanos = meshes.add(escalones().malla());
    let mut azar = Azar::new(77);
    for lado in 0..4 {
        let giro = lado as f32 * FRAC_PI_2;
        let tf = Transform::from_rotation(Quat::from_rotation_y(giro));
        commands.spawn((Mesh3d(peldanos.clone()), MeshMaterial3d(grada.clone()), tf, Tapa::Muro(lado), Solo::Coliseo, NotShadowCaster));
        commands.spawn((Mesh3d(meshes.add(publico(&mut azar, giro).malla())), MeshMaterial3d(mat.clone()), tf, Tapa::Muro(lado), Solo::Coliseo, NotShadowCaster));
    }
    commands.insert_resource(Gradas(mat));
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::actor::ARENA;

    #[test]
    fn las_gradas_y_el_publico_quedan_fuera_de_la_arena() {
        let mut azar = Azar::new(1);
        for f in [escalones(), publico(&mut azar, 0.)] {
            assert!(!f.pos.is_empty());
            assert!(f.pos.iter().all(|p| p.z < -ARENA - 0.5 && p.y > 2.), "algo invade la arena");
            assert!([f.normales.len(), f.colores.len(), f.uvs.len()].iter().all(|n| *n == f.pos.len()));
        }
    }

    #[test]
    fn los_escalones_miran_hacia_arriba_o_al_centro() {
        for n in escalones().normales {
            assert!(n.y > 0.9 || n.z > 0.9, "cara del revés: {n}");
        }
    }
}

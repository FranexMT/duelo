//! Partículas, estelas, ondas, luces, cámara lenta y temblor.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::PrimitiveTopology;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use std::collections::VecDeque;

use crate::actor::*;
use crate::animacion::{Animado, Piel};
use crate::azar::Azar;
use crate::camara::{Camara, mas_cercana};
use crate::compas::{Compas, Juicio, RADIO_ESTALLIDO, RANGOS, Remate};
use crate::datos::{Arma, Efecto, Elemento};
use crate::partida::{DePartida, Pantalla, Partida, Simulacion};
use crate::registro::Opciones;

#[derive(Resource)]
pub(crate) struct Taller {
    chispa: Handle<Mesh>,
    esfera: Handle<Mesh>,
    aro: Handle<Mesh>,
    disco: Handle<Mesh>,
    luna: Handle<Mesh>,
    pua: Handle<Mesh>,
    mats: HashMap<(u32, bool), Handle<StandardMaterial>>,
}

impl Taller {
    /// Material luminoso compartido por color. `suave` lo hace translúcido.
    fn material(&mut self, mats: &mut Assets<StandardMaterial>, c: [f32; 3], fuerza: f32, suave: bool) -> Handle<StandardMaterial> {
        let q = |v: f32| (v * fuerza * 8.0).clamp(0.0, 1023.0) as u32;
        let clave = q(c[0]) << 20 | q(c[1]) << 10 | q(c[2]);
        self.mats.entry((clave, suave)).or_insert_with(|| mats.add(luminoso(c, fuerza, suave.then_some(0.4)))).clone()
    }
}

fn luminoso(c: [f32; 3], fuerza: f32, alfa: Option<f32>) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::LinearRgba(LinearRgba::new(c[0] * fuerza, c[1] * fuerza, c[2] * fuerza, alfa.unwrap_or(1.0))),
        unlit: true,
        fog_enabled: false,
        alpha_mode: if alfa.is_some() { AlphaMode::Add } else { AlphaMode::Opaque },
        cull_mode: None,
        ..default()
    }
}

#[derive(Component)]
struct Particula {
    vel: Vec3,
    peso: f32,
    freno: f32,
    vida: f32,
    dura: f32,
    tam: f32,
    /// Se alarga en la dirección en que vuela.
    alarga: f32,
}

/// Aros y discos que crecen y se apagan; cada uno con su material.
#[derive(Component)]
struct Onda {
    vida: f32,
    dura: f32,
    de: f32,
    a: f32,
    alfa: f32,
    color: LinearRgba,
}

#[derive(Component)]
struct Fogonazo {
    vida: f32,
    dura: f32,
    fuerza: f32,
}

#[derive(Component)]
struct Estela {
    dueno: Entity,
    mano: Entity,
    /// Mano derecha, izquierda o pie: según el arma, dejan rastro o no.
    cual: usize,
    puntos: VecDeque<(Vec3, Vec3, f32)>,
    previo: Option<Vec3>,
}

/// Efecto pegado al suelo bajo un actor.
#[derive(Component)]
struct Sigue(Entity);

/// Bola que cae para un meteoro.
#[derive(Component)]
struct Cayendo;

/// Pausas de impacto y cámara lenta, en segundos reales.
#[derive(Resource, Default)]
pub struct Ritmo {
    pub pausa: f32,
    pub lento: f32,
}

pub struct EfectosPlugin;

impl Plugin for EfectosPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Ritmo>()
            .add_systems(Startup, preparar)
            .add_systems(
                Update,
                (reaccionar, latir, vestir_proyectiles, vestir_meteoros, crear_estelas, rastro)
                    .after(Simulacion)
                    .run_if(in_state(Pantalla::Juego)),
            )
            .add_systems(Update, (mover_particulas, mover_ondas, mover_trazos, mover_puas, seguir_actor, apagar_luces, caer, marcar_ritmo).after(Simulacion))
            .add_systems(PostUpdate, dibujar_estelas.after(TransformSystems::Propagate));
    }
}

fn preparar(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(Taller {
        chispa: meshes.add(Cuboid::from_length(1.0)),
        esfera: meshes.add(Sphere::new(1.0).mesh().ico(3).unwrap()),
        aro: meshes.add(anillo(&[(0.70, 0.0), (0.93, 0.55), (0.965, 1.0), (1.0, 0.0)])),
        disco: meshes.add(anillo(&[(0.0, 0.25), (0.6, 0.4), (1.0, 0.9)])),
        luna: meshes.add(media_luna()),
        pua: meshes.add(Cone::new(0.5, 1.0).mesh().resolution(5).build().translated_by(Vec3::Y * 0.5)),
        mats: HashMap::default(),
    });
}

/// Media luna tumbada de radio 1, con la panza hacia +Z y brillante en el filo.
fn media_luna() -> Mesh {
    const N: u32 = 28;
    let (mut pos, mut col, mut ind) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..=N {
        let k = i as f32 / N as f32 * 2.0 - 1.0;
        let (sen, cos) = (k * 1.35).sin_cos();
        let dentro = 1.0 - 0.42 * (1.0 - k * k);
        for (r, alfa) in [(1.0, 1.0), (dentro, 0.0)] {
            pos.push([sen * r, 0.0, cos * r]);
            col.push([1.0, 1.0, 1.0, alfa]);
        }
        if i < N {
            let a = i * 2;
            ind.extend([a, a + 1, a + 3, a, a + 3, a + 2]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(bevy::mesh::Indices::U32(ind))
}

/// Malla plana de radio 1 con opacidad distinta en cada radio: da bordes suaves.
fn anillo(perfil: &[(f32, f32)]) -> Mesh {
    const N: usize = 72;
    let (mut pos, mut col, mut ind) = (Vec::new(), Vec::new(), Vec::new());
    for &(r, alfa) in perfil {
        for i in 0..=N {
            let a = i as f32 / N as f32 * std::f32::consts::TAU;
            pos.push([a.cos() * r, a.sin() * r, 0.0]);
            col.push([1.0, 1.0, 1.0, alfa]);
        }
    }
    let fila = N as u32 + 1;
    for f in 0..perfil.len() as u32 - 1 {
        for i in 0..N as u32 {
            let (a, b) = (f * fila + i, (f + 1) * fila + i);
            ind.extend([a, b, b + 1, a, b + 1, a + 1]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(bevy::mesh::Indices::U32(ind))
}

/// Acceso cómodo para crear efectos desde varios sistemas.
pub(crate) struct Pincel<'a, 'w, 's> {
    pub commands: &'a mut Commands<'w, 's>,
    pub taller: &'a mut Taller,
    pub mats: &'a mut Assets<StandardMaterial>,
    pub azar: &'a mut Azar,
    /// Luces y fogonazos permitidos por las opciones.
    pub destellos: bool,
}

impl Pincel<'_, '_, '_> {
    pub fn chispas(&mut self, pos: Vec3, dir: Vec3, n: usize, fuerza: f32, tam: f32, color: [f32; 3]) {
        let mat = self.taller.material(self.mats, color, 7.0, false);
        for _ in 0..n {
            let az = &mut *self.azar;
            let r = Vec3::new(az.rango(-1.0, 1.0), az.rango(-0.5, 1.0), az.rango(-1.0, 1.0));
            let vel = (dir * 0.7 + r) * fuerza * az.rango(0.35, 1.0);
            let dura = az.rango(0.2, 0.55);
            let tam = tam * az.rango(0.5, 1.2);
            self.commands.spawn((
                Mesh3d(self.taller.chispa.clone()),
                MeshMaterial3d(mat.clone()),
                Transform::from_translation(pos).with_scale(Vec3::ZERO),
                NotShadowCaster,
                Particula { vel, peso: 14.0, freno: 2.2, vida: dura, dura, tam, alarga: 0.055 },
            ));
        }
    }

    pub fn polvo(&mut self, pos: Vec3, n: usize, radio: f32, color: [f32; 3]) {
        let mat = self.taller.material(self.mats, color, 0.16, true);
        for i in 0..n {
            let az = &mut *self.azar;
            let ang = i as f32 / n as f32 * std::f32::consts::TAU + az.rango(-0.2, 0.2);
            let dir = Vec3::new(ang.sin(), 0.0, ang.cos());
            let dura = az.rango(0.45, 0.9);
            let vel = dir * radio * az.rango(1.2, 2.4) + Vec3::Y * az.rango(0.4, 1.6);
            let tam = az.rango(0.12, 0.3) * (1.0 + radio * 0.12);
            self.commands.spawn((
                Mesh3d(self.taller.esfera.clone()),
                MeshMaterial3d(mat.clone()),
                Transform::from_translation(pos + dir * radio * 0.2 + Vec3::Y * 0.15).with_scale(Vec3::ZERO),
                NotShadowCaster,
                Particula { vel, peso: 0.0, freno: 3.4, vida: dura, dura, tam, alarga: 0.0 },
            ));
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn onda(&mut self, pos: Vec3, de: f32, a: f32, dura: f32, color: [f32; 3], alfa: f32, disco: bool, giro: Quat) -> Entity {
        let color = LinearRgba::rgb(color[0], color[1], color[2]);
        self.commands.spawn((
            Mesh3d(if disco { self.taller.disco.clone() } else { self.taller.aro.clone() }),
            MeshMaterial3d(self.mats.add(luminoso([color.red, color.green, color.blue], 2.2, Some(if alfa < 0.0 { -alfa * 0.35 } else { alfa })))),
            Transform::from_translation(pos).with_rotation(giro).with_scale(Vec3::splat(de)),
            NotShadowCaster,
            Onda { vida: dura, dura, de, a, alfa, color },
        )).id()
    }

    /// Relámpago: tramos quebrados entre dos puntos.
    fn rayo(&mut self, desde: Vec3, hasta: Vec3) {
        let mat = self.taller.material(self.mats, [0.75, 0.85, 1.0], 9.0, false);
        let halo = self.taller.material(self.mats, [0.45, 0.6, 1.0], 1.6, true);
        let n = 3 + (desde.distance(hasta) * 1.6) as usize;
        for grosor in [0.05, 0.028] {
            let mut previo = desde;
            for i in 1..=n {
                let k = i as f32 / n as f32;
                let az = &mut *self.azar;
                let tiembla = if i == n { Vec3::ZERO } else { Vec3::new(az.rango(-1.0, 1.0), az.rango(-1.0, 1.0), az.rango(-1.0, 1.0)) * 0.32 };
                let punto = desde.lerp(hasta, k) + tiembla;
                let d = punto - previo;
                if d.length() > 0.01 {
                    let tf = Transform::from_translation(previo + d * 0.5).looking_to(d, Vec3::Y);
                    for (m, g) in [(&mat, grosor), (&halo, grosor * 3.5)] {
                        self.commands.spawn((Mesh3d(self.taller.chispa.clone()), MeshMaterial3d(m.clone()), tf.with_scale(Vec3::new(g, g, d.length())), NotShadowCaster, Trazo { vida: 0.2, grosor: g }));
                    }
                }
                previo = punto;
            }
        }
    }

    /// Rayas que salen del golpe, como en un tebeo. `giro` es el de la cámara.
    fn estallido(&mut self, pos: Vec3, n: usize, largo: f32, color: [f32; 3], giro: Quat) {
        let mat = self.taller.material(self.mats, color, 8.0, false);
        let base = self.azar.rango(0.0, 1.0);
        for i in 0..n {
            let ang = (i as f32 + base) / n as f32 * std::f32::consts::TAU;
            let dir = giro * Vec3::new(ang.cos(), ang.sin(), 0.0);
            let l = largo * self.azar.rango(0.55, 1.0);
            let tf = Transform::from_translation(pos + dir * (0.3 + l * 0.5)).looking_to(dir, giro * Vec3::Z);
            self.commands.spawn((Mesh3d(self.taller.chispa.clone()), MeshMaterial3d(mat.clone()), tf.with_scale(Vec3::new(0.06, 0.06, l)), NotShadowCaster, Trazo { vida: 0.16, grosor: 0.07 }));
        }
    }

    /// Púas que brotan del suelo: cristales de hielo o lenguas de fuego.
    fn puas(&mut self, centro: Vec3, radio: f32, n: usize, alto: f32, dura: f32, color: [f32; 3]) {
        let mat = self.taller.material(self.mats, color, 1.6, false);
        for i in 0..n {
            let az = &mut *self.azar;
            let ang = i as f32 * 2.4;
            let r = radio * ((i as f32 + 0.5) / n as f32).sqrt();
            let dir = Vec3::new(ang.sin(), 0.0, ang.cos());
            // Se abren hacia fuera como una flor.
            let giro = Quat::from_axis_angle(Vec3::Y.cross(dir), 0.5 * r / radio) * Quat::from_rotation_y(ang);
            let alto = alto * az.rango(0.6, 1.15);
            self.commands.spawn((
                Mesh3d(self.taller.pua.clone()),
                MeshMaterial3d(mat.clone()),
                Transform::from_translation(centro.with_y(0.0) + dir * r).with_rotation(giro).with_scale(Vec3::ZERO),
                NotShadowCaster,
                Pua { t: -0.1 * r / radio, dura, alto },
            ));
        }
    }

    pub fn luz(&mut self, pos: Vec3, color: [f32; 3], fuerza: f32, dura: f32) {
        if !self.destellos {
            return;
        }
        self.commands.spawn((
            PointLight { color: Color::linear_rgb(color[0], color[1], color[2]), intensity: fuerza, range: 14.0, ..default() },
            Transform::from_translation(pos),
            Fogonazo { vida: dura, dura, fuerza },
        ));
    }
}

impl Pincel<'_, '_, '_> {
    /// Lo propio de cada golpe del jugador: puño o filo, y su elemento.
    #[allow(clippy::too_many_arguments)]
    fn golpe(&mut self, pos: Vec3, dir: Vec3, k: f32, color: [f32; 3], elemento: Option<Elemento>, filo: bool, mira: Quat) {
        if filo {
            // Un corte cruza al enemigo.
            let giro = mira * Quat::from_rotation_z(self.azar.rango(0.3, 1.2) * if self.azar.prob(0.5) { 1.0 } else { -1.0 });
            let claro = color.map(|c| 0.5 + c * 0.5);
            let mat = self.taller.material(self.mats, claro, 9.0, false);
            let tf = Transform::from_translation(pos).with_rotation(giro * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
            self.commands.spawn((Mesh3d(self.taller.chispa.clone()), MeshMaterial3d(mat), tf.with_scale(Vec3::new(0.05, 0.05, 1.7 + k)), NotShadowCaster, Trazo { vida: 0.17, grosor: 0.075 }));
        } else {
            self.estallido(pos, 7 + (k * 3.0) as usize, 0.55 + 0.45 * k, color.map(|c| 0.35 + c * 0.65), mira);
        }
        match elemento {
            Some(Elemento::Fuego) => self.chispas(pos, Vec3::Y * 2.2, 14, 4.5, 0.13, [1.0, 0.45, 0.06]),
            Some(Elemento::Hielo) => {
                // Esquirlas que saltan y un velo de escarcha.
                self.chispas(pos, dir, 12, 8.0, 0.12, [0.75, 0.93, 1.0]);
                self.onda(pos, 0.7, 1.1, 0.4, Elemento::Hielo.color(), 0.4, true, mira);
            }
            Some(Elemento::Rayo) => {
                for _ in 0..3 {
                    let az = &mut *self.azar;
                    let lejos = Vec3::new(az.rango(-1.0, 1.0), az.rango(-0.6, 1.0), az.rango(-1.0, 1.0)).normalize_or(Vec3::Y);
                    self.rayo(pos, pos + lejos * 1.3);
                }
            }
            Some(Elemento::Luna) => {
                self.onda(pos, 1.2, 0.2, 0.22, Elemento::Luna.color(), 0.8, false, mira);
            }
            None => {}
        }
    }
}

/// Tramo de relámpago que adelgaza hasta apagarse.
#[derive(Component)]
struct Trazo {
    vida: f32,
    grosor: f32,
}

/// Sale de golpe, aguanta y se encoge.
#[derive(Component)]
struct Pua {
    t: f32,
    dura: f32,
    alto: f32,
}

fn mover_puas(time: Res<Time>, mut commands: Commands, mut q: Query<(Entity, &mut Pua, &mut Transform)>) {
    for (e, mut p, mut tf) in &mut q {
        p.t += time.delta_secs();
        if p.t > p.dura {
            commands.entity(e).despawn();
            continue;
        }
        let k = (p.t / 0.09).clamp(0.0, 1.0) * ((p.dura - p.t) / (p.dura * 0.45)).min(1.0);
        tf.scale = Vec3::new(p.alto * 0.42 * k.sqrt(), p.alto * k, p.alto * 0.42 * k.sqrt());
    }
}

fn mover_trazos(time: Res<Time>, mut commands: Commands, mut q: Query<(Entity, &mut Trazo, &mut Transform)>) {
    for (e, mut t, mut tf) in &mut q {
        t.vida -= time.delta_secs();
        if t.vida <= 0.0 {
            commands.entity(e).despawn();
            continue;
        }
        let g = t.grosor * t.vida / 0.2;
        (tf.scale.x, tf.scale.y) = (g, g);
    }
}

pub(crate) fn plano() -> Quat {
    Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)
}

const POLVO: [f32; 3] = [0.75, 0.65, 0.55];
const ORO: [f32; 3] = [1.0, 0.82, 0.35];
const ACERO: [f32; 3] = [0.65, 0.8, 1.0];
/// Un color por rango de racha, igual que en el marcador.
pub const COLOR_RANGO: [[f32; 3]; 6] =
    [[0.65, 0.8, 1.0], [0.35, 0.9, 1.0], [0.35, 1.0, 0.5], [1.0, 0.8, 0.25], [1.0, 0.4, 0.15], [1.0, 0.2, 0.75]];

/// Sacude la cámara de quien está cerca; con un solo jugador, siempre la suya.
struct Temblores<'a, 'w, 's> {
    camaras: &'a mut Query<'w, 's, (&'static mut Camara, &'static Transform)>,
    donde: Option<Vec3>,
}

impl Temblores<'_, '_, '_> {
    fn temblar(&mut self, n: f32) {
        for (mut c, _) in self.camaras.iter_mut() {
            if self.donde.is_none_or(|p| c.foco.distance(p) < 7.0) {
                c.temblar(n);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn reaccionar(
    opciones: Res<Opciones>,
    mut commands: Commands,
    mut taller: ResMut<Taller>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut azar: Local<Azar>,
    mut sucesos: MessageReader<Suceso>,
    mut ritmo: ResMut<Ritmo>,
    compas: Res<Compas>,
    partida: Res<Partida>,
    mut camaras: Query<(&'static mut Camara, &'static Transform)>,
    mut pieles: Query<&mut Piel>,
) {
    for (mut c, _) in &mut camaras {
        c.sacudida = opciones.temblor as f32 * 0.5;
    }
    let mut p = Pincel { commands: &mut commands, taller: &mut taller, mats: &mut mats, azar: &mut azar, destellos: opciones.destellos };
    for s in sucesos.read() {
        // Con dos vistas, los brillos planos encaran a quien los tiene más cerca.
        let donde = s.pos();
        let mira = mas_cercana(camaras.iter().filter(|c| partida.vistas().contains(&c.0.de)), donde.unwrap_or_default()).map_or(Quat::IDENTITY, |t| t.rotation);
        let mut cam = Temblores { camaras: &mut camaras, donde: donde.filter(|_| partida.local) };
        match *s {
            Suceso::Impacto { pos, dir, dano, color, victima, a_heroe, elemento, filo, .. } => {
                let k = (dano / 40.0).clamp(0.25, 2.5);
                if !a_heroe {
                    p.golpe(pos, dir, k, color, elemento, filo, mira);
                }
                p.chispas(pos, dir, (8.0 + k * 12.0) as usize, 6.0 + k * 3.0, 0.07 + k * 0.02, color);
                p.onda(pos, 0.15, 0.7 + k * 0.7, 0.2, color, 0.9, false, mira);
                if p.destellos {
                    p.onda(pos, 0.5 + k * 0.3, 0.1, 0.12, [1.0, 1.0, 1.0], 0.9, true, mira);
                }
                p.luz(pos, color, 160_000.0 * k, 0.16);
                cam.temblar(if a_heroe { 0.22 } else { 0.07 + 0.09 * k });
                ritmo.pausa = ritmo.pausa.max(0.03 + 0.035 * k);
                if let Ok(mut piel) = pieles.get_mut(victima) {
                    piel.destello = if p.destellos { 1.0 } else { 0.4 };
                    piel.color = if a_heroe { LinearRgba::rgb(1.1, 0.06, 0.04) } else { LinearRgba::rgb(1.6, 1.4, 1.2) };
                }
            }
            Suceso::Bloqueo { pos } => {
                p.chispas(pos, Vec3::Y, 12, 6.0, 0.06, ACERO);
                p.onda(pos, 0.2, 1.0, 0.18, ACERO, 0.7, false, mira);
                cam.temblar(0.1);
                ritmo.pausa = ritmo.pausa.max(0.04);
            }
            Suceso::Parada { pos, .. } => {
                p.chispas(pos, Vec3::Y, 60, 12.0, 0.1, ORO);
                p.estallido(pos, 12, 2.4, [1.0, 0.95, 0.75], mira);
                for (a, dura) in [(1.4, 0.18), (2.8, 0.32), (4.4, 0.5)] {
                    p.onda(pos, 0.2, a, dura, ORO, 1.0, false, mira);
                }
                if p.destellos {
                    p.onda(pos, 1.3, 0.1, 0.16, [1.0, 1.0, 1.0], 1.0, true, mira);
                }
                p.onda(pos.with_y(0.13), 0.4, 3.6, 0.45, ORO, 0.9, false, plano());
                p.luz(pos, ORO, 1_600_000.0, 0.35);
                cam.temblar(0.35);
                ritmo.pausa = 0.12;
                ritmo.lento = 0.45;
            }
            Suceso::GuardiaRota { pos } => {
                p.chispas(pos, Vec3::Y, 36, 9.0, 0.1, ACERO);
                p.onda(pos, 0.2, 2.2, 0.3, [1.0, 0.25, 0.2], 0.9, false, mira);
                cam.temblar(0.35);
            }
            Suceso::EsquivaPerfecta { pos, .. } => {
                p.onda(pos, 0.3, 2.4, 0.4, ACERO, 0.7, false, mira);
                p.chispas(pos, Vec3::Y, 16, 5.0, 0.06, ACERO);
                ritmo.lento = 0.7;
            }
            Suceso::Esquiva { pos } => p.polvo(pos, 9, 1.0, POLVO),
            Suceso::Salto { pos, doble: false } => p.polvo(pos, 7, 0.8, POLVO),
            Suceso::Salto { pos, .. } => {
                p.onda(pos, 0.3, 1.5, 0.3, ACERO, 0.8, false, plano());
                p.chispas(pos, Vec3::NEG_Y, 14, 5.0, 0.06, ACERO);
            }
            Suceso::Desliza { pos, inicio } => {
                p.polvo(pos, if inicio { 10 } else { 2 }, 0.8, POLVO);
                p.chispas(pos + Vec3::Y * 0.08, Vec3::Y, if inicio { 10 } else { 3 }, 4.0, 0.04, ORO);
            }
            Suceso::Aterriza { pos } => p.polvo(pos, 9, 1.0, POLVO),
            Suceso::Onda { pos, radio, color } => {
                let suelo = pos + Vec3::Y * 0.12;
                p.onda(suelo, 0.4, radio, 0.38, color, 1.0, false, plano());
                p.onda(suelo, 0.4, radio * 0.75, 0.55, color, 0.6, false, plano());
                p.onda(suelo, radio * 0.5, radio, 0.3, color, 0.25, true, plano());
                p.polvo(pos, 22, radio, POLVO);
                p.chispas(suelo, Vec3::Y * 1.6, 34, 8.0, 0.11, color);
                p.luz(pos + Vec3::Y, color, 900_000.0, 0.35);
                cam.temblar(0.4);
            }
            Suceso::Explosion { pos, radio, color } => {
                let grande = radio > 1.5;
                let k = if grande { 1.0 } else { 0.35 };
                p.chispas(pos + Vec3::Y * 0.2, Vec3::Y, (60.0 * k) as usize, 14.0 * k, 0.18 * k.max(0.45), color);
                p.onda(pos, 0.1, radio * if grande { 0.8 } else { 2.2 }, 0.25, color, 0.9, true, mira);
                p.luz(pos + Vec3::Y, color, 2_500_000.0 * k * k, 0.45);
                if grande {
                    let suelo = pos + Vec3::Y * 0.12;
                    p.onda(suelo, 0.5, radio * 1.25, 0.5, color, 1.0, false, plano());
                    p.onda(suelo, radio, radio * 0.9, 1.4, color, 0.3, true, plano());
                    p.polvo(pos, 30, radio, POLVO);
                    cam.temblar(0.6);
                    ritmo.pausa = ritmo.pausa.max(0.07);
                }
            }
            Suceso::Disparo { pos, color } => {
                p.chispas(pos, Vec3::ZERO, 12, 4.0, 0.06, color);
                p.onda(pos, 0.1, 0.8, 0.18, color, 0.8, false, mira);
                p.luz(pos, color, 200_000.0, 0.15);
            }
            Suceso::Aviso { pos, radio, dura, .. } if radio > 0.0 => {
                let rojo = [1.0, 0.12, 0.06];
                p.onda(pos + Vec3::Y * 0.09, 0.2, radio, dura, rojo, -0.35, true, plano());
                p.onda(pos + Vec3::Y * 0.1, radio, radio, dura, rojo, -0.8, false, plano());
            }
            // El resto lo señala `marcas` sobre el enemigo.
            Suceso::Aviso { .. } if compas.activo() => {}
            Suceso::Aviso { pos, .. } => {
                // Un destello breve anuncia el golpe: es el momento de parar.
                p.onda(pos + Vec3::Y * 2.5, 0.35, 0.02, 0.3, [1.0, 0.3, 0.15], 0.9, true, mira);
            }
            Suceso::Especial { pos, color } => {
                p.onda(pos + Vec3::Y * 0.1, 2.6, 0.2, 0.3, color, 0.9, false, plano());
                p.chispas(pos + Vec3::Y, Vec3::Y * 2.0, 26, 5.0, 0.08, color);
                p.luz(pos + Vec3::Y * 1.5, color, 700_000.0, 0.4);
            }
            Suceso::Muerte { pos, clase, a_ritmo } => {
                let color = clase.ficha().color;
                p.chispas(pos + Vec3::Y, Vec3::Y, 36, 8.0, 0.09, color);
                p.polvo(pos, 14, 1.6, POLVO);
                if a_ritmo {
                    // Aro que se cierra: estalla en el tiempo siguiente.
                    let falta = (1.0 - compas.error() / compas.periodo) * compas.periodo;
                    p.onda(pos + Vec3::Y * 0.12, RADIO_ESTALLIDO, 0.3, falta, COLOR_RANGO[compas.rango()], -0.9, false, plano());
                }
                if clase.es_jefe() || !clase.es_esqueleto() {
                    p.onda(pos + Vec3::Y, 0.5, 9.0, 0.9, color, 1.0, false, mira);
                    p.luz(pos + Vec3::Y * 2.0, color, 4_000_000.0, 1.0);
                    ritmo.pausa = 0.2;
                    ritmo.lento = 1.8;
                    cam.temblar(0.7);
                } else {
                    ritmo.pausa = ritmo.pausa.max(0.09);
                }
            }
            Suceso::Aparicion { pos } => {
                p.polvo(pos, 16, 1.4, POLVO);
                p.onda(pos + Vec3::Y * 0.1, 0.2, 1.7, 0.9, [0.5, 1.0, 0.4], 0.7, false, plano());
                p.luz(pos + Vec3::Y * 0.5, [0.4, 1.0, 0.4], 300_000.0, 0.9);
            }
            Suceso::Cura { pos } => {
                p.onda(pos + Vec3::Y * 0.1, 0.3, 2.2, 0.8, [0.3, 1.0, 0.45], 0.8, false, plano());
                p.chispas(pos + Vec3::Y * 0.4, Vec3::Y * 2.2, 26, 3.5, 0.07, [0.3, 1.0, 0.45]);
            }
            Suceso::Invocar { pos } => {
                p.onda(pos + Vec3::Y, 0.5, 7.0, 0.7, [1.0, 0.18, 0.08], 0.8, false, plano());
            }
            Suceso::Arenga { pos } => {
                let c = [0.2, 1.0, 0.75];
                p.onda(pos + Vec3::Y * 0.12, 0.4, 9.0, 0.7, c, 0.7, false, plano());
                p.chispas(pos + Vec3::Y * 1.5, Vec3::Y * 2.0, 22, 4.0, 0.07, c);
            }
            Suceso::Nota { pos, juicio, dorada } => {
                let suelo = pos + Vec3::Y * 0.11;
                if dorada {
                    p.onda(suelo, 0.4, 3.2, 0.4, ORO, 1.0, false, plano());
                    p.chispas(pos + Vec3::Y * 0.4, Vec3::Y * 2.5, 24, 6.0, 0.08, ORO);
                    p.luz(pos + Vec3::Y, ORO, 500_000.0, 0.25);
                }
                match juicio {
                    Juicio::Perfecto => {
                        let c = COLOR_RANGO[compas.rango()];
                        p.onda(suelo, 0.5, 2.3, 0.32, c, 0.9, false, plano());
                        p.chispas(pos + Vec3::Y * 0.3, Vec3::Y * 2.0, 6 + compas.rango() * 4, 4.0, 0.06, c);
                    }
                    Juicio::Bien => {
                        p.onda(suelo, 0.5, 1.5, 0.25, ACERO, 0.4, false, plano());
                    }
                    Juicio::Fuera => {}
                }
            }
            Suceso::Estallido { pos } => {
                let c = COLOR_RANGO[compas.rango()];
                p.onda(pos + Vec3::Y * 0.12, 0.3, RADIO_ESTALLIDO * compas.eco.sqrt(), 0.35, c, 1.0, false, plano());
                p.onda(pos + Vec3::Y * 0.8, 0.2, 1.6, 0.2, c, 0.8, true, mira);
                p.chispas(pos + Vec3::Y * 0.6, Vec3::Y, 28, 9.0, 0.1, c);
                p.luz(pos + Vec3::Y, c, 900_000.0, 0.3);
                cam.temblar(0.2);
            }
            Suceso::Remate { pos, remate } => {
                let c = match remate {
                    Remate::Crescendo => ORO,
                    Remate::Armonia => [0.3, 1.0, 0.5],
                    Remate::Sincopa => [0.9, 0.3, 1.0],
                };
                for (de, a, dura) in [(0.5, 7.0, 0.5), (0.3, 4.5, 0.7), (0.2, 2.5, 0.9)] {
                    p.onda(pos + Vec3::Y * 0.13, de, a, dura, c, 0.8, false, plano());
                }
                p.chispas(pos + Vec3::Y, Vec3::Y * 1.5, 50, 9.0, 0.1, c);
                p.luz(pos + Vec3::Y * 2.0, c, 1_800_000.0, 0.5);
                cam.temblar(0.3);
            }
            Suceso::Pisoton { pos } => {
                p.onda(pos, 0.3, 2.0, 0.28, ORO, 0.9, false, plano());
                p.chispas(pos, Vec3::NEG_Y, 18, 6.0, 0.07, ORO);
                cam.temblar(0.14);
            }
            Suceso::Corte { pos, radio } => {
                let c = [0.25, 1.0, 0.6];
                for inclina in [0.0, 0.5, -0.5] {
                    p.onda(pos, 0.5, radio, 0.3, c, 0.8, false, plano() * Quat::from_rotation_y(inclina));
                }
                p.chispas(pos, Vec3::Y, 16, 8.0, 0.07, c);
            }
            Suceso::Rayo { desde, hasta } => {
                p.rayo(desde, hasta);
                p.chispas(hasta, Vec3::Y, 14, 7.0, 0.06, [0.7, 0.85, 1.0]);
                p.luz(hasta, [0.6, 0.75, 1.0], 700_000.0, 0.18);
            }
            Suceso::Quemadura { pos, .. } => p.chispas(pos, Vec3::Y * 1.5, 7, 3.5, 0.09, [1.0, 0.3, 0.05]),
            Suceso::Escudo { pos } => {
                let c = [0.4, 0.55, 1.0];
                p.onda(pos, 1.5, 2.4, 0.35, c, 0.9, true, mira);
                p.chispas(pos, Vec3::Y, 34, 9.0, 0.09, c);
                p.luz(pos, c, 700_000.0, 0.3);
                cam.temblar(0.15);
            }
            Suceso::Fenix { pos } => {
                let c = [1.0, 0.35, 0.06];
                for (a, dura) in [(6.0, 0.6), (4.0, 0.9), (2.0, 1.2)] {
                    p.onda(pos + Vec3::Y * 0.13, 0.3, a, dura, c, 1.0, false, plano());
                }
                p.chispas(pos + Vec3::Y, Vec3::Y * 2.5, 70, 10.0, 0.13, c);
                p.luz(pos + Vec3::Y * 2.0, c, 2_500_000.0, 0.9);
                cam.temblar(0.5);
                ritmo.lento = 1.2;
            }
            Suceso::Cofre { pos } => {
                p.onda(pos + Vec3::Y * 0.12, 3.0, 0.4, 0.6, ORO, 0.8, false, plano());
                p.chispas(pos + Vec3::Y * 0.5, Vec3::Y * 2.0, 24, 6.0, 0.08, ORO);
            }
            Suceso::CofreAbre { pos } => {
                p.onda(pos + Vec3::Y * 0.12, 0.4, 3.4, 0.6, ORO, 1.0, false, plano());
                p.chispas(pos + Vec3::Y, Vec3::Y * 3.0, 50, 8.0, 0.1, ORO);
                p.luz(pos + Vec3::Y * 1.5, ORO, 1_400_000.0, 0.7);
            }
            Suceso::Recoge { pos, que, .. } => {
                let c = que.color();
                p.onda(pos + Vec3::Y * 0.12, 0.3, 2.6, 0.5, c, 1.0, false, plano());
                p.onda(pos + Vec3::Y, 1.8, 0.2, 0.3, c, 0.7, true, mira);
                p.chispas(pos + Vec3::Y * 0.6, Vec3::Y * 2.5, 34, 5.0, 0.08, c);
                p.luz(pos + Vec3::Y, c, 700_000.0, 0.4);
            }
            Suceso::Final { pos, elemento, radio } => {
                let suelo = pos.with_y(pos.y + 0.13);
                match elemento {
                    Some(Elemento::Fuego) => {
                        let c = Elemento::Fuego.color();
                        p.puas(pos, radio * 0.85, 22, 1.7, 0.42, [1.0, 0.24, 0.03]);
                        p.puas(pos, radio * 0.55, 10, 1.3, 0.36, [1.0, 0.7, 0.15]);
                        p.onda(suelo, 0.4, radio * 1.15, 0.4, c, 1.0, false, plano());
                        p.chispas(pos + Vec3::Y * 0.4, Vec3::Y * 2.0, 40, 9.0, 0.12, c);
                        p.luz(pos + Vec3::Y, c, 1_600_000.0, 0.45);
                        cam.temblar(0.3);
                    }
                    Some(Elemento::Hielo) => {
                        let c = Elemento::Hielo.color();
                        p.puas(pos, radio * 0.95, 26, 1.3, 1.1, [0.3, 0.72, 1.0]);
                        p.onda(suelo, 0.4, radio * 1.15, 0.5, c, 1.0, false, plano());
                        p.onda(suelo, radio, radio * 0.95, 1.2, c, 0.35, true, plano());
                        p.chispas(pos + Vec3::Y * 0.5, Vec3::Y, 30, 6.0, 0.09, [0.8, 0.95, 1.0]);
                        p.luz(pos + Vec3::Y, c, 1_000_000.0, 0.6);
                        cam.temblar(0.2);
                    }
                    Some(Elemento::Rayo) => {
                        // Baja del techo.
                        p.rayo(pos + Vec3::new(0.6, 9.0, 0.3), pos);
                        p.onda(suelo, 0.3, radio, 0.3, Elemento::Rayo.color(), 1.0, false, plano());
                        p.luz(pos + Vec3::Y, [0.7, 0.8, 1.0], 1_800_000.0, 0.22);
                        cam.temblar(0.25);
                    }
                    Some(Elemento::Luna) => p.chispas(pos + Vec3::Y, Vec3::ZERO, 24, 7.0, 0.08, Elemento::Luna.color()),
                    None => {
                        p.onda(pos + Vec3::Y * 1.05, 0.3, 2.2, 0.28, ORO, 0.9, false, mira);
                        p.polvo(pos, 12, 1.4, POLVO);
                        cam.temblar(0.14);
                    }
                }
            }
            Suceso::Contra { pos } => {
                p.estallido(pos, 16, 3.2, ORO, mira);
                p.onda(pos, 0.2, 3.6, 0.35, ORO, 1.0, false, mira);
                p.chispas(pos, Vec3::Y, 50, 13.0, 0.12, ORO);
                p.luz(pos, ORO, 1_800_000.0, 0.3);
                cam.temblar(0.45);
            }
            Suceso::Rompe { pos, arma } => {
                p.chispas(pos, Vec3::Y, 40, 9.0, 0.12, arma.elemento().color());
                p.chispas(pos, Vec3::Y, 16, 6.0, 0.09, ACERO);
                p.onda(pos, 0.2, 1.8, 0.3, ACERO, 0.8, false, mira);
            }
            Suceso::Silbido { .. } => {}
        }
    }
    if compas.activo() {
        // Congelar la escena en cada golpe se siente como un tirón y va contra la música.
        ritmo.pausa = 0.0;
        if ritmo.lento < 1.0 {
            ritmo.lento = 0.0;
        }
    }
}

fn seguir_actor(mut q: Query<(&Sigue, &mut Transform)>, actores: Query<&Transform, (With<Actor>, Without<Sigue>)>) {
    for (s, mut tf) in &mut q {
        if let Ok(a) = actores.get(s.0) {
            tf.translation = a.translation.with_y(tf.translation.y);
        }
    }
}

/// Una onda recorre el suelo en cada compás.
fn latir(
    opciones: Res<Opciones>,
    mut commands: Commands,
    mut taller: ResMut<Taller>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut azar: Local<Azar>,
    compas: Res<Compas>,
    mut ultimo: Local<i64>,
) {
    let tiempo = compas.pos.floor() as i64;
    if !compas.activo() || tiempo == *ultimo {
        return;
    }
    *ultimo = tiempo;
    let mut p = Pincel { commands: &mut commands, taller: &mut taller, mats: &mut mats, azar: &mut azar, destellos: opciones.destellos };
    let c = COLOR_RANGO[compas.rango()];
    let fuerza = 0.25 + 0.5 * compas.rango() as f32 / RANGOS.len() as f32;
    if (tiempo - compas.acento).rem_euclid(4) == 0 {
        p.onda(Vec3::Y * 0.1, 1.0, 15.0, compas.periodo * 2.5, c, fuerza * compas.energia.max(0.3) * 0.6, false, plano());
    }
}

fn mover_particulas(time: Res<Time>, mut commands: Commands, mut q: Query<(Entity, &mut Particula, &mut Transform)>) {
    let dt = time.delta_secs();
    for (e, mut p, mut tf) in &mut q {
        p.vida -= dt;
        if p.vida <= 0.0 {
            commands.entity(e).despawn();
            continue;
        }
        let (peso, freno) = (p.peso, p.freno);
        p.vel.y -= peso * dt;
        p.vel *= (-freno * dt).exp();
        tf.translation += p.vel * dt;
        if tf.translation.y < 0.08 && p.peso > 0.0 {
            tf.translation.y = 0.08;
            p.vel.y = p.vel.y.abs() * 0.4;
        }
        let k = p.vida / p.dura;
        if p.alarga > 0.0 {
            let v = p.vel.length();
            tf.scale = Vec3::new(p.tam * k, p.tam * k, p.tam * k + v * p.alarga * k);
            if v > 0.05 {
                tf.look_to(p.vel / v, Vec3::Y);
            }
        } else {
            tf.scale = Vec3::splat(p.tam * (1.7 - k) * k.sqrt());
        }
    }
}

fn mover_ondas(
    time: Res<Time>,
    mut commands: Commands,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut q: Query<(Entity, &mut Onda, &mut Transform, &MeshMaterial3d<StandardMaterial>)>,
) {
    for (e, mut o, mut tf, m) in &mut q {
        o.vida -= time.delta_secs();
        if o.vida <= 0.0 {
            commands.entity(e).despawn();
            continue;
        }
        let k = 1.0 - o.vida / o.dura;
        // Alfa negativa: aviso que se intensifica en vez de apagarse.
        let (avance, alfa) = if o.alfa < 0.0 { (k, -o.alfa * (0.35 + 0.65 * k)) } else { (1.0 - (1.0 - k).powi(3), o.alfa * (1.0 - k)) };
        tf.scale = Vec3::splat((o.de + (o.a - o.de) * avance).max(0.001));
        if let Some(mat) = mats.get_mut(&m.0) {
            mat.base_color = Color::LinearRgba((o.color * 2.2).with_alpha(alfa));
        }
    }
}

fn apagar_luces(time: Res<Time>, mut commands: Commands, mut q: Query<(Entity, &mut Fogonazo, &mut PointLight)>) {
    for (e, mut f, mut l) in &mut q {
        f.vida -= time.delta_secs();
        if f.vida <= 0.0 {
            commands.entity(e).despawn();
            continue;
        }
        l.intensity = f.fuerza * (f.vida / f.dura).powi(2);
    }
}

fn vestir_proyectiles(
    mut commands: Commands,
    mut taller: ResMut<Taller>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    nuevos: Query<(Entity, &Proyectil), Added<Proyectil>>,
) {
    for (e, p) in &nuevos {
        if p.forma != Forma::Bola {
            // El arma lanzada la viste `botin`.
            let mat = taller.material(&mut mats, p.color, 3.2, true);
            commands.entity(e).insert(DePartida).with_children(|h| match p.forma {
                Forma::Filo => {
                    for (alto, k) in [(0.0, 1.0), (0.12, 0.86), (-0.12, 0.86)] {
                        h.spawn((Mesh3d(taller.luna.clone()), MeshMaterial3d(mat.clone()), NotShadowCaster, Transform::from_xyz(0.0, alto, -0.6).with_scale(Vec3::splat(p.radio * 1.35 * k))));
                    }
                }
                Forma::Aire => {
                    for (z, k) in [(0.0, 1.0), (-0.35, 0.7), (-0.65, 0.45)] {
                        h.spawn((Mesh3d(taller.aro.clone()), MeshMaterial3d(mat.clone()), NotShadowCaster, Transform::from_xyz(0.0, 0.0, z).with_scale(Vec3::splat(p.radio * k))));
                    }
                }
                _ => {}
            });
            continue;
        }
        let nucleo = taller.material(&mut mats, [0.6 + p.color[0], 0.6 + p.color[1], 0.6 + p.color[2]], 5.0, false);
        let halo = taller.material(&mut mats, p.color, 2.0, true);
        commands.entity(e).insert(DePartida).with_children(|h| {
            h.spawn((Mesh3d(taller.esfera.clone()), MeshMaterial3d(nucleo), NotShadowCaster, Transform::from_scale(Vec3::new(0.45, 0.45, 0.8) * p.radio)));
            h.spawn((Mesh3d(taller.esfera.clone()), MeshMaterial3d(halo), NotShadowCaster, Transform::from_scale(Vec3::splat(p.radio))));
            h.spawn(PointLight { color: Color::linear_rgb(p.color[0], p.color[1], p.color[2]), intensity: 220_000.0, range: 9.0, ..default() });
        });
    }
}

/// Chispas que dejan atrás los proyectiles y los meteoros al caer.
fn rastro(
    time: Res<Time>,
    opciones: Res<Opciones>,
    mut commands: Commands,
    mut taller: ResMut<Taller>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut azar: Local<Azar>,
    proyectiles: Query<(&Proyectil, &Transform)>,
    meteoros: Query<(&GlobalTransform, &ChildOf), With<Cayendo>>,
    datos: Query<&Meteoro>,
) {
    if time.delta_secs() <= 0.0 {
        return;
    }
    let mut p = Pincel { commands: &mut commands, taller: &mut taller, mats: &mut mats, azar: &mut azar, destellos: opciones.destellos };
    for (b, tf) in &proyectiles {
        if p.azar.prob(time.delta_secs() * 70.0) {
            p.chispas(tf.translation, -b.vel.normalize() * 0.5, 1, 2.0, 0.09 + b.radio * 0.08, b.color);
        }
    }
    for (tf, padre) in &meteoros {
        if let Ok(m) = datos.get(padre.parent())
            && m.t > m.dura * 0.4
        {
            p.chispas(tf.translation(), Vec3::Y, 2, 4.0, 0.2, m.color);
        }
    }
}

fn vestir_meteoros(
    opciones: Res<Opciones>,
    mut commands: Commands,
    mut taller: ResMut<Taller>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut azar: Local<Azar>,
    nuevos: Query<(Entity, &Meteoro, &Transform), Added<Meteoro>>,
) {
    for (e, m, tf) in &nuevos {
        let color = if m.bando == Bando::Enemigo { [1.0, 0.15, 0.06] } else { m.color };
        let mut p = Pincel { commands: &mut commands, taller: &mut taller, mats: &mut mats, azar: &mut azar, destellos: opciones.destellos };
        let suelo = tf.translation + Vec3::Y * 0.1;
        p.onda(suelo, 0.2, m.radio, m.dura, color, -0.35, true, plano());
        p.onda(suelo, m.radio, m.radio, m.dura, color, -0.8, false, plano());
        let mat = taller.material(&mut mats, m.color, 9.0, false);
        commands.entity(e).insert(DePartida).with_children(|h| {
            h.spawn((
                Mesh3d(taller.esfera.clone()),
                MeshMaterial3d(mat),
                NotShadowCaster,
                Transform::from_xyz(0.0, 40.0, 0.0).with_scale(Vec3::splat(m.radio * 0.2)),
                Cayendo,
            ))
            .with_child(PointLight {
                color: Color::linear_rgb(m.color[0], m.color[1], m.color[2]),
                intensity: 900_000.0,
                range: 16.0,
                ..default()
            });
        });
    }
}

fn caer(meteoros: Query<&Meteoro>, mut bolas: Query<(&mut Transform, &ChildOf), With<Cayendo>>) {
    for (mut tf, padre) in &mut bolas {
        if let Ok(m) = meteoros.get(padre.parent()) {
            let k = 1.0 - (m.t / m.dura).clamp(0.0, 1.0);
            tf.translation = Vec3::new(k * 7.0, k * 20.0, k * -5.0);
        }
    }
}

fn marcar_ritmo(real: Res<Time<Real>>, mut virt: ResMut<Time<Virtual>>, mut r: ResMut<Ritmo>) {
    let dt = real.delta_secs();
    let vel = if r.pausa > 0.0 {
        r.pausa -= dt;
        0.04
    } else if r.lento > 0.0 {
        r.lento -= dt;
        0.35
    } else {
        1.0
    };
    if virt.relative_speed() != vel {
        virt.set_relative_speed(vel);
    }
}

/// Tramo que deja estela y rapidez mínima: los puños que no pegan no dejan rastro.
fn corte(a: &Actor, cual: usize) -> Option<(f32, f32, f32)> {
    use crate::datos::Clase;
    let filo = a.estilo().filo;
    if a.a_puno() {
        // Con un elemento, el rastro es más ancho.
        let filo = if a.elemento().is_some() || a.contra > 0.0 { filo * 1.5 } else { filo };
        return Some((-filo, filo, 4.5));
    }
    let gemelas = a.arma.map_or(matches!(a.clase, Clase::Picaro | Clase::Acechador), |x| x.0 == Arma::Dagas);
    (filo > 0.0 && (cual == 0 || cual == 1 && gemelas)).then_some((0.3, filo, 0.0))
}

fn crear_estelas(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    nuevos: Query<(Entity, &Actor, &Animado), Added<Animado>>,
) {
    for (dueno, a, an) in &nuevos {
        // Un héroe puede cambiar de arma: se preparan todas y se elige al dibujar.
        let manos = [an.mano, an.mano_izq, an.pie];
        for (cual, mano) in manos.into_iter().enumerate() {
            let Some(mano) = mano.filter(|_| a.bando == Bando::Heroe || corte(a, cual).is_some()) else { continue };
            let vacia = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; 3])
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0f32; 4]; 3]);
            commands.spawn((
                Mesh3d(meshes.add(vacia)),
                MeshMaterial3d(mats.add(StandardMaterial {
                    base_color: Color::WHITE,
                    unlit: true,
                    fog_enabled: false,
                    alpha_mode: AlphaMode::Add,
                    cull_mode: None,
                    ..default()
                })),
                Transform::default(),
                Visibility::Hidden,
                NoFrustumCulling,
                NotShadowCaster,
                DePartida,
                Estela {
                    dueno,
                    mano,
                    cual,
                    puntos: VecDeque::new(),
                    previo: None,
                },
            ));
        }
    }
}

fn dibujar_estelas(
    time: Res<Time>,
    mut commands: Commands,
    actores: Query<&Actor>,
    manos: Query<&GlobalTransform>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut q: Query<(Entity, &mut Estela, &Mesh3d, &mut Visibility)>,
) {
    const DURA: f32 = 0.17;
    let dt = time.delta_secs();
    for (e, mut s, malla, mut vis) in &mut q {
        let Ok(a) = actores.get(s.dueno) else {
            commands.entity(e).despawn();
            continue;
        };
        let tramo = corte(a, s.cual);
        let color = if a.contra > 0.0 { ORO } else { a.color() };
        let color = LinearRgba::rgb(color[0], color[1], color[2]);
        for p in &mut s.puntos {
            p.2 -= dt;
        }
        while s.puntos.front().is_some_and(|p| p.2 <= 0.0) {
            s.puntos.pop_front();
        }
        let corta = matches!(a.estado, Estado::Ataque { atq, .. }
            if matches!(atq.efecto, Efecto::Tajo | Efecto::Sombra | Efecto::Onda) && a.t > atq.desde - 0.14 && a.t < atq.hasta + 0.05);
        if corta
            && dt > 0.0
            && let Some((de, a, umbral)) = tramo
            && let Ok(g) = manos.get(s.mano)
        {
            // El puño avanza a lo largo del brazo: su estela es ancha en vertical.
            let (base, punta) = if umbral > 0.0 {
                (g.translation() + Vec3::Y * de, g.translation() + Vec3::Y * a)
            } else {
                (g.transform_point(Vec3::Y * de), g.transform_point(Vec3::Y * a))
            };
            let lento = s.previo.is_some_and(|p| p.distance(base) < umbral * dt);
            s.previo = Some(base);
            if lento {
                s.puntos.clear();
            } else {
                s.puntos.push_back((base, punta, DURA));
            }
        }
        let ver = s.puntos.len() >= 2;
        let nueva = if ver { Visibility::Visible } else { Visibility::Hidden };
        if *vis != nueva {
            *vis = nueva;
        }
        if !ver {
            continue;
        }
        let (mut pos, mut col) = (Vec::new(), Vec::new());
        let n = s.puntos.len();
        for i in 1..n {
            let (p, q) = (s.puntos[i - 1], s.puntos[i]);
            let c = |p: (Vec3, Vec3, f32), punta: bool| {
                let k = (p.2 / DURA).clamp(0.0, 1.0);
                let fuerza = if punta { 5.0 } else { 1.2 };
                let c = color * fuerza + LinearRgba::rgb(0.5, 0.5, 0.5) * if punta { k * 2.0 } else { 0.0 };
                [c.red, c.green, c.blue, k * k * if punta { 0.85 } else { 0.25 }]
            };
            let (pb, pt, qb, qt) = (c(p, false), c(p, true), c(q, false), c(q, true));
            pos.extend([p.0, p.1, q.1, p.0, q.1, q.0].map(|v| v.to_array()));
            col.extend([pb, pt, qt, pb, qt, qb]);
        }
        if let Some(m) = meshes.get_mut(&malla.0) {
            m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
            m.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
        }
    }
}

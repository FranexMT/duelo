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
use crate::camara::Camara;
use crate::compas::{Compas, Juicio, RADIO_ESTALLIDO, RANGOS, Remate};
use crate::datos::Efecto;
use crate::partida::{DePartida, Pantalla, Simulacion};
use crate::registro::Opciones;

#[derive(Resource)]
struct Taller {
    chispa: Handle<Mesh>,
    esfera: Handle<Mesh>,
    aro: Handle<Mesh>,
    disco: Handle<Mesh>,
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
    filo: f32,
    color: LinearRgba,
    puntos: VecDeque<(Vec3, Vec3, f32)>,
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
            .add_systems(Update, (mover_particulas, mover_ondas, seguir_actor, apagar_luces, caer, marcar_ritmo).after(Simulacion))
            .add_systems(PostUpdate, dibujar_estelas.after(TransformSystems::Propagate));
    }
}

fn preparar(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(Taller {
        chispa: meshes.add(Cuboid::from_length(1.0)),
        esfera: meshes.add(Sphere::new(1.0).mesh().ico(3).unwrap()),
        aro: meshes.add(anillo(&[(0.70, 0.0), (0.93, 0.55), (0.965, 1.0), (1.0, 0.0)])),
        disco: meshes.add(anillo(&[(0.0, 0.25), (0.6, 0.4), (1.0, 0.9)])),
        mats: HashMap::default(),
    });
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
struct Pincel<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    taller: &'a mut Taller,
    mats: &'a mut Assets<StandardMaterial>,
    azar: &'a mut Azar,
    /// Luces y fogonazos permitidos por las opciones.
    destellos: bool,
}

impl Pincel<'_, '_, '_> {
    fn chispas(&mut self, pos: Vec3, dir: Vec3, n: usize, fuerza: f32, tam: f32, color: [f32; 3]) {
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

    fn polvo(&mut self, pos: Vec3, n: usize, radio: f32, color: [f32; 3]) {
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
    fn onda(&mut self, pos: Vec3, de: f32, a: f32, dura: f32, color: [f32; 3], alfa: f32, disco: bool, giro: Quat) -> Entity {
        let color = LinearRgba::rgb(color[0], color[1], color[2]);
        self.commands.spawn((
            Mesh3d(if disco { self.taller.disco.clone() } else { self.taller.aro.clone() }),
            MeshMaterial3d(self.mats.add(luminoso([color.red, color.green, color.blue], 2.2, Some(if alfa < 0.0 { -alfa * 0.35 } else { alfa })))),
            Transform::from_translation(pos).with_rotation(giro).with_scale(Vec3::splat(de)),
            NotShadowCaster,
            Onda { vida: dura, dura, de, a, alfa, color },
        )).id()
    }

    fn luz(&mut self, pos: Vec3, color: [f32; 3], fuerza: f32, dura: f32) {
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

fn plano() -> Quat {
    Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)
}

const POLVO: [f32; 3] = [0.75, 0.65, 0.55];
const ORO: [f32; 3] = [1.0, 0.82, 0.35];
const ACERO: [f32; 3] = [0.65, 0.8, 1.0];
/// Un color por rango de racha, igual que en el marcador.
pub const COLOR_RANGO: [[f32; 3]; 6] =
    [[0.65, 0.8, 1.0], [0.35, 0.9, 1.0], [0.35, 1.0, 0.5], [1.0, 0.8, 0.25], [1.0, 0.4, 0.15], [1.0, 0.2, 0.75]];

#[allow(clippy::too_many_arguments)]
fn reaccionar(
    opciones: Res<Opciones>,
    mut commands: Commands,
    mut taller: ResMut<Taller>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut azar: ResMut<Azar>,
    mut sucesos: MessageReader<Suceso>,
    mut ritmo: ResMut<Ritmo>,
    compas: Res<Compas>,
    mut camara: Single<(&mut Camara, &Transform)>,
    mut pieles: Query<&mut Piel>,
) {
    let mira = camara.1.rotation;
    let cam = &mut camara.0;
    cam.sacudida = opciones.temblor as f32 * 0.5;
    let mut p = Pincel { commands: &mut commands, taller: &mut taller, mats: &mut mats, azar: &mut azar, destellos: opciones.destellos };
    for s in sucesos.read() {
        match *s {
            Suceso::Impacto { pos, dir, dano, color, victima, a_heroe } => {
                let k = (dano / 40.0).clamp(0.25, 2.5);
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
                p.chispas(pos, Vec3::Y, 40, 10.0, 0.09, ORO);
                p.onda(pos, 0.2, 2.8, 0.35, ORO, 1.0, false, mira);
                p.luz(pos, ORO, 900_000.0, 0.3);
                cam.temblar(0.25);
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
            Suceso::Aviso { quien, pos, dura, .. } if compas.activo() => {
                // Aro que se cierra sobre el enemigo: al cerrarse, golpea.
                let e = p.onda(pos + Vec3::Y * 0.12, 2.6, 0.7, dura, [1.0, 0.16, 0.08], -0.95, false, plano());
                p.commands.entity(e).insert(Sigue(quien));
                p.onda(pos + Vec3::Y * 2.5, 0.35, 0.02, 0.3, [1.0, 0.3, 0.15], 0.9, true, mira);
            }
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

/// Un aro se cierra sobre el héroe en cada tiempo (al cerrarse, toca pegar) y una
/// onda recorre el suelo en cada compás.
fn latir(
    opciones: Res<Opciones>,
    mut commands: Commands,
    mut taller: ResMut<Taller>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut azar: ResMut<Azar>,
    compas: Res<Compas>,
    heroe: Query<(Entity, &Actor), With<crate::partida::Jugador>>,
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
    if let Ok((e, a)) = heroe.single()
        && a.vivo()
    {
        // Dorado si el próximo tiempo vale doble; el contratiempo dorado lleva su propio aro.
        let c = if compas.dorada((tiempo + 1) * 2) { ORO } else { c };
        let aro = p.onda(Vec3::Y * 0.1, 2.5, 0.8, compas.periodo, c, -(0.45 + fuerza * 0.5), false, plano());
        p.commands.entity(aro).insert(Sigue(e));
        if compas.dorada(tiempo * 2 + 1) {
            let aro = p.onda(Vec3::Y * 0.11, 1.9, 0.8, compas.periodo * 0.5, ORO, -1.0, false, plano());
            p.commands.entity(aro).insert(Sigue(e));
        }
    }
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
    mut azar: ResMut<Azar>,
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
    mut azar: ResMut<Azar>,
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

fn crear_estelas(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    nuevos: Query<(Entity, &Actor, &Animado), Added<Animado>>,
) {
    for (dueno, a, an) in &nuevos {
        let f = a.clase.ficha();
        if f.filo <= 0.0 {
            continue;
        }
        let gemelas = matches!(a.clase, crate::datos::Clase::Picaro | crate::datos::Clase::Acechador);
        let manos = [an.mano, an.mano_izq.filter(|_| gemelas)];
        for mano in manos.into_iter().flatten() {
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
                    filo: f.filo,
                    color: LinearRgba::rgb(f.color[0], f.color[1], f.color[2]),
                    puntos: VecDeque::new(),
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
            && let Ok(g) = manos.get(s.mano)
        {
            let (base, punta) = (g.transform_point(Vec3::Y * 0.3), g.transform_point(Vec3::Y * s.filo));
            s.puntos.push_back((base, punta, DURA));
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
                let c = s.color * fuerza + LinearRgba::rgb(0.5, 0.5, 0.5) * if punta { k * 2.0 } else { 0.0 };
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

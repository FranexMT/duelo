use bevy::anti_alias::fxaa::Fxaa;
use bevy::core_pipeline::prepass::DepthPrepass;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy::post_process::bloom::Bloom;
use bevy::render::view::Hdr;

use crate::actor::*;
use crate::azar::Azar;
use crate::partida::*;

#[derive(Component)]
pub struct Camara {
    /// Ángulo horizontal hacia el que mira la cámara.
    pub giro: f32,
    pub inclina: f32,
    pub foco: Vec3,
    dist: f32,
    temblor: f32,
    /// De 0 a 1, según las opciones.
    pub sacudida: f32,
}

impl Camara {
    pub fn temblar(&mut self, n: f32) {
        self.temblor = self.temblor.max(n * self.sacudida);
    }
    pub fn frente(&self) -> Vec3 {
        direccion(self.giro)
    }
}

/// Enemigo fijado por el jugador.
#[derive(Resource, Default)]
pub struct Fijado(pub Option<Entity>);

/// Momento del cuadro en que la cámara toma su posición.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Encuadre;

pub struct CamaraPlugin;

impl Plugin for CamaraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Fijado>()
            .add_systems(Startup, crear)
            .add_systems(OnEnter(Pantalla::Juego), |mut c: Single<&mut Camara>, p: Res<Partida>| {
                // Al volver de la pausa se respeta el encuadre.
                if p.tiempo == 0.0 {
                    c.giro = std::f32::consts::PI;
                    c.inclina = 0.38;
                }
            })
            .add_systems(Update, (seguir, girar_menu, abrir_angulo).after(Simulacion).in_set(Encuadre));
    }
}

fn crear(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Hdr,
        // Suavizar con FXAA y saber antes qué se ve cuesta mucho menos que MSAA.
        Msaa::Off,
        Fxaa::default(),
        DepthPrepass,
        Tonemapping::TonyMcMapface,
        Bloom { intensity: 0.22, max_mip_dimension: 256, ..Bloom::NATURAL },
        Projection::Perspective(PerspectiveProjection { fov: 58f32.to_radians(), ..default() }),
        DistanceFog {
            color: Color::srgb(0.035, 0.03, 0.07),
            falloff: FogFalloff::Linear { start: 14.0, end: 52.0 },
            ..default()
        },
        Transform::from_xyz(0.0, 3.0, 8.0),
        Camara { giro: std::f32::consts::PI, inclina: 0.3, foco: Vec3::Y, dist: 6.0, temblor: 0.0, sacudida: 1.0 },
    ))
    // Luz de relleno: sin ella los héroes se ven negros por la espalda.
    .with_child((
        PointLight { color: Color::srgb(1.0, 0.86, 0.72), intensity: 420_000.0, range: 17.0, ..default() },
        Transform::from_xyz(-1.8, 1.4, 1.0),
    ));
}

#[allow(clippy::too_many_arguments)]
fn seguir(
    real: Res<Time<Real>>,
    pantalla: Res<State<Pantalla>>,
    mut azar: ResMut<Azar>,
    fijado: Res<Fijado>,
    partida: Res<Partida>,
    heroe: Query<(&Actor, &Transform), (With<Jugador>, Without<Camara>)>,
    otros: Query<(&Actor, &Transform), (Without<Jugador>, Without<Camara>)>,
    mut cam: Single<(&mut Camara, &mut Transform)>,
) {
    if !matches!(pantalla.get(), Pantalla::Juego | Pantalla::Fin) {
        return;
    }
    let Ok((h, tf)) = heroe.single() else { return };
    let dt = real.delta_secs().min(0.05);
    let (c, ctf) = &mut *cam;
    let k = |v: f32| 1.0 - (-v * dt).exp();
    let mut meta = tf.translation + Vec3::Y * 1.65;
    let mut dist: f32 = 7.2;

    let objetivo = fijado.0.and_then(|e| otros.get(e).ok()).or_else(|| {
        // En automático la cámara encuadra al enemigo más cercano.
        partida.automatico.then(|| {
            otros
                .iter()
                .filter(|(a, _)| a.vivo())
                .min_by(|x, y| x.1.translation.distance_squared(tf.translation).total_cmp(&y.1.translation.distance_squared(tf.translation)))
        })?
    });
    if let Some((o, otf)) = objetivo.filter(|(o, _)| o.vivo()) {
        let d = otf.translation - tf.translation;
        if d.length() > 1.0 {
            // Un poco de lado, para que el héroe no tape al rival.
            let meta = angulo(d) - 0.5;
            let dif = (meta - c.giro + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            c.giro += dif * k(if partida.automatico { 2.2 } else { 6.0 });
            c.inclina += (0.42 - c.inclina) * k(3.0);
        }
        meta += (d * 0.28).clamp_length_max(2.5);
        dist += (d.length() * 0.18).min(1.6) + (o.clase.ficha().escala - 1.0).max(0.0) * 1.6;
    }
    if !h.vivo() || h.estado == Estado::Victoria {
        c.giro += dt * 0.35;
        dist = 5.0;
    }
    c.foco = c.foco.lerp(meta, k(11.0));
    c.dist += (dist - c.dist) * k(4.0);
    // La distancia no cambia nunca: `escenario` oculta el muro o la columna que tape la vista.
    let atras = -(direccion(c.giro) * c.inclina.cos()) + Vec3::Y * c.inclina.sin();
    let libre = c.dist;
    let t = c.temblor;
    c.temblor *= (-7.0 * dt).exp();
    let sacude = Vec3::new(azar.rango(-t, t), azar.rango(-t, t), azar.rango(-t, t)) * 0.45;
    let mut pos = c.foco + atras * libre;
    pos.y = pos.y.max(0.35);
    ctf.translation = pos + sacude;
    let foco = c.foco;
    ctf.look_at(foco + sacude * 0.5, Vec3::Y);
}

fn girar_menu(real: Res<Time<Real>>, pantalla: Res<State<Pantalla>>, mut cam: Single<&mut Transform, With<Camara>>) {
    if *pantalla.get() != Pantalla::Menu {
        return;
    }
    let t = real.elapsed_secs();
    // El héroe queda a la derecha; el panel ocupa la izquierda.
    cam.translation = Vec3::new(-0.6 + (t * 0.35).sin() * 0.5, 1.9 + (t * 0.5).sin() * 0.08, 5.2);
    cam.look_at(Vec3::new(-1.35, 1.25, 0.0), Vec3::Y);
}

/// En ventanas estrechas abre el ángulo para no recortar la pelea por los lados.
fn abrir_angulo(w: Single<&Window>, mut p: Single<&mut Projection, With<Camara>>) {
    let aspecto = w.width() / w.height().max(1.0);
    let fov = (2.0 * (33f32.to_radians().tan() / aspecto).atan()).clamp(58f32.to_radians(), 88f32.to_radians());
    if let Projection::Perspective(v) = &**p
        && (v.fov - fov).abs() > 0.001
        && let Projection::Perspective(v) = &mut **p
    {
        v.fov = fov;
    }
}

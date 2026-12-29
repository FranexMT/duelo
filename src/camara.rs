use bevy::anti_alias::fxaa::Fxaa;
use bevy::core_pipeline::prepass::DepthPrepass;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::ecs::system::SystemParam;
use bevy::light::ShadowFilteringMethod;
use bevy::prelude::*;
use bevy::post_process::bloom::Bloom;
use bevy::render::view::Hdr;

use crate::actor::*;
use crate::azar::Azar;
use crate::partida::*;

#[derive(Component)]
pub struct Camara {
    /// Jugador al que sigue: 0 o 1.
    pub de: usize,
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

/// Enemigo fijado por cada jugador.
#[derive(Resource, Default)]
pub struct Fijado(pub [Option<Entity>; 2]);

/// Para colocar marcas de la interfaz sobre el mundo, tal como lo ve cada jugador.
#[derive(SystemParam)]
pub struct Ojos<'w, 's> {
    camaras: Query<'w, 's, (&'static Camera, &'static Transform, &'static Camara)>,
    escala: Res<'w, UiScale>,
}

impl Ojos<'_, '_> {
    fn de(&self, j: usize) -> Option<(&Camera, &Transform, &Camara)> {
        self.camaras.iter().find(|c| c.2.de == j)
    }

    /// Dónde cae un punto en la vista de un jugador, en unidades de la interfaz.
    pub fn ver(&self, j: usize, p: Vec3) -> Option<Vec2> {
        let (c, tf, _) = self.de(j)?;
        // La posición de este cuadro: la global aún es la del anterior.
        Some(c.world_to_viewport(&GlobalTransform::from(*tf), p).ok()? / self.escala.0)
    }

    pub fn distancia(&self, j: usize, p: Vec3) -> f32 {
        self.de(j).map_or(f32::MAX, |c| c.1.translation.distance(p))
    }

    pub fn tamano(&self, j: usize) -> Vec2 {
        self.de(j).and_then(|c| c.0.logical_viewport_size()).unwrap_or_default() / self.escala.0
    }

    pub fn ancho(&self, j: usize) -> f32 {
        self.tamano(j).x
    }
}

/// La cámara activa que tiene más cerca un punto.
pub fn mas_cercana<'a>(it: impl Iterator<Item = (&'a Camara, &'a Transform)>, p: Vec3) -> Option<&'a Transform> {
    it.min_by(|a, b| a.0.foco.distance_squared(p).total_cmp(&b.0.foco.distance_squared(p))).map(|c| c.1)
}

/// Momento del cuadro en que la cámara toma su posición.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Encuadre;

pub struct CamaraPlugin;

impl Plugin for CamaraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Fijado>()
            .add_systems(Startup, crear)
            .add_systems(OnEnter(Pantalla::Juego), |mut q: Query<&mut Camara>, p: Res<Partida>| {
                // Al volver de la pausa se respeta el encuadre.
                if p.tiempo > 0.0 {
                    return;
                }
                for mut c in &mut q {
                    c.inclina = 0.38;
                    // Frente a frente, cada uno empieza mirando al otro.
                    c.giro = if p.versus() { std::f32::consts::FRAC_PI_2 * [1.0, -1.0][c.de] } else { std::f32::consts::PI };
                }
            })
            .add_systems(Update, encender.before(Encuadre))
            .add_systems(Update, (seguir, girar_menu, abrir_angulo).after(Simulacion).in_set(Encuadre));
    }
}

/// La segunda cámara, con su luz, solo trabaja en partidas de dos.
fn encender(p: Res<Partida>, mut q: Query<(&Camara, &mut Camera, &mut Visibility)>) {
    for (c, mut cam, mut vis) in &mut q {
        let si = p.vistas().contains(&c.de);
        if cam.is_active != si {
            cam.is_active = si;
            *vis = if si { Visibility::Inherited } else { Visibility::Hidden };
        }
    }
}

fn crear(mut commands: Commands) {
    for de in 0..2 {
        crear_una(&mut commands, de);
    }
}

fn crear_una(commands: &mut Commands, de: usize) {
    commands.spawn((
        Camera3d::default(),
        Hdr,
        // Suavizar con FXAA y saber antes qué se ve cuesta mucho menos que MSAA.
        Msaa::Off,
        Fxaa::default(),
        DepthPrepass,
        // Bordes de sombra sencillos: un quinto menos de trabajo en la escena.
        ShadowFilteringMethod::Hardware2x2,
        Tonemapping::TonyMcMapface,
        Bloom { intensity: 0.22, max_mip_dimension: 256, ..Bloom::NATURAL },
        Projection::Perspective(PerspectiveProjection { fov: 58f32.to_radians(), ..default() }),
        DistanceFog {
            color: Color::srgb(0.035, 0.03, 0.07),
            falloff: FogFalloff::Linear { start: 14.0, end: 52.0 },
            ..default()
        },
        Transform::from_xyz(0.0, 3.0, 8.0),
        // Cada una dibuja en su propia imagen: ver `lienzo`.
        Camara { de, giro: std::f32::consts::PI, inclina: 0.3, foco: Vec3::Y, dist: 6.0, temblor: 0.0, sacudida: 1.0 },
    ))
    // Luz de relleno: sin ella los héroes se ven negros por la espalda.
    .with_child((
        PointLight { color: Color::srgb(1.0, 0.86, 0.72), intensity: 420_000.0, range: 17.0, ..default() },
        Transform::from_xyz(-1.8, 1.4, 1.0),
    ));
}

/// Se acerca a un ángulo por el lado más corto.
fn hacia(desde: f32, meta: f32) -> f32 {
    (meta - desde + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

#[allow(clippy::too_many_arguments)]
fn seguir(
    real: Res<Time<Real>>,
    pantalla: Res<State<Pantalla>>,
    mut azar: Local<Azar>,
    fijado: Res<Fijado>,
    partida: Res<Partida>,
    mandos: Query<(), With<Gamepad>>,
    actores: Query<(&Actor, &Transform, Option<&De>), Without<Camara>>,
    mut cams: Query<(&mut Camara, &mut Transform)>,
) {
    if !matches!(pantalla.get(), Pantalla::Juego | Pantalla::Fin) {
        return;
    }
    let dt = real.delta_secs().min(0.05);
    let k = |v: f32| 1.0 - (-v * dt).exp();
    for (mut c, mut ctf) in &mut cams {
        let c = &mut *c;
        let Some((h, tf, _)) = actores.iter().find(|a| a.2.is_some_and(|d| d.0 == c.de)) else { continue };
        // En los saltos sube solo a medias: se nota la altura.
        let mut meta = tf.translation.with_y(tf.translation.y * 0.5) + Vec3::Y * 1.65;
        let mut dist: f32 = 7.2;

        let rivales = || actores.iter().filter(|(a, ..)| a.vivo() && a.bando != h.bando);
        let cerca = || rivales().min_by(|x, y| x.1.translation.distance_squared(tf.translation).total_cmp(&y.1.translation.distance_squared(tf.translation)));
        let objetivo = if partida.versus() || partida.automatico {
            // Uno contra otro, el rival siempre está en cuadro; en la demostración, el más cercano.
            cerca()
        } else {
            fijado.0[c.de].and_then(|e| actores.get(e).ok()).filter(|(o, ..)| o.vivo())
        };
        if let Some((o, otf, _)) = objetivo {
            let d = otf.translation - tf.translation;
            if d.length() > 1.0 {
                // Un poco de lado, para que el héroe no tape al rival.
                c.giro += hacia(c.giro, angulo(d) - 0.5) * k(if partida.automatico { 2.2 } else { 6.0 });
                c.inclina += (0.42 - c.inclina) * k(3.0);
            }
            meta += (d * 0.28).clamp_length_max(2.5);
            dist += (d.length() * 0.18).min(1.6) + (o.clase.ficha().escala - 1.0).max(0.0) * 1.6;
        } else if partida.mitades() && c.de == 1 && mandos.is_empty() && h.vivo() {
            // El segundo jugador en el teclado no tiene ratón: la cámara busca sola al
            // enemigo cercano y, si no hay, acompaña los giros del héroe.
            let (meta, rapidez) = match cerca().map(|o| o.1.translation - tf.translation) {
                Some(d) if d.length() < 13.0 => (angulo(d), 2.6),
                _ if h.vel.with_y(0.0).length() > 2.0 => (angulo(h.vel), 1.1),
                _ => (c.giro, 0.0),
            };
            let falta = hacia(c.giro, meta);
            // Lo que ya se ve bien no la mueve, y al venir hacia ella no da la vuelta.
            let quieta = if rapidez > 2.0 { falta.abs() < 0.45 } else { falta.abs() > 2.3 };
            if !quieta {
                c.giro += falta.clamp(-1.2, 1.2) * k(rapidez);
            }
        }
        if !h.vivo() || h.estado == Estado::Victoria {
            c.giro += dt * 0.35;
            dist = 5.0;
        }
        c.foco = c.foco.lerp(meta, k(15.0));
        c.dist += (dist - c.dist) * k(4.0);
        // La distancia no cambia nunca: `escenario` oculta el muro o la columna que tape la vista.
        let atras = -(direccion(c.giro) * c.inclina.cos()) + Vec3::Y * c.inclina.sin();
        let t = c.temblor;
        c.temblor *= (-7.0 * dt).exp();
        let sacude = Vec3::new(azar.rango(-t, t), azar.rango(-t, t), azar.rango(-t, t)) * 0.45;
        let mut pos = c.foco + atras * c.dist;
        pos.y = pos.y.max(0.35);
        ctf.translation = pos + sacude;
        ctf.look_at(c.foco + sacude * 0.5, Vec3::Y);
    }
}

fn girar_menu(real: Res<Time<Real>>, pantalla: Res<State<Pantalla>>, mut cams: Query<&mut Transform, With<Camara>>) {
    if !matches!(pantalla.get(), Pantalla::Menu | Pantalla::Red) {
        return;
    }
    let t = real.elapsed_secs();
    for mut cam in &mut cams {
        // El héroe queda a la derecha; el panel ocupa la izquierda.
        cam.translation = Vec3::new(-0.6 + (t * 0.35).sin() * 0.5, 1.9 + (t * 0.5).sin() * 0.08, 5.2);
        cam.look_at(Vec3::new(-1.35, 1.25, 0.0), Vec3::Y);
    }
}

/// En ventanas estrechas abre el ángulo para no recortar la pelea por los lados.
fn abrir_angulo(w: Single<&Window>, partida: Res<Partida>, mut q: Query<&mut Projection, With<Camara>>) {
    let aspecto = w.width() / partida.vistas().len() as f32 / w.height().max(1.0);
    let fov = (2.0 * (33f32.to_radians().tan() / aspecto).atan()).clamp(58f32.to_radians(), 88f32.to_radians());
    for mut p in &mut q {
        if let Projection::Perspective(v) = &*p
            && (v.fov - fov).abs() > 0.001
            && let Projection::Perspective(v) = &mut *p
        {
            v.fov = fov;
        }
    }
}

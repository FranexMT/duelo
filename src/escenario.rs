use bevy::camera::visibility::RenderLayers;
use bevy::ecs::entity::EntityHashMap;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};

use crate::actor::{ARENA, SALAS};
use crate::animacion::Modelos;
use crate::azar::Azar;
use crate::camara::{Camara, Encuadre};
use crate::compas::Compas;
use crate::efectos::COLOR_RANGO;
use crate::partida::{Modo, Partida};

#[derive(Component)]
struct Antorcha {
    fase: f32,
    base: f32,
}

#[derive(Component)]
pub(crate) struct Luna;

/// Color de las llamas, de la luna y de la niebla en cada sala.
/// La última es la del coliseo.
const AMBIENTE: [([f32; 3], [f32; 3], [f32; 3]); 3] = [
    ([1.0, 0.55, 0.22], [0.62, 0.72, 1.0], [0.035, 0.03, 0.07]),
    ([0.35, 1.0, 0.45], [0.86, 0.6, 0.8], [0.045, 0.02, 0.04]),
    ([1.0, 0.55, 0.22], [1.0, 0.80, 0.62], [0.17, 0.11, 0.17]),
];

#[derive(Resource)]
struct Fuego(Handle<StandardMaterial>);

/// Decorado que se oculta cuando tapa la vista.
#[derive(Component, Clone, Copy)]
pub(crate) enum Tapa {
    Suelo,
    /// Pieza de uno de los cuatro muros.
    Muro(usize),
    /// Sala x 8 + índice en `SALAS`.
    Columna(usize),
}

/// Decorado que solo existe en uno de los dos sitios.
#[derive(Component, Clone, Copy, PartialEq)]
pub(crate) enum Solo {
    Cripta,
    Coliseo,
}

/// Luz del centro de la arena.
#[derive(Component)]
struct Foco;

#[derive(Component)]
struct Pavesa {
    fase: f32,
    vel: f32,
}

pub struct EscenarioPlugin;

impl Plugin for EscenarioPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(Color::srgb(0.02, 0.018, 0.045)))
            .insert_resource(GlobalAmbientLight { color: Color::srgb(0.55, 0.6, 1.0), brightness: 170.0, ..default() })
            .add_systems(Startup, construir)
            .add_systems(Update, (titilar, flotar, ambientar.after(crate::cielo::cambiar), despejar.after(Encuadre)));
    }
}

fn construir(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut modelos: ResMut<Modelos>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let mut azar = Azar::new(5);
    let mut cargar = |n: &str| {
        let h: Handle<Scene> = assets.load(GltfAssetLabel::Scene(0).from_asset(format!("cripta/{n}.glb")));
        modelos.cripta.push(h.clone());
        h
    };
    let losa = cargar("floor_tile_large");
    let losa_rota = cargar("floor_tile_large_rocks");
    let reja = cargar("floor_tile_extralarge_grates");
    let muros = ["wall", "wall_cracked", "wall_arched", "wall_archedwindow_gated", "wall_broken"].map(&mut cargar);
    let pilar = cargar("pillar");
    let pilar_deco = cargar("pillar_decorated");
    let antorcha = cargar("torch_mounted");
    let estandartes = ["banner_patternA_red", "banner_shield_red", "banner_triple_red"].map(&mut cargar);
    let trastos = ["barrel_large_decorated", "crates_stacked", "keg", "barrel_large_decorated"].map(&mut cargar);
    let trofeo = cargar("sword_shield_gold");
    let velas = cargar("candle_triple");

    let mut poner = |h: &Handle<Scene>, pos: Vec3, giro: f32, escala: f32, tapa: Tapa, donde: Option<Solo>| {
        let mut e = commands.spawn((
            SceneRoot(h.clone()),
            Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(giro)).with_scale(Vec3::splat(escala)),
            tapa,
        ));
        if let Some(donde) = donde {
            e.insert(donde);
        }
    };

    for i in 0..8 {
        for j in 0..8 {
            let (x, z) = (-14.0 + i as f32 * 4.0, -14.0 + j as f32 * 4.0);
            if x.abs() < 3.0 && z.abs() < 3.0 {
                continue;
            }
            let borde = i == 0 || j == 0 || i == 7 || j == 7;
            let h = if borde && azar.prob(0.3) { &losa_rota } else { &losa };
            poner(h, Vec3::new(x, -0.05, z), (azar.unidad() * 4.0).floor() * FRAC_PI_2, 1.0, Tapa::Suelo, None);
        }
    }

    // En el coliseo no hay reja en el centro ni segundo piso: detrás van las gradas.
    poner(&reja, Vec3::new(0.0, -0.09, 0.0), 0.0, 1.0, Tapa::Suelo, Some(Solo::Cripta));
    for (x, z) in [(-2.0, -2.0), (2.0, -2.0), (-2.0, 2.0), (2.0, 2.0)] {
        poner(&losa, Vec3::new(x, -0.05, z), 0.0, 1.0, Tapa::Suelo, Some(Solo::Coliseo));
    }

    // Cuatro muros de dos pisos; la cara interior mira al centro.
    for lado in 0..4 {
        let giro = lado as f32 * FRAC_PI_2;
        let q = Quat::from_rotation_y(giro);
        for i in 0..8 {
            let x = -14.0 + i as f32 * 4.0;
            let bajo = match i {
                1 | 6 => &muros[2],
                3 | 4 => &muros[3],
                _ if azar.prob(0.35) => &muros[1],
                _ => &muros[0],
            };
            poner(bajo, q * Vec3::new(x, 0.0, -16.5), giro, 1.0, Tapa::Muro(lado), None);
            let alto = if azar.prob(0.22) { &muros[4] } else { &muros[0] };
            poner(alto, q * Vec3::new(x, 4.0, -16.5), giro, 1.0, Tapa::Muro(lado), Some(Solo::Cripta));
        }
        for x in [-12.0, -4.0, 4.0, 12.0] {
            poner(&pilar_deco, q * Vec3::new(x, 0.0, -16.0), giro, 1.0, Tapa::Muro(lado), None);
        }
        for (i, x) in [-8.0, 0.0, 8.0].into_iter().enumerate() {
            let y = if x == 0.0 { 3.9 } else { 3.2 };
            poner(&estandartes[(i + lado) % 3], q * Vec3::new(x, y, -16.45), giro, 1.25, Tapa::Muro(lado), Some(Solo::Cripta));
        }
        for x in [-6.0, 6.0] {
            poner(&estandartes[1], q * Vec3::new(x, 0.1, -16.45), giro, 1.0, Tapa::Muro(lado), Some(Solo::Coliseo));
        }
    }
    for (sala, n, (x, z, r)) in (0..2).flat_map(|s| SALAS[s].into_iter().enumerate().map(move |(n, o)| (s, n, o))) {
        if sala == 1 && n >= 4 {
            // Las esquinas son comunes a las dos salas.
            continue;
        }
        let n = n + sala * 8;
        let pos = Vec3::new(x, 0.0, z);
        if r < 1.5 {
            poner(&pilar, pos, 0.0, 1.35, Tapa::Columna(n), None);
            poner(&trofeo, pos + Vec3::new(0.0, 2.9, if z > 0.0 { -1.12 } else { 1.12 }), if z > 0.0 { PI } else { 0.0 }, 0.9, Tapa::Columna(n), None);
        } else {
            poner(&trastos[n % 4], pos, azar.rango(0.0, 6.0), 1.2, Tapa::Columna(n), None);
            poner(&velas, pos + Vec3::new(x.signum() * -1.6, 0.0, 0.6), 0.0, 0.9, Tapa::Columna(n), None);
        }
    }

    let fuego = mats.add(StandardMaterial { base_color: Color::linear_rgb(14.0, 5.0, 1.0), unlit: true, ..default() });
    commands.insert_resource(Fuego(fuego.clone()));
    let llama = meshes.add(Sphere::new(0.13).mesh().ico(2).unwrap());
    for lado in 0..4 {
        let giro = lado as f32 * FRAC_PI_2;
        let q = Quat::from_rotation_y(giro);
        // Una luz por muro para sus dos antorchas: iluminar es lo que más cuesta dibujar.
        let base = 2_300_000.0;
        commands.spawn((
            PointLight { color: Color::srgb(1.0, 0.55, 0.22), intensity: base, range: 14.0, radius: 0.2, ..default() },
            Transform::from_translation(q * Vec3::new(0.0, 4.2, -14.2)),
            Antorcha { fase: azar.rango(0.0, 50.0), base },
        ));
        for x in [-10.0, 10.0] {
            commands.spawn((
                SceneRoot(antorcha.clone()),
                Transform::from_translation(q * Vec3::new(x, 2.5, -16.0)).with_rotation(q).with_scale(Vec3::splat(1.3)),
                Tapa::Muro(lado),
            ));
            let pos = q * Vec3::new(x, 3.5, -15.35);
            commands.spawn((
                Mesh3d(llama.clone()),
                MeshMaterial3d(fuego.clone()),
                Transform::from_translation(pos).with_scale(Vec3::new(1.0, 1.9, 1.0)),
                NotShadowCaster,
                Antorcha { fase: azar.rango(0.0, 50.0), base: 0.0 },
                Tapa::Muro(lado),
            ));
        }
    }

    // Luna: la única luz que proyecta sombras.
    commands.spawn((
        Luna,
        DirectionalLight { color: Color::srgb(0.62, 0.72, 1.0), illuminance: 3600.0, shadows_enabled: true, ..default() },
        crate::cielo::sombras_cripta(),
        Transform::from_xyz(9.0, 19.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        PointLight { color: Color::srgb(0.55, 0.25, 1.0), intensity: 70_000.0, range: 7.0, ..default() },
        Transform::from_xyz(0.0, 0.25, 0.0),
        Foco,
    ));

    let pavesa = mats.add(StandardMaterial { base_color: Color::linear_rgb(6.0, 2.4, 0.6), unlit: true, ..default() });
    let punto = meshes.add(Cuboid::from_length(0.035));
    for _ in 0..90 {
        commands.spawn((
            Mesh3d(punto.clone()),
            MeshMaterial3d(pavesa.clone()),
            Transform::from_xyz(azar.rango(-15.0, 15.0), azar.rango(0.0, 8.0), azar.rango(-15.0, 15.0)),
            NotShadowCaster,
            Pavesa { fase: azar.rango(0.0, 6.0), vel: azar.rango(0.25, 0.8) },
        ));
    }
}

fn titilar(partida: Res<Partida>, time: Res<Time>, compas: Res<Compas>, mut foco: Query<&mut PointLight, (With<Foco>, Without<Antorcha>)>, mut q: Query<(&Antorcha, &mut Transform, Option<&mut PointLight>)>) {
    let t = time.elapsed_secs();
    // Todo el fuego late con la música, más cuanto más fuerte suena.
    let exterior = partida.modo == Modo::Mundo;
    let late = compas.latido() * (0.25 + 0.6 * compas.energia);
    for mut l in &mut foco {
        let c = if compas.rango() == 0 { [0.35, 0.12, 1.0] } else { COLOR_RANGO[compas.rango()] };
        l.color = Color::linear_rgb(c[0], c[1], c[2]);
        l.intensity = if exterior { 0.0 } else { 70_000.0 + 420_000.0 * late };
    }
    for (a, mut tf, luz) in &mut q {
        let s = t + a.fase;
        let k = 1.0 + 0.10 * (s * 11.0).sin() + 0.08 * (s * 17.3).sin() + 0.05 * (s * 5.1).sin() + late;
        match luz {
            Some(mut l) => l.intensity = if exterior { 0.0 } else { a.base * k },
            None => tf.scale = Vec3::new(1.0, 1.9 * k * k, 1.0),
        }
    }
}

/// Tras cada jefe se pasa a otra sala: cambian las columnas y la luz.
fn ambientar(
    p: Res<Partida>,
    mut cielo: ResMut<ClearColor>,
    mut actual: Local<usize>,
    fuego: Res<Fuego>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut antorchas: Query<&mut PointLight, With<Antorcha>>,
    luna: Single<(&mut DirectionalLight, &mut Transform), With<Luna>>,
    mut ambiente: ResMut<GlobalAmbientLight>,
    mut nieblas: Query<&mut DistanceFog>,
) {
    let exterior = p.modo == Modo::Mundo;
    let coliseo = p.modo == Modo::Duelo;
    let indice = if exterior { 3 } else if coliseo { 2 } else { p.sala };
    if *actual == indice {
        return;
    }
    *actual = indice;
    let (mut luna, mut mira) = luna.into_inner();
    cielo.0 = if exterior { Color::srgb(0.56, 0.75, 0.9) } else { Color::srgb(0.02,0.018,0.045) };
    let (f, l, n) = if exterior {
        ([0.95, 0.6, 0.25], [1.0, 0.92, 0.82], [0.66, 0.70, 0.76])
    } else { AMBIENTE[indice] };
    luna.illuminance = if exterior { 21000.0 } else if coliseo { 6800.0 } else { 3600.0 };
    if !exterior {
        // En el coliseo aún queda sol; en la cripta, solo luna.
        *mira = Transform::from_translation(if coliseo { crate::coliseo::OCASO } else { crate::cielo::LUNA }).looking_at(Vec3::ZERO, Vec3::Y);
        (ambiente.color, ambiente.brightness) =
            if coliseo { (Color::srgb(0.58, 0.60, 1.0), 330.0) } else { (Color::srgb(0.55, 0.6, 1.0), 170.0) };
    }
    for mut a in &mut antorchas {
        a.color = Color::srgb(f[0], f[1], f[2]);
    }
    luna.color = Color::srgb(l[0], l[1], l[2]);
    for mut niebla in &mut nieblas {
        niebla.falloff = if exterior { FogFalloff::Linear { start: 18.0, end: 230.0 } }
            else { FogFalloff::Linear { start: 14.0, end: 52.0 } };
        niebla.color = Color::srgb(n[0], n[1], n[2]);
        // Hacia el sol la bruma se dora.
        (niebla.directional_light_color, niebla.directional_light_exponent) =
            if exterior { (Color::srgba(1.0, 0.66, 0.38, 0.42), 6.0) } else { (Color::NONE, 8.0) };
    }
    if let Some(m) = mats.get_mut(&fuego.0) {
        m.base_color = Color::linear_rgb(f[0].powi(2) * 14.0, f[1].powi(2) * 14.0, f[2].powi(2) * 14.0);
    }
}

fn flotar(time: Res<Time>, mut q: Query<(&Pavesa, &mut Transform)>) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    for (p, mut tf) in &mut q {
        tf.translation.y += p.vel * dt;
        tf.translation.x += (t * 0.8 + p.fase).sin() * dt * 0.4;
        if tf.translation.y > 8.5 {
            tf.translation.y = 0.0;
        }
    }
}

/// Capas de dibujo propias de cada cámara; la 0 la ven las dos.
const CAPA: [usize; 2] = [1, 2];

/// Quita de en medio lo que quede entre cada cámara y su héroe. Lo que solo estorba a
/// una de las dos sigue a la vista de la otra.
fn despejar(
    mut commands: Commands,
    partida: Res<Partida>,
    cams: Query<(Entity, &Transform, &Camara)>,
    mut q: Query<(Entity, &Tapa, Option<&Solo>, &mut Visibility)>,
    hijos: Query<&Children>,
    mallas: Query<(), With<Mesh3d>>,
    mut puestas: Local<bool>,
    mut solo_de: Local<EntityHashMap<usize>>,
) {
    if !std::mem::replace(&mut *puestas, true) {
        for (e, _, c) in &cams {
            commands.entity(e).insert(RenderLayers::from_layers(&[0, CAPA[c.de]]));
        }
    }
    let vistas = partida.vistas();
    let mut muro = [[false; 4]; 2];
    let mut columna = [[false; 8]; 2];
    for (_, tf, cam) in cams.iter().filter(|c| vistas.contains(&c.2.de)) {
        let (c, foco) = (tf.translation, cam.foco);
        muro[cam.de] = std::array::from_fn(|lado| {
            let fuera = Quat::from_rotation_y(lado as f32 * FRAC_PI_2) * Vec3::NEG_Z;
            c.dot(fuera) > ARENA - 0.6
        });
        columna[cam.de] = std::array::from_fn(|i| {
            let (x, z, r) = SALAS[partida.sala][i];
            let alto = if r < 1.5 { 6.0 } else { 3.4 };
            (0..=20).any(|k| {
                let p = c.lerp(foco, k as f32 / 20.0);
                p.y < alto && Vec2::new(p.x - x, p.z - z).length() < r + 0.35
            })
        });
    }
    let aqui = if partida.modo == Modo::Duelo { Solo::Coliseo } else { Solo::Cripta };
    for (e, t, solo, mut v) in &mut q {
        let estorba = |j: usize| match *t {
            Tapa::Suelo => false,
            Tapa::Muro(i) => muro[j][i],
            Tapa::Columna(i) => {
                let (sala, i) = (i / 8, i % 8);
                (i < 4 && sala != partida.sala) || columna[j][i]
            }
        };
        let oculto = partida.modo == Modo::Mundo || solo.is_some_and(|s| *s != aqui) || vistas.clone().all(estorba);
        v.set_if_neq(if oculto { Visibility::Hidden } else { Visibility::Inherited });
        // Capa en la que se queda: la común o la del único que debe verlo.
        let capa = if vistas.len() < 2 || oculto || estorba(0) == estorba(1) { 0 } else { CAPA[estorba(0) as usize] };
        if solo_de.get(&e).copied().unwrap_or(0) != capa {
            solo_de.insert(e, capa);
            for m in std::iter::once(e).chain(hijos.iter_descendants(e)).filter(|m| mallas.contains(*m)) {
                commands.entity(m).insert(RenderLayers::layer(capa));
            }
        }
    }
}

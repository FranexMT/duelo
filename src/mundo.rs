//! Valle del Eclipse. El mapa, las colisiones y el escenario comparten coordenadas.
use crate::{
    azar::Azar,
    bosque::{self, Bosque},
    camara::Camara,
    datos::Clase::{self, *},
    interfaz::{Fuentes, letra},
    partida::*,
};
use bevy::{camera::visibility::VisibilityRange, light::NotShadowCaster, prelude::*};

pub const LIMITE: f32 = 72.0;
pub const SITIOS: [(&str, Vec3); 4] = [
    ("Pinar", Vec3::new(-46., 0., -21.)),
    ("Cantera", Vec3::new(44., 0., -18.)),
    ("Ermita", Vec3::new(8., 0., 49.)),
    ("Trono", Vec3::new(0., 0., -55.)),
];
pub(crate) const ECOS: [Vec3; 3] = [
    Vec3::new(-40., 0., 33.),
    Vec3::new(50., 0., 28.),
    Vec3::new(-26., 0., -49.),
];
pub const GUARDIAS: [&[Clase]; 4] = [
    &[Esbirro, Esbirro, Acechador],
    &[Guerrero, Hechicero],
    &[Tambor, Acechador, Guerrero],
    &[Rey],
];

#[derive(Default)]
pub struct Viaje {
    pub activo: Option<usize>,
    libres: [bool; 3],
    destino: Option<usize>,
    hallados: [bool; 3],
    pub obstaculos: Vec<(f32, f32, f32)>,
    aviso: String,
    restante: f32,
    pub(crate) grande: bool,
}

#[derive(Debug, PartialEq)]
pub enum Evento {
    Guardia(usize),
    Sello(usize),
    Premio,
    Victoria,
    Nada,
}

impl Viaje {
    pub fn sellos(&self) -> usize {
        self.libres.iter().filter(|v| **v).count()
    }
    pub fn ecos(&self) -> usize {
        self.hallados.iter().filter(|v| **v).count()
    }
    fn disponible(&self, i: usize) -> bool {
        if i == 3 {
            self.sellos() == 3
        } else {
            !self.libres[i]
        }
    }
    // 0..4 son los altares y el trono. 4..7 son los ecos, como en el mapa.
    fn pendiente(&self, i: usize) -> bool {
        if i < 4 {
            self.disponible(i)
        } else {
            !self.hallados[i - 4]
        }
    }

    fn objetivo(&mut self, pos: Vec3, cambiar: bool) -> usize {
        if let Some(i) = self.activo {
            return i;
        }
        let cercano = (0..4)
            .filter(|&i| self.disponible(i))
            .min_by_key(|&i| pos.distance_squared(SITIOS[i].1) as u32)
            .unwrap_or(3);
        self.destino = self.destino.filter(|&i| self.pendiente(i));
        if cambiar {
            let desde = self.destino.unwrap_or(cercano);
            self.destino = (1..=7)
                .map(|n| (desde + n) % 7)
                .find(|&i| self.pendiente(i));
        }
        self.destino.unwrap_or(cercano)
    }

    fn anunciar(&mut self, texto: String) {
        self.aviso = texto;
        self.restante = 3.5;
    }
    pub fn actualizar(&mut self, pos: Vec3, vivos: usize, dt: f32) -> Evento {
        self.restante -= dt;
        if let Some(i) = self.activo
            && vivos == 0
        {
            self.activo = None;
            if i == 3 {
                return Evento::Victoria;
            }
            self.libres[i] = true;
            self.anunciar(format!("{} libre · Cofre en el altar", SITIOS[i].0));
            return Evento::Sello(i);
        }
        for (i, p) in ECOS.iter().enumerate() {
            if !self.hallados[i] && pos.distance(*p) < 2.5 {
                self.hallados[i] = true;
                if self.ecos() == 3 {
                    self.anunciar("Tres ecos · Vida máxima +35".into());
                    return Evento::Premio;
                }
                self.anunciar(format!("Eco recuperado · {}/3", self.ecos()));
            }
        }
        if self.activo.is_none() {
            for (i, &(nombre, p)) in SITIOS.iter().enumerate() {
                if self.disponible(i) && pos.distance(p) < 12. {
                    self.activo = Some(i);
                    self.anunciar(format!("{nombre} · Derrota a la guardia"));
                    return Evento::Guardia(i);
                }
            }
        }
        Evento::Nada
    }
}

pub struct MundoPlugin;
impl Plugin for MundoPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, bosque::cargar)
            .add_systems(OnEnter(Pantalla::Juego), construir)
            .add_systems(
                Update,
                despejar
                    .after(crate::camara::Encuadre)
                    .run_if(in_state(Pantalla::Juego)),
            )
            .add_systems(
                Update,
                orientar.after(Simulacion).run_if(in_state(Pantalla::Juego)),
            );
    }
}

#[derive(Component)]
struct Valle;
#[derive(Component)]
struct Ocultable {
    /// Altura del centro de lo que tapa la vista, sobre el suelo.
    alto: f32,
    radio: f32,
}
#[derive(Component)]
struct Faro(usize);
#[derive(Component)]
struct Mapa;
#[derive(Component)]
struct Diario;
#[derive(Component)]
struct Marca(usize);

fn construir(
    mut commands: Commands,
    mut p: ResMut<Partida>,
    f: Res<Fuentes>,
    bosque: Res<Bosque>,
    prado: Res<crate::prado::Prado>,
    opciones: Res<crate::registro::Opciones>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    existente: Query<(), With<Valle>>,
) {
    if p.modo != Modo::Mundo || !existente.is_empty() {
        return;
    }
    let valle = commands
        .spawn((
            Valle,
            DePartida,
            Transform::default(),
            Visibility::default(),
        ))
        .id();
    let mut obs = Vec::new();
    commands.entity(valle).with_children(|r| {
        r.spawn((
            Mesh3d(meshes.add(bosque::llano())),
            MeshMaterial3d(prado.suelo.clone()),
            Transform::from_xyz(0., -0.02, 0.),
            NotShadowCaster,
        ));
        r.spawn((
            Mesh3d(meshes.add(bosque::colinas())),
            MeshMaterial3d(prado.suelo.clone()),
        ));
        altares(r, &bosque, &mut meshes, &mut mats, &mut obs);
        vegetacion(r, &bosque, &mut obs);
        crate::prado::sembrar(r, &prado, &mut meshes, &obs, opciones.calidad == 3);
    });
    p.viaje.obstaculos = obs;
    crear_mapa(&mut commands, &f);
}

/// Altares, ruinas, cruce central y ecos.
fn altares(
    r: &mut ChildSpawnerCommands,
    bosque: &Bosque,
    meshes: &mut Assets<Mesh>,
    mats: &mut Assets<StandardMaterial>,
    obs: &mut Vec<(f32, f32, f32)>,
) {
    use crate::actor::{angulo, direccion};
    let cubo = meshes.add(Cuboid::from_length(1.));
    let cono = meshes.add(Cone::new(1., 1.).mesh().resolution(7));
    let gema = meshes.add(Sphere::new(1.).mesh().ico(1).unwrap());
    let disco = meshes.add(Cylinder::new(1., 1.).mesh().resolution(24));
    // Piedra oscura, clara y dorada; luego la luz de cada altar y la de los ecos.
    let colores = [
        0x353a4c, 0x7b8294, 0xcfae78, 0x50ffd2, 0xff963d, 0x8dcaff, 0xff416c, 0xe6a0ff,
    ]
    .map(|hex: u32| {
        mats.add(StandardMaterial {
            base_color: Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8),
            unlit: hex > 0xd00000 || hex == 0x50ffd2 || hex == 0x8dcaff,
            perceptual_roughness: 0.9,
            ..default()
        })
    });
    let pieza = |r: &mut ChildSpawnerCommands,
                 forma: &Handle<Mesh>,
                 color: usize,
                 pos: Vec3,
                 tam: Vec3,
                 giro: f32,
                 marca: Option<usize>| {
        let mut e = r.spawn((
            Mesh3d(forma.clone()),
            MeshMaterial3d(colores[color].clone()),
            Transform::from_translation(pos)
                .with_scale(tam)
                .with_rotation(Quat::from_rotation_y(giro)),
        ));
        if let Some(i) = marca {
            e.insert((Faro(i), NotShadowCaster));
        }
    };
    for (i, &(_, centro)) in SITIOS.iter().enumerate() {
        let giro = angulo(centro);
        for (color, radio, alto, marca) in [
            (0, 4., 0.1, None),
            (3 + i, 3.7, 0.12, Some(i)),
            (1, 3.45, 0.14, None),
        ] {
            let tam = Vec3::new(radio, alto, radio);
            pieza(r, &disco, color, centro, tam, giro, marca);
        }
        let haz = Vec3::new(0.13, 14., 0.13);
        pieza(r, &disco, 3 + i, centro + Vec3::Y * 7., haz, 0., Some(i));
        for j in 0..6 {
            let a = giro + j as f32 * std::f32::consts::TAU / 6. + 0.52;
            let pos = centro + direccion(a) * 9.;
            let escala = if i == 3 {
                1.7
            } else {
                0.85 + (j % 3) as f32 * 0.25
            };
            obs.push((pos.x, pos.z, 0.9));
            r.spawn((
                SceneRoot(
                    if i == 3 {
                        &bosque.pilar_real
                    } else {
                        &bosque.pilar
                    }
                    .clone(),
                ),
                Transform::from_translation(pos)
                    .with_rotation(Quat::from_rotation_y(a + std::f32::consts::PI))
                    .with_scale(Vec3::new(escala.min(1.25), escala, escala.min(1.25))),
                Ocultable {
                    alto: 2. * escala,
                    radio: 1.1,
                },
            ));
            let gema_en = pos + Vec3::Y * (4. * escala + 0.45);
            pieza(r, &gema, 3 + i, gema_en, Vec3::splat(0.34), a, None);
        }
        // Muros en ruinas detrás de la Ermita y del Trono, de frente a quien llega.
        if i >= 2 {
            for j in 0..5 {
                let a = giro + (j as f32 - 2.) * 0.42;
                let pos = centro + direccion(a) * 13.4;
                let muro = [2, 0, 1, 0, 2][j];
                let escala = if i == 3 { 1.45 } else { 1.15 };
                r.spawn((
                    SceneRoot(bosque.muros[muro].clone()),
                    Transform::from_translation(pos)
                        .with_rotation(Quat::from_rotation_y(a))
                        .with_scale(Vec3::splat(escala)),
                    Ocultable {
                        alto: 2. * escala,
                        radio: 2.4,
                    },
                ));
                let lado = direccion(a).cross(Vec3::Y);
                for k in [-1.5, 0., 1.5] {
                    let c = pos + lado * k * escala;
                    obs.push((c.x, c.z, 0.9));
                }
            }
        }
    }
    // Rosa de los vientos del cruce central.
    for (color, radio, alto) in [(0, 4.3, 0.08), (2, 4., 0.1), (1, 3.83, 0.12)] {
        pieza(
            r,
            &disco,
            color,
            Vec3::ZERO,
            Vec3::new(radio, alto, radio),
            0.,
            None,
        );
    }
    for j in 0..8 {
        let a = std::f32::consts::FRAC_PI_4 * j as f32;
        let tam = Vec3::new(0.24, 0.15, if j % 2 == 0 { 2.35 } else { 1.15 });
        let color = if j == 4 { 3 } else { 2 };
        pieza(r, &cubo, color, direccion(a) * 2.3, tam, a, None);
    }
    for (i, &pos) in ECOS.iter().enumerate() {
        pieza(r, &disco, 0, pos, Vec3::new(2., 0.14, 2.), 0., None);
        for s in [-1., 1.] {
            let centro = pos + Vec3::Y * (1.8 + s * 0.55);
            let tam = Vec3::new(0.62, s * 1.1, 0.62);
            pieza(r, &cono, 7, centro, tam, 0., Some(4 + i));
        }
    }
}

/// Árboles, rocas y hierba. Lo que estorba el paso añade su círculo a `obs`.
fn vegetacion(r: &mut ChildSpawnerCommands, bosque: &Bosque, obs: &mut Vec<(f32, f32, f32)>) {
    use bosque::*;
    let mut azar = Azar::new(826);
    let al_altar = |pos: Vec3| {
        let altares = SITIOS.iter().map(|s| pos.distance(s.1));
        altares.fold(f32::MAX, f32::min)
    };
    let al_eco = |pos: Vec3| {
        let ecos = ECOS.iter().map(|e| pos.distance(*e));
        ecos.fold(f32::MAX, f32::min)
    };
    let puesta = |pos: Vec3, giro: f32, escala: f32| {
        Transform::from_translation(pos)
            .with_rotation(Quat::from_rotation_y(giro))
            .with_scale(Vec3::splat(escala))
    };
    // Riscos que cierran el paso, con un anillo de árboles en las laderas.
    for i in 0..132 {
        let dir = crate::actor::direccion(i as f32 * std::f32::consts::TAU / 132.);
        let borde = LIMITE / dir.x.abs().max(dir.z.abs());
        let pos = dir * (borde + azar.rango(1.8, 3.2)) - Vec3::Y * 0.2;
        let tam = azar.rango(1.1, 1.9);
        r.spawn((
            bosque.pieza(una(&mut azar, RISCOS), Zona::de(pos)),
            puesta(pos, azar.rango(0., 6.), tam),
            Ocultable {
                alto: 1.8 * tam,
                radio: 1.8 * tam,
            },
        ));
    }
    for _ in 0..420 {
        let (x, z) = (azar.rango(-118., 118.), azar.rango(-118., 118.));
        let y = altura(x, z);
        if !(1.6..22.).contains(&y) {
            continue;
        }
        let pos = Vec3::new(x, y, z);
        let zona = Zona::de(pos);
        let grupo = match zona {
            Zona::Ermita => FRONDOSOS,
            Zona::Trono | Zona::Cantera => SECOS,
            _ => PINOS,
        };
        let tam = azar.rango(1.2, 1.9);
        let i = una(&mut azar, grupo);
        bosque.arbol(r, i, zona, puesta(pos, azar.rango(0., 6.), tam));
    }
    for _ in 0..400 {
        let pos = Vec3::new(azar.rango(-69., 69.), 0., azar.rango(-69., 69.));
        let zona = Zona::de(pos);
        let dado = azar.unidad();
        let (grupo, copa, tronco) = match zona {
            Zona::Cantera if dado < 0.4 => (ROCAS, 0., 1.35),
            Zona::Cantera if dado < 0.65 => (RISCOS, 0., 1.75),
            Zona::Cantera => (SECOS, 1.2, 0.4),
            Zona::Pinar if dado < 0.9 => (PINOS, 1.5, 0.45),
            Zona::Trono if dado < 0.75 => (SECOS, 1.2, 0.4),
            Zona::Ermita if dado < 0.85 => (FRONDOSOS, 2.2, 0.5),
            Zona::Pradera if dado < 0.45 => (FRONDOSOS, 2.2, 0.5),
            Zona::Pradera if dado < 0.6 => (PINOS, 1.5, 0.45),
            _ => (ROCAS, 0., 1.35),
        };
        let tam = azar.rango(0.85, 1.25);
        let radio = tronco * tam;
        if pos.length() < 12.
            || al_eco(pos) < 3.5 + radio
            || al_altar(pos) < 16. + radio
            || al_camino(pos) < 3. + radio
            || obs
                .iter()
                .any(|&(x, z, r)| pos.distance(Vec3::new(x, 0., z)) < radio + r + 1.9)
        {
            continue;
        }
        obs.push((pos.x, pos.z, radio));
        let i = una(&mut azar, grupo);
        bosque.arbol(r, i, zona, (
            puesta(pos, azar.rango(0., 6.), tam),
            // De los árboles tapa la copa; de las rocas, el cuerpo.
            Ocultable {
                alto: if copa > 0. { 3.6 * tam } else { 1.2 * tam },
                radio: if copa > 0. { copa * tam } else { radio },
            },
        ));
    }
    // Matorral, guijarros y hierba: solo adorno, desaparece a lo lejos.
    for i in 0..5200 {
        let pos = Vec3::new(azar.rango(-71., 71.), -0.02, azar.rango(-71., 71.));
        let zona = Zona::de(pos);
        let raro = i % 13 == 0;
        // La hierba crece a corros y más junto a los caminos; en piedra casi no hay.
        let junto = al_camino(pos) < 5.;
        let pide = match zona {
            Zona::Cantera => 0.78,
            Zona::Trono => 0.72,
            _ if junto => 0.3,
            _ => 0.45,
        };
        if al_camino(pos) < 2.6
            || al_altar(pos) < 10.
            || al_eco(pos) < 2.4
            || pos.length() < 6.5
            || (!raro && ruido(pos.x, pos.z, 6.) < pide)
        {
            continue;
        }
        let (grupo, tam, lejos) = match (raro, azar.prob(0.5)) {
            (false, _) => (HIERBAS, azar.rango(0.55, 0.95), 46.),
            (true, true) if zona != Zona::Cantera => (MATAS, azar.rango(0.45, 0.8), 80.),
            _ => (GUIJARROS, azar.rango(0.35, 0.8), 80.),
        };
        r.spawn((
            bosque.pieza(una(&mut azar, grupo), zona),
            puesta(pos, azar.rango(0., 6.), tam),
            VisibilityRange {
                start_margin: 0.0..0.0,
                end_margin: lejos - 8.0..lejos,
                use_aabb: false,
            },
            NotShadowCaster,
        ));
    }
}

const ORO: Color = Color::srgb(1., 0.8, 0.4);
const JADE: Color = Color::srgb(0.38, 1., 0.82);
const LILA: Color = Color::srgb(0.9, 0.64, 1.);
fn ubicar(n: &mut Node, p: Vec3) {
    n.left = percent(50. + p.x * 45. / LIMITE);
    n.top = percent(50. + p.z * 45. / LIMITE);
}
fn crear_mapa(commands: &mut Commands, f: &Fuentes) {
    let fondo = Color::srgba(0.024, 0.055, 0.077, 0.93);
    commands
        .spawn((
            Mapa,
            DePartida,
            Node {
                position_type: PositionType::Absolute,
                top: px(16),
                right: px(22),
                width: px(194),
                height: px(194),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(12)),
                ..default()
            },
            BackgroundColor(fondo),
            BorderColor::all(ORO.with_alpha(0.64)),
            ZIndex(8),
        ))
        .with_children(|r| {
            for (_, p) in SITIOS {
                for j in 0..18 {
                    let mut n = Node {
                        position_type: PositionType::Absolute,
                        width: px(3),
                        height: px(3),
                        ..default()
                    };
                    ubicar(&mut n, p * j as f32 / 18.);
                    r.spawn((n, BackgroundColor(ORO.with_alpha(0.4))));
                }
            }
            for i in 0..18 {
                let mut n = Node {
                    position_type: PositionType::Absolute,
                    ..default()
                };
                let (pos, texto, color, tam) = match i {
                    0..=3 => (SITIOS[i].1, SITIOS[i].0, ORO, 14.),
                    4..=6 => (ECOS[i - 4], "*", LILA, 24.),
                    17 => (Vec3::ZERO, "v", Color::WHITE, 18.),
                    7 => (Vec3::ZERO, "o", JADE, 23.),
                    8 => (Vec3::ZERO, "+", Color::WHITE, 17.),
                    _ => (Vec3::ZERO, "x", Color::srgb(1., 0.36, 0.23), 18.),
                };
                ubicar(&mut n, pos);
                let tr = UiTransform {
                    translation: Val2::new(percent(-50), percent(-50)),
                    ..default()
                };
                r.spawn((
                    n,
                    tr,
                    Marca(i),
                    letra(&f.texto, texto, tam, color),
                    TextShadow::default(),
                ));
            }
            r.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: px(1),
                    left: percent(48),
                    ..default()
                },
                letra(&f.texto, "N", 13., Color::WHITE),
            ));
        });
    commands.spawn((
        Diario,
        DePartida,
        Node {
            position_type: PositionType::Absolute,
            top: px(18),
            left: px(22),
            padding: UiRect::axes(px(14), px(9)),
            border_radius: BorderRadius::all(px(6)),
            ..default()
        },
        letra(&f.texto, "", 18., Color::WHITE),
        BackgroundColor(fondo),
    ));
}

fn rumbo(frente: Vec3, hacia: Vec3) -> &'static str {
    let d = hacia.normalize_or_zero();
    if frente.dot(d) > 0.93 {
        "De frente"
    } else if frente.dot(d) < -0.93 {
        "Detrás"
    } else if frente.cross(Vec3::Y).dot(d) > 0.0 {
        "Gira a la derecha"
    } else {
        "Gira a la izquierda"
    }
}

fn orientar(
    teclas: Res<ButtonInput<KeyCode>>,
    mut p: ResMut<Partida>,
    enemigos: Query<(&crate::actor::Actor, &Transform), Ajeno>,
    heroe: Query<&Transform, With<Jugador>>,
    cams: Query<&Camara>,
    mut mapa: Query<&mut Node, (With<Mapa>, Without<Marca>)>,
    mut marcas: Query<(&Marca, &mut Node, &mut TextColor, &mut Visibility)>,
    mut diario: Query<&mut Text, With<Diario>>,
    mut faros: Query<(&Faro, &mut Visibility), Without<Marca>>,
) {
    if p.modo != Modo::Mundo {
        return;
    }
    let (Ok(tf), Ok(mut mapa), Ok(mut texto)) =
        (heroe.single(), mapa.single_mut(), diario.single_mut())
    else {
        return;
    };
    let pos = tf.translation.with_y(0.);
    let v = &mut p.viaje;
    if teclas.just_pressed(KeyCode::KeyV) {
        v.grande = !v.grande;
    }
    let tam = if v.grande { 430. } else { 194. };
    mapa.width = px(tam);
    mapa.height = px(tam);
    let dir = cams
        .iter()
        .find(|c| c.de == 0)
        .map_or(Vec3::NEG_Z, Camara::frente);
    let objetivo = v.objetivo(pos, teclas.just_pressed(KeyCode::KeyZ));
    let (nombre, dest) = if objetivo < 4 {
        SITIOS[objetivo]
    } else {
        ("Eco", ECOS[objetivo - 4])
    };
    let visible = |i: usize| {
        if (i < 3 && v.libres[i]) || (i >= 4 && v.hallados[i - 4]) {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        }
    };
    for (f, mut vis) in &mut faros {
        vis.set_if_neq(visible(f.0));
    }
    let mut vivos = enemigos.iter().filter(|(a, _)| a.vivo());
    for (m, mut n, mut c, mut vis) in &mut marcas {
        match m.0 {
            17 => {
                ubicar(&mut n, dest);
                n.top = percent((50. + dest.z * 45. / LIMITE - 1400. / tam).max(2.));
            }
            9.. => {
                if let Some((_, t)) = vivos.next() {
                    ubicar(&mut n, t.translation);
                    *vis = Visibility::Inherited;
                } else {
                    *vis = Visibility::Hidden;
                }
            }
            7 => ubicar(&mut n, pos),
            8 => ubicar(&mut n, pos + dir * (if v.grande { 6. } else { 13. })),
            i if i < 4 => {
                c.0 = if v.disponible(i) {
                    ORO
                } else if i == 3 {
                    Color::srgb(0.65, 0.65, 0.69)
                } else {
                    JADE
                }
            }
            i => *vis = visible(i),
        }
    }
    let tarea = if v.restante > 0. {
        v.aviso.clone()
    } else if v.activo.is_some() {
        format!("Vence a la guardia de {nombre}")
    } else if v.sellos() < 3 && pos.distance(SITIOS[3].1) < 12. {
        "Trono cerrado · Libera los tres altares".into()
    } else if objetivo >= 4 {
        format!("Busca el eco a {:.0} m", pos.distance(dest))
    } else if v.sellos() == 3 {
        format!("Derrota al Rey · Trono a {:.0} m", pos.distance(dest))
    } else {
        format!(
            "Libera los altares · {nombre} a {:.0} m",
            pos.distance(dest)
        )
    };
    let guia = if v.activo.is_none() {
        format!("\n{}    Z cambia destino", rumbo(dir, dest - pos))
    } else {
        let restantes = enemigos.iter().filter(|(a, _)| a.vivo()).count();
        format!("\nEnemigos restantes   {restantes}")
    };
    let extra = if v.grande {
        "\nOro   destino pendiente\nVerde   altar libre     x   enemigo\n*   Encuentra los tres ecos para ganar vida\no   Tu posición     +   Dirección de cámara"
    } else {
        ""
    };
    let t = format!(
        "VALLE DEL ECLIPSE   ·   V mapa\nSellos {}/3     Ecos {}/3\n{tarea}{guia}{extra}",
        v.sellos(),
        v.ecos()
    );
    if texto.0 != t {
        texto.0 = t;
    }
}

// Oculta las copas y pilares que cruzan la línea entre cámara y personaje.
fn despejar(
    cams: Query<(&Camara, &Transform)>,
    mut q: Query<(&Transform, &Ocultable, &mut Visibility)>,
) {
    let Some((cam, t)) = cams.iter().find(|(c, _)| c.de == 0) else {
        return;
    };
    let d = cam.foco - t.translation;
    for (obj, r, mut vis) in &mut q {
        // Lo ancho, a su altura; y el tronco o la base, junto al suelo.
        let tapa = [(r.alto, r.radio), (1.2, r.radio.min(0.6))]
            .into_iter()
            .any(|(y, radio)| {
                let rel = obj.translation + Vec3::Y * y - t.translation;
                let k = rel.dot(d) / d.length_squared().max(0.01);
                (-0.1..1.05).contains(&k) && (rel - d * k).length_squared() < (radio + 0.45).powi(2)
            });
        vis.set_if_neq(if tapa {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn la_guia_respeta_el_combate_y_descarta_destinos_resueltos() {
        let mut v = Viaje::default();
        let pos = Vec3::ZERO;
        v.destino = Some(2);
        assert_eq!(v.objetivo(pos, true), 4);
        v.actualizar(ECOS[0], 0, 0.);
        assert!(v.objetivo(pos, false) < 3);
        v.actualizar(SITIOS[1].1, 0, 0.);
        assert_eq!(v.objetivo(pos, true), 1);
        v.actualizar(SITIOS[1].1, 0, 0.);
        assert_ne!(v.objetivo(pos, false), 1);
        assert_eq!(rumbo(Vec3::NEG_Z, Vec3::X), "Gira a la derecha");
        assert_eq!(rumbo(Vec3::X, Vec3::NEG_Z), "Gira a la izquierda");
    }

    #[test]
    fn cada_eco_cuenta_una_vez() {
        let mut viaje = Viaje::default();
        for (i, pos) in ECOS.into_iter().enumerate() {
            let evento = viaje.actualizar(pos, 0, 0.);
            assert_eq!(evento, if i == 2 { Evento::Premio } else { Evento::Nada });
            assert_eq!(viaje.actualizar(pos, 0, 0.), Evento::Nada);
            assert_eq!(viaje.ecos(), i + 1);
        }
    }
}

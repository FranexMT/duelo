//! Lo que se ve de los objetos: iconos, armas, cofres, avisos al recoger y las auras
//! que dejan las reliquias en el héroe y en los enemigos.

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::PrimitiveTopology;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use crate::actor::*;
use crate::animacion::{Animado, Modelos, Piel};
use crate::azar::Azar;
use crate::camara::{Camara, mas_cercana};
use crate::compas::Compas;
use crate::datos::*;
use crate::efectos::{COLOR_RANGO, Pincel, Taller, plano};
use crate::entrada::{Plantilla, controles};
use crate::interfaz::{Fuentes, HUESO, NOCHE, ORO, letra};
use crate::jugador::mandos_de;
use crate::objetos::*;
use crate::partida::*;
use crate::registro::Opciones;

#[derive(Resource)]
pub struct Iconos {
    imagenes: HashMap<&'static str, Handle<Image>>,
    cofre: Handle<Scene>,
    cartel: Handle<Mesh>,
    haz: Handle<Mesh>,
    burbuja: Handle<Mesh>,
}

impl Iconos {
    pub fn imagen(&self, nombre: &str) -> ImageNode {
        ImageNode::new(self.imagenes[nombre].clone())
    }
}

/// Fila de iconos con lo que lleva el héroe.
#[derive(Component)]
pub struct Bolsa;

/// Casilla de la bolsa: lo que se apaga mientras se recarga.
#[derive(Component)]
struct Casilla(&'static str);

/// Arma recogida: icono, nombre y golpes que le quedan.
#[derive(Component)]
pub struct EnMano;

#[derive(Component)]
struct Usos;

/// Línea del marcador con el especial y la defensa.
#[derive(Component)]
pub struct Ayuda;

/// Modelo de un arma suelta, en el suelo o por el aire.
#[derive(Component)]
struct Gira {
    eje: Vec3,
    vel: f32,
    base: Quat,
}

/// Resplandor de una mano: 0 la derecha, 1 la izquierda.
#[derive(Component)]
struct Brillo(usize);

/// Imagen que siempre mira a la cámara.
#[derive(Component)]
struct Cartel;

#[derive(Component)]
struct Haz;

/// Escudo lunar alrededor del héroe.
#[derive(Component)]
struct Burbuja(usize);

/// Panel que dice qué se acaba de recoger.
#[derive(Component)]
struct Hallazgo(f32);

pub struct BotinPlugin;

impl Plugin for BotinPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreStartup, cargar)
            .add_systems(Update, (vestir_caidos, vestir_cofres, vestir_lanzadas, hallar, llenar_bolsa, mostrar_arma, auras, burbuja).after(Simulacion).run_if(in_state(Pantalla::Juego)))
            .add_systems(Update, (abrir_cofres, apagar_hallazgo, girar).after(Simulacion))
            .add_systems(PostUpdate, encarar.before(TransformSystems::Propagate))
            .add_systems(PostUpdate, brillar.after(TransformSystems::Propagate).run_if(in_state(Pantalla::Juego)));
    }
}

fn cargar(mut commands: Commands, assets: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>, mut m: ResMut<Modelos>) {
    let nombres = Mejora::TODAS.into_iter().chain(Mejora::RELIQUIAS).map(Mejora::icono).chain([Que::Pocion, Que::Estrella, Que::Furia].map(Que::icono)).chain(Arma::TODAS.map(Arma::icono));
    let cofre: Handle<Scene> = assets.load(GltfAssetLabel::Scene(0).from_asset("cripta/chest_gold.glb"));
    m.cripta.push(cofre.clone());
    // Haz de luz: opaco abajo y transparente arriba y en los bordes.
    let (mut pos, mut col, mut ind) = (Vec::new(), Vec::new(), Vec::new());
    for (i, y) in [0.0, 0.25, 1.0].into_iter().enumerate() {
        for (x, borde) in [(-0.5, 0.0), (0.0, 1.0), (0.5, 0.0)] {
            pos.push([x, y, 0.0]);
            col.push([1.0, 1.0, 1.0, borde * [0.5, 0.8, 0.0][i]]);
        }
    }
    for f in 0..2u32 {
        for c in 0..2u32 {
            let a = f * 3 + c;
            ind.extend([a, a + 1, a + 4, a, a + 4, a + 3]);
        }
    }
    let haz = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(bevy::mesh::Indices::U32(ind));
    commands.insert_resource(Iconos {
        imagenes: nombres.map(|n| (n, assets.load(format!("iconos/{n}.png")))).collect(),
        cofre,
        cartel: meshes.add(Rectangle::new(1.0, 1.0)),
        haz: meshes.add(haz),
        burbuja: meshes.add(Sphere::new(1.0).mesh().ico(4).unwrap()),
    });
}

fn brillante(c: [f32; 3], fuerza: f32, alfa: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::LinearRgba(LinearRgba::new(c[0] * fuerza, c[1] * fuerza, c[2] * fuerza, alfa)),
        unlit: true,
        fog_enabled: false,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        ..default()
    }
}

fn vestir_caidos(mut commands: Commands, iconos: Res<Iconos>, modelos: Res<Modelos>, mut mats: ResMut<Assets<StandardMaterial>>, nuevos: Query<(Entity, &Caido), Added<Caido>>) {
    for (e, c) in &nuevos {
        let arma = if let Que::Arma(a) = c.que { Some(a) } else { None };
        let reliquia = matches!(c.que, Que::Reliquia(_)) || arma.is_some();
        let color = c.que.color();
        let dibujo = mats.add(StandardMaterial {
            base_color_texture: Some(iconos.imagenes[c.que.icono()].clone()),
            unlit: true,
            fog_enabled: false,
            // Recortada, no translúcida: así el haz no la lava.
            alpha_mode: AlphaMode::Mask(0.5),
            cull_mode: None,
            ..default()
        });
        let luz = mats.add(brillante(color, 2.4, 0.8));
        commands.entity(e).with_children(|h| {
            if let Some(a) = arma {
                // El arma de verdad, dando vueltas ladeada.
                let base = Quat::from_rotation_z(0.45);
                h.spawn((SceneRoot(modelos.arma(a)), Transform::from_xyz(0.0, 0.1, 0.0).with_rotation(base), Gira { eje: Vec3::Y, vel: 2.4, base }));
            } else {
            h.spawn((Mesh3d(iconos.cartel.clone()), MeshMaterial3d(dibujo), Transform::from_scale(Vec3::splat(if reliquia { 1.05 } else { 0.72 })), NotShadowCaster, Cartel));
            }
            h.spawn((Mesh3d(iconos.haz.clone()), MeshMaterial3d(luz), Transform::from_xyz(0.0, -0.75, 0.0).with_scale(if reliquia { Vec3::new(1.3, 5.5, 1.0) } else { Vec3::new(0.7, 2.2, 1.0) }), NotShadowCaster, Haz));
            if reliquia {
                h.spawn(PointLight { color: Color::linear_rgb(color[0], color[1], color[2]), intensity: 260_000.0, range: 8.0, ..default() });
            }
        });
    }
}

fn vestir_cofres(mut commands: Commands, iconos: Res<Iconos>, mut mats: ResMut<Assets<StandardMaterial>>, nuevos: Query<Entity, Added<Cofre>>) {
    for e in &nuevos {
        let luz = mats.add(brillante([1.0, 0.72, 0.2], 1.6, 0.6));
        commands.entity(e).with_children(|h| {
            h.spawn((SceneRoot(iconos.cofre.clone()), Transform::from_scale(Vec3::splat(0.95))));
            h.spawn((Mesh3d(iconos.haz.clone()), MeshMaterial3d(luz), Transform::from_xyz(0.0, 0.6, 0.0).with_scale(Vec3::new(1.5, 7.0, 1.0)), NotShadowCaster, Haz));
        });
    }
}

fn vestir_lanzadas(mut commands: Commands, modelos: Res<Modelos>, nuevos: Query<(Entity, &Proyectil), Added<Proyectil>>) {
    for (e, p) in &nuevos {
        if let Forma::Arma(a) = p.forma {
            // Tumbada y dando vueltas como un aspa.
            let base = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
            commands.entity(e).with_child((SceneRoot(modelos.arma(a)), Transform::from_rotation(base), Gira { eje: Vec3::Y, vel: 22.0, base }));
        }
    }
}

fn girar(time: Res<Time>, mut q: Query<(&mut Transform, &Gira)>) {
    for (mut tf, g) in &mut q {
        tf.rotation = Quat::from_axis_angle(g.eje, time.elapsed_secs() * g.vel) * g.base;
    }
}

/// Icono, nombre y uso del arma recogida; y qué hace el especial con ella.
#[allow(clippy::too_many_arguments)]
fn mostrar_arma(
    mut commands: Commands,
    iconos: Res<Iconos>,
    f: Res<Fuentes>,
    p: Res<Partida>,
    mandos: Query<(Entity, &Gamepad)>,
    heroes: Query<(&Actor, &De)>,
    cajas: Query<(Entity, Ref<EnMano>, &De)>,
    mut ayuda: Query<(&mut Plantilla, &De), With<Ayuda>>,
    mut usos: Query<(&mut Text, &De), With<Usos>>,
    mut previas: Local<[Option<Arma>; 2]>,
) {
    let mitades = p.mitades();
    for (h, de) in &heroes {
        let Some((caja, marca, _)) = cajas.iter().find(|c| c.2 == de) else { continue };
        let con_mando = mitades && !mandos_de(de.0, true, &mandos).is_empty();
        if mitades {
            for (mut p, _) in ayuda.iter_mut().filter(|a| a.1 == de && a.0.0 != controles(de.0, con_mando)) {
                p.0 = controles(de.0, con_mando).into();
            }
        } else {
            let s = format!("{{Q}}: {} (media barra)    {{B}} con la señal dorada: parry", h.estilo().nombre_especial);
            for (mut p, _) in ayuda.iter_mut().filter(|a| a.0.0 != s) {
                p.0.clone_from(&s);
            }
        }
        let arma = h.arma.map(|a| a.0);
        let quedan = h.arma.map_or(String::new(), |a| format!("{} golpes", a.1));
        let previa = &mut previas[de.0];
        if arma == *previa && !marca.is_added() {
            for (mut t, _) in usos.iter_mut().filter(|u| u.1 == de) {
                if t.0 != quedan {
                    t.0.clone_from(&quedan);
                }
            }
            continue;
        }
        *previa = arma;
        commands.entity(caja).despawn_children();
        let Some(a) = arma else { continue };
        let c = a.elemento().color();
        let lanzar = if con_mando { "Y: lanzar" } else if mitades { ["G: lanzar", "P: lanzar"][de.0] } else { "{G}: lanzar" };
        commands.entity(caja).with_children(|r| {
            r.spawn((iconos.imagen(a.icono()), Node { width: px(64), height: px(64), ..default() }));
            r.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|r| {
                r.spawn((letra(&f.titulo, a.texto().0, 24.0, Color::linear_rgb(0.15 + c[0], 0.15 + c[1], 0.15 + c[2])), TextShadow::default()));
                r.spawn(Node { column_gap: px(14), ..default() }).with_children(|r| {
                    r.spawn((letra(&f.texto, quedan, 18.0, HUESO), TextShadow::default(), Usos, *de));
                    r.spawn((letra(&f.texto, "", 18.0, HUESO), TextShadow::default(), Plantilla(lanzar.into())));
                });
            });
        });
    }
}

/// Enciende los puños del héroe con su elemento, su racha o el parry.
#[allow(clippy::too_many_arguments)]
fn brillar(
    time: Res<Time>,
    compas: Res<Compas>,
    oidos: Query<(&crate::compas::Oido, &De)>,
    mut commands: Commands,
    iconos: Res<Iconos>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    partida: Res<Partida>,
    heroes: Query<(&Actor, &Animado, &De)>,
    manos: Query<&GlobalTransform, Without<Brillo>>,
    mut q: Query<(&Brillo, &De, &mut Transform, &mut GlobalTransform, &mut Visibility, &MeshMaterial3d<StandardMaterial>)>,
) {
    if q.is_empty() {
        for (j, i) in (0..partida.jugadores()).flat_map(|j| [(j, 0), (j, 1)]) {
            let mat = mats.add(brillante([0.0; 3], 1.0, 0.5));
            commands.spawn((Mesh3d(iconos.burbuja.clone()), MeshMaterial3d(mat), Transform::default(), Visibility::Hidden, NotShadowCaster, Brillo(i), De(j), DePartida));
        }
        return;
    }
    let t = time.elapsed_secs();
    for (b, de, mut tf, mut g, mut vis, mat) in &mut q {
        let Some((a, an, _)) = heroes.iter().find(|h| h.2 == de) else { continue };
        let lista = a.elementos();
        let rango = oidos.iter().find(|o| o.1 == de).map_or(compas.rango(), |o| o.0.c.rango());
        let color = if a.contra > 0.0 {
            Some([1.0, 0.75, 0.2])
        } else if !lista.is_empty() {
            // Con varios elementos, un puño de cada y van rotando.
            Some(lista[((t * 0.8) as usize + b.0) % lista.len()].color())
        } else if rango >= 2 {
            Some(COLOR_RANGO[rango])
        } else {
            None
        };
        let pega = matches!(a.estado, Estado::Ataque { .. });
        let mano = [an.mano, an.mano_izq][b.0].and_then(|m| manos.get(m).ok());
        let (Some(color), Some(mano), true) = (color, mano, a.a_puno() && a.vivo()) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        vis.set_if_neq(Visibility::Inherited);
        let late = 1.0 + 0.12 * (t * 17.0 + b.0 as f32 * 2.0).sin();
        tf.translation = mano.translation();
        tf.scale = Vec3::splat(if pega { 0.34 } else { 0.24 } * late * if a.contra > 0.0 { 1.4 } else { 1.0 });
        *g = GlobalTransform::from(*tf);
        if let Some(m) = mats.get_mut(&mat.0) {
            let k = if pega { 1.1 } else { 0.55 };
            m.base_color = Color::LinearRgba(LinearRgba::new(color[0] * k, color[1] * k, color[2] * k, 0.5));
        }
    }
}

/// Imágenes y haces giran hacia la cámara; los haces, sin inclinarse.
fn encarar(
    time: Res<Time>,
    partida: Res<Partida>,
    cams: Query<(&Camara, &Transform)>,
    padres: Query<&Transform, (Without<Camara>, Or<(With<Caido>, With<Cofre>)>)>,
    mut q: Query<(&mut Transform, &ChildOf, Has<Cartel>), (Without<Camara>, Without<Caido>, Without<Cofre>, Or<(With<Cartel>, With<Haz>)>)>,
) {
    let t = time.elapsed_secs();
    for (mut tf, padre, cartel) in &mut q {
        let Ok(p) = padres.get(padre.parent()) else { continue };
        // Con dos vistas, hacia la de quien está más cerca.
        let Some(cam) = mas_cercana(cams.iter().filter(|c| partida.vistas().contains(&c.0.de)), p.translation) else { continue };
        let giro = if cartel {
            tf.translation.y = 0.35 + 0.14 * (t * 2.6 + p.translation.x).sin();
            cam.rotation * Quat::from_rotation_z(0.08 * (t * 1.7).sin())
        } else {
            // Por detrás del objeto, visto desde la cámara.
            let hacia = (cam.translation - p.translation).with_y(0.0).normalize_or(Vec3::Z);
            tf.translation = p.rotation.inverse() * (hacia * -0.5) + Vec3::Y * tf.translation.y;
            Quat::from_rotation_y(angulo(hacia))
        };
        tf.rotation = p.rotation.inverse() * giro;
    }
}

fn abrir_cofres(mut cofres: Query<(&Cofre, &mut Transform, &Children)>, hijos: Query<&Children>, mut partes: Query<(&Name, &mut Transform), Without<Cofre>>, mut haces: Query<&mut Visibility, With<Haz>>) {
    for (c, mut tf, hs) in &mut cofres {
        // Brota del suelo, tiembla un poco para llamar la atención y se hunde al vaciarse.
        let sale = (c.t / 0.45).min(1.0);
        let bote = 1.0 + 0.25 * (sale * std::f32::consts::PI).sin();
        let vacio = c.abierto.map_or(0.0, |x| ((x - 1.9) / 0.6).clamp(0.0, 1.0));
        tf.scale = Vec3::splat((sale * bote * (1.0 - vacio)).max(0.001));
        let salto = if c.abierto.is_none() { ((c.t * 1.1).fract() * 9.0 * std::f32::consts::PI).sin().abs() * ((c.t * 1.1).fract() < 0.22) as u8 as f32 } else { 0.0 };
        tf.translation.y = salto * 0.09;
        let Some(x) = c.abierto else { continue };
        for h in hs {
            if let Ok(mut v) = haces.get_mut(*h) {
                *v = Visibility::Hidden;
            }
            for d in hijos.iter_descendants(*h) {
                if let Ok((n, mut t)) = partes.get_mut(d)
                    && n.as_str() == "chest_gold_lid"
                {
                    let k = (x / 0.3).min(1.0);
                    t.rotation = Quat::from_rotation_x(-1.9 * (1.0 - (1.0 - k).powi(3)));
                }
            }
        }
    }
}

fn hallar(mut commands: Commands, iconos: Res<Iconos>, f: Res<Fuentes>, p: Res<Partida>, viejos: Query<(Entity, &De), With<Hallazgo>>, mut sucesos: MessageReader<Suceso>) {
    let mut ultimos = [None; 2];
    for s in sucesos.read() {
        if let Suceso::Recoge { que, quien, .. } = *s {
            ultimos[quien.min(1)] = Some(que);
        }
    }
    for (j, que) in ultimos.into_iter().enumerate() {
        let Some(que) = que.filter(|_| p.vistas().contains(&j)) else { continue };
        for (v, _) in viejos.iter().filter(|v| v.1.0 == j) {
            commands.entity(v).despawn();
        }
        anunciar_hallazgo(&mut commands, &iconos, &f, &p, j, que);
    }
}

fn anunciar_hallazgo(commands: &mut Commands, iconos: &Iconos, f: &Fuentes, p: &Partida, j: usize, que: Que) {
    let (nombre, texto) = que.texto();
    let c = que.color();
    let tam = if p.mitades() { 44 } else { 76 };
    let veces = if let Que::Reliquia(m) = que { p.mejoras_de(j).iter().filter(|x| **x == m).count() } else { 1 };
    let nombre = if veces > 1 { format!("{nombre} x{veces}") } else { nombre.into() };
    commands
        .spawn((
            Node { position_type: PositionType::Absolute, left: percent(if p.mitades() { 50 * j as i32 } else { 0 }), width: percent(100 / p.vistas().len() as i32), bottom: px(ALTO_HALLAZGO[p.mitades() as usize]), justify_content: if p.mitades() { JustifyContent::Start } else { JustifyContent::Center }, padding: UiRect::left(px(if p.mitades() { 22 } else { 0 })), ..default() },
            crate::navegador::Panel, Hallazgo(if matches!(que, Que::Reliquia(_) | Que::Arma(_)) { 3.6 } else { 1.8 }),
            De(j),
            DePartida,
        ))
        .with_children(|r| {
            r.spawn((
                Node { align_items: AlignItems::Center, column_gap: px(if p.mitades() { 10 } else { 16 }), padding: if p.mitades() { UiRect::axes(px(10), px(5)) } else { UiRect::axes(px(16), px(10)) }, border: UiRect::left(px(5)), border_radius: BorderRadius::all(px(6)), ..default() },
                BackgroundColor(Color::srgba(0.035, 0.03, 0.06, 0.9)),
                BorderColor::all(Color::linear_rgb(c[0], c[1], c[2])),
            ))
            .with_children(|r| {
                r.spawn((iconos.imagen(que.icono()), Node { width: px(tam), height: px(tam), ..default() }));
                r.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|r| {
                    r.spawn((letra(&f.titulo, nombre, if p.mitades() { 21.0 } else { 30.0 }, ORO), TextShadow::default()));
                    r.spawn(letra(&f.texto, texto, if p.mitades() { 15.0 } else { 19.0 }, HUESO));
                });
            });
        });
}

/// Entre dos sale sobre el marcador de cada uno, pequeño y a un lado: ahí no tapa la pelea.
const ALTO_HALLAZGO: [f32; 2] = [36.0, 262.0];

fn apagar_hallazgo(real: Res<Time<Real>>, p: Res<Partida>, mut commands: Commands, mut q: Query<(Entity, &mut Hallazgo, &mut Node)>) {
    for (e, mut h, mut n) in &mut q {
        h.0 -= real.delta_secs();
        if h.0 <= 0.0 {
            commands.entity(e).despawn();
        } else if h.0 < 0.25 {
            // Se va hacia abajo.
            n.bottom = px(ALTO_HALLAZGO[p.mitades() as usize] - if p.mitades() { 60.0 } else { 260.0 } * (1.0 - h.0 / 0.25));
        }
    }
}

/// Rehace la fila al cambiar lo que se lleva y apaga lo que se está recargando.
fn llenar_bolsa(
    mut commands: Commands,
    iconos: Res<Iconos>,
    f: Res<Fuentes>,
    p: Res<Partida>,
    heroes: Query<(&Actor, &De)>,
    bolsas: Query<(Entity, Ref<Bolsa>, &De)>,
    mut casillas: Query<(&Casilla, &De, &mut ImageNode)>,
    mut previos: Local<[(usize, bool, u8); 2]>,
) {
    for (h, de) in &heroes {
        let Some((caja, b, _)) = bolsas.iter().find(|b| b.2 == de) else { continue };
        let previo = &mut previos[de.0];
        let ahora = (p.mejoras_de(de.0).len(), h.dones.furia > 0.0, h.dones.fenix);
        if ahora != *previo || b.is_added() {
            *previo = ahora;
            let mut cuenta: Vec<(&'static str, usize)> = Vec::new();
            // Las reliquias primero: son las que cambian cómo se pelea.
            let mut lista = p.mejoras_de(de.0).clone();
            lista.sort_by_key(|m| !m.reliquia());
            for m in lista {
                match cuenta.iter_mut().find(|c| c.0 == m.icono()) {
                    Some(c) => c.1 += 1,
                    None => cuenta.push((m.icono(), 1)),
                }
            }
            if h.dones.furia > 0.0 {
                cuenta.insert(0, ("furia", 1));
            }
            commands.entity(caja).despawn_children().with_children(|r| {
                for (icono, n) in cuenta {
                    r.spawn((iconos.imagen(icono), Node { width: px(40), height: px(40), ..default() }, Casilla(icono), *de)).with_children(|r| {
                        if n > 1 {
                            r.spawn((Node { position_type: PositionType::Absolute, right: px(-3), bottom: px(-4), padding: UiRect::axes(px(4), px(0)), border_radius: BorderRadius::all(px(4)), ..default() }, BackgroundColor(NOCHE)))
                                .with_child(letra(&f.texto, format!("{n}"), 14.0, HUESO));
                        }
                    });
                }
            });
            continue;
        }
        for (c, _, mut i) in casillas.iter_mut().filter(|c| c.1 == de) {
            let alfa = match c.0 {
                "escudo" if h.dones.t_escudo > 0.0 => 0.3,
                "fenix" if h.dones.fenix == 0 => 0.25,
                // La furia parpadea cuando se acaba.
                "furia" if h.dones.furia < 2.5 => 0.45 + 0.55 * (h.dones.furia * 12.0).sin().abs(),
                _ => 1.0,
            };
            let color = Color::WHITE.with_alpha(alfa);
            if i.color != color {
                i.color = color;
            }
        }
    }
}

/// Fuego, chispas y escarcha en los puños del héroe; llamas y hielo en los enemigos.
#[allow(clippy::too_many_arguments)]
fn auras(
    time: Res<Time>,
    opciones: Res<Opciones>,
    mut commands: Commands,
    mut taller: ResMut<Taller>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut azar: Local<Azar>,
    manos: Query<&GlobalTransform>,
    mut q: Query<(&Actor, &Transform, Option<&Animado>, Option<&mut Piel>)>,
    mut reloj: Local<f32>,
) {
    *reloj += time.delta_secs();
    let toca = *reloj > 0.05;
    if toca {
        *reloj = 0.0;
    }
    let mut p = Pincel { commands: &mut commands, taller: &mut taller, mats: &mut mats, azar: &mut azar, destellos: opciones.destellos };
    for (a, tf, an, piel) in &mut q {
        if !a.vivo() {
            continue;
        }
        let d = &a.dones;
        let tinte = if a.quema.0 > 0.0 {
            Some(LinearRgba::rgb(1.0, 0.22, 0.03))
        } else if a.frio > 0.0 {
            Some(LinearRgba::rgb(0.08, 0.4, 1.0))
        } else if d.furia > 0.0 {
            Some(LinearRgba::rgb(0.9, 0.12, 0.03))
        } else {
            None
        };
        if let (Some(c), Some(mut piel)) = (tinte, piel)
            && piel.destello < 0.55
        {
            (piel.destello, piel.color) = (0.55, c);
        }
        if !toca {
            continue;
        }
        let cuerpo = |az: &mut Azar| tf.translation + Vec3::new(az.rango(-0.4, 0.4), az.rango(0.3, 1.7), az.rango(-0.4, 0.4));
        if a.quema.0 > 0.0 {
            let en = cuerpo(p.azar);
            p.chispas(en, Vec3::Y * 1.6, 2, 2.6, 0.1, [1.0, 0.32, 0.05]);
        }
        if a.frio > 0.0 {
            let en = cuerpo(p.azar);
            p.chispas(en, Vec3::NEG_Y * 0.3, 1, 1.0, 0.09, [0.45, 0.85, 1.0]);
        }
        if a.bando != Bando::Heroe {
            continue;
        }
        if d.furia > 0.0 {
            let en = cuerpo(p.azar);
            p.chispas(en, Vec3::Y * 2.0, 2, 3.0, 0.08, [1.0, 0.2, 0.05]);
        }
        if d.cometa > 0 && matches!(a.estado, Estado::Deslizar { .. }) {
            p.chispas(tf.translation + Vec3::Y * 0.4, -a.vel * 0.12, 7, 3.0, 0.13, [0.95, 0.3, 0.9]);
            p.onda(tf.translation + Vec3::Y * 0.1, 0.9, 0.2, 0.35, [0.95, 0.3, 0.9], 0.5, true, plano());
        }
        if d.alas > 0 && a.saltos > 0 && a.vy > 0.0 {
            p.chispas(tf.translation, Vec3::NEG_Y * 0.6, 2, 1.4, 0.1, [0.75, 0.92, 1.0]);
        }
        let Some(an) = an else { continue };
        if let Some((arma, _)) = a.arma {
            // El elemento recorre la hoja.
            let c = arma.elemento().color();
            for mano in [an.mano, an.mano_izq.filter(|_| arma == Arma::Dagas)].into_iter().flatten() {
                let Ok(g) = manos.get(mano) else { continue };
                let en = g.transform_point(Vec3::Y * p.azar.rango(0.3, arma.estilo().filo.max(1.1)));
                p.chispas(en, Vec3::Y * 0.8, 1, 1.4, 0.075, c);
            }
            continue;
        }
        for mano in [an.mano, an.mano_izq].into_iter().flatten() {
            let Ok(g) = manos.get(mano) else { continue };
            let en = g.translation();
            for (n, color, sube, prob) in [(d.fuego, [1.0, 0.32, 0.05], 1.3, 0.75), (d.trueno, [1.0, 0.9, 0.35], 0.0, 0.25), (d.hielo, [0.45, 0.85, 1.0], -0.5, 0.35)] {
                if n > 0 && p.azar.prob(prob) {
                    p.chispas(en, Vec3::Y * sube, 1, 1.6, 0.075, color);
                }
            }
        }
    }
}

/// El escudo lunar se ve mientras está listo.
fn burbuja(
    time: Res<Time>,
    mut commands: Commands,
    iconos: Res<Iconos>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    heroes: Query<(&Actor, &Transform, &De), Without<Burbuja>>,
    mut q: Query<(Entity, &Burbuja, &mut Transform)>,
) {
    for (a, tf, de) in &heroes {
        let listo = a.dones.escudo > 0 && a.dones.t_escudo <= 0.0 && a.vivo();
        match q.iter_mut().find(|b| b.1.0 == de.0) {
            Some((e, ..)) if !listo => commands.entity(e).despawn(),
            Some((_, _, mut t)) => {
                t.translation = tf.translation + Vec3::Y * 0.95;
                t.scale = Vec3::new(1.05, 1.2, 1.05) * (1.0 + 0.02 * (time.elapsed_secs() * 3.0).sin());
            }
            None if listo => {
                let mat = mats.add(brillante([0.3, 0.45, 1.0], 0.5, 0.16));
                commands.spawn((Mesh3d(iconos.burbuja.clone()), MeshMaterial3d(mat), Transform::from_translation(tf.translation + Vec3::Y * 0.95), NotShadowCaster, Burbuja(de.0), DePartida));
            }
            None => {}
        }
    }
}

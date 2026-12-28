//! Carga los modelos, los viste y elige qué clip toca según el estado del actor.

use bevy::animation::RepeatAnimation;
use bevy::gltf::Gltf;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use std::time::Duration;

use crate::actor::*;
use crate::compas::Compas;
use crate::datos::*;
use crate::partida::Pantalla;

type Grafo = (Handle<AnimationGraph>, HashMap<String, AnimationNodeIndex>);

#[derive(Resource, Default)]
pub struct Modelos {
    gltfs: HashMap<&'static str, Handle<Gltf>>,
    grafos: HashMap<&'static str, Grafo>,
    armas: HashMap<&'static str, Handle<Scene>>,
    /// Decorado que también debe estar listo antes del menú.
    pub cripta: Vec<Handle<Scene>>,
}

/// Raíz visual, hija del actor.
#[derive(Component)]
pub struct Cuerpo;

#[derive(Component)]
pub struct Animado {
    reproductor: Entity,
    clip: &'static str,
    serie: u32,
    /// Mano que lleva el arma principal.
    pub mano: Option<Entity>,
    pub mano_izq: Option<Entity>,
}

/// Materiales propios del actor, para que destelle él solo.
#[derive(Component)]
pub struct Piel {
    materiales: Vec<(Handle<StandardMaterial>, LinearRgba)>,
    pub destello: f32,
    pub color: LinearRgba,
    encendido: bool,
}

pub struct AnimacionPlugin;

impl Plugin for AnimacionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Modelos>()
            .add_systems(Startup, cargar)
            .add_systems(Update, esperar_carga.run_if(in_state(Pantalla::Carga)))
            .add_systems(PostUpdate, (vestir, conectar, animar, destellar, bailar, hundir).chain().before(bevy::app::AnimationSystems));
    }
}

fn cargar(mut m: ResMut<Modelos>, assets: Res<AssetServer>) {
    for c in TODAS {
        let f = c.ficha();
        m.gltfs.entry(f.modelo).or_insert_with(|| assets.load(f.modelo));
        for (_, arma) in f.armas {
            m.armas.entry(arma).or_insert_with(|| assets.load(GltfAssetLabel::Scene(0).from_asset(*arma)));
        }
    }
}

fn esperar_carga(
    mut m: ResMut<Modelos>,
    assets: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    mut grafos: ResMut<Assets<AnimationGraph>>,
    mut sig: ResMut<NextState<Pantalla>>,
) {
    let listo = m.gltfs.values().all(|h| assets.is_loaded_with_dependencies(h))
        && m.armas.values().chain(&m.cripta).all(|h| assets.is_loaded_with_dependencies(h));
    if !listo {
        return;
    }
    let mut nuevos = HashMap::default();
    for (&ruta, h) in &m.gltfs {
        let Some(g) = gltfs.get(h) else { return };
        let mut grafo = AnimationGraph::new();
        let raiz = grafo.root;
        let nodos = g
            .named_animations
            .iter()
            .map(|(n, clip)| (n.to_string(), grafo.add_clip(clip.clone(), 1.0, raiz)))
            .collect();
        nuevos.insert(ruta, (grafos.add(grafo), nodos));
    }
    m.grafos = nuevos;
    sig.set(Pantalla::Menu);
}

fn vestir(mut commands: Commands, m: Res<Modelos>, gltfs: Res<Assets<Gltf>>, nuevos: Query<(Entity, &Actor), Added<Actor>>) {
    for (e, a) in &nuevos {
        let f = a.clase.ficha();
        let Some(g) = m.gltfs.get(f.modelo).and_then(|h| gltfs.get(h)) else { continue };
        commands.entity(e).with_child((
            SceneRoot(g.scenes[0].clone()),
            Transform::from_scale(Vec3::splat(f.escala)),
            Cuerpo,
        ));
    }
}

#[allow(clippy::too_many_arguments)]
fn conectar(
    mut commands: Commands,
    m: Res<Modelos>,
    nuevos: Query<Entity, Added<AnimationPlayer>>,
    padres: Query<&ChildOf>,
    hijos: Query<&Children>,
    nombres: Query<&Name>,
    actores: Query<&Actor>,
    pieles: Query<&MeshMaterial3d<StandardMaterial>>,
    mut materiales: ResMut<Assets<StandardMaterial>>,
) {
    for jugador in &nuevos {
        let Some((dueno, actor)) = padres.iter_ancestors(jugador).find_map(|p| actores.get(p).ok().map(|a| (p, a))) else {
            continue;
        };
        let f = actor.clase.ficha();
        let Some((grafo, _)) = m.grafos.get(f.modelo) else { continue };
        commands.entity(jugador).insert((AnimationGraphHandle(grafo.clone()), AnimationTransitions::new()));

        let (mut der, mut izq) = (None, None);
        let mut copias: HashMap<AssetId<StandardMaterial>, Handle<StandardMaterial>> = HashMap::default();
        let mut propios = Vec::new();
        for e in hijos.iter_descendants(dueno) {
            if let Ok(n) = nombres.get(e) {
                let n = n.as_str();
                if f.oculta.contains(&n) {
                    commands.entity(e).insert(Visibility::Hidden);
                }
                match n {
                    "handslot.r" => der = Some(e),
                    "handslot.l" => izq = Some(e),
                    _ => {}
                }
                for (mano, arma) in f.armas {
                    if n == *mano {
                        commands.entity(e).with_child(SceneRoot(m.armas[arma].clone()));
                    }
                }
            }
            if let Ok(mat) = pieles.get(e) {
                let id = mat.0.id();
                let copia = copias.entry(id).or_insert_with(|| {
                    let mut nuevo = materiales.get(id).cloned().unwrap_or_default();
                    if nuevo.emissive != LinearRgba::BLACK {
                        // Los ojos de los esqueletos brillan con el color de su clase.
                        let c = f.color;
                        nuevo.emissive = LinearRgba::rgb(c[0], c[1], c[2]) * 14.0;
                    }
                    nuevo.perceptual_roughness = 0.75;
                    let emision = nuevo.emissive;
                    let h = materiales.add(nuevo);
                    propios.push((h.clone(), emision));
                    h
                });
                commands.entity(e).insert(MeshMaterial3d(copia.clone()));
            }
        }
        commands.entity(dueno).insert((
            Animado { reproductor: jugador, clip: "", serie: u32::MAX, mano: der, mano_izq: izq },
            Piel { materiales: propios, destello: 0.0, color: LinearRgba::WHITE, encendido: false },
        ));
    }
}

struct Clip {
    nombre: &'static str,
    vel: f32,
    bucle: bool,
    mezcla: f32,
}

fn elegir(a: &Actor) -> Clip {
    let f = a.clase.ficha();
    let clip = |nombre, vel, bucle, mezcla| Clip { nombre, vel, bucle, mezcla };
    match a.estado {
        Estado::Aparecer => clip("Spawn_Ground_Skeletons", 2.4 * a.tempo, false, 0.0),
        Estado::Libre => {
            let v = a.vel.with_y(0.0);
            let rapidez = v.length();
            if rapidez < 0.6 {
                return clip(f.quieto, 1.0, true, 0.18);
            }
            let frente = direccion(a.giro);
            let (adelante, lado) = (v.dot(frente) / rapidez, v.dot(Vec3::Y.cross(frente)) / rapidez);
            let k = (rapidez / 5.4 / f.escala).max(0.45);
            if adelante > 0.55 {
                if rapidez < 2.4 * f.escala {
                    clip("Walking_A", rapidez / 2.0 / f.escala, true, 0.15)
                } else {
                    clip("Running_A", k, true, 0.12)
                }
            } else if adelante < -0.55 {
                clip("Walking_Backwards", (rapidez / 2.2).min(2.2), true, 0.15)
            } else if lado > 0.0 {
                clip("Running_Strafe_Left", k, true, 0.15)
            } else {
                clip("Running_Strafe_Right", k, true, 0.15)
            }
        }
        Estado::Ataque { atq, .. } => clip(atq.anim, atq.vel * a.tempo, false, 0.07),
        Estado::Esquivar { dir } => {
            let frente = direccion(a.giro);
            let (adelante, lado) = (dir.dot(frente), dir.dot(Vec3::Y.cross(frente)));
            let nombre = if adelante > 0.6 {
                "Dodge_Forward"
            } else if adelante < -0.6 {
                "Dodge_Backward"
            } else if lado > 0.0 {
                "Dodge_Left"
            } else {
                "Dodge_Right"
            };
            clip(nombre, 0.4 / DURA_ESQUIVA, false, 0.04)
        }
        Estado::Bloqueo => clip("Blocking", 1.0, true, 0.08),
        Estado::Golpeado { dura } => {
            if dura > 0.85 {
                clip("Hit_B", 0.87 / dura, false, 0.05)
            } else {
                clip("Hit_A", 1.25, false, 0.04)
            }
        }
        Estado::Muerto if a.clase.es_esqueleto() => clip("Death_C_Skeletons", 1.3, false, 0.06),
        Estado::Muerto => clip("Death_B", 1.4, false, 0.08),
        Estado::Victoria => clip("Cheer", 1.0, true, 0.2),
    }
}

fn animar(
    m: Res<Modelos>,
    mut actores: Query<(&Actor, &mut Animado)>,
    mut jugadores: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
) {
    for (a, mut an) in &mut actores {
        let Ok((mut player, mut trans)) = jugadores.get_mut(an.reproductor) else { continue };
        let c = elegir(a);
        let nodo = m.grafos.get(a.clase.ficha().modelo).and_then(|(_, n)| n.get(c.nombre)).copied();
        let Some(nodo) = nodo else { continue };
        let reinicia = !c.bucle && an.serie != a.serie;
        if c.nombre != an.clip || reinicia {
            let activa = trans.play(&mut player, nodo, Duration::from_secs_f32(c.mezcla));
            activa.set_repeat(if c.bucle { RepeatAnimation::Forever } else { RepeatAnimation::Never });
            if reinicia {
                // Los golpes a ritmo empiezan a mitad de la preparación.
                activa.seek_to(if matches!(a.estado, Estado::Ataque { .. }) { a.t } else { 0.0 });
            }
            an.clip = c.nombre;
        }
        an.serie = a.serie;
        if let Some(activa) = player.animation_mut(nodo) {
            activa.set_speed(c.vel);
        }
    }
}

fn destellar(time: Res<Time<Real>>, mut q: Query<&mut Piel>, mut materiales: ResMut<Assets<StandardMaterial>>) {
    for mut p in &mut q {
        if p.destello <= 0.0 && !p.encendido {
            continue;
        }
        p.destello = (p.destello - time.delta_secs() * 6.0).max(0.0);
        p.encendido = p.destello > 0.0;
        for (h, base) in &p.materiales {
            if let Some(mat) = materiales.get_mut(h) {
                mat.emissive = *base + p.color * (p.destello * p.destello);
            }
        }
    }
}

/// Todos se mueven con la música: se agachan en cada golpe y los enemigos que
/// caminan avanzan a saltos, tocando el suelo a tiempo.
fn bailar(compas: Res<Compas>, actores: Query<(&Actor, &Children)>, mut cuerpos: Query<&mut Transform, With<Cuerpo>>) {
    let fase = compas.pos.rem_euclid(1.0) as f32;
    for (a, hijos) in &actores {
        let suelto = matches!(a.estado, Estado::Libre | Estado::Bloqueo) && compas.activo();
        let enemigo = a.bando == Bando::Enemigo;
        let hunde = if suelto { compas.latido() * if enemigo { 0.09 } else { 0.035 } } else { 0.0 };
        let salto = if suelto && enemigo && a.vel.length() > 0.5 { 0.2 * (fase * std::f32::consts::PI).sin() } else { 0.0 };
        let e = a.clase.ficha().escala;
        for h in hijos {
            if let Ok(mut tf) = cuerpos.get_mut(*h) {
                tf.scale = Vec3::new(e * (1.0 + hunde * 0.5), e * (1.0 - hunde), e * (1.0 + hunde * 0.5));
                tf.translation.y = salto * e;
            }
        }
    }
}

/// Los enemigos caídos se hunden antes de desaparecer.
fn hundir(actores: Query<(&Actor, &Children)>, mut cuerpos: Query<&mut Transform, With<Cuerpo>>) {
    for (a, hijos) in &actores {
        if a.estado != Estado::Muerto || a.bando == Bando::Heroe || a.t < 2.2 {
            continue;
        }
        for h in hijos {
            if let Ok(mut tf) = cuerpos.get_mut(*h) {
                tf.translation.y = -(a.t - 2.2) * 1.2;
            }
        }
    }
}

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
use crate::registro::Opciones;

/// Segundos que se congelan los dos al parar un golpe, y quien pierde la guardia.
const FRENO_PARRY: f32 = 0.13;
const FRENO_GUARDIA: f32 = 0.1;
/// Lo más que el cuerpo se queda atrás de su sitio real durante el freno.
const ARRASTRE_MAX: f32 = 0.5;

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
#[derive(Component, Default)]
pub struct Cuerpo {
    /// Inclinación suavizada y giro del cuadro anterior.
    inclina: Vec2,
    giro: f32,
}

#[derive(Component)]
pub struct Animado {
    reproductor: Entity,
    clip: &'static str,
    serie: u32,
    /// Mano que lleva el arma principal.
    pub mano: Option<Entity>,
    pub mano_izq: Option<Entity>,
    /// Pie derecho, el que da las patadas.
    pub pie: Option<Entity>,
    /// Arma recogida que se ve en las manos y las suyas, que se guardan.
    arma: Option<Arma>,
    recogidas: Vec<Entity>,
    propias: Vec<Entity>,
    /// Segundos que le quedan congelado tras un impacto.
    freno: f32,
    /// Lo que duraba al empezar: el temblor se apaga con él.
    freno_total: f32,
    /// Lugar donde recibió el golpe: el cuerpo aguanta ahí y luego sale despedido.
    ancla: Option<Vec3>,
    arrastre: Vec3,
}

impl Animado {
    fn detener(&mut self, dura: f32) {
        if dura > self.freno {
            (self.freno, self.freno_total) = (dura, dura);
        }
    }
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
            .add_systems(PostUpdate, (ondear, rodar).before(TransformSystems::Propagate))
            .add_systems(PostUpdate, (vestir, conectar, armar, frenar, animar, destellar, bailar, aguantar, hundir).chain().before(bevy::app::AnimationSystems));
    }
}

fn cargar(mut m: ResMut<Modelos>, assets: Res<AssetServer>) {
    for a in Arma::TODAS {
        m.armas.insert(a.modelo(), assets.load(GltfAssetLabel::Scene(0).from_asset(a.modelo())));
    }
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
    mut clips: ResMut<Assets<AnimationClip>>,
    mut sig: ResMut<NextState<Pantalla>>,
) {
    let listo = m.gltfs.values().all(|h| assets.is_loaded_with_dependencies(h))
        && m.armas.values().chain(&m.cripta).all(|h| assets.is_loaded_with_dependencies(h));
    if !listo {
        return;
    }
    let mut nuevos = HashMap::default();
    let propios: Vec<_> = crate::gestos::clips().into_iter().map(|(n, c)| (n, clips.add(c))).collect();
    for (&ruta, h) in &m.gltfs {
        let Some(g) = gltfs.get(h) else { return };
        let mut grafo = AnimationGraph::new();
        let raiz = grafo.root;
        let nodos = g
            .named_animations
            .iter()
            .map(|(n, clip)| (n.to_string(), clip))
            .chain(propios.iter().map(|(n, clip)| (n.to_string(), clip)))
            .map(|(n, clip)| (n, grafo.add_clip(clip.clone(), 1.0, raiz)))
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
            Cuerpo::default(),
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
    lugares: Query<&Transform>,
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

        let (mut der, mut izq, mut pie) = (None, None, None);
        let mut copias: HashMap<AssetId<StandardMaterial>, Handle<StandardMaterial>> = HashMap::default();
        let mut propios = Vec::new();
        for e in hijos.iter_descendants(dueno) {
            if let Ok(n) = nombres.get(e) {
                let n = n.as_str();
                if f.oculta.contains(&n) {
                    commands.entity(e).insert(Visibility::Hidden);
                }
                if n.starts_with("Cola")
                    && let Ok(t) = lugares.get(e)
                {
                    let tramo = n.trim_start_matches(|c: char| !c.is_ascii_digit()).parse().unwrap_or(0);
                    let fase = n.as_bytes()[4] as f32 * 1.7;
                    commands.entity(e).insert(Tela { dueno, reposo: t.rotation, tramo, fase, angulo: Vec2::ZERO, vel: Vec2::ZERO });
                }
                if n == "Halo" {
                    commands.entity(e).insert(Halo);
                }
                match n {
                    "handslot.r" => der = Some(e),
                    "handslot.l" => izq = Some(e),
                    "toes.r" => pie = Some(e),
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
        let propias = [der, izq]
            .into_iter()
            .flatten()
            .filter_map(|m| hijos.get(m).ok())
            .flatten()
            .filter(|e| nombres.get(**e).is_ok_and(|n| !f.oculta.contains(&n.as_str())))
            .copied()
            .collect();
        commands.entity(dueno).insert((
            Animado { reproductor: jugador, clip: "", serie: u32::MAX, mano: der, mano_izq: izq, pie, arma: None, recogidas: Vec::new(), propias, freno: 0.0, freno_total: 0.0, ancla: None, arrastre: Vec3::ZERO },
            Piel { materiales: propios, destello: 0.0, color: LinearRgba::WHITE, encendido: false },
        ));
    }
}

/// Rueda de esquirlas a la espalda del nigromante.
#[derive(Component)]
struct Halo;

fn rodar(time: Res<Time>, mut q: Query<&mut Transform, With<Halo>>) {
    for mut tf in &mut q {
        tf.rotate_local_z(time.delta_secs() * 0.7);
    }
}

/// Tramo de una tela que cuelga: pañuelo, cinta o capa.
#[derive(Component)]
struct Tela {
    dueno: Entity,
    reposo: Quat,
    tramo: u8,
    fase: f32,
    /// Cuánto se levanta (x) y se ladea (y), con su velocidad.
    angulo: Vec2,
    vel: Vec2,
}

/// La tela se queda atrás al correr, sube al caer y no para quieta del todo.
fn ondear(time: Res<Time>, actores: Query<(&Actor, &Transform), Without<Tela>>, mut q: Query<(&mut Tela, &mut Transform)>) {
    let dt = time.delta_secs().min(0.03);
    let t = time.elapsed_secs();
    for (mut c, mut tf) in &mut q {
        let Ok((a, cuerpo)) = actores.get(c.dueno) else { continue };
        let v = cuerpo.rotation.inverse() * a.vel;
        let rapido = (a.vel.length() / 9.0).min(1.0);
        let onda = t * (2.2 + 7.0 * rapido) - c.tramo as f32 * 0.9 + c.fase;
        let agita = 0.05 + 0.13 * rapido;
        // El primer tramo se levanta; los demás solo siguen la curva.
        let peso = if c.tramo == 0 { 1.0 } else { 0.22 };
        let meta = Vec2::new(
            (v.z.clamp(-1.0, 12.0) * 0.085 - v.y.clamp(-10.0, 10.0) * 0.06).clamp(-0.25, 1.15) * peso + onda.sin() * agita,
            (v.x * -0.05).clamp(-0.5, 0.5) * peso + (onda * 0.7).cos() * agita,
        );
        let fuerza = (meta - c.angulo) * 110.0 - c.vel * 13.0;
        c.vel += fuerza * dt;
        let paso = c.vel * dt;
        c.angulo += paso;
        tf.rotation = c.reposo * Quat::from_euler(EulerRot::XYZ, c.angulo.x, 0.0, c.angulo.y);
    }
}

impl Modelos {
    pub fn arma(&self, a: Arma) -> Handle<Scene> {
        self.armas[a.modelo()].clone()
    }
}

/// Pone en las manos el arma recogida y esconde las propias mientras dure.
fn armar(mut commands: Commands, m: Res<Modelos>, mut q: Query<(&Actor, &mut Animado)>) {
    for (a, mut an) in &mut q {
        let arma = a.arma.map(|x| x.0);
        if an.arma == arma {
            continue;
        }
        an.arma = arma;
        for e in std::mem::take(&mut an.recogidas) {
            commands.entity(e).try_despawn();
        }
        for e in &an.propias {
            commands.entity(*e).insert(if arma.is_some() { Visibility::Hidden } else { Visibility::Inherited });
        }
        let Some(arma) = arma else { continue };
        let izquierda = an.mano_izq.filter(|_| arma == Arma::Dagas);
        for (mano, vuelta) in [(an.mano, std::f32::consts::PI), (izquierda, 0.0)] {
            let Some(mano) = mano else { continue };
            let e = commands.spawn((SceneRoot(m.arma(arma)), Transform::from_xyz(0.0, 0.03, 0.0).with_rotation(Quat::from_rotation_y(vuelta)), ChildOf(mano))).id();
            an.recogidas.push(e);
        }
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
        Estado::Libre | Estado::Esquivar { .. } if a.pirueta.1 > 0.0 => clip(a.pirueta.0, 1.05, false, 0.04),
        Estado::Aparecer => clip("Spawn_Ground_Skeletons", 2.4 * a.tempo, false, 0.0),
        Estado::Libre if a.en_aire() => {
            if a.vy > 2.0 { clip("Jump_Start", 1.7, false, 0.05) } else { clip("Jump_Idle", 1.0, true, 0.12) }
        }
        Estado::Libre => {
            let v = a.vel.with_y(0.0);
            let rapidez = v.length();
            if rapidez < 0.6 {
                return clip(a.estilo().quieto, 1.0, true, 0.18);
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
        Estado::Deslizar { .. } => clip("Deslizar", 1.0, false, 0.06),
        Estado::Bloqueo => clip(if a.a_puno() { "Cubrirse" } else { "Blocking" }, 1.0, true, 0.08),
        Estado::Golpeado { dura } => {
            if dura >= 0.8 {
                // Parry o guardia rota: se queda vendido todo el aturdimiento.
                clip("Hit_B", (0.87 - pico("Hit_B")) / dura, false, 0.03)
            } else if dura >= 0.45 && !a.en_aire() {
                // Golpe fuerte o final de combo.
                clip("Hit_B", 1.5, false, 0.03)
            } else {
                clip("Hit_A", 1.25, false, 0.04)
            }
        }
        Estado::Muerto if a.clase.es_esqueleto() => clip("Death_C_Skeletons", 1.3, false, 0.06),
        Estado::Muerto => clip("Death_B", 1.4, false, 0.08),
        Estado::Victoria => clip("Cheer", 1.0, true, 0.2),
    }
}

/// Segundo del clip en que el cuerpo está más doblado por el golpe.
fn pico(clip: &str) -> f32 {
    match clip {
        "Hit_A" => 0.07,
        "Hit_B" => 0.17,
        _ => 0.0,
    }
}

/// Segundos de freno de un golpe. Los de varias pasadas frenan poco para no atascarse.
fn peso(dano: f32, pasadas: u8) -> f32 {
    let dura = (0.035 + dano * 0.0011).min(0.12);
    if pasadas > 2 { dura.min(0.03) } else { dura }
}

/// El ataque cuerpo a cuerpo que está conectando ahora; un disparo no frena a quien lo lanzó.
fn conecta(a: &Actor) -> Option<&'static Ataque> {
    match a.estado {
        Estado::Ataque { atq, .. } if a.t >= atq.desde && matches!(atq.efecto, Efecto::Tajo | Efecto::Sombra | Efecto::Onda) => Some(atq),
        _ => None,
    }
}

/// Al acertar, quien pega y quien recibe se congelan unas centésimas: el golpe pesa
/// sin parar el juego ni la música.
fn frenar(mut sucesos: MessageReader<Suceso>, mut q: Query<(Entity, &Actor, &Transform, &mut Animado)>) {
    for s in sucesos.read() {
        match *s {
            Suceso::Impacto { victima, dano, atacante, .. } => {
                let atq = q.get(atacante).ok().and_then(|(_, a, ..)| conecta(a));
                let dura = peso(dano, atq.map_or(1, |x| x.pasadas));
                if let Ok((_, _, tf, mut an)) = q.get_mut(victima) {
                    an.detener(dura);
                    an.ancla = Some(tf.translation + an.arrastre);
                }
                if atq.is_some()
                    && let Ok((.., mut an)) = q.get_mut(atacante)
                {
                    an.detener(dura);
                }
            }
            // Estos sucesos no dicen quiénes son: se buscan por lo que acaba de pasarles.
            Suceso::Parada { pos, .. } => {
                detener_cercano(&mut q, pos, FRENO_PARRY, |a| a.estado == Estado::Bloqueo);
                detener_cercano(&mut q, pos, FRENO_PARRY, aturdido_ahora);
            }
            Suceso::GuardiaRota { pos } => detener_cercano(&mut q, pos, FRENO_GUARDIA, aturdido_ahora),
            _ => {}
        }
    }
}

fn aturdido_ahora(a: &Actor) -> bool {
    matches!(a.estado, Estado::Golpeado { dura } if dura >= 0.8 && a.t < 0.1)
}

fn detener_cercano(q: &mut Query<(Entity, &Actor, &Transform, &mut Animado)>, pos: Vec3, dura: f32, vale: impl Fn(&Actor) -> bool) {
    let lejos = |tf: &Transform| (tf.translation - pos).with_y(0.0).length();
    let cual = q
        .iter()
        .filter(|(_, a, tf, _)| vale(a) && lejos(tf) < 5.5)
        .min_by(|x, y| lejos(x.2).total_cmp(&lejos(y.2)))
        .map(|x| x.0);
    if let Some((.., mut an)) = cual.and_then(|e| q.get_mut(e).ok()) {
        an.detener(dura);
    }
}

/// Durante el freno el cuerpo golpeado tiembla donde recibió el golpe; al soltarse
/// alcanza a su posición real, que nunca dejó de moverse.
fn aguantar(real: Res<Time<Real>>, opciones: Res<Opciones>, mut actores: Query<(&Actor, &Transform, &mut Animado, &Children)>, mut cuerpos: Query<&mut Transform, (With<Cuerpo>, Without<Actor>)>) {
    let dt = real.delta_secs();
    for (a, tf, mut an, hijos) in &mut actores {
        let mut tiembla = Vec3::ZERO;
        if let Some(ancla) = an.ancla.filter(|_| an.freno > 0.0) {
            an.arrastre = (ancla - tf.translation).with_y(0.0).clamp_length_max(ARRASTRE_MAX);
            let eje = a.vel.with_y(0.0).normalize_or(direccion(a.giro));
            let fuerza = 0.07 * opciones.temblor as f32 * 0.5 * (an.freno / an.freno_total);
            tiembla = eje * (an.freno * 190.0).sin() * fuerza;
        } else {
            an.ancla = None;
            an.arrastre *= (-dt * 22.0).exp();
        }
        let local = tf.rotation.inverse() * (an.arrastre + tiembla);
        for h in hijos {
            if let Ok(mut c) = cuerpos.get_mut(*h) {
                (c.translation.x, c.translation.z) = (local.x, local.z);
            }
        }
    }
}

fn animar(
    // Tiempo real: sin música el juego ya se pausa en el golpe y las dos pausas se sumarían.
    real: Res<Time<Real>>,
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
                // Quien recibe un golpe aparece ya doblado: es la pose que se congela.
                activa.seek_to(if matches!(a.estado, Estado::Ataque { .. }) { a.t } else { pico(c.nombre) });
            }
            an.clip = c.nombre;
        }
        an.serie = a.serie;
        an.freno -= real.delta_secs();
        if let Some(activa) = player.animation_mut(nodo) {
            let ataca = matches!(a.estado, Estado::Ataque { .. });
            // Tras el freno, el clip alcanza al golpe en vez de quedarse atrás.
            let prisa = if ataca { (1.0 + (a.t - activa.seek_time()) * 9.0).clamp(0.5, 3.0) } else { 1.0 };
            let vel = if an.freno > 0.0 { 0.03 } else { c.vel * prisa };
            activa.set_speed(vel);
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

/// Cuánto se echa el cuerpo adelante y a un lado, y con qué rapidez llega.
fn inclinar(a: &Actor, vuelta: f32) -> (Vec2, f32) {
    let local = Quat::from_rotation_y(-a.giro) * a.vel.with_y(0.0);
    match a.estado {
        // Se dobla hacia donde lo manda el golpe, y más cuanto más fuerte.
        Estado::Golpeado { dura } => {
            let k = if a.en_aire() { 0.9 } else { (if dura >= 0.8 { 0.8 } else { 0.55 }) * (1.0 - a.t / dura).max(0.0) };
            let dir = local.normalize_or_zero() * k * (0.4 + local.length() * 0.1).min(1.0);
            (Vec2::new(dir.z, -dir.x), 30.0)
        }
        Estado::Libre if a.es_jugable() => {
            let corre = (local.length() / 9.0).min(1.3);
            // Al girar corriendo se tumba hacia dentro de la curva.
            let curva = (vuelta * 0.03).clamp(-0.28, 0.28) * corre;
            (Vec2::new(local.z / 9.0 * 0.13, -local.x / 9.0 * 0.13 - curva), 11.0)
        }
        _ => (Vec2::ZERO, 16.0),
    }
}

/// Todos se mueven con la música: se agachan en cada golpe y los enemigos que
/// caminan avanzan a saltos, tocando el suelo a tiempo.
fn bailar(time: Res<Time>, compas: Res<Compas>, actores: Query<(&Actor, &Children)>, mut cuerpos: Query<(&mut Transform, &mut Cuerpo)>) {
    let dt = time.delta_secs().max(1e-4);
    let fase = compas.pos.rem_euclid(1.0) as f32;
    for (a, hijos) in &actores {
        let suelto = matches!(a.estado, Estado::Libre | Estado::Bloqueo) && compas.activo() && !a.en_aire();
        let enemigo = !a.es_jugable();
        let hunde = if suelto { compas.latido() * if enemigo { 0.09 } else { 0.035 } } else { 0.0 };
        let salto = if suelto && enemigo && a.vel.length() > 0.5 { 0.2 * (fase * std::f32::consts::PI).sin() } else { 0.0 };
        let e = a.clase.ficha().escala;
        for h in hijos {
            if let Ok((mut tf, mut c)) = cuerpos.get_mut(*h) {
                // Se estira al subir o caer y se aplasta al aterrizar.
                let hunde = hunde + 0.24 * a.planta * a.planta - (a.vy.abs() * 0.011).min(0.13);
                tf.scale = Vec3::new(e * (1.0 + hunde * 0.5), e * (1.0 - hunde), e * (1.0 + hunde * 0.5));
                let (meta, rapidez) = inclinar(a, (a.giro - c.giro) / dt);
                c.giro = a.giro;
                c.inclina = c.inclina.lerp(meta, 1.0 - (-rapidez * dt).exp());
                tf.rotation = Quat::from_euler(EulerRot::XZY, c.inclina.x, c.inclina.y, 0.0);
                tf.translation.y = if a.en_aire() { 0.0 } else { salto * e };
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

#[cfg(test)]
mod pruebas {
    use super::*;

    fn golpeado(dura: f32) -> Actor {
        let mut a = Actor::new(Clase::Esbirro, Bando::Enemigo);
        a.cambiar(Estado::Golpeado { dura });
        a
    }

    #[test]
    fn cada_golpe_tiene_su_reaccion() {
        let (ligero, fuerte, parry) = (elegir(&golpeado(0.35)), elegir(&golpeado(0.5)), elegir(&golpeado(1.7)));
        assert_eq!((ligero.nombre, fuerte.nombre, parry.nombre), ("Hit_A", "Hit_B", "Hit_B"));
        // El parry se recupera despacio, durante todo el aturdimiento.
        assert!(parry.vel < fuerte.vel * 0.5);
        // El del duelo dura menos, pero es la misma reacción.
        assert!(elegir(&golpeado(0.85)).vel < 1.0);
    }

    #[test]
    fn el_freno_crece_con_el_dano_y_no_atasca_las_rafagas() {
        assert!(peso(20.0, 1) < peso(50.0, 1));
        assert!(peso(1000.0, 1) <= 0.12);
        assert!(peso(1000.0, 8) <= 0.03);
    }

    #[test]
    fn un_disparo_no_frena_a_quien_lo_lanza() {
        for (clase, frena) in [(Clase::Maga, false), (Clase::Caballero, true)] {
            let mut a = Actor::new(clase, Bando::Heroe);
            let atq = &clase.ficha().ligeros[0];
            a.cambiar(Estado::Ataque { atq, paso: 0 });
            assert!(conecta(&a).is_none());
            a.t = atq.desde;
            assert_eq!(conecta(&a).is_some(), frena);
        }
    }
}

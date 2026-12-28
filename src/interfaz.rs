use bevy::ecs::relationship::RelatedSpawnerCommands;
use bevy::prelude::*;
use bevy::state::state_scoped::DespawnOnExit;
use bevy::window::{MonitorSelection, PrimaryWindow, WindowMode};

use crate::actor::*;
use crate::camara::{Camara, Fijado};
use crate::compas::*;
use crate::datos::*;
use crate::efectos::COLOR_RANGO;
use crate::escucha::{Escucha, TOQUES};
use crate::partida::*;

#[derive(Resource)]
struct Fuentes {
    titulo: Handle<Font>,
    texto: Handle<Font>,
}

impl FromWorld for Fuentes {
    fn from_world(mundo: &mut World) -> Self {
        let a = mundo.resource::<AssetServer>();
        Fuentes { titulo: a.load("fuentes/titulo.otf"), texto: a.load("fuentes/texto.otf") }
    }
}

const ROJO: Color = Color::srgb(0.86, 0.20, 0.22);
const HUESO: Color = Color::srgb(0.93, 0.90, 0.82);
const GRIS: Color = Color::srgb(0.62, 0.60, 0.66);
const ORO: Color = Color::srgb(1.0, 0.80, 0.38);
const NOCHE: Color = Color::srgba(0.035, 0.03, 0.06, 0.82);

pub struct InterfazPlugin;

impl Plugin for InterfazPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Eleccion>()
            // Antes de Startup: la pantalla de carga ya las usa.
            .init_resource::<Fuentes>()
            .add_systems(OnEnter(Pantalla::Carga), (pantalla_carga, crear_cancion))
            .add_systems(OnEnter(Pantalla::Menu), entrar_menu)
            .add_systems(OnEnter(Pantalla::Pausa), pantalla_pausa)
            .add_systems(OnEnter(Pantalla::Fin), pantalla_fin)
            .add_systems(OnEnter(Pantalla::Juego), crear_hud)
            .add_systems(
                Update,
                (
                    (navegar, pintar_menu).chain().run_if(in_state(Pantalla::Menu)),
                    navegar_opciones.run_if(in_state(Pantalla::Pausa).or(in_state(Pantalla::Fin))),
                    pausar.run_if(in_state(Pantalla::Juego)),
                    (barras, avisos, anunciar, numeros_nuevos, barras_enemigas, mira).after(Simulacion).run_if(in_state(Pantalla::Juego)),
                    (pista, marcador_ritmo, lista_remates).after(Simulacion).run_if(in_state(Pantalla::Juego)),
                    subir_numeros,
                    cancion,
                    pantalla_completa,
                    ajustar_escala,
                ),
            );
    }
}

fn letra(f: &Handle<Font>, s: impl Into<String>, tam: f32, color: Color) -> impl Bundle {
    (Text::new(s), TextFont { font: f.clone(), font_size: tam, ..default() }, TextColor(color))
}

fn pantalla_carga(mut commands: Commands, f: Res<Fuentes>) {
    commands
        .spawn((
            Node { width: percent(100), height: percent(100), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },
            BackgroundColor(Color::srgb(0.03, 0.025, 0.05)),
            GlobalZIndex(10),
            DespawnOnExit(Pantalla::Carga),
        ))
        .with_child(letra(&f.titulo, "Abriendo la cripta...", 38.0, HUESO));
}

// ---------- Menú ----------

#[derive(Resource)]
struct Eleccion {
    heroe: usize,
    fila: usize,
}

impl Default for Eleccion {
    fn default() -> Self {
        Eleccion { heroe: 0, fila: 0 }
    }
}

#[derive(Component, Clone, Copy)]
struct Opcion(usize);

#[derive(Component)]
struct Heroe(usize);

#[derive(Component)]
enum Dato {
    Nombre,
    Lema,
    Arma,
    Fuerte,
    Especial,
}

const FILAS: [&str; 4] = ["La cripta", "Duelo contra un héroe", "Ver demostración", "Salir"];

fn entrar_menu(
    mut commands: Commands,
    f: Res<Fuentes>,
    viejos: Query<Entity, With<DePartida>>,
    mut e: ResMut<Eleccion>,
    mut fijado: ResMut<Fijado>,
) {
    for v in &viejos {
        commands.entity(v).despawn();
    }
    fijado.0 = None;
    // Obliga a `pintar_menu` a crear al héroe de muestra.
    e.set_changed();
    for (pos, color, fuerza) in [
        (Vec3::new(-1.6, 3.2, 3.4), Color::srgb(1.0, 0.82, 0.62), 420_000.0),
        (Vec3::new(2.6, 2.6, -2.2), Color::srgb(0.45, 0.6, 1.0), 700_000.0),
    ] {
        commands.spawn((
            PointLight { color, intensity: fuerza, range: 12.0, shadows_enabled: false, ..default() },
            Transform::from_translation(pos),
            DespawnOnExit(Pantalla::Menu),
        ));
    }
    commands
        .spawn((
            Node { width: percent(100), height: percent(100), justify_content: JustifyContent::SpaceBetween, flex_direction: FlexDirection::Column, padding: UiRect::axes(px(56), px(24)), ..default() },
            DespawnOnExit(Pantalla::Menu),
        ))
        .with_children(|p| {
            p.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|p| {
                p.spawn((letra(&f.titulo, "DUELO", 92.0, HUESO), TextShadow { offset: Vec2::splat(4.0), color: Color::BLACK }));
                p.spawn(letra(&f.texto, "La cripta del Rey de los Huesos", 25.0, ORO));
            });
            p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(3), width: px(430), ..default() }).with_children(|p| {
                for (i, s) in FILAS.iter().enumerate() {
                    p.spawn((Button, Opcion(i), Node { padding: UiRect::axes(px(18), px(6)), ..default() }, BackgroundColor(Color::NONE)))
                        .with_child(letra(&f.titulo, *s, 28.0, HUESO));
                }
            });
            p.spawn((
                Node { flex_direction: FlexDirection::Column, row_gap: px(4), padding: UiRect::axes(px(20), px(14)), width: px(560), border_radius: BorderRadius::all(px(4)), ..default() },
                BackgroundColor(NOCHE),
            ))
            .with_children(|p| {
                p.spawn(Node { column_gap: px(8), margin: UiRect::bottom(px(8)), ..default() }).with_children(|p| {
                    for (i, h) in HEROES.iter().enumerate() {
                        p.spawn((Button, Heroe(i), Node { padding: UiRect::axes(px(12), px(6)), ..default() }, BackgroundColor(Color::NONE)))
                            .with_child(letra(&f.texto, h.ficha().nombre, 20.0, HUESO));
                    }
                });
                p.spawn((letra(&f.titulo, "", 34.0, HUESO), Dato::Nombre));
                p.spawn((letra(&f.texto, "", 19.0, ORO), Dato::Lema));
                p.spawn((letra(&f.texto, "", 18.0, GRIS), Dato::Arma));
                p.spawn((letra(&f.texto, "", 18.0, GRIS), Dato::Fuerte));
                p.spawn((letra(&f.texto, "", 18.0, GRIS), Dato::Especial));
            });
            p.spawn(letra(&f.texto, "Izquierda y derecha: héroe    Arriba y abajo: modo    Enter o clic: empezar    F11: pantalla completa    M: sonido", 16.0, HUESO));
        });
}

#[allow(clippy::too_many_arguments)]
fn navegar(
    mut commands: Commands,
    teclas: Res<ButtonInput<KeyCode>>,
    mandos: Query<&Gamepad>,
    mut e: ResMut<Eleccion>,
    mut p: ResMut<Partida>,
    opciones: Query<(&Interaction, &Opcion), Changed<Interaction>>,
    heroes: Query<(&Interaction, &Heroe), Changed<Interaction>>,
    mut sig: ResMut<NextState<Pantalla>>,
    mut salir: MessageWriter<AppExit>,
) {
    use KeyCode::*;
    let boton = |b| mandos.iter().any(|m| m.just_pressed(b));
    let der = teclas.any_just_pressed([ArrowRight, KeyD]) || boton(GamepadButton::DPadRight);
    let izq = teclas.any_just_pressed([ArrowLeft, KeyA]) || boton(GamepadButton::DPadLeft);
    let aba = teclas.any_just_pressed([ArrowDown, KeyS]) || boton(GamepadButton::DPadDown);
    let arr = teclas.any_just_pressed([ArrowUp, KeyW]) || boton(GamepadButton::DPadUp);
    if der || izq {
        e.heroe = (e.heroe + if der { 1 } else { 3 }) % 4;
    }
    if aba || arr {
        e.fila = (e.fila + if aba { 1 } else { 3 }) % 4;
    }
    let mut acepta = teclas.any_just_pressed([Enter, NumpadEnter]) || boton(GamepadButton::South);
    for (i, o) in &opciones {
        match i {
            Interaction::Pressed => {
                e.fila = o.0;
                acepta = true;
            }
            Interaction::Hovered => e.fila = o.0,
            Interaction::None => {}
        }
    }
    for (i, h) in &heroes {
        if *i == Interaction::Pressed {
            e.heroe = h.0;
        }
    }
    if !acepta {
        return;
    }
    if e.fila == 3 {
        salir.write(AppExit::Success);
        return;
    }
    p.heroe = HEROES[e.heroe];
    p.modo = if e.fila == 1 { Modo::Duelo } else { Modo::Cripta };
    p.rival = HEROES[(e.heroe + 1 + (p.tiempo * 10.0) as usize % 3) % 4];
    p.automatico = e.fila == 2;
    commands.run_system_cached(empezar);
    sig.set(Pantalla::Juego);
}

#[allow(clippy::type_complexity)]
fn pintar_menu(
    mut commands: Commands,
    e: Res<Eleccion>,
    muestra: Query<(Entity, &Actor), With<DePartida>>,
    mut opciones: Query<(&Opcion, &mut BackgroundColor), Without<Heroe>>,
    mut heroes: Query<(&Heroe, &mut BackgroundColor), Without<Opcion>>,
    mut datos: Query<(&Dato, &mut Text, &mut TextColor)>,
) {
    if !e.is_changed() {
        return;
    }
    let clase = HEROES[e.heroe];
    let f = clase.ficha();
    for (o, mut b) in &mut opciones {
        b.0 = if o.0 == e.fila { ROJO } else { Color::NONE };
    }
    for (h, mut b) in &mut heroes {
        b.0 = if h.0 == e.heroe { ROJO } else { Color::srgba(1.0, 1.0, 1.0, 0.06) };
    }
    for (d, mut t, mut c) in &mut datos {
        t.0 = match d {
            Dato::Nombre => {
                c.0 = Color::linear_rgb(0.4 + f.color[0], 0.4 + f.color[1], 0.4 + f.color[2]);
                f.nombre.into()
            }
            Dato::Lema => f.lema.into(),
            Dato::Arma => format!("{}   Vida {:.0}   Velocidad {:.1}", f.arma, f.vida, f.velocidad),
            Dato::Fuerte => format!("Clic derecho: {}", f.nombre_fuerte),
            Dato::Especial => format!("Q: {}", f.nombre_especial),
        };
    }
    if muestra.iter().any(|(_, a)| a.clase == clase) {
        return;
    }
    for (m, _) in &muestra {
        commands.entity(m).despawn();
    }
    let mut a = Actor::new(clase, Bando::Heroe);
    a.giro = -0.25;
    commands.spawn((a, DePartida, Transform::from_xyz(0.35, 0.0, 0.0).with_rotation(Quat::from_rotation_y(-0.25)), Visibility::default()));
}

// ---------- Pausa y final ----------

#[derive(Resource, Default)]
struct Fila(usize);

fn panel(commands: &mut Commands, f: &Fuentes, estado: Pantalla, titulo: &str, color: Color, lineas: Vec<String>, opciones: [&str; 2]) {
    commands.insert_resource(Fila(0));
    commands
        .spawn((
            Node { width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::Center, row_gap: px(8), ..default() },
            BackgroundColor(Color::srgba(0.02, 0.015, 0.04, 0.72)),
            GlobalZIndex(5),
            DespawnOnExit(estado),
        ))
        .with_children(|p| {
            p.spawn((letra(&f.titulo, titulo, 92.0, color), TextShadow { offset: Vec2::splat(4.0), color: Color::BLACK }));
            for l in lineas {
                p.spawn(letra(&f.texto, l, 23.0, HUESO));
            }
            p.spawn(Node { height: px(18), ..default() });
            for (i, s) in opciones.iter().enumerate() {
                p.spawn((
                    Button,
                    Opcion(i),
                    Node { padding: UiRect::axes(px(26), px(9)), width: px(330), justify_content: JustifyContent::Center, ..default() },
                    BackgroundColor(Color::NONE),
                ))
                .with_child(letra(&f.titulo, *s, 32.0, HUESO));
            }
        });
}

fn pantalla_pausa(mut commands: Commands, f: Res<Fuentes>) {
    let l = [
        "WASD moverse    Ratón o flechas: cámara    Tab fijar enemigo",
        "Clic izquierdo o J: combo    Clic derecho o K: golpe fuerte    Q: especial",
        "Espacio: esquivar    Mayús: bloquear    Bloquea justo a tiempo para una parada",
        "Pega cuando el aro se cierre sobre ti: a ritmo haces más daño",
        "Música: P pausa, N siguiente, B anterior    ¿No coincide? Toca T ocho veces al compás",
    ];
    panel(&mut commands, &f, Pantalla::Pausa, "Pausa", HUESO, l.map(String::from).into(), ["Continuar", "Salir al menú"]);
}

fn pantalla_fin(mut commands: Commands, f: Res<Fuentes>, p: Res<Partida>, compas: Res<Compas>) {
    let (t, c) = if p.victoria { ("Victoria", ORO) } else { ("Has caído", ROJO) };
    let mut l = vec![format!("Tiempo {}:{:02}    Mejor combo {}", p.tiempo as u32 / 60, p.tiempo as u32 % 60, p.combo_max)];
    if compas.racha_max > 0 {
        l.push(format!("Mejor racha a ritmo {}    Notas perfectas {}", compas.racha_max, compas.perfectos));
    }
    if p.modo == Modo::Cripta {
        l.push(format!("Oleada {} de {}    Enemigos vencidos {}", p.oleada, p.total_oleadas(), p.bajas));
    }
    panel(&mut commands, &f, Pantalla::Fin, t, c, l, ["Otra vez", "Salir al menú"]);
}

#[allow(clippy::too_many_arguments)]
fn navegar_opciones(
    mut commands: Commands,
    teclas: Res<ButtonInput<KeyCode>>,
    mandos: Query<&Gamepad>,
    pantalla: Res<State<Pantalla>>,
    mut fila: ResMut<Fila>,
    mut q: Query<(Ref<Interaction>, &Opcion, &mut BackgroundColor)>,
    mut sig: ResMut<NextState<Pantalla>>,
) {
    use KeyCode::*;
    let boton = |b| mandos.iter().any(|m| m.just_pressed(b));
    if teclas.any_just_pressed([ArrowUp, ArrowDown, KeyW, KeyS]) || boton(GamepadButton::DPadUp) || boton(GamepadButton::DPadDown) {
        fila.0 = 1 - fila.0;
    }
    let mut acepta = teclas.any_just_pressed([Enter, NumpadEnter]) || boton(GamepadButton::South);
    for (i, o, _) in &q {
        if i.is_changed() && *i != Interaction::None {
            fila.0 = o.0;
            acepta |= *i == Interaction::Pressed;
        }
    }
    for (_, o, mut b) in &mut q {
        b.0 = if o.0 == fila.0 { ROJO } else { Color::NONE };
    }
    let pausa = *pantalla.get() == Pantalla::Pausa;
    if pausa && (teclas.just_pressed(Escape) || boton(GamepadButton::Start)) {
        sig.set(Pantalla::Juego);
    } else if acepta && fila.0 == 1 {
        sig.set(Pantalla::Menu);
    } else if acepta {
        if !pausa {
            commands.run_system_cached(empezar);
        }
        sig.set(Pantalla::Juego);
    }
}

fn pausar(
    teclas: Res<ButtonInput<KeyCode>>,
    mandos: Query<&Gamepad>,
    p: Res<Partida>,
    ventana: Single<&Window, With<PrimaryWindow>>,
    captura: Option<Res<crate::captura::Guion>>,
    mut sig: ResMut<NextState<Pantalla>>,
) {
    // Al cambiar de ventana se pausa solo y se suelta el ratón.
    let ausente = !ventana.focused && captura.is_none() && !p.automatico && p.tiempo > 0.5;
    let pulsa = ausente || teclas.just_pressed(KeyCode::Escape) || mandos.iter().any(|m| m.just_pressed(GamepadButton::Start));
    if p.t_final.is_some_and(|t| t > if p.victoria { 3.0 } else { 2.2 }) {
        sig.set(Pantalla::Fin);
    } else if pulsa {
        sig.set(if p.automatico { Pantalla::Menu } else { Pantalla::Pausa });
    }
}

// ---------- Marcador ----------

#[derive(Component)]
enum Barra {
    Vida,
    VidaLenta,
    Energia,
    Aguante,
    Jefe,
    JefeLenta,
}

#[derive(Component)]
struct Combo;
#[derive(Component)]
struct ComboTexto;
#[derive(Component)]
struct Oleada;
#[derive(Component)]
struct PanelJefe;
#[derive(Component)]
struct NombreJefe;
#[derive(Component)]
struct Aviso(f32);
#[derive(Component)]
struct Hud;
#[derive(Component)]
struct Mira;

fn barra(p: &mut RelatedSpawnerCommands<ChildOf>, ancho: f32, alto: f32, color: Color, tipo: Barra, lenta: Option<Barra>) {
    p.spawn((
        Node { width: px(ancho), height: px(alto), padding: UiRect::all(px(2)), border_radius: BorderRadius::all(px(3)), ..default() },
        BackgroundColor(NOCHE),
    ))
    .with_children(|p| {
        p.spawn(Node { width: percent(100), height: percent(100), ..default() }).with_children(|p| {
            let nodo = Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), border_radius: BorderRadius::all(px(2)), ..default() };
            if let Some(l) = lenta {
                p.spawn((nodo.clone(), BackgroundColor(Color::srgb(0.95, 0.72, 0.45)), l));
            }
            p.spawn((nodo, BackgroundColor(color), tipo));
        });
    });
}

fn crear_hud(mut commands: Commands, f: Res<Fuentes>, viejo: Query<Entity, With<Hud>>, p: Res<Partida>) {
    // Al volver de la pausa el marcador sigue ahí.
    if p.tiempo > 0.0 && !viejo.is_empty() {
        return;
    }
    for v in &viejo {
        commands.entity(v).despawn();
    }
    let ficha = p.heroe.ficha();
    let raiz = Node { width: percent(100), height: percent(100), position_type: PositionType::Absolute, ..default() };
    commands.spawn((raiz, Hud, DePartida)).with_children(|r| {
        r.spawn(Node { position_type: PositionType::Absolute, left: px(34), bottom: px(30), flex_direction: FlexDirection::Column, row_gap: px(5), ..default() })
            .with_children(|p| {
                p.spawn((letra(&f.titulo, ficha.nombre, 28.0, HUESO), TextShadow::default()));
                barra(p, 360.0, 22.0, Color::srgb(0.80, 0.16, 0.18), Barra::Vida, Some(Barra::VidaLenta));
                barra(p, 300.0, 12.0, Color::srgb(0.42, 0.78, 0.36), Barra::Aguante, None);
                let c = ficha.color;
                barra(p, 300.0, 12.0, Color::linear_rgb(c[0], c[1], c[2]), Barra::Energia, None);
                p.spawn(letra(&f.texto, format!("Q: {} (media barra)", ficha.nombre_especial), 15.0, GRIS));
            });
        r.spawn(Node { position_type: PositionType::Absolute, top: px(24), right: px(34), ..default() })
            .with_child((letra(&f.titulo, "", 26.0, HUESO), TextShadow::default(), Oleada));
        r.spawn((Node { position_type: PositionType::Absolute, right: px(60), top: percent(38), flex_direction: FlexDirection::Column, align_items: AlignItems::FlexEnd, ..default() }, Combo))
            .with_children(|p| {
                p.spawn((letra(&f.titulo, "", 64.0, ORO), TextShadow::default(), ComboTexto));
            });
        r.spawn((
            Node { position_type: PositionType::Absolute, top: px(30), width: percent(100), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(5), ..default() },
            Visibility::Hidden,
            PanelJefe,
        ))
        .with_children(|p| {
            p.spawn((letra(&f.titulo, "", 30.0, HUESO), TextShadow::default(), NombreJefe));
            barra(p, 620.0, 18.0, Color::srgb(0.78, 0.12, 0.10), Barra::Jefe, Some(Barra::JefeLenta));
        });
        r.spawn(Node { position_type: PositionType::Absolute, top: percent(24), width: percent(100), justify_content: JustifyContent::Center, ..default() })
            .with_child((letra(&f.titulo, "", 76.0, HUESO), TextShadow { offset: Vec2::splat(3.0), color: Color::BLACK }, Aviso(0.0)));
        if p.automatico {
            r.spawn(Node { position_type: PositionType::Absolute, top: px(24), left: px(34), ..default() })
                .with_child(letra(&f.texto, "Demostración    Esc para volver", 20.0, GRIS));
        }
        crear_pista(r, &f);
        r.spawn((
            Node { position_type: PositionType::Absolute, width: px(16), height: px(16), border: UiRect::all(px(3)), border_radius: BorderRadius::all(px(8)), ..default() },
            BorderColor::all(ORO),
            Visibility::Hidden,
            Mira,
        ));
    });
}

fn jefe<'a>(p: &Partida, mut otros: impl Iterator<Item = &'a Actor>) -> Option<&'a Actor> {
    otros.find(|a| a.clase == Clase::Rey || p.modo == Modo::Duelo)
}

#[allow(clippy::type_complexity)]
fn barras(
    real: Res<Time<Real>>,
    p: Res<Partida>,
    heroe: Query<&Actor, With<Jugador>>,
    otros: Query<&Actor, Without<Jugador>>,
    mut q: Query<(&Barra, &mut Node)>,
    mut panel: Single<&mut Visibility, With<PanelJefe>>,
    mut nombre: Single<&mut Text, With<NombreJefe>>,
) {
    let Ok(h) = heroe.single() else { return };
    let j = jefe(&p, otros.iter());
    panel.set_if_neq(if j.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    if let Some(j) = j
        && nombre.0 != j.clase.ficha().nombre
    {
        nombre.0 = j.clase.ficha().nombre.into();
    }
    let vida_jefe = j.map_or(0.0, |j| j.vida / j.vida_max);
    for (b, mut n) in &mut q {
        let (meta, lenta) = match b {
            Barra::Vida => (h.vida / h.vida_max, false),
            Barra::VidaLenta => (h.vida / h.vida_max, true),
            Barra::Energia => (h.energia / ENERGIA_MAX, false),
            Barra::Aguante => (h.aguante / AGUANTE_MAX, false),
            Barra::Jefe => (vida_jefe, false),
            Barra::JefeLenta => (vida_jefe, true),
        };
        let meta = meta * 100.0;
        let ahora = if let Val::Percent(v) = n.width { v } else { 100.0 };
        n.width = percent(if lenta && ahora > meta { (ahora - 35.0 * real.delta_secs()).max(meta) } else { meta });
    }
}

fn avisos(
    p: Res<Partida>,
    otros: Query<&Actor, Without<Jugador>>,
    mut oleada: Single<&mut Text, (With<Oleada>, Without<ComboTexto>)>,
    mut combo: Single<(&mut Text, &mut TextColor), With<ComboTexto>>,
) {
    let vivos = otros.iter().filter(|a| a.vivo()).count();
    let s = match p.modo {
        Modo::Duelo => String::new(),
        Modo::Cripta if p.oleada == 0 => "Prepárate".into(),
        Modo::Cripta => format!("Oleada {} de {}    Quedan {}", p.oleada, p.total_oleadas(), vivos + p.cola.len()),
    };
    if oleada.0 != s {
        oleada.0 = s;
    }
    let s = if p.combo >= 2 && p.t_combo > 0.1 { format!("{} golpes", p.combo) } else { String::new() };
    if combo.0.0 != s {
        combo.0.0 = s;
    }
    combo.1.0 = ORO.with_alpha((p.t_combo * 2.0).clamp(0.0, 1.0));
}

fn anunciar(
    real: Res<Time<Real>>,
    p: Res<Partida>,
    mut sucesos: MessageReader<Suceso>,
    mut previo: Local<(usize, bool)>,
    mut q: Single<(&mut Text, &mut TextColor, &mut Aviso)>,
) {
    let (texto, color, aviso) = &mut *q;
    let mut decir = |s: &str, c: Color, dura: f32| {
        texto.0 = s.into();
        color.0 = c;
        aviso.0 = dura;
    };
    for s in sucesos.read() {
        match s {
            Suceso::Parada { .. } => decir("¡Parada!", ORO, 0.7),
            Suceso::EsquivaPerfecta { .. } => decir("Esquiva perfecta", Color::srgb(0.65, 0.85, 1.0), 0.7),
            Suceso::Remate { remate, .. } => {
                if let Some(r) = REMATES.iter().find(|r| r.0 == *remate) {
                    decir(&format!("¡{}!", r.1), ORO, 1.0);
                }
            }
            Suceso::GuardiaRota { .. } => decir("Guardia rota", ROJO, 0.9),
            _ => {}
        }
    }
    let ahora = (p.oleada, p.t_final.is_some());
    if ahora != *previo {
        *previo = ahora;
        match (p.t_final.is_some(), p.modo) {
            (true, _) if p.victoria => decir("La cripta calla", ORO, 3.0),
            (true, _) => {}
            (_, Modo::Duelo) if p.oleada == 1 => decir("¡En guardia!", HUESO, 1.8),
            _ if p.oleada == p.total_oleadas() => decir("El rey despierta", ROJO, 2.6),
            _ if p.oleada > 0 => decir(&format!("Oleada {}", p.oleada), HUESO, 1.8),
            _ => {}
        }
    }
    aviso.0 = (aviso.0 - real.delta_secs()).max(0.0);
    if aviso.0 <= 0.0 && !texto.0.is_empty() {
        // La sombra no sigue al alfa del texto: hay que vaciarlo.
        texto.0.clear();
    }
    color.0 = color.0.with_alpha((aviso.0 * 3.0).min(1.0));
}

// ---------- Ritmo ----------

#[derive(Component)]
struct Pista;
/// Marca que viaja hacia el centro: (tiempo por delante, lado).
#[derive(Component)]
struct Marca(i64, f32);
#[derive(Component)]
struct Centro;
#[derive(Component)]
struct Rango;
#[derive(Component)]
struct Racha;
/// Símbolo de una secuencia: (remate, posición).
#[derive(Component)]
struct Simbolo(usize, usize);
#[derive(Component)]
struct Cancion;

/// Medio ancho de la pista y cuántos tiempos se ven venir.
const PISTA: f32 = 230.0;
const VISTA: i64 = 4;

fn crear_pista(r: &mut RelatedSpawnerCommands<ChildOf>, f: &Fuentes) {
    r.spawn((
        Node { position_type: PositionType::Absolute, bottom: px(34), width: percent(100), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(4), ..default() },
        Visibility::Hidden,
        Pista,
    ))
    .with_children(|p| {
        p.spawn((
            Node { width: px(PISTA * 2.0), height: px(44), border_radius: BorderRadius::all(px(4)), ..default() },
            BackgroundColor(Color::srgba(0.035, 0.03, 0.06, 0.55)),
        ))
        .with_children(|p| {
            for i in 0..VISTA {
                for lado in [-1.0, 1.0] {
                    p.spawn((
                        Node { position_type: PositionType::Absolute, width: px(6), height: px(28), top: px(8), border_radius: BorderRadius::all(px(3)), ..default() },
                        BackgroundColor(HUESO),
                        Marca(i, lado),
                    ));
                }
            }
            p.spawn((
                Node { position_type: PositionType::Absolute, border: UiRect::all(px(3)), border_radius: BorderRadius::all(px(30)), ..default() },
                BorderColor::all(ORO),
                Centro,
            ));
        });
    });
    r.spawn(Node { position_type: PositionType::Absolute, right: px(60), top: percent(50), flex_direction: FlexDirection::Column, align_items: AlignItems::FlexEnd, ..default() })
        .with_children(|p| {
            p.spawn((letra(&f.titulo, "", 88.0, HUESO), TextShadow { offset: Vec2::splat(3.0), color: Color::BLACK }, Rango));
            p.spawn((letra(&f.texto, "", 20.0, HUESO), TextShadow::default(), Racha));
        });
    r.spawn(Node { position_type: PositionType::Absolute, left: px(34), top: percent(34), flex_direction: FlexDirection::Column, row_gap: px(8), ..default() })
        .with_children(|p| {
            for (i, (_, nombre, notas)) in REMATES.iter().enumerate() {
                p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(2), ..default() }).with_children(|p| {
                    p.spawn((letra(&f.texto, *nombre, 17.0, HUESO), TextShadow::default()));
                    p.spawn(Node { column_gap: px(4), ..default() }).with_children(|p| {
                        for (j, n) in notas.iter().enumerate() {
                            let s = match n {
                                Accion::Ligero => "Izq",
                                Accion::Fuerte => "Der",
                                Accion::Esquivar => "Esp",
                                Accion::Especial => "Q",
                            };
                            p.spawn((
                                Node { width: px(38), height: px(24), align_items: AlignItems::Center, justify_content: JustifyContent::Center, border_radius: BorderRadius::all(px(3)), ..default() },
                                BackgroundColor(NOCHE),
                                Simbolo(i, j),
                            ))
                            .with_child(letra(&f.texto, s, 14.0, HUESO));
                        }
                    });
                });
            }
        });
}

fn color_rango(c: &Compas) -> Color {
    let c = COLOR_RANGO[c.rango()];
    Color::linear_rgb(c[0], c[1], c[2])
}

#[allow(clippy::type_complexity)]
fn pista(
    c: Res<Compas>,
    ventana: Single<&Window, With<PrimaryWindow>>,
    escala: Res<UiScale>,
    mut raiz: Single<(&mut Visibility, &mut Node), (With<Pista>, Without<Marca>, Without<Centro>)>,
    mut marcas: Query<(&Marca, &mut Node, &mut BackgroundColor)>,
    mut centro: Single<(&mut Node, &mut BorderColor), (With<Centro>, Without<Marca>)>,
) {
    raiz.0.set_if_neq(if c.activo() { Visibility::Inherited } else { Visibility::Hidden });
    // Sin sitio entre la vida y la canción, la pista sube.
    raiz.1.bottom = px(if ventana.width() / escala.0 < 1240.0 { 170 } else { 34 });
    let fase = c.pos.rem_euclid(1.0) as f32;
    let siguiente = c.pos.floor() as i64 + 1;
    for (m, mut n, mut color) in &mut marcas {
        let falta = m.0 as f32 + 1.0 - fase;
        n.left = px(PISTA + m.1 * falta / VISTA as f32 * PISTA - 3.0);
        // El primer tiempo de cada cuatro se ve más alto.
        let fuerte = (siguiente + m.0).rem_euclid(4) == 0;
        n.height = px(if fuerte { 36 } else { 22 });
        n.top = px(if fuerte { 4 } else { 11 });
        color.0 = HUESO.with_alpha((1.15 - falta / VISTA as f32).clamp(0.0, 1.0));
    }
    let d = 26.0 + 14.0 * c.latido();
    let n = &mut centro.0;
    (n.width, n.height, n.left, n.top) = (px(d), px(d), px(PISTA - d / 2.0), px(22.0 - d / 2.0));
    centro.1.set_all(color_rango(&c));
}

#[allow(clippy::type_complexity)]
fn marcador_ritmo(
    c: Res<Compas>,
    mut rango: Single<(&mut Text, &mut TextColor, &mut TextFont), With<Rango>>,
    mut racha: Single<&mut Text, (With<Racha>, Without<Rango>)>,
) {
    let r = RANGOS[c.rango()];
    let letra = if c.activo() { r.1 } else { "" };
    if rango.0.0 != letra {
        rango.0.0 = letra.into();
        rango.1.0 = color_rango(&c);
    }
    // La letra late con la música.
    let tam = (88.0 + 14.0 * c.latido()).round();
    if rango.2.font_size != tam && !letra.is_empty() {
        rango.2.font_size = tam;
    }
    let s = if c.activo() && c.racha > 0 { format!("Racha {}    Daño x{:.2}", c.racha, r.2) } else { String::new() };
    if racha.0 != s {
        racha.0 = s;
    }
}

fn lista_remates(c: Res<Compas>, mut q: Query<(&Simbolo, &mut BackgroundColor)>) {
    for (s, mut b) in &mut q {
        let hecho = c.activo() && s.1 < c.avance(&REMATES[s.0].2);
        let color = if hecho { ROJO } else { NOCHE };
        if b.0 != color {
            b.0 = color;
        }
    }
}

/// Rótulo permanente con lo que suena; vive en todas las pantallas.
fn crear_cancion(mut commands: Commands, f: Res<Fuentes>) {
    commands.spawn((
        Node { position_type: PositionType::Absolute, right: px(34), bottom: px(28), max_width: px(330), ..default() },
        letra(&f.texto, "", 17.0, HUESO),
        TextLayout::new_with_justify(Justify::Right),
        TextShadow::default(),
        GlobalZIndex(6),
        Cancion,
    ));
}

fn cancion(c: Res<Compas>, e: Res<Escucha>, mut t: Single<&mut Text, With<Cancion>>) {
    let s = if !e.toques.is_empty() {
        format!("Toca T al ritmo de la música: {} de {TOQUES}", e.toques.len())
    } else if e.t_ajuste > 0.0 {
        format!("Sincronizado: {:+.0} ms", e.ajuste * 1000.0)
    } else {
        match c.fuente {
            Fuente::Externa => format!("{}\n{:.0} pulsos por minuto    T: sincronizar", e.cancion, 60.0 / c.periodo),
            _ if e.oyendo => format!("{}\nBuscando el ritmo...", e.cancion),
            _ => "Pon música en Spotify o YouTube Music\ny el combate seguirá su ritmo".into(),
        }
    };
    if t.0 != s {
        t.0 = s;
    }
}

// ---------- Marcas sobre el mundo ----------

#[derive(Component)]
struct Numero {
    mundo: Vec3,
    vida: f32,
    lado: f32,
}

#[derive(Component)]
struct BarraEnemiga(Entity);

fn numeros_nuevos(mut commands: Commands, f: Res<Fuentes>, mut sucesos: MessageReader<Suceso>, mut n: Local<u32>) {
    for s in sucesos.read() {
        if let Suceso::Nota { pos, juicio } = *s {
            let (texto, tam, color) = match juicio {
                Juicio::Perfecto => ("¡Perfecto!", 30.0, ORO),
                Juicio::Bien => ("Bien", 24.0, Color::srgb(0.65, 0.85, 1.0)),
                Juicio::Fuera => ("A destiempo", 20.0, GRIS),
            };
            commands.spawn((
                letra(&f.titulo, texto, tam, color),
                TextShadow { offset: Vec2::splat(2.0), color: Color::BLACK },
                Node { position_type: PositionType::Absolute, left: px(-300), ..default() },
                Numero { mundo: pos + Vec3::Y * 2.7, vida: 0.55, lado: -1.0 },
                DePartida,
            ));
        }
        let Suceso::Impacto { pos, dano, a_heroe, .. } = *s else { continue };
        *n += 1;
        let grande = dano > 45.0;
        let color = if a_heroe { ROJO } else if grande { ORO } else { HUESO };
        commands.spawn((
            letra(&f.titulo, format!("{dano:.0}"), if grande { 46.0 } else { 30.0 }, color),
            TextShadow { offset: Vec2::splat(2.0), color: Color::BLACK },
            Node { position_type: PositionType::Absolute, left: px(-200), ..default() },
            Numero { mundo: pos + Vec3::Y * 0.5, vida: 0.8, lado: (*n % 5) as f32 - 2.0 },
            DePartida,
        ));
    }
}

fn subir_numeros(
    real: Res<Time<Real>>,
    mut commands: Commands,
    cam: Single<(&Camera, &GlobalTransform), With<Camara>>,
    escala: Res<UiScale>,
    mut q: Query<(Entity, &mut Numero, &mut Node, &mut TextColor, &mut TextShadow)>,
) {
    for (e, mut n, mut nodo, mut c, mut sombra) in &mut q {
        n.vida -= real.delta_secs();
        if n.vida <= 0.0 {
            commands.entity(e).despawn();
            continue;
        }
        let k = 1.0 - n.vida / 0.8;
        if let Ok(p) = cam.0.world_to_viewport(cam.1, n.mundo).map(|p| p / escala.0) {
            nodo.left = px(p.x - 14.0 + n.lado * 26.0 * k);
            nodo.top = px(p.y - 20.0 - 110.0 * k * (1.7 - k));
        }
        let alfa = (n.vida * 4.0).min(1.0);
        c.0 = c.0.with_alpha(alfa);
        sombra.color = Color::BLACK.with_alpha(alfa);
    }
}

#[allow(clippy::type_complexity)]
fn barras_enemigas(
    mut commands: Commands,
    p: Res<Partida>,
    cam: Single<(&Camera, &GlobalTransform), With<Camara>>,
    escala: Res<UiScale>,
    nuevos: Query<(Entity, &Actor), (Added<Actor>, Without<Jugador>)>,
    actores: Query<(&Actor, &Transform)>,
    mut q: Query<(Entity, &BarraEnemiga, &mut Node, &mut Visibility, &Children)>,
    mut rellenos: Query<&mut Node, Without<BarraEnemiga>>,
) {
    for (e, a) in &nuevos {
        if a.clase == Clase::Rey || p.modo == Modo::Duelo {
            continue;
        }
        commands
            .spawn((
                Node { position_type: PositionType::Absolute, width: px(66), height: px(8), padding: UiRect::all(px(2)), ..default() },
                BackgroundColor(NOCHE),
                Visibility::Hidden,
                BarraEnemiga(e),
                DePartida,
            ))
            .with_child((Node { height: percent(100), ..default() }, BackgroundColor(ROJO)));
    }
    for (e, b, mut nodo, mut vis, hijos) in &mut q {
        let Ok((a, tf)) = actores.get(b.0) else {
            commands.entity(e).despawn();
            continue;
        };
        let pos = tf.translation + Vec3::Y * 2.75 * a.clase.ficha().escala;
        let donde = cam.0.world_to_viewport(cam.1, pos).ok().map(|p| p / escala.0);
        let ver = a.vivo() && a.vida < a.vida_max && donde.is_some();
        vis.set_if_neq(if ver { Visibility::Visible } else { Visibility::Hidden });
        if let (true, Some(d)) = (ver, donde) {
            nodo.left = px(d.x - 33.0);
            nodo.top = px(d.y);
            for h in hijos {
                if let Ok(mut r) = rellenos.get_mut(*h) {
                    r.width = percent(a.vida / a.vida_max * 100.0);
                }
            }
        }
    }
}

fn mira(
    fijado: Res<Fijado>,
    cam: Single<(&Camera, &GlobalTransform), With<Camara>>,
    escala: Res<UiScale>,
    actores: Query<(&Actor, &Transform)>,
    mut m: Single<(&mut Node, &mut Visibility), With<Mira>>,
) {
    let donde = fijado
        .0
        .and_then(|e| actores.get(e).ok())
        .and_then(|(a, tf)| cam.0.world_to_viewport(cam.1, tf.translation + Vec3::Y * 1.2 * a.clase.ficha().escala).ok())
        .map(|p| p / escala.0);
    m.1.set_if_neq(if donde.is_some() { Visibility::Visible } else { Visibility::Hidden });
    if let Some(p) = donde {
        m.0.left = px(p.x - 8.0);
        m.0.top = px(p.y - 8.0);
    }
}

/// La interfaz está pensada para 720 líneas y crece con la ventana.
fn ajustar_escala(w: Single<&Window, With<PrimaryWindow>>, mut e: ResMut<UiScale>) {
    let k = (w.height() / 720.0).min(w.width() / 1180.0).clamp(0.5, 3.0);
    if (e.0 - k).abs() > 0.001 {
        e.0 = k;
    }
}

fn pantalla_completa(teclas: Res<ButtonInput<KeyCode>>, mut w: Single<&mut Window, With<PrimaryWindow>>) {
    if teclas.just_pressed(KeyCode::F11) {
        w.mode = match w.mode {
            WindowMode::Windowed => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
            _ => WindowMode::Windowed,
        };
    }
}

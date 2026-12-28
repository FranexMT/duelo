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
use crate::entrada::*;
use crate::partida::*;
use crate::practica::{LECCIONES, Leccion};
use crate::registro::*;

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
            .insert_resource(Vuelve(Pantalla::Menu))
            .add_systems(OnEnter(Pantalla::Opciones), pantalla_opciones)
            .add_systems(OnEnter(Pantalla::Pausa), pantalla_pausa)
            .add_systems(OnEnter(Pantalla::Fin), pantalla_fin)
            .add_systems(OnEnter(Pantalla::Juego), crear_hud)
            .add_systems(
                Update,
                (
                    (navegar, pintar_menu).chain().run_if(in_state(Pantalla::Menu)),
                    navegar_opciones.run_if(in_state(Pantalla::Pausa).or(in_state(Pantalla::Fin))),
                    navegar_ajustes.run_if(in_state(Pantalla::Opciones)),
                    pausar.run_if(in_state(Pantalla::Juego)),
                    (barras, avisos, anunciar, numeros_nuevos, barras_enemigas, mira).after(Simulacion).run_if(in_state(Pantalla::Juego)),
                    (pista, cargas, marcador_ritmo, lista_remates, ofrecer, leccion).after(Simulacion).run_if(in_state(Pantalla::Juego)),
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
    rival: usize,
    dificultad: usize,
    fila: usize,
}

impl FromWorld for Eleccion {
    fn from_world(w: &mut World) -> Self {
        // La primera vez, el menú empieza en las lecciones.
        let sabe = w.get_resource::<Registro>().is_none_or(|r| r.aprendido());
        Eleccion { heroe: 0, rival: 1, dificultad: 1, fila: if sabe { 0 } else { 4 } }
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
    Record,
    /// Rótulo de una fila que cambia con izquierda y derecha.
    Fila(usize),
}

const FILAS: [&str; 8] = ["La cripta", "Sin fin", "Duelo", "Dificultad", "Aprender a jugar", "Ver demostración", "Opciones", "Salir"];

fn entrar_menu(
    mut commands: Commands,
    f: Res<Fuentes>,
    viejos: Query<Entity, With<DePartida>>,
    mut e: ResMut<Eleccion>,
    mut p: ResMut<Partida>,
    mut fijado: ResMut<Fijado>,
) {
    for v in &viejos {
        commands.entity(v).despawn();
    }
    fijado.0 = None;
    p.sala = 0;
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
            Node { width: percent(100), height: percent(100), justify_content: JustifyContent::SpaceBetween, flex_direction: FlexDirection::Column, padding: UiRect::axes(px(56), px(18)), ..default() },
            DespawnOnExit(Pantalla::Menu),
        ))
        .with_children(|p| {
            p.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|p| {
                p.spawn((letra(&f.titulo, "DUELO", 76.0, HUESO), TextShadow { offset: Vec2::splat(4.0), color: Color::BLACK }));
                p.spawn(letra(&f.texto, "La cripta del Rey de los Huesos", 22.0, ORO));
            });
            p.spawn((Node { flex_direction: FlexDirection::Column, row_gap: px(1), width: px(430), padding: UiRect::all(px(6)), border_radius: BorderRadius::all(px(4)), ..default() }, BackgroundColor(Color::srgba(0.035, 0.03, 0.06, 0.6)))).with_children(|p| {
                for (i, s) in FILAS.iter().enumerate() {
                    p.spawn((Button, Opcion(i), Node { padding: UiRect::axes(px(16), px(3)), ..default() }, BackgroundColor(Color::NONE)))
                        .with_child((letra(&f.titulo, *s, 24.0, HUESO), Dato::Fila(i)));
                }
            });
            p.spawn((
                Node { flex_direction: FlexDirection::Column, row_gap: px(3), padding: UiRect::axes(px(20), px(12)), width: px(560), border_radius: BorderRadius::all(px(4)), ..default() },
                BackgroundColor(NOCHE),
            ))
            .with_children(|p| {
                p.spawn(Node { column_gap: px(8), margin: UiRect::bottom(px(6)), ..default() }).with_children(|p| {
                    for (i, h) in HEROES.iter().enumerate() {
                        p.spawn((Button, Heroe(i), Node { padding: UiRect::axes(px(12), px(6)), ..default() }, BackgroundColor(Color::NONE)))
                            .with_child(letra(&f.texto, h.ficha().nombre, 20.0, HUESO));
                    }
                });
                p.spawn((letra(&f.titulo, "", 32.0, HUESO), Dato::Nombre));
                p.spawn((letra(&f.texto, "", 18.0, ORO), Dato::Lema));
                p.spawn((letra(&f.texto, "", 17.0, GRIS), Dato::Arma));
                p.spawn((letra(&f.texto, "", 17.0, GRIS), Dato::Fuerte));
                p.spawn((letra(&f.texto, "", 17.0, GRIS), Dato::Especial));
                p.spawn((letra(&f.texto, "", 17.0, ORO), Dato::Record));
            });
            p.spawn(letra(&f.texto, "Izquierda y derecha: cambiar    Arriba y abajo: elegir    F11: pantalla completa    M: silencio", 16.0, HUESO));
        });
}

#[allow(clippy::too_many_arguments)]
fn navegar(
    mut commands: Commands,
    entrada: Res<Entrada>,
    mut e: ResMut<Eleccion>,
    mut p: ResMut<Partida>,
    mut vuelve: ResMut<Vuelve>,
    opciones: Query<(&Interaction, &Opcion), Changed<Interaction>>,
    heroes: Query<(&Interaction, &Heroe), Changed<Interaction>>,
    mut sig: ResMut<NextState<Pantalla>>,
    mut salir: MessageWriter<AppExit>,
) {
    let mut acepta = entrada.acepta;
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
    let lado = entrada.derecha as usize + entrada.izquierda as usize * 3;
    if lado > 0 {
        match e.fila {
            2 => e.rival = (e.rival + lado) % 4,
            3 => e.dificultad = (e.dificultad + if entrada.derecha { 1 } else { 2 }) % 3,
            _ => e.heroe = (e.heroe + lado) % 4,
        }
    }
    if entrada.abajo || entrada.arriba {
        e.fila = (e.fila + if entrada.abajo { 1 } else { FILAS.len() - 1 }) % FILAS.len();
    }
    for (i, h) in &heroes {
        if *i == Interaction::Pressed {
            e.heroe = h.0;
        }
    }
    if p.dificultad as usize != e.dificultad {
        p.dificultad = Dificultad::TODAS[e.dificultad];
    }
    if !acepta {
        return;
    }
    match e.fila {
        3 => {
            e.dificultad = (e.dificultad + 1) % 3;
            return;
        }
        6 => {
            vuelve.0 = Pantalla::Menu;
            sig.set(Pantalla::Opciones);
            return;
        }
        7 => {
            salir.write(AppExit::Success);
            return;
        }
        _ => {}
    }
    p.heroe = HEROES[e.heroe];
    p.rival = HEROES[e.rival];
    p.modo = [Modo::Cripta, Modo::SinFin, Modo::Duelo, Modo::Cripta, Modo::Practica, Modo::Cripta][e.fila];
    p.automatico = e.fila == 5;
    commands.run_system_cached(empezar);
    sig.set(Pantalla::Juego);
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn pintar_menu(
    mut commands: Commands,
    e: Res<Eleccion>,
    entrada: Res<Entrada>,
    registro: Res<Registro>,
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
    let dificultad = Dificultad::TODAS[e.dificultad];
    for (d, mut t, mut c) in &mut datos {
        t.0 = match d {
            Dato::Nombre => {
                c.0 = Color::linear_rgb(0.4 + f.color[0], 0.4 + f.color[1], 0.4 + f.color[2]);
                f.nombre.into()
            }
            Dato::Lema => f.lema.into(),
            Dato::Arma => format!("{}   Vida {:.0}   Velocidad {:.1}{}", f.arma, f.vida, f.velocidad, if f.doble { "   Dos golpes por tiempo" } else { "" }),
            Dato::Fuerte => entrada.rellenar(&format!("{{F}}: {}", f.nombre_fuerte)),
            Dato::Especial => entrada.rellenar(&format!("{{Q}}: {}", f.nombre_especial)),
            Dato::Record => {
                let modo = if e.fila == 1 { Modo::SinFin } else if e.fila == 2 { Modo::Duelo } else { Modo::Cripta };
                match registro.mejor(&Partida { modo, dificultad, heroe: clase, ..default() }) {
                    0 => "Aún sin récord con este héroe".into(),
                    n => format!("Tu récord: {n}"),
                }
            }
            Dato::Fila(2) => format!("Duelo contra {}", HEROES[e.rival].ficha().nombre),
            Dato::Fila(3) => format!("Dificultad: {}", dificultad.nombre()),
            Dato::Fila(i) => FILAS[*i].into(),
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

// ---------- Pausa, final y opciones ----------

#[derive(Resource, Default)]
struct Fila(usize);

/// Pantalla a la que se vuelve desde las opciones.
#[derive(Resource)]
struct Vuelve(Pantalla);

fn fondo(estado: Pantalla) -> impl Bundle {
    let alfa = if estado == Pantalla::Opciones { 0.93 } else { 0.78 };
    (
        Node { width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::Center, row_gap: px(7), ..default() },
        BackgroundColor(Color::srgba(0.02, 0.015, 0.04, alfa)),
        GlobalZIndex(5),
        DespawnOnExit(estado),
    )
}

fn panel(commands: &mut Commands, f: &Fuentes, estado: Pantalla, titulo: &str, color: Color, lineas: Vec<String>, opciones: &[&str]) {
    commands.insert_resource(Fila(0));
    commands.spawn(fondo(estado)).with_children(|p| {
        p.spawn((letra(&f.titulo, titulo, 84.0, color), TextShadow { offset: Vec2::splat(4.0), color: Color::BLACK }));
        for l in lineas {
            p.spawn((letra(&f.texto, "", 22.0, HUESO), Plantilla(l)));
        }
        p.spawn(Node { height: px(14), ..default() });
        for (i, s) in opciones.iter().enumerate() {
            p.spawn((
                Button,
                Opcion(i),
                Node { padding: UiRect::axes(px(26), px(7)), width: px(330), justify_content: JustifyContent::Center, ..default() },
                BackgroundColor(Color::NONE),
            ))
            .with_child(letra(&f.titulo, *s, 29.0, HUESO));
        }
    });
}

fn pantalla_pausa(mut commands: Commands, f: Res<Fuentes>, p: Res<Partida>) {
    let mut l: Vec<String> = [
        "{M}: moverse    {L}: ligero    {F}: fuerte    {Q}: especial",
        "{E}: esquivar    {B}: bloquear, y justo a tiempo es una parada",
        "Los ligeros a tiempo llenan tus cargas; el fuerte las gasta y pega más",
        "P, N y B: pausa, siguiente y anterior    ¿No coincide? Toca T ocho veces al compás",
    ]
    .map(String::from)
    .into();
    if !p.mejoras.is_empty() {
        let mut v: Vec<(&str, u32)> = Vec::new();
        for m in &p.mejoras {
            let n = m.texto().0;
            match v.iter_mut().find(|x| x.0 == n) {
                Some(x) => x.1 += 1,
                None => v.push((n, 1)),
            }
        }
        let v: Vec<_> = v.iter().map(|(n, k)| if *k > 1 { format!("{n} x{k}") } else { n.to_string() }).collect();
        l.push(format!("Mejoras: {}", v.join(", ")));
    }
    panel(&mut commands, &f, Pantalla::Pausa, "Pausa", HUESO, l, &["Continuar", "Opciones", "Salir al menú"]);
}

fn pantalla_fin(mut commands: Commands, f: Res<Fuentes>, p: Res<Partida>, compas: Res<Compas>, escucha: Res<Escucha>, mut r: ResMut<Registro>) {
    if p.modo == Modo::Practica {
        let l = vec!["Ya sabes lo básico: tres ligeros, un fuerte, y defiéndete a tiempo".into(), "Pon tu música y entra en la cripta".into()];
        panel(&mut commands, &f, Pantalla::Fin, "¡Listo!", ORO, l, &["Repetir", "Salir al menú"]);
        return;
    }
    let (t, c) = if p.victoria { ("Victoria", ORO) } else { ("Has caído", ROJO) };
    let puntos = (compas.puntos as f32 * p.dificultad.puntos()) as u32;
    r.anotar(&p, puntos, if compas.fuente == Fuente::Externa { &escucha.cancion } else { "" });
    let mut l = vec![format!("{puntos} puntos    Dificultad {}", p.dificultad.nombre())];
    l.extend(r.nuevo.iter().cloned());
    let notas = compas.perfectos + compas.buenas;
    if notas > 0 {
        let total = notas + compas.fallos;
        l.push(format!("A tiempo {} %    Perfectas {}    Mejor racha {}", notas * 100 / total, compas.perfectos, compas.racha_max));
    }
    l.push(format!("Tiempo {}:{:02}    Mejor combo {}", p.tiempo as u32 / 60, p.tiempo as u32 % 60, p.combo_max));
    match p.modo {
        Modo::Cripta => l.push(format!("Oleada {} de {}    Enemigos vencidos {}", p.oleada, p.total_oleadas(), p.bajas)),
        Modo::SinFin => l.push(format!("Llegaste a la oleada {}    Enemigos vencidos {}", p.oleada, p.bajas)),
        _ => {}
    }
    panel(&mut commands, &f, Pantalla::Fin, t, c, l, &["Otra vez", "Salir al menú"]);
}

#[allow(clippy::too_many_arguments)]
fn navegar_opciones(
    mut commands: Commands,
    entrada: Res<Entrada>,
    mandos: Query<&Gamepad>,
    pantalla: Res<State<Pantalla>>,
    mut fila: ResMut<Fila>,
    mut vuelve: ResMut<Vuelve>,
    mut q: Query<(Ref<Interaction>, &Opcion, &mut BackgroundColor)>,
    mut sig: ResMut<NextState<Pantalla>>,
) {
    let n = q.iter().count().max(1);
    if entrada.arriba || entrada.abajo {
        fila.0 = (fila.0 + if entrada.abajo { 1 } else { n - 1 }) % n;
    }
    let mut acepta = entrada.acepta;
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
    if pausa && (entrada.atras || mandos.iter().any(|m| m.just_pressed(GamepadButton::Start))) {
        sig.set(Pantalla::Juego);
    } else if acepta && fila.0 + 1 == n {
        sig.set(Pantalla::Menu);
    } else if acepta && pausa && fila.0 == 1 {
        vuelve.0 = Pantalla::Pausa;
        sig.set(Pantalla::Opciones);
    } else if acepta {
        if !pausa {
            commands.run_system_cached(empezar);
        }
        sig.set(Pantalla::Juego);
    }
}

#[derive(Component)]
struct Valor(usize);

const AJUSTES: [&str; 10] = [
    "Efectos de sonido",
    "Música del juego",
    "Sensibilidad de la cámara",
    "Invertir cámara vertical",
    "Temblor de cámara",
    "Destellos",
    "Vibración del mando",
    "Calidad gráfica",
    "Retraso del sonido",
    "Volver",
];

fn pantalla_opciones(mut commands: Commands, f: Res<Fuentes>) {
    commands.insert_resource(Fila(0));
    commands.spawn(fondo(Pantalla::Opciones)).with_children(|p| {
        p.spawn((letra(&f.titulo, "Opciones", 64.0, HUESO), TextShadow { offset: Vec2::splat(4.0), color: Color::BLACK }));
        for (i, s) in AJUSTES.iter().enumerate() {
            p.spawn((
                Button,
                Opcion(i),
                Node { padding: UiRect::axes(px(20), px(5)), width: px(620), justify_content: JustifyContent::SpaceBetween, ..default() },
                BackgroundColor(Color::NONE),
            ))
            .with_children(|p| {
                p.spawn(letra(&f.texto, *s, 25.0, HUESO));
                p.spawn((letra(&f.texto, "", 25.0, ORO), Valor(i)));
            });
        }
        p.spawn(letra(&f.texto, "Izquierda y derecha cambian el valor. El retraso sirve si oyes la música tarde (Bluetooth).", 17.0, GRIS));
    });
}

#[allow(clippy::too_many_arguments)]
fn navegar_ajustes(
    entrada: Res<Entrada>,
    mut fila: ResMut<Fila>,
    vuelve: Res<Vuelve>,
    mut o: ResMut<Opciones>,
    mut escucha: ResMut<Escucha>,
    mut q: Query<(Ref<Interaction>, &Opcion, &mut BackgroundColor)>,
    mut valores: Query<(&Valor, &mut Text)>,
    mut sig: ResMut<NextState<Pantalla>>,
) {
    let n = AJUSTES.len();
    if entrada.arriba || entrada.abajo {
        fila.0 = (fila.0 + if entrada.abajo { 1 } else { n - 1 }) % n;
    }
    let mut acepta = entrada.acepta;
    for (i, op, _) in &q {
        if i.is_changed() && *i != Interaction::None {
            fila.0 = op.0;
            acepta |= *i == Interaction::Pressed;
        }
    }
    for (_, op, mut b) in &mut q {
        b.0 = if op.0 == fila.0 { ROJO } else { Color::NONE };
    }
    if entrada.atras || (acepta && fila.0 == n - 1) {
        sig.set(vuelve.0);
        return;
    }
    let lado = entrada.derecha as i32 - entrada.izquierda as i32;
    if lado != 0 || acepta {
        // Aceptar avanza y da la vuelta; las flechas se paran en los extremos.
        let mover = |v: u8, min: u8, max: u8| {
            if lado == 0 { if v >= max { min } else { v + 1 } } else { (v as i32 + lado).clamp(min as i32, max as i32) as u8 }
        };
        let mut x = *o;
        match fila.0 {
            0 => x.efectos = mover(x.efectos, 0, 10),
            1 => x.musica = mover(x.musica, 0, 10),
            2 => x.sensibilidad = mover(x.sensibilidad, 1, 10),
            3 => x.invertir = !x.invertir,
            4 => x.temblor = mover(x.temblor, 0, 2),
            5 => x.destellos = !x.destellos,
            6 => x.vibracion = !x.vibracion,
            7 => x.calidad = mover(x.calidad, 0, 3),
            8 => escucha.ajustar(if lado == 0 { 0.01 } else { lado as f32 * 0.01 }),
            _ => {}
        }
        o.set_if_neq(x);
    }
    let si = |b| if b { "Sí" } else { "No" }.to_string();
    for (v, mut t) in &mut valores {
        let s = match v.0 {
            0 => o.efectos.to_string(),
            1 => o.musica.to_string(),
            2 => o.sensibilidad.to_string(),
            3 => si(o.invertir),
            4 => ["No", "Suave", "Completo"][o.temblor as usize].into(),
            5 => si(o.destellos),
            6 => si(o.vibracion),
            7 => ["Automática", "Alta", "Media", "Baja"][o.calidad as usize].into(),
            8 => format!("{:+.0} ms", escucha.ajuste * 1000.0),
            _ => String::new(),
        };
        if t.0 != s {
            t.0 = s;
        }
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
                p.spawn((letra(&f.texto, "", 15.0, GRIS), Plantilla(format!("{{Q}}: {} (media barra)", ficha.nombre_especial))));
            });
        r.spawn(Node { position_type: PositionType::Absolute, top: px(24), right: px(34), ..default() })
            .with_child((letra(&f.titulo, "", 26.0, HUESO), TextShadow::default(), TextLayout::new_with_justify(Justify::Right), Oleada));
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
        if p.modo == Modo::Practica {
            r.spawn(Node { position_type: PositionType::Absolute, top: px(70), width: percent(100), justify_content: JustifyContent::Center, ..default() })
                .with_child((letra(&f.titulo, "", 30.0, HUESO), TextShadow::default(), TextLayout::new_with_justify(Justify::Center), Plantilla(String::new()), Ensena));
        }
        r.spawn((
            Node { position_type: PositionType::Absolute, width: px(16), height: px(16), border: UiRect::all(px(3)), border_radius: BorderRadius::all(px(8)), ..default() },
            BorderColor::all(ORO),
            Visibility::Hidden,
            Mira,
        ));
    });
}

fn jefe<'a>(p: &Partida, mut otros: impl Iterator<Item = &'a Actor>) -> Option<&'a Actor> {
    otros.find(|a| a.clase.es_jefe() || p.modo == Modo::Duelo)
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
    c: Res<Compas>,
    otros: Query<&Actor, Without<Jugador>>,
    mut oleada: Single<&mut Text, (With<Oleada>, Without<ComboTexto>)>,
    mut combo: Single<(&mut Text, &mut TextColor), With<ComboTexto>>,
) {
    let vivos = otros.iter().filter(|a| a.vivo()).count();
    let s = match p.modo {
        Modo::Duelo | Modo::Practica => String::new(),
        _ if p.oleada == 0 => "Prepárate".into(),
        Modo::SinFin => format!("Oleada {}    Quedan {}\n{} puntos", p.oleada, vivos + p.cola.len(), c.puntos),
        _ => format!("Oleada {} de {}    Quedan {}\n{} puntos", p.oleada, p.total_oleadas(), vivos + p.cola.len(), c.puntos),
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
            Suceso::Parada { heroe: true, .. } => decir("¡Parada!", ORO, 0.7),
            Suceso::EsquivaPerfecta { heroe: true, .. } => decir("Esquiva perfecta", Color::srgb(0.65, 0.85, 1.0), 0.7),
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
            (true, Modo::Cripta) if p.victoria => decir("La cripta calla", ORO, 3.0),
            (true, Modo::Duelo) if p.victoria => decir("Duelo ganado", ORO, 3.0),
            (true, _) => {}
            (_, Modo::Duelo) if p.oleada == 1 => decir("¡En guardia!", HUESO, 1.8),
            _ if p.oleada == p.total_oleadas() => decir("El rey despierta", ROJO, 2.6),
            (_, Modo::Cripta) if p.oleada == 5 => decir("El Nigromante te esperaba", ROJO, 2.6),
            (_, Modo::SinFin) if p.oleada > 0 && p.oleada.is_multiple_of(5) => decir("¡Jefe!", ROJO, 2.4),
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
/// Marca que viaja hacia el centro: (medios tiempos por delante, lado).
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
        // Cargas para el golpe fuerte.
        p.spawn(Node { column_gap: px(7), ..default() }).with_children(|p| {
            for i in 0..CARGAS_MAX {
                p.spawn((
                    Node { width: px(34), height: px(9), border_radius: BorderRadius::all(px(4)), ..default() },
                    BackgroundColor(NOCHE),
                    Carga(i),
                ));
            }
        });
        p.spawn((
            Node { width: px(PISTA * 2.0), height: px(44), border_radius: BorderRadius::all(px(4)), ..default() },
            BackgroundColor(Color::srgba(0.035, 0.03, 0.06, 0.55)),
        ))
        .with_children(|p| {
            for i in 0..VISTA * 2 {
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
                                Accion::Ligero => "{l}",
                                Accion::Fuerte => "{f}",
                                Accion::Esquivar => "{e}",
                                Accion::Especial => "{Q}",
                            };
                            p.spawn((
                                Node { width: px(38), height: px(24), align_items: AlignItems::Center, justify_content: JustifyContent::Center, border_radius: BorderRadius::all(px(3)), ..default() },
                                BackgroundColor(NOCHE),
                                Simbolo(i, j),
                            ))
                            .with_child((letra(&f.texto, "", 14.0, HUESO), Plantilla(s.into())));
                        }
                    });
                });
            }
        });
}

#[derive(Component)]
struct Carga(u32);

fn cargas(c: Res<Compas>, mut q: Query<(&Carga, &mut BackgroundColor)>) {
    let llenas = c.cargas == CARGAS_MAX;
    for (n, mut b) in &mut q {
        let color = if n.0 < c.cargas { if llenas { ORO } else { HUESO } } else { NOCHE };
        if b.0 != color {
            b.0 = color;
        }
    }
}

#[derive(Component)]
struct Cartas;

/// Tres mejoras entre las que elegir al limpiar una oleada.
fn ofrecer(mut commands: Commands, f: Res<Fuentes>, p: Res<Partida>, ya: Query<Entity, With<Cartas>>) {
    let Some(oferta) = p.oferta.filter(|_| !p.automatico) else {
        for e in &ya {
            commands.entity(e).despawn();
        }
        return;
    };
    if !ya.is_empty() {
        return;
    }
    commands
        .spawn((
            Node { position_type: PositionType::Absolute, width: percent(100), top: percent(26), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(12), ..default() },
            Cartas,
            DePartida,
        ))
        .with_children(|r| {
            r.spawn((letra(&f.titulo, "Elige una mejora", 42.0, ORO), TextShadow::default()));
            r.spawn(Node { column_gap: px(16), ..default() }).with_children(|r| {
                for (i, m) in oferta.iter().enumerate() {
                    let (nombre, que) = m.texto();
                    r.spawn((
                        Node { width: px(250), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(6), padding: UiRect::all(px(16)), border_radius: BorderRadius::all(px(5)), ..default() },
                        BackgroundColor(Color::srgba(0.035, 0.03, 0.06, 0.88)),
                    ))
                    .with_children(|c| {
                        c.spawn((letra(&f.titulo, "", 24.0, ROJO), Plantilla(format!("{{{}}}", i + 1))));
                        c.spawn(letra(&f.titulo, nombre, 32.0, HUESO));
                        c.spawn((letra(&f.texto, que, 18.0, HUESO), TextLayout::new_with_justify(Justify::Center)));
                    });
                }
            });
        });
}

#[derive(Component)]
struct Ensena;

fn leccion(l: Res<Leccion>, p: Res<Partida>, mut q: Query<&mut Plantilla, With<Ensena>>) {
    let Ok(mut t) = q.single_mut() else { return };
    let s = match LECCIONES.get(l.paso) {
        _ if p.t_final.is_some() => String::new(),
        Some(_) if l.lograda() => "¡Muy bien!".into(),
        Some((que, n)) if *n > 1 => format!("{} de {}: {que}\n{} de {n}", l.paso + 1, LECCIONES.len(), l.hechas),
        Some((que, _)) => format!("{} de {}: {que}", l.paso + 1, LECCIONES.len()),
        None => String::new(),
    };
    if t.0 != s {
        t.0 = s;
    }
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
    let fase = (c.pos * 2.0).rem_euclid(1.0) as f32;
    let siguiente = (c.pos * 2.0).floor() as i64 + 1;
    for (m, mut n, mut color) in &mut marcas {
        let falta = (m.0 as f32 + 1.0 - fase) * 0.5;
        let casilla = siguiente + m.0;
        let (entera, dorada) = (casilla.rem_euclid(2) == 0, c.dorada(casilla));
        n.left = px(PISTA + m.1 * falta / VISTA as f32 * PISTA - 3.0);
        // El primer tiempo del compás se ve más alto.
        let fuerte = entera && (casilla / 2 - c.acento).rem_euclid(4) == 0;
        n.height = px(if fuerte { 36 } else { 22 });
        n.top = px(if fuerte { 4 } else { 11 });
        let alfa = (1.15 - falta / VISTA as f32).clamp(0.0, 1.0);
        color.0 = match (dorada, entera) {
            (true, _) => Color::srgb(1.0, 0.74, 0.15).with_alpha(alfa.max(0.35)),
            (_, true) => HUESO.with_alpha(alfa),
            _ => HUESO.with_alpha(if c.doble && c.medios() { alfa * 0.35 } else { 0.0 }),
        };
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

/// «¡Perfecto!», «Bien»...
#[derive(Component)]
struct Veredicto;

#[derive(Component)]
struct BarraEnemiga(Entity);

fn numeros_nuevos(mut commands: Commands, f: Res<Fuentes>, mut sucesos: MessageReader<Suceso>, mut n: Local<u32>, previos: Query<Entity, With<Veredicto>>) {
    for s in sucesos.read() {
        if let Suceso::Nota { pos, juicio, dorada } = *s {
            // Solo se lee el último: uno sobre otro no se entienden.
            for e in &previos {
                commands.entity(e).try_despawn();
            }
            let (texto, tam, color) = match juicio {
                Juicio::Perfecto | Juicio::Bien if dorada => ("¡Doble!", 36.0, ORO),
                Juicio::Perfecto => ("¡Perfecto!", 30.0, ORO),
                Juicio::Bien => ("Bien", 24.0, Color::srgb(0.65, 0.85, 1.0)),
                Juicio::Fuera => ("A destiempo", 20.0, GRIS),
            };
            commands.spawn((
                letra(&f.titulo, texto, tam, color),
                TextShadow { offset: Vec2::splat(2.0), color: Color::BLACK },
                Node { position_type: PositionType::Absolute, left: px(-300), ..default() },
                Numero { mundo: pos + Vec3::Y * 2.7, vida: 0.55, lado: -1.0 },
                Veredicto,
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
        if a.clase.es_jefe() || p.modo == Modo::Duelo {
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

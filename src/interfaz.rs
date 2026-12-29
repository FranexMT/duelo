use bevy::ecs::relationship::RelatedSpawnerCommands;
use bevy::prelude::*;
use bevy::state::state_scoped::DespawnOnExit;
use bevy::window::{MonitorSelection, PrimaryWindow, WindowMode};

use crate::botin::Iconos;
use crate::actor::*;
use crate::camara::{Encuadre, Fijado, Ojos};
use crate::compas::*;
use crate::datos::*;
use crate::efectos::COLOR_RANGO;
use crate::escucha::{Escucha, TOQUES};
use crate::entrada::*;
use crate::jugador::mandos_de;
use crate::lienzo::Capas;
use crate::marcas::{COLOR_JUGADOR, Objetivo};
use crate::partida::*;
use crate::practica::{LECCIONES, Leccion};
use crate::red::Red;
use crate::registro::*;

#[derive(Resource)]
pub(crate) struct Fuentes {
    pub titulo: Handle<Font>,
    pub texto: Handle<Font>,
}

impl FromWorld for Fuentes {
    fn from_world(mundo: &mut World) -> Self {
        let a = mundo.resource::<AssetServer>();
        Fuentes { titulo: a.load("fuentes/titulo.otf"), texto: a.load("fuentes/texto.otf") }
    }
}

pub(crate) const ROJO: Color = Color::srgb(0.86, 0.20, 0.22);
pub(crate) const HUESO: Color = Color::srgb(0.93, 0.90, 0.82);
pub(crate) const GRIS: Color = Color::srgb(0.62, 0.60, 0.66);
pub(crate) const ORO: Color = Color::srgb(1.0, 0.80, 0.38);
pub(crate) const NOCHE: Color = Color::srgba(0.035, 0.03, 0.06, 0.82);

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
                    (barras, avisos, socorro, (anunciar, aviso_pausa).chain(), numeros_nuevos).after(Simulacion).run_if(in_state(Pantalla::Juego)),
                    (barras_enemigas, mira).after(Encuadre).run_if(in_state(Pantalla::Juego)),
                    (marcador_ritmo, lista_remates, ofrecer, leccion).after(Simulacion).run_if(in_state(Pantalla::Juego)),
                    (subir_numeros, mover_suma).after(Encuadre),
                    cancion,
                    pantalla_completa,
                    ajustar_escala,
                ),
            );
    }
}

pub(crate) fn letra(f: &Handle<Font>, s: impl Into<String>, tam: f32, color: Color) -> impl Bundle {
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
    listo: Option<bool>,
    heroe: usize,
    rival: usize,
    dificultad: usize,
    fila: usize,
}

impl FromWorld for Eleccion {
    fn from_world(w: &mut World) -> Self {
        // La primera vez, el menú empieza en las lecciones.
        let sabe = w.get_resource::<Registro>().is_none_or(|r| r.aprendido());
        Eleccion { listo: None, heroe: 0, rival: 1, dificultad: 1, fila: if std::env::args_os().any(|a| a == "--mundo") { 10 } else if std::env::args_os().any(|a| a == "--local" || a == "--web") { 7 } else if sabe { 0 } else { 4 } }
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

const FILAS: [&str; 12] = ["La cripta", "Sin fin", "Duelo", "Dificultad", "Aprender a jugar", "Ver demostración", "Opciones", "Dos jugadores: duelo", "Dos jugadores: oleadas", "En red: cada uno en su PC", "Mundo abierto", "Salir"];

fn entrar_menu(
    mut commands: Commands,
    f: Res<Fuentes>,
    viejos: Query<Entity, With<DePartida>>,
    mut e: ResMut<Eleccion>,
    mut p: ResMut<Partida>,
    mut fijado: ResMut<Fijado>,
    mut red: ResMut<Red>,
) {
    for v in &viejos {
        commands.entity(v).despawn();
    }
    *fijado = Fijado::default();
    p.sala = 0;
    if p.modo == Modo::Mundo { p.modo = Modo::Cripta; }
    (p.local, p.juntos, p.vista) = (false, false, None);
    red.colgar();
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
                p.spawn((letra(&f.titulo, "DUELO", 62.0, HUESO), TextShadow { offset: Vec2::splat(4.0), color: Color::BLACK }));
                p.spawn(letra(&f.texto, "La cripta del Rey de los Huesos", 22.0, ORO));
            });
            p.spawn((Node { flex_direction: FlexDirection::Column, row_gap: px(0), width: px(430), padding: UiRect::all(px(6)), border_radius: BorderRadius::all(px(4)), ..default() }, BackgroundColor(Color::srgba(0.035, 0.03, 0.06, 0.6)))).with_children(|p| {
                for (i, s) in FILAS.iter().enumerate() {
                    p.spawn((Button, Opcion(i), Node { padding: UiRect::axes(px(16), px(2)), ..default() }, BackgroundColor(Color::NONE)))
                        .with_child((letra(&f.titulo, *s, 19.0, HUESO), Dato::Fila(i)));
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
    web: Option<Res<crate::navegador::Sala>>,
    teclas: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    entrada: Res<Entrada>,
    mandos: Query<(Entity, &Gamepad)>,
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
    let lado = entrada.derecha as usize + entrada.izquierda as usize * (HEROES.len() - 1);
    if lado > 0 {
        // Con dos mandos, el primero elige por J1.
        let suyo = teclas.any_just_pressed([KeyCode::KeyA, KeyCode::KeyD])
            || mandos_de(0, true, &mandos).into_iter().filter_map(|e| mandos.get(e).ok()).any(|m| m.1.any_just_pressed([GamepadButton::DPadLeft, GamepadButton::DPadRight]) || m.1.left_stick().x.abs() > 0.6);
        match e.fila {
            7 | 8 if suyo => e.heroe = (e.heroe + lado) % HEROES.len(),
            2 | 7 | 8 => e.rival = (e.rival + lado) % HEROES.len(),
            3 => e.dificultad = (e.dificultad + if entrada.derecha { 1 } else { 2 }) % 3,
            _ => e.heroe = (e.heroe + lado) % HEROES.len(),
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
    let invitado = web.as_ref().and_then(|s| s.seleccionar(e.heroe, e.rival));
    let listo = invitado.map(|(_, listo)| listo);
    if e.listo != listo { e.listo = listo; }
    if matches!(e.fila, 7 | 8) && let Some((j, listo)) = invitado {
        if e.rival != j { e.rival = j; }
        if !listo { acepta = false; }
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
        9 => {
            sig.set(Pantalla::Red);
            return;
        }
        11 => {
            salir.write(AppExit::Success);
            return;
        }
        _ => {}
    }
    p.heroe = HEROES[e.heroe];
    p.rival = HEROES[e.rival];
    (p.local, p.juntos) = (matches!(e.fila, 7 | 8), e.fila == 8);
    p.modo = match e.fila {
        1 => Modo::SinFin,
        2 | 7 => Modo::Duelo,
        4 => Modo::Practica,
        10 => Modo::Mundo,
        _ => Modo::Cripta,
    };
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
            Dato::Record if e.fila == 10 => "Valle del Eclipse    Tres sellos, un rey    V abre el mapa".into(),
            Dato::Record if matches!(e.fila, 7 | 8) && e.listo.is_some() => format!("J1 A/D  {}     J2  {}   ·   {}", f.nombre, HEROES[e.rival].ficha().nombre, if e.listo == Some(true) { "Listo · Enter para jugar" } else { "Eligiendo…" }),
            Dato::Record if matches!(e.fila, 7 | 8) => format!("J1 (A y D): {}      J2 (flechas): {}", f.nombre, HEROES[e.rival].ficha().nombre),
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

fn pantalla_pausa(mut commands: Commands, f: Res<Fuentes>, p: Res<Partida>, mandos: Query<(Entity, &Gamepad)>) {
    if p.mitades() {
        let mut lineas = Vec::new();
        for j in 0..2 {
            let mando = !mandos_de(j, true, &mandos).is_empty();
            let mueve = if mando { "la palanca" } else { ["WASD", "las flechas"][j] };
            lineas.push(format!("J{}: se mueve con {mueve}", j + 1));
            lineas.extend(controles(j, mando).split('\n').map(String::from));
            lineas.push(String::new());
        }
        if p.versus() { lineas.push("Pega cuando se cierre el aro: a tiempo haces más daño, cargas el fuerte y puedes tocar un remate.".into()); }
        if p.versus() { lineas.push("Finta al cubrirte antes del impacto (12 de aguante). Tras esquivar justo, ataca de inmediato.".into()); }
        lineas.push(if p.juntos {
            "Si tu compañero cae, quédate a su lado para levantarlo    J1 gira la cámara con el ratón; J2, con coma y punto".into()
        } else {
            "Tras recibir un golpe normal, espera un instante y esquiva para salir (44 de aguante).".into()
        });
        lineas.push("Con un mando, lo lleva J2; con dos, uno cada uno".into());
        panel(&mut commands, &f, Pantalla::Pausa, "Dos jugadores", HUESO, lineas, &["Continuar", "Opciones", "Salir al menú"]);
        return;
    }
    let mut l: Vec<String> = [
        "{M}: moverse    {S}: saltar, y otra vez en el aire    {D}: deslizarse    {E}: esquivar    {B}: bloquear",
        "{L}: ligero    {F}: fuerte    {Q}: especial    {F} en el aire: caer en picado    {L} al deslizarte: barrida",
        "Tres ligeros a tiempo llenan las cargas; con ellas, el fuerte levanta al enemigo",
        "Salta otra vez junto a una pared o columna para impulsarte, y cae sobre un enemigo para rebotar",
        "Señal roja: esquiva o bloquea. Señal violeta: también puedes saltarla",
        "Señal dorada: pulsa {B} en ese momento para un parry; tu siguiente golpe pega el doble",
        "Las armas del suelo se recogen al pasar por encima; {G} lanza la que lleves",
        "¿La música no coincide con las marcas? Toca T ocho veces al compás",
    ]
    .map(String::from)
    .into();
    if p.local {
        // En las oleadas para dos no hay racha.
        l.retain(|s| p.versus() && !s.contains("levanta al enemigo") || !s.contains("a tiempo") && !s.contains("al compás"));
        l.push(if p.invitado() { "La partida sigue mientras estás aquí" } else { "La partida está en pausa para los dos" }.into());
    }
    let mias = p.mejoras_de(p.vista.unwrap_or(0));
    if !mias.is_empty() {
        let mut v: Vec<(&str, u32)> = Vec::new();
        for m in mias {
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

/// Solo quien creó la partida puede repetirla.
fn opciones_fin(p: &Partida, otra: &'static str) -> &'static [&'static str] {
    match otra {
        _ if p.invitado() => &["Salir al menú"],
        "Revancha" => &["Revancha", "Salir al menú"],
        _ => &["Otra vez", "Salir al menú"],
    }
}

fn con_espera(p: &Partida, mut l: Vec<String>) -> Vec<String> {
    if p.invitado() {
        l.push("Tu amigo puede empezar otra: espera aquí".into());
    }
    l
}

fn pantalla_fin(web: Option<Res<crate::navegador::Sala>>, mut commands: Commands, f: Res<Fuentes>, p: Res<Partida>, compas: Res<Compas>, escucha: Res<Escucha>, mut r: ResMut<Registro>) {
    if p.modo == Modo::Practica {
        let l = vec!["Ya sabes lo básico: tres ligeros, un fuerte, y defiéndete a tiempo".into(), "La cripta te espera".into()];
        panel(&mut commands, &f, Pantalla::Fin, "¡Listo!", ORO, l, &["Repetir", "Salir al menú"]);
        return;
    }
    if p.local && p.juntos {
        let (t, c) = if p.victoria { ("Victoria", ORO) } else { ("Han caído", ROJO) };
        let l = vec![
            format!("{} y {}    Dificultad {}", p.heroe.ficha().nombre, p.rival.ficha().nombre, p.dificultad.nombre()),
            format!("Oleada {} de {}    Enemigos vencidos {}", p.oleada, p.total_oleadas(), p.bajas),
            format!("Tiempo {}:{:02}", p.tiempo as u32 / 60, p.tiempo as u32 % 60),
        ];
        panel(&mut commands, &f, Pantalla::Fin, t, c, con_espera(&p, l), opciones_fin(&p, "Otra vez"));
        return;
    }
    if p.local {
        if p.versus() && p.mitades() && web.is_some() {
            commands.spawn((DespawnOnExit(Pantalla::Fin), GlobalZIndex(8), Node {position_type:PositionType::Absolute, bottom:percent(8),width:percent(100),justify_content:JustifyContent::Center,..default()}))
                .with_child((letra(&f.titulo, "", 24.0, ORO), Revancha));
        }
        let titulo = if let (Some(v), false) = (p.vista, p.empate) {
            if p.victoria == (v == 0) { "Has ganado" } else { "Has perdido" }
        } else if p.empate { "Empate" } else if p.victoria { "Gana J1" } else { "Gana J2" };
        panel(&mut commands, &f, Pantalla::Fin, titulo, ORO, con_espera(&p, vec![format!("{}  {} – {}  {}", p.heroe.ficha().nombre, p.rondas[0], p.rondas[1], p.rival.ficha().nombre)]), opciones_fin(&p, "Revancha"));
        return;
    }
    let (t, c) = if p.victoria { ("Victoria", ORO) } else { ("Has caído", ROJO) };
    let puntos = (compas.puntos as f32 * p.dificultad.puntos()) as u32;
    r.anotar(&p, puntos, if compas.fuente == Fuente::Externa { &escucha.cancion } else { "" });
    let mut l = vec![format!("{puntos} puntos    Dificultad {}", p.dificultad.nombre())];
    l.extend(r.nuevo.iter().cloned());
    let notas = compas.perfectos + compas.buenas;
    let total = notas + compas.fallos;
    if total > 0 {
        l.push(format!("A tiempo {} %    Perfectas {}    Mejor racha {}", notas * 100 / total, compas.perfectos, compas.racha_max));
    }
    if compas.fallos > 0 {
        l.push(format!("Pronto {}    Tarde {}    Pulsos repetidos {}", compas.pronto, compas.tarde, compas.repetidos()));
        if let Some(pista) = compas.consejo() { l.push(pista.into()); }
    }
    l.push(format!("Tiempo {}:{:02}    Mejor combo {}", p.tiempo as u32 / 60, p.tiempo as u32 % 60, p.combo_max));
    match p.modo {
        Modo::Mundo => l.push(format!("Valle del Eclipse    Sellos {}/3    Ecos {}/3    Bajas {}", p.viaje.sellos(), p.viaje.ecos(), p.bajas)),
        Modo::Cripta => l.push(format!("Oleada {} de {}    Enemigos vencidos {}", p.oleada, p.total_oleadas(), p.bajas)),
        Modo::SinFin => l.push(format!("Llegaste a la oleada {}    Enemigos vencidos {}", p.oleada, p.bajas)),
        _ => {}
    }
    panel(&mut commands, &f, Pantalla::Fin, t, c, l, &["Otra vez", "Salir al menú"]);
}

#[derive(Component)]
struct Revancha;

#[allow(clippy::too_many_arguments)]
fn navegar_opciones(
    web: Option<Res<crate::navegador::Sala>>,
    mut e: ResMut<Eleccion>,
    mut p: ResMut<Partida>,
    mut cartel: Query<&mut Text, With<Revancha>>,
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
    if !pausa && p.mitades() && p.versus() && let Some(s) = web {
        if entrada.derecha || entrada.izquierda {
            e.heroe = (e.heroe + if entrada.derecha {1} else {HEROES.len()-1}) % HEROES.len();
        }
        let invitado = s.seleccionar(e.heroe, e.rival);
        if let Some((j, _)) = invitado { e.rival = j; }
        let listo = invitado.is_none_or(|(_, listo)| listo);
        if let Ok(mut t) = cartel.single_mut() {
            let [a,b] = s.puntos();
            let estado = if listo { "Enter para confirmar" } else { "J2 está eligiendo" };
            t.0 = format!("{a} – {b}    J1 A/D  {}    J2  {}    ·    {estado}", HEROES[e.heroe].ficha().nombre, HEROES[e.rival].ficha().nombre);
        }
        if acepta && fila.0 == 0 {
            if !listo { return; }
            p.heroe = HEROES[e.heroe];
            p.rival = HEROES[e.rival];
        }
    }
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

const AJUSTES: [&str; 11] = [
    "Efectos de sonido",
    "Música del juego",
    "Sensibilidad de la cámara",
    "Invertir cámara vertical",
    "Temblor de cámara",
    "Destellos",
    "Vibración del mando",
    "Calidad gráfica",
    "Retraso del sonido",
    "Música que manda",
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
                Node { padding: UiRect::axes(px(20), px(3)), width: px(620), justify_content: JustifyContent::SpaceBetween, ..default() },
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
            9 => x.ajena = !x.ajena,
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
            9 => if o.ajena { "Spotify o YouTube Music" } else { "La del juego" }.into(),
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
    let ausente = !ventana.focused && captura.is_none() && !p.automatico && p.vista.is_none() && p.tiempo > 0.5;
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

fn barra(p: &mut RelatedSpawnerCommands<ChildOf>, de: usize, ancho: f32, alto: f32, color: Color, tipo: Barra, lenta: Option<Barra>) {
    p.spawn((
        Node { width: px(ancho), height: px(alto), padding: UiRect::all(px(2)), border_radius: BorderRadius::all(px(3)), ..default() },
        BackgroundColor(NOCHE),
    ))
    .with_children(|p| {
        p.spawn(Node { width: percent(100), height: percent(100), ..default() }).with_children(|p| {
            let nodo = Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), border_radius: BorderRadius::all(px(2)), ..default() };
            if let Some(l) = lenta {
                p.spawn((nodo.clone(), BackgroundColor(Color::srgb(0.95, 0.72, 0.45)), l, De(de)));
            }
            p.spawn((nodo, BackgroundColor(color), tipo, De(de)));
        });
    });
}

fn crear_hud(web: Option<Res<crate::navegador::Vista>>, mut commands: Commands, f: Res<Fuentes>, viejo: Query<Entity, With<Hud>>, p: Res<Partida>) {
    // Al volver de la pausa el marcador sigue ahí.
    if p.tiempo > 0.0 && !viejo.is_empty() {
        return;
    }
    for v in &viejo {
        commands.entity(v).despawn();
    }
    let n = p.vistas().len();
    let raiz = Node { width: percent(100), height: percent(100), position_type: PositionType::Absolute, ..default() };
    for (j, ficha) in [p.heroe.ficha(), p.rival.ficha()].into_iter().enumerate().filter(|x| p.vistas().contains(&x.0)) {
        let nodo = Node { left: percent(if n > 1 { 50 * j as i32 } else { 0 }), width: percent(100 / n as i32), overflow: Overflow::clip(), ..raiz.clone() };
        commands.spawn((nodo, Hud, DePartida, De(j), crate::navegador::Panel))
            .with_children(|r| marcador(r, &f, &p, j, ficha, web.is_some() && p.mitades()));
    }
    commands.spawn((raiz, Hud, DePartida)).with_children(|r| {
        r.spawn(if p.mitades() {
            Node { position_type: PositionType::Absolute, top: px(12), width: percent(100), justify_content: JustifyContent::Center, ..default() }
        } else {
            Node { position_type: PositionType::Absolute, top: px(24), right: px(34), ..default() }
        })
        .with_child((letra(&f.titulo, "", 26.0, HUESO), TextShadow::default(), TextLayout::new_with_justify(if p.mitades() { Justify::Center } else { Justify::Right }), Oleada));
        r.spawn((
            Node { position_type: PositionType::Absolute, top: px(if p.mitades() { 48 } else { 30 }), width: percent(100), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(5), ..default() },
            Visibility::Hidden,
            PanelJefe,
        ))
        .with_children(|p| {
            p.spawn((letra(&f.titulo, "", 30.0, HUESO), TextShadow::default(), NombreJefe));
            barra(p, 0, 620.0, 18.0, Color::srgb(0.78, 0.12, 0.10), Barra::Jefe, Some(Barra::JefeLenta));
        });
        if p.automatico {
            r.spawn(Node { position_type: PositionType::Absolute, top: px(24), left: px(34), ..default() })
                .with_child(letra(&f.texto, "Demostración    Esc para volver", 20.0, GRIS));
        }
        if !p.local {
            r.spawn((Node { position_type: PositionType::Absolute, right: px(60), top: percent(38), flex_direction: FlexDirection::Column, align_items: AlignItems::FlexEnd, ..default() }, Combo))
                .with_children(|p| {
                    p.spawn((letra(&f.titulo, "", 64.0, ORO), TextShadow::default(), ComboTexto));
                });
            crear_racha(r, &f, 0, false);
        }
        if p.modo == Modo::Practica {
            r.spawn(Node { position_type: PositionType::Absolute, top: px(70), width: percent(100), justify_content: JustifyContent::Center, ..default() })
                .with_child((letra(&f.titulo, "", 30.0, HUESO), TextShadow::default(), TextLayout::new_with_justify(Justify::Center), Plantilla(String::new()), Ensena));
        }
    });
}

/// Vida, energía, objetos y avisos de un jugador, dentro de su parte de la ventana.
fn marcador(r: &mut RelatedSpawnerCommands<ChildOf>, f: &Fuentes, p: &Partida, j: usize, ficha: &Ficha, web: bool) {
    let invitado = web && j == 1;
    if p.versus() && web {
        let rival = if j == 0 { p.rival } else { p.heroe };
        r.spawn(Node { position_type: PositionType::Absolute, right: px(22), top: px(if invitado {76} else {22}), flex_direction: FlexDirection::Column, align_items: AlignItems::FlexEnd, row_gap:px(5), ..default() })
            .with_children(|r| {
                r.spawn((letra(&f.titulo, format!("J{}  {}", 2-j, rival.ficha().nombre), 22.0, HUESO), TextShadow::default()));
                barra(r, 1-j, 248.0, 14.0, ROJO, Barra::Vida, Some(Barra::VidaLenta));
                barra(r, 1-j, 248.0, 8.0, Color::srgb(0.42, 0.78, 0.36), Barra::Aguante, None);
            });
    }
    let borde = if p.mitades() { 22 } else { 34 };
    r.spawn(Node { position_type: PositionType::Absolute, left: px(borde), top: if invitado { px(12) } else { Val::Auto }, bottom: if invitado { Val::Auto } else { px(borde - 4) }, flex_direction: FlexDirection::Column, row_gap: px(5), ..default() })
        .with_children(|r| {
            r.spawn((Node { column_gap: px(6), row_gap: px(6), flex_wrap: FlexWrap::Wrap, max_width: px(420), ..default() }, crate::botin::Bolsa, De(j)));
            r.spawn((Node { column_gap: px(12), align_items: AlignItems::Center, ..default() }, crate::botin::EnMano, De(j)));
            let (nombre, color) = if p.local { (format!("J{}  {}", j + 1, ficha.nombre), COLOR_JUGADOR[j]) } else { (ficha.nombre.into(), HUESO) };
            r.spawn((letra(&f.titulo, nombre, 28.0, color), TextShadow::default()));
            barra(r, j, 360.0, 22.0, Color::srgb(0.80, 0.16, 0.18), Barra::Vida, Some(Barra::VidaLenta));
            barra(r, j, 300.0, 12.0, Color::srgb(0.42, 0.78, 0.36), Barra::Aguante, None);
            let c = ficha.color;
            barra(r, j, 300.0, 12.0, Color::linear_rgb(c[0], c[1], c[2]), Barra::Energia, None);
            r.spawn((letra(&f.texto, "", 15.0, if p.mitades() { HUESO } else { GRIS }), TextShadow { offset: Vec2::splat(1.5), color: if p.mitades() { Color::BLACK } else { Color::NONE } }, Plantilla(String::new()), crate::botin::Ayuda, De(j)));
        });
    r.spawn(Node { position_type: PositionType::Absolute, top: percent(24), width: percent(100), justify_content: JustifyContent::Center, ..default() })
        .with_child((letra(&f.titulo, "", if p.mitades() { 46.0 } else { 76.0 }, HUESO), TextShadow { offset: Vec2::splat(3.0), color: Color::BLACK }, Aviso(0.0), De(j)));
    if p.local {
        r.spawn(Node { position_type: PositionType::Absolute, top: percent(36), width: percent(100), justify_content: JustifyContent::Center, ..default() })
            .with_child((letra(&f.titulo, "", 25.0, HUESO), TextShadow::default(), TextLayout::new_with_justify(Justify::Center), Socorro, De(j)));
    }
    if p.versus() {
        crear_racha(r, f, j, p.mitades());
    }
    r.spawn((
        Node { position_type: PositionType::Absolute, width: px(16), height: px(16), border: UiRect::all(px(3)), border_radius: BorderRadius::all(px(8)), ..default() },
        BorderColor::all(ORO),
        Visibility::Hidden,
        Mira,
        De(j),
    ));
}

/// Qué hacer cuando cae uno de los dos.
#[derive(Component)]
struct Socorro;

fn socorro(p: Res<Partida>, heroes: Query<(&Actor, &De)>, mut q: Query<(&mut Text, &De), With<Socorro>>) {
    let caido = heroes.iter().find(|h| !h.0.vivo()).map(|h| h.1.0).filter(|_| p.juntos && p.t_final.is_none());
    for (mut t, de) in &mut q {
        let s = match caido {
            None => String::new(),
            Some(_) if p.auxilio > 0.0 => format!("Levantando... {:.0} %", (p.auxilio / LEVANTAR * 100.0).min(100.0)),
            Some(j) if j == de.0 => format!("Has caído. J{} puede levantarte", 2 - j),
            Some(j) => format!("J{} ha caído. Quédate a su lado para levantarlo", j + 1),
        };
        if t.0 != s {
            t.0 = s;
        }
    }
}

fn jefe<'a>(p: &Partida, mut otros: impl Iterator<Item = &'a Actor>) -> Option<&'a Actor> {
    otros.find(|a| a.clase.es_jefe() || p.modo == Modo::Duelo)
}

#[allow(clippy::type_complexity)]
fn barras(
    real: Res<Time<Real>>,
    p: Res<Partida>,
    heroes: Query<(&Actor, &De)>,
    otros: Query<&Actor, Ajeno>,
    mut q: Query<(&Barra, &De, &mut Node)>,
    mut panel: Single<&mut Visibility, With<PanelJefe>>,
    mut nombre: Single<&mut Text, With<NombreJefe>>,
) {
    let j = jefe(&p, otros.iter());
    panel.set_if_neq(if j.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    if let Some(j) = j
        && nombre.0 != j.clase.ficha().nombre
    {
        nombre.0 = j.clase.ficha().nombre.into();
    }
    let vida_jefe = j.map_or(0.0, |j| j.vida / j.vida_max);
    for (b, de, mut n) in &mut q {
        let Some((h, _)) = heroes.iter().find(|h| h.1 == de) else { continue };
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
    otros: Query<&Actor, Ajeno>,
    mut oleada: Single<&mut Text, (With<Oleada>, Without<ComboTexto>)>,
    combo: Option<Single<(&mut Text, &mut TextColor), With<ComboTexto>>>,
) {
    let vivos = otros.iter().filter(|a| a.vivo()).count();
    let s = match p.modo {
        Modo::Mundo => String::new(),
        _ if p.versus() => format!("Ronda {}\nJ1  {} – {}  J2", p.oleada, p.rondas[0], p.rondas[1]),
        Modo::Duelo | Modo::Practica => String::new(),
        _ if p.oleada == 0 => "Prepárate".into(),
        _ if p.local => format!("Oleada {} de {}    Quedan {}", p.oleada, p.total_oleadas(), vivos + p.cola.len()),
        Modo::SinFin => format!("Oleada {}    Quedan {}\n{} puntos", p.oleada, vivos + p.cola.len(), c.puntos),
        _ => format!("Oleada {} de {}    Quedan {}\n{} puntos", p.oleada, p.total_oleadas(), vivos + p.cola.len(), c.puntos),
    };
    if oleada.0 != s {
        oleada.0 = s;
    }
    let Some(mut combo) = combo else { return };
    let s = if p.combo >= 2 && p.t_combo > 0.1 { format!("{} golpes", p.combo) } else { String::new() };
    if combo.0.0 != s {
        combo.0.0 = s;
    }
    combo.1.0 = ORO.with_alpha((p.t_combo * 2.0).clamp(0.0, 1.0));
}

/// En red, avisa de que quien lleva la partida la ha pausado.
fn aviso_pausa(red: Res<Red>, mut q: Query<(&mut Text, &mut TextColor, &mut Aviso)>) {
    if red.pausado {
        for (mut t, mut c, mut a) in &mut q {
            t.0 = "En pausa".into();
            c.0 = HUESO;
            a.0 = 0.3;
        }
    }
}

fn anunciar(
    real: Res<Time<Real>>,
    p: Res<Partida>,
    mut sucesos: MessageReader<Suceso>,
    mut previo: Local<(usize, bool, bool)>,
    heroes: Query<(&Transform, &De, &Actor)>,
    mut q: Query<(&mut Text, &mut TextColor, &mut Aviso, &De)>,
) {
    // Con `donde`, solo se entera el jugador más cercano: a quien le pasa.
    let mut decir_a = |donde: Option<Vec3>, s: &str, c: Color, dura: f32| {
        let quien = donde.and_then(|p| heroes.iter().min_by(|a, b| a.0.translation.distance_squared(p).total_cmp(&b.0.translation.distance_squared(p)))).map(|h| h.1);
        for (mut texto, mut color, mut aviso, _) in q.iter_mut().filter(|a| quien.is_none_or(|d| d == a.3)) {
            texto.0 = s.into();
            color.0 = c;
            aviso.0 = dura;
        }
    };
    for s in sucesos.read() {
        match s {
            Suceso::Parada { heroe, pos } if *heroe || p.versus() => decir_a(Some(*pos), "¡Parry! Contraataca", ORO, 0.9),
            Suceso::EsquivaPerfecta { heroe, pos } if *heroe || p.versus() => decir_a(Some(*pos), if p.versus() { "¡Esquiva! Ataca ya" } else { "Esquiva perfecta" }, Color::srgb(0.65, 0.85, 1.0), 0.7),
            Suceso::Remate { remate, .. } => {
                if let Some(r) = REMATES.iter().find(|r| r.0 == *remate) {
                    decir_a(None, &format!("¡{}!", r.1), ORO, 1.0);
                }
            }
            Suceso::GuardiaRota { pos } => decir_a(Some(*pos), "Guardia rota", ROJO, 0.9),
            _ => {}
        }
    }
    let mut decir = |s: &str, c, dura| decir_a(None, s, c, dura);
    let ahora = (p.oleada, p.t_final.is_some(), p.entre.is_some());
    if ahora != *previo {
        *previo = ahora;
        match (p.t_final.is_some(), p.modo) {
            (false, _) if p.versus() && p.entre.is_some() => match heroes.iter().find(|h| h.2.vivo()).map(|h| h.1.0) {
                Some(j) => decir(&format!("Ronda para J{}", j + 1), COLOR_JUGADOR[j], ENTRE_RONDAS - 0.4),
                None => decir("Han caído los dos", HUESO, ENTRE_RONDAS - 0.4),
            },
            (false, _) if p.versus() && p.oleada > 1 => {
                let ultima = p.rondas.iter().all(|r| r + 1 >= RONDAS_GANAR);
                decir(&if ultima { "¡Ronda final!".into() } else { format!("Ronda {}", p.oleada) }, HUESO, 1.8);
            }
            (true, Modo::Mundo) if p.victoria => decir("El valle es libre", ORO, 3.0),
            (true, Modo::Cripta) if p.victoria => decir("La cripta calla", ORO, 3.0),
            (true, _) if p.local => {}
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
    for (mut texto, mut color, mut aviso, _) in &mut q {
        aviso.0 = (aviso.0 - real.delta_secs()).max(0.0);
        if aviso.0 <= 0.0 && !texto.0.is_empty() {
            // La sombra no sigue al alfa del texto: hay que vaciarlo.
            texto.0.clear();
        }
        color.0 = color.0.with_alpha((aviso.0 * 3.0).min(1.0));
    }
}

// ---------- Ritmo ----------

#[derive(Component)]
struct Rango;
#[derive(Component)]
struct Racha;
/// Símbolo de una secuencia: (remate, posición).
#[derive(Component)]
struct Simbolo(usize, usize);
#[derive(Component)]
struct Cancion;

/// `media`: en media pantalla va más pequeño y sin nombrar teclas, que cada uno tiene las suyas.
fn crear_racha(r: &mut RelatedSpawnerCommands<ChildOf>, f: &Fuentes, de: usize, media: bool) {
    r.spawn(Node { position_type: PositionType::Absolute, right: px(if media { 22 } else { 60 }), top: percent(50), flex_direction: FlexDirection::Column, align_items: AlignItems::FlexEnd, ..default() })
        .with_children(|p| {
            p.spawn((letra(&f.titulo, "", 88.0, HUESO), TextShadow { offset: Vec2::splat(3.0), color: Color::BLACK }, Rango, De(de)));
            p.spawn((letra(&f.texto, "", if media { 17.0 } else { 20.0 }, HUESO), TextShadow::default(), Racha, De(de)));
        });
    r.spawn(Node { position_type: PositionType::Absolute, left: px(if media { 22 } else { 34 }), top: percent(34), flex_direction: FlexDirection::Column, row_gap: px(8), ..default() })
        .with_children(|p| {
            for (i, (_, nombre, notas)) in REMATES.iter().enumerate() {
                p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(2), ..default() }).with_children(|p| {
                    p.spawn((letra(&f.texto, *nombre, 17.0, HUESO), TextShadow::default()));
                    p.spawn(Node { column_gap: px(4), ..default() }).with_children(|p| {
                        for (j, n) in notas.iter().enumerate() {
                            let s = match n {
                                Accion::Ligero if media => "Lig",
                                Accion::Fuerte if media => "Fue",
                                Accion::Esquivar if media => "Esq",
                                Accion::Ligero => "{l}",
                                Accion::Fuerte => "{f}",
                                Accion::Esquivar => "{e}",
                                Accion::Especial => "{Q}",
                                Accion::Saltar => "{S}",
                                Accion::Deslizar => "{D}",
                                Accion::Lanzar => "{G}",
                            };
                            p.spawn((
                                Node { width: px(38), height: px(24), align_items: AlignItems::Center, justify_content: JustifyContent::Center, border_radius: BorderRadius::all(px(3)), ..default() },
                                BackgroundColor(NOCHE),
                                Simbolo(i, j),
                                De(de),
                            ))
                            .with_child((letra(&f.texto, "", 14.0, HUESO), Plantilla(s.into())));
                        }
                    });
                });
            }
        });
}

#[derive(Component)]
struct Cartas;

/// Tres mejoras entre las que elegir al limpiar una oleada; con dos jugadores, cada
/// uno en su parte y a su aire.
fn ofrecer(mut commands: Commands, f: Res<Fuentes>, iconos: Res<Iconos>, p: Res<Partida>, mandos: Query<(Entity, &Gamepad)>, ya: Query<(Entity, &De), With<Cartas>>) {
    for j in 0..2 {
        let elegida = if j == 0 { p.elige } else { p.elige2 };
        let puestas = ya.iter().find(|c| c.1.0 == j);
        let Some(oferta) = p.oferta.filter(|_| !p.automatico && p.vistas().contains(&j) && elegida.is_none()) else {
            if let Some((e, _)) = puestas {
                commands.entity(e).despawn();
            }
            continue;
        };
        if puestas.is_some() {
            continue;
        }
        let mando = !mandos_de(j, p.mitades(), &mandos).is_empty();
        // Medidas de las cartas: en media ventana, más pequeñas.
        let (ancho, imagen, titulo, nombre_t, texto_t, aire) = if p.mitades() { (176, 76, 30.0, 23.0, 16.0, 10) } else { (250, 104, 42.0, 30.0, 18.0, 16) };
        commands
            .spawn((
                Node { position_type: PositionType::Absolute, left: percent(if p.mitades() { 50 * j as i32 } else { 0 }), width: percent(100 / p.vistas().len() as i32), top: percent(26), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(12), ..default() },
                Cartas, crate::navegador::Panel,
                De(j),
                DePartida,
            ))
            .with_children(|r| {
                r.spawn((letra(&f.titulo, "Elige una mejora", titulo, ORO), TextShadow::default()));
                r.spawn(Node { column_gap: px(aire), ..default() }).with_children(|r| {
                    for (i, m) in oferta.iter().enumerate() {
                        let (nombre, que) = m.texto();
                        let boton = if p.mitades() { elegir_con(j, i, mando).into() } else { format!("{{{}}}", i + 1) };
                        r.spawn((
                            Node { width: px(ancho), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(6), padding: UiRect::all(px(aire)), border_radius: BorderRadius::all(px(5)), ..default() },
                            BackgroundColor(Color::srgba(0.035, 0.03, 0.06, 0.88)),
                        ))
                        .with_children(|c| {
                            c.spawn((letra(&f.titulo, "", 24.0, ROJO), Plantilla(boton)));
                            c.spawn((iconos.imagen(m.icono()), Node { width: px(imagen), height: px(imagen), ..default() }));
                            c.spawn(letra(&f.titulo, nombre, nombre_t, HUESO));
                            c.spawn((letra(&f.texto, que, texto_t, HUESO), TextLayout::new_with_justify(Justify::Center)));
                        });
                    }
                });
            });
    }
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
fn marcador_ritmo(
    comun: Res<Compas>,
    flujo: Res<crate::flujo::Flujo>,
    p: Res<Partida>,
    oidos: Query<(&Oido, &De)>,
    mut rangos: Query<(&mut Text, &mut TextColor, &mut TextFont, &De), With<Rango>>,
    mut rachas: Query<(&mut Text, &De), (With<Racha>, Without<Rango>)>,
) {
    for (mut texto, mut color, mut letra_, de) in &mut rangos {
        let c = ritmo_de(&comun, &oidos, de);
        let letra = if c.activo() { RANGOS[c.rango()].1 } else { "" };
        if texto.0 != letra {
            texto.0 = letra.into();
            color.0 = color_rango(c);
        }
        // La letra late con la música.
        let tam = ((88.0 + 14.0 * c.latido()) * if p.mitades() { 0.7 } else { 1.0 }).round();
        if letra_.font_size != tam && !letra.is_empty() {
            letra_.font_size = tam;
        }
    }
    for (mut texto, de) in &mut rachas {
        let c = ritmo_de(&comun, &oidos, de);
        let s = if comun.fuente == Fuente::Propia && flujo.parada() {
            "La música se ha parado\nPega con el latido para que vuelva".into()
        } else if !c.activo() || c.racha == 0 {
            String::new()
        } else if p.versus() {
            // Entre personas el premio de daño es menor: ver `factor_duelo`.
            format!("Racha {}", c.racha)
        } else {
            format!("Racha {}    Daño x{:.2}", c.racha, RANGOS[c.rango()].2)
        };
        if texto.0 != s {
            texto.0 = s;
        }
    }
}

/// En un duelo cada uno lleva su ritmo; si no, el de la partida.
fn ritmo_de<'a>(comun: &'a Compas, oidos: &'a Query<(&Oido, &De)>, de: &De) -> &'a Compas {
    oidos.iter().find(|o| o.1 == de).map_or(comun, |o| &o.0.c)
}

fn lista_remates(comun: Res<Compas>, oidos: Query<(&Oido, &De)>, mut q: Query<(&Simbolo, &De, &mut BackgroundColor)>) {
    for (s, de, mut b) in &mut q {
        let c = ritmo_de(&comun, &oidos, de);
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

fn cancion(c: Res<Compas>, p: Res<Partida>, e: Res<Escucha>, o: Res<Opciones>, mut t: Single<&mut Text, With<Cancion>>) {
    let s = if !e.toques.is_empty() {
        format!("Toca T al ritmo de la música: {} de {TOQUES}", e.toques.len())
    } else if e.t_ajuste > 0.0 {
        format!("Sincronizado: {:+.0} ms", e.ajuste * 1000.0)
    } else {
        match c.fuente {
            Fuente::Externa if !p.local => format!("{}\n{:.0} pulsos por minuto    T: sincronizar", e.cancion, 60.0 / c.periodo),
            _ if e.oyendo && !p.local => format!("{}\nBuscando el ritmo...", e.cancion),
            // Entre dos, ese rincón es del segundo jugador.
            _ if !o.ajena || p.local => String::new(),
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
    dura: f32,
    lado: f32,
    /// De 0 a 1: cuánto salta al aparecer.
    fuerza: f32,
}

/// «¡Perfecto!», «Bien»...
#[derive(Component)]
struct Veredicto;

#[derive(Component)]
struct BarraEnemiga(Entity);

#[allow(clippy::too_many_arguments)]
fn numeros_nuevos(compas: Res<Compas>, p: Res<Partida>, capas: Res<Capas>, ojos: Ojos, mut commands: Commands, objetivo: Res<Objetivo>, donde: Query<(&Actor, &Transform)>, f: Res<Fuentes>, mut sucesos: MessageReader<Suceso>, mut n: Local<u32>, heroes: Query<(&Transform, &De, &Oido)>, previos: Query<(Entity, &De), With<Veredicto>>, mut sumas: Query<(Entity, &mut Suma, &mut Text)>) {
    for s in sucesos.read() {
        if let Suceso::Nota { pos, juicio, dorada } = *s {
            // En un duelo la nota es de quien está en ese sitio, y solo la ve él.
            let autor = heroes.iter().min_by(|a, b| a.0.translation.distance_squared(pos).total_cmp(&b.0.translation.distance_squared(pos)));
            let j = autor.map_or(0, |a| a.1.0);
            if !p.vistas().contains(&j) {
                continue;
            }
            // Solo se lee el último: uno sobre otro no se entienden.
            for (e, _) in previos.iter().filter(|x| x.1.0 == j) {
                commands.entity(e).try_despawn();
            }
            let (texto, tam, color) = match juicio {
                Juicio::Perfecto | Juicio::Bien if dorada => ("¡Doble!", 36.0, ORO),
                Juicio::Perfecto => ("¡Perfecto!", 30.0, ORO),
                Juicio::Bien => ("Bien", 24.0, Color::srgb(0.65, 0.85, 1.0)),
                Juicio::Fuera => (autor.map_or(compas.aviso_fallo(), |a| MOTIVOS[a.2.motivo as usize % MOTIVOS.len()]), 23.0, Color::srgb(1.0, 0.58, 0.42)),
            };
            // Se lee sobre el enemigo, que es donde está la vista.
            let rival = heroes.iter().find(|h| h.1.0 != j).map(|h| h.0.translation + Vec3::Y * 2.3);
            let mundo = rival.unwrap_or_else(|| objetivo.0.and_then(|e| donde.get(e).ok()).map_or(pos + Vec3::Y * 2.7, |(a, t)| t.translation + Vec3::Y * 2.3 * a.clase.ficha().escala));
            commands.spawn((
                letra(&f.titulo, texto, tam, color),
                TextShadow { offset: Vec2::splat(2.0), color: Color::BLACK },
                Node { position_type: PositionType::Absolute, left: px(-300), ..default() },
                Numero { mundo, vida: 0.55, dura: 0.8, lado: -1.0, fuerza: 0.0 },
                Veredicto,
                De(j),
                ChildOf(capas.0[j]),
                DePartida,
            ));
        }
        // Cada vista lleva los suyos; de lejos, los del otro solo estorban.
        let vistas: Vec<usize> = p.vistas().filter(|j| !p.mitades() || s.pos().is_some_and(|d| ojos.distancia(*j, d) < 17.0)).collect();
        // Daño: cuánto, de qué color y a quién.
        let (pos, dano, color, victima) = match *s {
            Suceso::Impacto { pos, dano, a_heroe: true, .. } if !p.versus() => (pos, dano, ROJO, None),
            Suceso::Impacto { pos, dano, elemento, victima, .. } => {
                let color = match elemento {
                    Some(e) => claro(e.color()),
                    None if dano > 45.0 => ORO,
                    None => HUESO,
                };
                (pos, dano, color, Some(victima))
            }
            Suceso::Quemadura { pos, dano } => (pos, dano, claro(Elemento::Fuego.color()), None),
            Suceso::Contra { pos } => {
                for j in vistas {
                commands.spawn((
                    letra(&f.titulo, "¡Contraataque!", 44.0, ORO),
                    TextShadow { offset: Vec2::splat(3.0), color: Color::BLACK },
                    Node { position_type: PositionType::Absolute, left: px(-400), ..default() },
                    Numero { mundo: pos + Vec3::Y * 1.3, vida: 1.0, dura: 1.0, lado: -2.0, fuerza: 1.0 },
                    De(j),
                    ChildOf(capas.0[j]),
                    DePartida,
                ));
                }
                continue;
            }
            _ => continue,
        };
        *n += 1;
        let quema = matches!(s, Suceso::Quemadura { .. });
        // Crece con el daño, sin llegar a tapar la pelea.
        let tam = if quema { 24.0 } else { 34.0 + (dano * 0.38).min(38.0) };
        let dura = if quema { 0.6 } else { 1.0 };
        for &j in &vistas {
            commands.spawn((
                letra(&f.titulo, format!("{:.0}", dano.max(1.0)), tam, color),
                TextShadow { offset: Vec2::splat(3.0), color: Color::BLACK },
                Node { position_type: PositionType::Absolute, left: px(-200), ..default() },
                Numero { mundo: pos + Vec3::Y * 0.4, vida: dura, dura, lado: (*n * 2 % 5) as f32 - 2.0, fuerza: (dano / 60.0).min(1.0) },
                De(j),
                ChildOf(capas.0[j]),
                DePartida,
            ));
        }
        let Some(victima) = victima else { continue };
        // Suma de los golpes seguidos al mismo enemigo.
        let mut seguia = false;
        for (_, mut x, mut t) in sumas.iter_mut().filter(|(_, x, _)| x.victima == victima && x.vida > 0.25) {
            seguia = true;
            (x.total, x.golpes, x.vida) = (x.total + dano, x.golpes + 1, 1.6);
            if x.golpes > 1 {
                t.0 = format!("Total {:.0}", x.total);
            }
        }
        if seguia {
            continue;
        }
        // A solas solo cuenta el último enemigo; entre dos, cada uno tiene el suyo.
        for (e, x, _) in &sumas {
            if !p.local || x.victima == victima {
                commands.entity(e).try_despawn();
            }
        }
        for j in vistas {
            commands.spawn((
                letra(&f.titulo, "", 30.0, ORO),
                TextShadow { offset: Vec2::splat(2.0), color: Color::BLACK },
                Node { position_type: PositionType::Absolute, left: px(-400), ..default() },
                Suma { victima, total: dano, golpes: 1, vida: 1.6, mundo: pos },
                De(j),
                ChildOf(capas.0[j]),
                DePartida,
            ));
        }
    }
}

/// Aclara un color para que se lea como texto.
fn claro(c: [f32; 3]) -> Color {
    Color::srgb(0.2 + c[0] * 0.8, 0.2 + c[1] * 0.8, 0.2 + c[2] * 0.8)
}

/// Daño acumulado sobre un enemigo; se queda a su lado mientras le sigan pegando.
#[derive(Component)]
struct Suma {
    victima: Entity,
    total: f32,
    golpes: u32,
    vida: f32,
    mundo: Vec3,
}

fn mover_suma(
    real: Res<Time<Real>>,
    mut commands: Commands,
    ojos: Ojos,
    actores: Query<(&Actor, &Transform)>,
    mut q: Query<(Entity, &De, &mut Suma, &mut Node, &mut UiTransform, &mut TextColor, &mut TextShadow)>,
) {
    for (e, de, mut s, mut nodo, mut ut, mut c, mut sombra) in &mut q {
        s.vida -= real.delta_secs();
        if s.vida <= 0.0 {
            commands.entity(e).try_despawn();
            continue;
        }
        if let Ok((a, t)) = actores.get(s.victima) {
            s.mundo = t.translation + Vec3::Y * 1.5 * a.clase.ficha().escala;
        }
        if let Some(p) = ojos.ver(de.0, s.mundo) {
            (nodo.left, nodo.top) = (px(p.x + 84.0), px((p.y + 34.0).max(96.0)));
        }
        ut.scale = Vec2::splat(1.0 + 0.35 * ((s.vida - 1.45) / 0.15).clamp(0.0, 1.0));
        let alfa = (s.vida * 3.0).min(1.0);
        c.0 = c.0.with_alpha(alfa);
        sombra.color = Color::BLACK.with_alpha(alfa);
    }
}

fn subir_numeros(
    real: Res<Time<Real>>,
    mut commands: Commands,
    ojos: Ojos,
    mut q: Query<(Entity, &De, &mut Numero, &mut Node, &mut UiTransform, &mut TextColor, &mut TextShadow, Has<Veredicto>)>,
) {
    for (e, de, mut n, mut nodo, mut ut, mut c, mut sombra, veredicto) in &mut q {
        n.vida -= real.delta_secs();
        if n.vida <= 0.0 {
            commands.entity(e).try_despawn();
            continue;
        }
        let t = n.dura - n.vida;
        let k = t / n.dura;
        if let Some(p) = ojos.ver(de.0, n.mundo) {
            // Salta y se queda flotando cerca del golpe.
            let sube = 1.0 - (1.0 - k).powi(3);
            nodo.left = px(p.x - 20.0 + n.lado * 34.0 * sube);
            // Deja libre la señal de parada sobre la cabeza del enemigo.
            if veredicto {
                let derecha = p.x < ojos.ancho(de.0) * 0.5;
                nodo.left = px(p.x + if derecha { 58.0 } else { -58.0 });
                ut.translation.x = percent(if derecha { 0.0 } else { -100.0 });
            }
            // Sin tapar la barra del jefe.
            nodo.top = px((p.y - 24.0 - 74.0 * sube).max(96.0));
        }
        // Aparece grande y encoge de golpe; más cuanto más duele.
        ut.scale = Vec2::splat(1.0 + (0.5 + 0.7 * n.fuerza) * (1.0 - t / 0.13).max(0.0));
        let alfa = (n.vida * 4.0).min(1.0);
        c.0 = c.0.with_alpha(alfa);
        sombra.color = Color::BLACK.with_alpha(alfa);
    }
}

#[allow(clippy::type_complexity)]
fn barras_enemigas(
    mut commands: Commands,
    p: Res<Partida>,
    ojos: Ojos,
    capas: Res<Capas>,
    nuevos: Query<(Entity, &Actor, Option<&De>), Added<Actor>>,
    actores: Query<(&Actor, &Transform, Has<De>)>,
    mut q: Query<(Entity, &BarraEnemiga, &De, &mut Node, &mut Visibility, &Children)>,
    mut rellenos: Query<&mut Node, Without<BarraEnemiga>>,
) {
    for (e, a, de) in &nuevos {
        // La barra del otro jugador solo hace falta en la vista del que no es él.
        let sobra = if de.is_some() { !p.local } else { a.clase.es_jefe() || p.modo == Modo::Duelo };
        if sobra {
            continue;
        }
        let (ancho, color) = de.map_or((66, ROJO), |d| (92, COLOR_JUGADOR[d.0]));
        for j in p.vistas().filter(|j| de.is_none_or(|d| d.0 != *j)) {
            commands
                .spawn((
                    Node { position_type: PositionType::Absolute, width: px(ancho), height: px(8), padding: UiRect::all(px(2)), ..default() },
                    BackgroundColor(NOCHE),
                    Visibility::Hidden,
                    BarraEnemiga(e),
                    De(j),
                    ChildOf(capas.0[j]),
                    DePartida,
                ))
                .with_child((Node { height: percent(100), ..default() }, BackgroundColor(color)));
        }
    }
    for (e, b, de, mut nodo, mut vis, hijos) in &mut q {
        let Ok((a, tf, jugador)) = actores.get(b.0) else {
            commands.entity(e).despawn();
            continue;
        };
        let pos = tf.translation + Vec3::Y * 2.75 * a.clase.ficha().escala;
        let donde = ojos.ver(de.0, pos);
        let ver = a.vivo() && (a.vida < a.vida_max || jugador) && donde.is_some();
        vis.set_if_neq(if ver { Visibility::Visible } else { Visibility::Hidden });
        if let (true, Some(d)) = (ver, donde) {
            nodo.left = px(d.x - if jugador { 46.0 } else { 33.0 });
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
    ojos: Ojos,
    actores: Query<(&Actor, &Transform)>,
    mut miras: Query<(&De, &mut Node, &mut Visibility), With<Mira>>,
) {
    for (de, mut nodo, mut vis) in &mut miras {
        let donde = fijado.0[de.0].and_then(|e| actores.get(e).ok()).and_then(|(a, tf)| ojos.ver(de.0, tf.translation + Vec3::Y * 1.2 * a.clase.ficha().escala));
        vis.set_if_neq(if donde.is_some() { Visibility::Visible } else { Visibility::Hidden });
        if let Some(p) = donde {
            (nodo.left, nodo.top) = (px(p.x - 8.0), px(p.y - 8.0));
        }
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

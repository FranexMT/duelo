//! Vestíbulo de las partidas en red: crear una, unirse a la de otro y acordar a qué se juega.

use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use bevy::state::state_scoped::DespawnOnExit;

use crate::datos::{Clase, HEROES};
use crate::entrada::Entrada;
use crate::interfaz::{Fuentes, GRIS, HUESO, NOCHE, ORO, ROJO, letra};
use crate::partida::*;
use crate::red::*;

pub struct SalaPlugin;

impl Plugin for SalaPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Sala>()
            .add_systems(OnEnter(Pantalla::Red), entrar)
            .add_systems(Update, (conversar, escribir, navegar, pintar).chain().run_if(in_state(Pantalla::Red)));
    }
}

#[derive(Resource)]
struct Sala {
    fila: usize,
    heroe: usize,
    dificultad: usize,
    juntos: bool,
    /// Lo que se ha escrito para unirse.
    direccion: String,
    mias: Vec<(&'static str, String)>,
}

impl Default for Sala {
    fn default() -> Self {
        Sala { fila: 0, heroe: 0, dificultad: 1, juntos: true, direccion: String::new(), mias: Vec::new() }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Fila {
    Crear,
    Unirse,
    Juego,
    Dificultad,
    Heroe,
    Empezar,
    Volver,
}

/// Lo que se puede hacer ahora.
fn filas(red: &Red) -> &'static [Fila] {
    use Fila::*;
    if red.creada() {
        // Siempre las mismas: al entrar el amigo, nada se mueve bajo el cursor.
        &[Juego, Dificultad, Heroe, Empezar, Volver]
    } else if red.unidos() {
        &[Heroe, Volver]
    } else if red.llamando() {
        &[Volver]
    } else {
        &[Crear, Unirse, Volver]
    }
}

const MAX_FILAS: usize = 5;

#[derive(Component)]
struct Renglon(usize);
#[derive(Component)]
struct Rotulo(usize);
#[derive(Component)]
enum Nota {
    Estado,
    Aviso,
}

fn entrar(mut commands: Commands, f: Res<Fuentes>, mut s: ResMut<Sala>, mut p: ResMut<Partida>, mut red: ResMut<Red>, viejos: Query<Entity, With<DePartida>>) {
    for v in &viejos {
        commands.entity(v).try_despawn();
    }
    *p = Partida { dificultad: p.dificultad, ..default() };
    red.buscar();
    (s.fila, s.mias) = (0, Vec::new());
    commands
        .spawn((
            Node { width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::Center, row_gap: px(8), ..default() },
            BackgroundColor(Color::srgba(0.02, 0.015, 0.04, 0.86)),
            DespawnOnExit(Pantalla::Red),
        ))
        .with_children(|r| {
            r.spawn((letra(&f.titulo, "Jugar en red", 64.0, HUESO), TextShadow { offset: Vec2::splat(4.0), color: Color::BLACK }));
            r.spawn((letra(&f.texto, "", 22.0, ORO), Nota::Aviso));
            for i in 0..MAX_FILAS {
                r.spawn((Button, Renglon(i), Node { padding: UiRect::axes(px(26), px(7)), width: px(620), justify_content: JustifyContent::Center, ..default() }, BackgroundColor(Color::NONE)))
                    .with_child((letra(&f.titulo, "", 28.0, HUESO), Rotulo(i)));
            }
            r.spawn((Node { padding: UiRect::axes(px(24), px(14)), margin: UiRect::top(px(14)), max_width: px(860), border_radius: BorderRadius::all(px(4)), ..default() }, BackgroundColor(NOCHE)))
                .with_child((letra(&f.texto, "", 20.0, HUESO), TextLayout::new_with_justify(Justify::Center), Nota::Estado));
            r.spawn(letra(&f.texto, "Arriba y abajo: elegir    Izquierda y derecha: cambiar    Enter: aceptar    Esc: volver", 16.0, GRIS));
        });
}

fn trato(s: &Sala) -> Trato {
    Trato { juntos: s.juntos, dificultad: Dificultad::TODAS[s.dificultad], anfitrion: HEROES[s.heroe] }
}

fn conversar(mut commands: Commands, mut red: ResMut<Red>, s: Res<Sala>, mut p: ResMut<Partida>, viejos: Query<Entity, With<DePartida>>, mut sig: ResMut<NextState<Pantalla>>) {
    if red.creada() {
        red.atender(trato(&s));
    } else {
        red.presentarse(HEROES[s.heroe]);
        escuchar_sala(&mut red, &mut commands, &mut p, &viejos, &mut sig);
    }
}

/// La dirección se teclea con su fila elegida. Solo números, puntos y dos puntos: así no
/// choca con las letras que mueven el menú.
fn escribir(mut teclas: MessageReader<KeyboardInput>, red: Res<Red>, mut s: ResMut<Sala>) {
    let elegida = filas(&red).get(s.fila) == Some(&Fila::Unirse);
    for t in teclas.read().filter(|t| elegida && t.state.is_pressed()) {
        match &t.logical_key {
            Key::Character(c) => {
                for c in c.chars().filter(|c| c.is_ascii_digit() || matches!(c, '.' | ':')) {
                    if s.direccion.len() < 21 {
                        s.direccion.push(c);
                    }
                }
            }
            Key::Backspace => _ = s.direccion.pop(),
            _ => {}
        }
    }
}

/// A quién se llamará: lo escrito o, si no hay nada, la partida oída en la red.
fn destino(s: &Sala, red: &Red) -> Option<String> {
    if s.direccion.is_empty() { red.cerca.clone() } else { Some(s.direccion.clone()) }
}

fn navegar(
    mut commands: Commands,
    entrada: Res<Entrada>,
    mut red: ResMut<Red>,
    mut s: ResMut<Sala>,
    mut p: ResMut<Partida>,
    q: Query<(Ref<Interaction>, &Renglon)>,
    mut sig: ResMut<NextState<Pantalla>>,
) {
    let lista = filas(&red);
    if s.fila >= lista.len() {
        s.fila = 0;
    }
    if entrada.arriba || entrada.abajo {
        s.fila = (s.fila + if entrada.abajo { 1 } else { lista.len() - 1 }) % lista.len();
    }
    let mut acepta = entrada.acepta;
    for (i, r) in &q {
        if i.is_changed() && *i != Interaction::None && r.0 < lista.len() {
            s.fila = r.0;
            acepta |= *i == Interaction::Pressed;
        }
    }
    let fila = lista[s.fila];
    let paso = |n: usize| if entrada.izquierda { n - 1 } else { (entrada.derecha || acepta) as usize };
    match fila {
        Fila::Juego => s.juntos ^= entrada.izquierda || entrada.derecha || acepta,
        Fila::Dificultad => s.dificultad = (s.dificultad + paso(3)) % 3,
        Fila::Heroe => s.heroe = (s.heroe + paso(HEROES.len())) % HEROES.len(),
        _ => {}
    }
    if entrada.atras || acepta && fila == Fila::Volver {
        // Primero se deja la partida; desde fuera, se vuelve al menú.
        if red.creada() || red.llamando() || red.unidos() {
            red.buscar();
            red.aviso.clear();
            s.fila = 0;
        } else {
            sig.set(Pantalla::Menu);
        }
        return;
    }
    if !acepta {
        return;
    }
    match fila {
        Fila::Crear => {
            red.aviso.clear();
            match red.crear() {
                Ok(()) => (s.fila, s.mias) = (0, direcciones()),
                Err(_) => {
                    red.buscar();
                    red.aviso = format!("No se pudo crear: el puerto {PUERTO} está ocupado. ¿Hay otro juego abierto?");
                }
            }
        }
        Fila::Unirse => match destino(&s, &red) {
            Some(d) => red.unirse(&d),
            None => red.aviso = "Escribe la dirección que ve tu amigo en su pantalla".into(),
        },
        Fila::Empezar => {
            let (t, Some(rival)) = (trato(&s), red.amigo.filter(|_| red.unidos())) else { return };
            *p = de_anfitrion(t, rival);
            commands.run_system_cached(empezar);
            sig.set(Pantalla::Juego);
        }
        _ => {}
    }
}

/// La partida tal como la empieza quien la crea.
pub fn de_anfitrion(t: Trato, rival: Clase) -> Partida {
    Partida {
        local: true,
        juntos: t.juntos,
        vista: Some(0),
        modo: if t.juntos { Modo::Cripta } else { Modo::Duelo },
        dificultad: t.dificultad,
        heroe: t.anfitrion,
        rival,
        ..default()
    }
}

fn juego(juntos: bool) -> &'static str {
    if juntos { "Oleadas, juntos" } else { "Duelo, uno contra otro" }
}

fn estado(s: &Sala, red: &Red) -> String {
    let nombre = |c: Clase| c.ficha().nombre;
    if red.creada() {
        if let Some(a) = red.amigo.filter(|_| red.unidos()) {
            return format!("Tu amigo está dentro y juega con {}. Cuando quieras, empieza.", nombre(a));
        }
        let mut t = String::from("Esperando a tu amigo. Que elija «Unirse» y escriba:\n");
        for (red, ip) in &s.mias {
            t += &format!("{ip}   ({red})\n");
        }
        if s.mias.is_empty() {
            t += "(este equipo no está conectado a ninguna red)\n";
        }
        return t + "Si está en otra casa, los dos necesitan la misma red de Tailscale o Hamachi.";
    }
    if red.unidos() {
        return red.trato.map_or(String::new(), |t| {
            format!("{}    Dificultad {}\nTu amigo juega con {}. Falta que empiece la partida.", juego(t.juntos), t.dificultad.nombre(), nombre(t.anfitrion))
        });
    }
    if red.llamando() {
        return "Llamando a tu amigo...".into();
    }
    match &red.cerca {
        Some(ip) if s.direccion.is_empty() => format!("Hay una partida en tu red ({ip}). Elige «Unirse» para entrar."),
        _ => "Uno crea la partida y el otro se une escribiendo la dirección que le salga al primero.\nSi están en la misma red, aparece sola.".into(),
    }
}

fn pintar(
    s: Res<Sala>,
    red: Res<Red>,
    mut renglones: Query<(&Renglon, &mut Node, &mut BackgroundColor)>,
    mut rotulos: Query<(&Rotulo, &mut Text), Without<Nota>>,
    mut notas: Query<(&Nota, &mut Text), Without<Rotulo>>,
) {
    let lista = filas(&red);
    for (r, mut n, mut b) in &mut renglones {
        let ver = if r.0 < lista.len() { Display::Flex } else { Display::None };
        if n.display != ver {
            n.display = ver;
        }
        b.0 = if r.0 == s.fila { ROJO } else { Color::NONE };
    }
    for (r, mut t) in &mut rotulos {
        let texto = match lista.get(r.0) {
            None => String::new(),
            Some(Fila::Crear) => "Crear partida".into(),
            Some(Fila::Unirse) => match destino(&s, &red) {
                Some(d) => format!("Unirse a {d}"),
                None => "Unirse a: escribe su dirección".into(),
            },
            Some(Fila::Juego) => juego(s.juntos).into(),
            Some(Fila::Dificultad) => format!("Dificultad: {}", Dificultad::TODAS[s.dificultad].nombre()),
            Some(Fila::Heroe) => format!("Tu héroe: {}", HEROES[s.heroe].ficha().nombre),
            Some(Fila::Empezar) => if red.unidos() { "Empezar" } else { "Empezar (falta tu amigo)" }.into(),
            Some(Fila::Volver) => "Volver".into(),
        };
        if t.0 != texto {
            t.0 = texto;
        }
    }
    for (n, mut t) in &mut notas {
        let texto = match n {
            Nota::Estado => estado(&s, &red),
            Nota::Aviso => red.aviso.clone(),
        };
        if t.0 != texto {
            t.0 = texto;
        }
    }
}

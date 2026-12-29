//! Navegación de menús con teclado o mando, nombres de los botones según el
//! dispositivo en uso y vibración.

use bevy::input::gamepad::{GamepadConnection, GamepadConnectionEvent, GamepadRumbleIntensity, GamepadRumbleRequest};
use bevy::prelude::*;
use std::time::Duration;

use crate::actor::*;
use crate::compas::Juicio;
use crate::jugador::mandos_de;
use crate::partida::*;
use crate::registro::Opciones;

/// Pulsaciones de menú de este cuadro.
#[derive(Resource, Default)]
pub struct Entrada {
    pub arriba: bool,
    pub abajo: bool,
    pub izquierda: bool,
    pub derecha: bool,
    pub acepta: bool,
    pub atras: bool,
    /// Lo último que se tocó fue un mando.
    pub mando: bool,
    palanca: Vec2,
}

impl Entrada {
    /// Cambia `{L}` y compañía por el botón que toca.
    pub fn rellenar(&self, s: &str) -> String {
        let nombres = [
            ("{L}", "clic izquierdo", "RB"),
            ("{F}", "clic derecho", "RT"),
            ("{S}", "Espacio", "A"),
            ("{E}", "Mayús", "B"),
            ("{B}", "F", "LB"),
            ("{D}", "C", "LT"),
            ("{Q}", "Q", "X"),
            ("{G}", "G", "Y"),
            ("{M}", "WASD", "la palanca izquierda"),
            ("{l}", "Izq", "RB"),
            ("{f}", "Der", "RT"),
            ("{e}", "May", "B"),
            ("{1}", "1", "Cruceta izquierda"),
            ("{2}", "2", "Cruceta arriba"),
            ("{3}", "3", "Cruceta derecha"),
        ];
        let s = nombres.iter().fold(s.to_string(), |s, (k, tecla, boton)| s.replace(k, if self.mando { boton } else { tecla }));
        // Mayúscula al empezar cada apartado, separados por cuatro espacios.
        let grande = |t: &str| t.chars().next().map_or(String::new(), |c| c.to_uppercase().collect::<String>() + &t[c.len_utf8()..]);
        s.split("    ").map(grande).collect::<Vec<_>>().join("    ")
    }
}

/// Texto con botones dentro: se reescribe al cambiar de dispositivo.
#[derive(Component)]
pub struct Plantilla(pub String);

pub struct EntradaPlugin;

impl Plugin for EntradaPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Entrada>()
            .add_systems(PreUpdate, leer.after(bevy::input::InputSystems))
            .add_systems(Update, (escribir, vibrar.after(Simulacion), elegir_mejora.before(Simulacion).run_if(in_state(Pantalla::Juego))));
    }
}

/// Controles de cada jugador cuando son dos, según tenga mando o no.
pub fn controles(j: usize, mando: bool) -> &'static str {
    match (mando, j) {
        (true, _) => "RB ligero   RT fuerte   X especial   LB bloqueo   A salto\nB esquiva   LT desliza   Y lanza el arma   R3 fija",
        (_, 0) => "E ligero   R fuerte   Q especial   F bloqueo   Espacio salto\nMayús izq. esquiva   C desliza   G lanza el arma   Tab fija",
        _ => "J ligero   K fuerte   L especial   U bloqueo   I salto\nO esquiva   Mayús der. desliza   P lanza el arma   H fija",
    }
}

/// Botón de cada mejora cuando eligen dos.
pub fn elegir_con(j: usize, i: usize, mando: bool) -> &'static str {
    if mando { ["Cruceta izq.", "Cruceta arriba", "Cruceta der."][i] } else { [["1", "2", "3"], ["8", "9", "0"]][j][i] }
}

fn leer(
    teclas: Res<ButtonInput<KeyCode>>,
    raton: Res<ButtonInput<MouseButton>>,
    mandos: Query<&Gamepad>,
    mut conexiones: MessageReader<GamepadConnectionEvent>,
    mut e: ResMut<Entrada>,
) {
    use KeyCode::*;
    let boton = |b| mandos.iter().any(|m| m.just_pressed(b));
    let p = mandos.iter().map(|m| m.left_stick()).fold(Vec2::ZERO, |a, b| if b.length() > a.length() { b } else { a });
    // La palanca cuenta una vez por cada empujón.
    let antes = e.palanca;
    let empuja = |v: f32, a: f32| v > 0.6 && a <= 0.6;
    let mando = if mandos.iter().any(|m| m.get_just_pressed().next().is_some()) || p.length() > 0.6 {
        true
    } else if teclas.get_just_pressed().next().is_some() || raton.get_just_pressed().next().is_some() {
        false
    } else {
        e.mando
    };
    let mando = mando && !conexiones.read().any(|c| matches!(c.connection, GamepadConnection::Disconnected));
    let nueva = Entrada {
        arriba: teclas.any_just_pressed([ArrowUp, KeyW]) || boton(GamepadButton::DPadUp) || empuja(p.y, antes.y),
        abajo: teclas.any_just_pressed([ArrowDown, KeyS]) || boton(GamepadButton::DPadDown) || empuja(-p.y, -antes.y),
        izquierda: teclas.any_just_pressed([ArrowLeft, KeyA]) || boton(GamepadButton::DPadLeft) || empuja(-p.x, -antes.x),
        derecha: teclas.any_just_pressed([ArrowRight, KeyD]) || boton(GamepadButton::DPadRight) || empuja(p.x, antes.x),
        acepta: teclas.any_just_pressed([Enter, NumpadEnter]) || boton(GamepadButton::South),
        atras: teclas.just_pressed(Escape) || boton(GamepadButton::East),
        mando,
        palanca: p,
    };
    *e = nueva;
}

fn escribir(e: Res<Entrada>, mut previo: Local<bool>, mut q: Query<(Ref<Plantilla>, &mut Text)>) {
    let cambia = *previo != e.mando;
    *previo = e.mando;
    for (p, mut t) in &mut q {
        if cambia || p.is_changed() {
            t.0 = e.rellenar(&p.0);
        }
    }
}

fn elegir_mejora(web: Option<Res<crate::navegador::Mando>>, teclas: Res<ButtonInput<KeyCode>>, mandos: Query<(Entity, &Gamepad)>, mut p: ResMut<Partida>) {
    if p.oferta.is_none() || p.automatico {
        return;
    }
    use KeyCode::*;
    let mitades = p.mitades();
    for j in p.vistas() {
        let suyos = mandos_de(j, mitades, &mandos);
        for (i, boton) in [GamepadButton::DPadLeft, GamepadButton::DPadUp, GamepadButton::DPadRight].into_iter().enumerate() {
            let tecla = [[Digit1, Digit2, Digit3], [Digit8, Digit9, Digit0]][if mitades { j } else { 0 }][i];
            if (mitades && j == 1 && web.as_ref().is_some_and(|w| w.0.just_pressed(tecla))) || teclas.just_pressed(tecla) || suyos.iter().filter_map(|e| mandos.get(*e).ok()).any(|m| m.1.just_pressed(boton)) {
                *(if j == 0 { &mut p.elige } else { &mut p.elige2 }) = Some(i);
            }
        }
    }
}

fn vibrar(
    o: Res<Opciones>,
    e: Res<Entrada>,
    p: Res<Partida>,
    mandos: Query<(Entity, &Gamepad)>,
    actores: Query<(&Transform, &De), With<Actor>>,
    mut sucesos: MessageReader<Suceso>,
    mut pide: MessageWriter<GamepadRumbleRequest>,
) {
    for s in sucesos.read() {
        let (fuerte, suave, ms) = match s {
            Suceso::Impacto { a_heroe, .. } if *a_heroe || p.versus() => (0.8, 0.3, 180),
            Suceso::Contra { .. } | Suceso::Final { .. } => (0.7, 0.2, 110),
            Suceso::Parada { heroe, .. } if *heroe || p.versus() => (0.6, 0.6, 160),
            Suceso::Remate { .. } => (0.6, 0.6, 160),
            Suceso::Nota { juicio: Juicio::Perfecto, .. } => (0.0, 0.35, 60),
            _ => continue,
        };
        if !o.vibracion || !(e.mando || p.mitades()) || p.automatico {
            continue;
        }
        // Con dos jugadores vibra el mando del que lo siente: el más cercano al suceso.
        let quien = match s.pos().filter(|_| p.local) {
            Some(d) => actores.iter().min_by(|a, b| a.0.translation.distance_squared(d).total_cmp(&b.0.translation.distance_squared(d))).map_or(0, |a| a.1.0),
            None => 0,
        };
        // En red, lo que le pasa al otro no se siente aquí.
        if p.local && !p.vistas().contains(&quien) {
            continue;
        }
        for gamepad in mandos_de(quien, p.mitades(), &mandos) {
            pide.write(GamepadRumbleRequest::Add {
                duration: Duration::from_millis(ms),
                intensity: GamepadRumbleIntensity { strong_motor: fuerte, weak_motor: suave },
                gamepad,
            });
        }
    }
}

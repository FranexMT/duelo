//! Navegación de menús con teclado o mando, nombres de los botones según el
//! dispositivo en uso y vibración.

use bevy::input::gamepad::{GamepadConnection, GamepadConnectionEvent, GamepadRumbleIntensity, GamepadRumbleRequest};
use bevy::prelude::*;
use std::time::Duration;

use crate::actor::*;
use crate::compas::Juicio;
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
            ("{E}", "Espacio", "B"),
            ("{B}", "Mayús", "LB"),
            ("{Q}", "Q", "X"),
            ("{M}", "WASD", "la palanca izquierda"),
            ("{l}", "Izq", "RB"),
            ("{f}", "Der", "RT"),
            ("{e}", "Esp", "B"),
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

fn elegir_mejora(teclas: Res<ButtonInput<KeyCode>>, mandos: Query<&Gamepad>, mut p: ResMut<Partida>) {
    if p.oferta.is_none() || p.automatico {
        return;
    }
    for (i, (tecla, boton)) in [
        (KeyCode::Digit1, GamepadButton::DPadLeft),
        (KeyCode::Digit2, GamepadButton::DPadUp),
        (KeyCode::Digit3, GamepadButton::DPadRight),
    ]
    .into_iter()
    .enumerate()
    {
        if teclas.just_pressed(tecla) || mandos.iter().any(|m| m.just_pressed(boton)) {
            p.elige = Some(i);
        }
    }
}

fn vibrar(
    o: Res<Opciones>,
    e: Res<Entrada>,
    p: Res<Partida>,
    mandos: Query<Entity, With<Gamepad>>,
    mut sucesos: MessageReader<Suceso>,
    mut pide: MessageWriter<GamepadRumbleRequest>,
) {
    for s in sucesos.read() {
        let (fuerte, suave, ms) = match s {
            Suceso::Impacto { a_heroe: true, .. } => (0.8, 0.3, 180),
            Suceso::Parada { heroe: true, .. } | Suceso::Remate { .. } => (0.6, 0.6, 160),
            Suceso::Nota { juicio: Juicio::Perfecto, .. } => (0.0, 0.35, 60),
            _ => continue,
        };
        if !o.vibracion || !e.mando || p.automatico {
            continue;
        }
        for gamepad in &mandos {
            pide.write(GamepadRumbleRequest::Add {
                duration: Duration::from_millis(ms),
                intensity: GamepadRumbleIntensity { strong_motor: fuerte, weak_motor: suave },
                gamepad,
            });
        }
    }
}

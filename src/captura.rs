//! Con DUELO_CAPTURA=<carpeta> el juego se juega solo a tiempo fijo, guarda
//! imágenes y sale. DUELO_ESCENA=<héroe>,<oleada>[,duelo|,oferta|,fin] elige qué mostrar;
//! DUELO_ESCENA=teclas maneja el juego con el teclado. Con DUELO_MEDIR=<segundos>
//! se juega solo a velocidad real y escribe cuánto tardan.

use bevy::input::{ButtonState, keyboard::KeyboardInput};
use bevy::prelude::*;
use bevy::render::view::window::screenshot::{Screenshot, save_to_disk};
use bevy::time::TimeUpdateStrategy;
use std::time::Duration;

use crate::datos::HEROES;
use crate::partida::*;

#[derive(Resource)]
pub struct Guion {
    carpeta: String,
    heroe: usize,
    oleada: usize,
    duelo: bool,
    /// Recorre menús y controles con pulsaciones de teclado.
    teclas: bool,
    /// Muestra la elección de mejoras tras la oleada pedida.
    oferta: bool,
    /// Muestra la pantalla final.
    fin: bool,
    cuadro: u32,
}

pub struct CapturaPlugin;

impl Plugin for CapturaPlugin {
    fn build(&self, app: &mut App) {
        if let Some(dura) = std::env::var("DUELO_MEDIR").ok().and_then(|s| s.parse().ok()) {
            app.insert_resource(Medida { dura, t: 0.0, cuadros: Vec::new() })
                .insert_resource(crate::sonido::Silencio(true))
                .add_systems(Update, medir);
        }
        let Ok(carpeta) = std::env::var("DUELO_CAPTURA") else { return };
        let escena = std::env::var("DUELO_ESCENA").unwrap_or_default();
        let mut it = escena.split(',');
        let mut num = || it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let (heroe, oleada) = (num(), num());
        app.insert_resource(Guion { carpeta, heroe, oleada, duelo: escena.ends_with("duelo"), teclas: escena == "teclas", oferta: escena.ends_with("oferta"), fin: escena.ends_with("fin"), cuadro: 0 })
            .insert_resource(crate::sonido::Silencio(true))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)))
            .add_systems(Update, dirigir_captura)
            .add_systems(PreUpdate, teclear.before(bevy::input::InputSystems));
    }
}

#[derive(Resource)]
struct Medida {
    dura: f32,
    t: f32,
    cuadros: Vec<f32>,
}

#[allow(clippy::too_many_arguments)]
fn medir(
    mut commands: Commands,
    mut m: ResMut<Medida>,
    mut p: ResMut<Partida>,
    real: Res<Time<Real>>,
    pantalla: Res<State<Pantalla>>,
    mut sig: ResMut<NextState<Pantalla>>,
    mut w: Single<&mut Window>,
    lienzo: Res<crate::lienzo::Lienzo>,
    mut salir: MessageWriter<AppExit>,
) {
    if *pantalla.get() == Pantalla::Menu && m.t == 0.0 {
        m.t = 0.001;
        w.resolution.set(1900.0, 1000.0);
        w.position = WindowPosition::At(IVec2::new(1930, 40));
        p.automatico = true;
        commands.run_system_cached(empezar);
        commands.queue(|w: &mut World| w.resource_mut::<Partida>().oleada = 3);
        sig.set(Pantalla::Juego);
        return;
    }
    if m.t == 0.0 {
        return;
    }
    m.t += real.delta_secs();
    // Los primeros segundos compilan sombreadores.
    if m.t > 5.0 {
        m.cuadros.push(real.delta_secs() * 1000.0);
    }
    if m.t > 5.0 + m.dura {
        m.cuadros.sort_by(f32::total_cmp);
        let (n, c) = (m.cuadros.len(), &m.cuadros);
        let media = c.iter().sum::<f32>() / n as f32;
        println!(
            "{} x {} al {:.0} %: media {media:.2} ms ({:.0} por segundo), mediana {:.2}, 99 % {:.2}, peor {:.2}",
            w.physical_width(), w.physical_height(), lienzo.escala() * 100.0, 1000.0 / media, c[n / 2], c[n * 99 / 100], c[n - 1]
        );
        salir.write(AppExit::Success);
    }
}

fn dirigir_captura(
    mut commands: Commands,
    mut g: ResMut<Guion>,
    mut p: ResMut<Partida>,
    pantalla: Res<State<Pantalla>>,
    mut sig: ResMut<NextState<Pantalla>>,
    mut heroe: Query<&mut crate::actor::Actor, With<Jugador>>,
    mut salir: MessageWriter<AppExit>,
) {
    if *pantalla.get() == Pantalla::Carga {
        return;
    }
    g.cuadro += 1;
    let c = g.cuadro;
    if g.teclas {
        if FOTOS.contains(&c) {
            let ruta = format!("{}/teclas_{c:04}.png", g.carpeta);
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(ruta));
        }
        if c > 1040 {
            salir.write(AppExit::Success);
        }
        return;
    }
    if c == 60 {
        p.heroe = HEROES[g.heroe % 4];
        p.rival = HEROES[(g.heroe + 1) % 4];
        p.modo = if g.duelo { Modo::Duelo } else { Modo::Cripta };
        p.automatico = !g.oferta;
        commands.run_system_cached(empezar);
        sig.set(Pantalla::Juego);
    }
    if c == 63 {
        p.oleada = g.oleada;
        p.sala = g.oleada / 5 % 2;
        p.en_pelea = g.oferta;
        p.espera = 0.5;
        for mut h in &mut heroe {
            h.energia = 100.0;
        }
    }
    if g.fin && c == 500 {
        (p.victoria, p.t_final) = (true, Some(0.0));
    }
    if c == 50 || (c > 100 && c.is_multiple_of(40)) {
        let ruta = format!("{}/{}-{}{}_{c:04}.png", g.carpeta, g.heroe, g.oleada, if g.oferta { "of" } else { "" });
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(ruta));
    }
    if c > if g.oferta { 150 } else { 900 } {
        salir.write(AppExit::Success);
    }
}

use KeyCode::*;

/// (cuadro, tecla, cuadros que se mantiene).
const TECLAS: &[(u32, KeyCode, u32)] = &[
    (30, ArrowRight, 3),
    (60, Enter, 3), // Aprender a jugar: es la fila inicial sin registro.
    (90, KeyW, 90),
    (330, KeyJ, 3),
    (365, KeyJ, 3),
    (400, KeyJ, 3),
    (434, KeyK, 3),
    (520, Escape, 3),
    (550, ArrowDown, 3),
    (560, Enter, 3), // Opciones.
    (590, ArrowDown, 3),
    (600, ArrowLeft, 3),
    (640, Escape, 3),
    (670, ArrowUp, 3),
    (680, Enter, 3), // Salir al menú.
    (720, ArrowUp, 3),
    (730, ArrowRight, 3), // Dificultad.
    (740, ArrowUp, 3),
    (750, ArrowRight, 3), // Rival.
    (780, Enter, 3),
];
const FOTOS: &[u32] = &[50, 170, 260, 336, 440, 535, 620, 655, 765, 1010];

fn teclear(g: Res<Guion>, ventana: Single<Entity, With<bevy::window::PrimaryWindow>>, mut salida: MessageWriter<KeyboardInput>) {
    if !g.teclas {
        return;
    }
    for &(cuando, key_code, dura) in TECLAS {
        let state = if g.cuadro == cuando {
            ButtonState::Pressed
        } else if g.cuadro == cuando + dura {
            ButtonState::Released
        } else {
            continue;
        };
        salida.write(KeyboardInput {
            key_code,
            logical_key: bevy::input::keyboard::Key::Dead(None),
            state,
            text: None,
            repeat: false,
            window: *ventana,
        });
    }
}

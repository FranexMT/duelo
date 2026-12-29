// En Windows, sin ventana de consola detrás.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use bevy::prelude::*;
use duelo3d::*;

/// Los modelos van junto al ejecutable si se distribuye; si no, en el proyecto.
fn carpeta_de_modelos() -> String {
    let junto = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("assets")));
    match junto {
        Some(p) if p.is_dir() => p.to_string_lossy().into_owned(),
        // Fuera de este equipo la carpeta del proyecto no existe.
        _ if cfg!(windows) => "assets".into(),
        _ => concat!(env!("CARGO_MANIFEST_DIR"), "/assets").into(),
    }
}

/// Sin esto, el sistema pide el sonido en bloques de un tercio de segundo: los
/// golpes suenan tarde y el compás no se puede seguir.
fn pedir_sonido_inmediato() {
    // La última acorta la cola de 100 a 46 ms: cada golpe se oye antes.
    let cola = "{ alsa.period-bytes = 4096 alsa.buffer-bytes = 16384 }";
    for (nombre, valor) in [("PULSE_LATENCY_MSEC", "30"), ("PIPEWIRE_LATENCY", "512/48000"), ("PIPEWIRE_ALSA", cola)] {
        if std::env::var_os(nombre).is_none() {
            // Seguro: aún no hay más hilos.
            unsafe { std::env::set_var(nombre, valor) };
        }
    }
}

fn main() {
    pedir_sonido_inmediato();
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window { title: "Duelo 3D".into(), resolution: (1280, 720).into(),
                // Menos cuadros en cola: lo que pulsas se ve antes. El límite lo pone `lienzo`.
                present_mode: bevy::window::PresentMode::AutoNoVsync,
                desired_maximum_frame_latency: std::num::NonZeroU32::new(1),
                ..default() }),
            ..default()
        }).set(AssetPlugin { file_path: carpeta_de_modelos(), ..default() }))
        .add_plugins((
            partida::Reglas,
            registro::RegistroPlugin,
            practica::PracticaPlugin,
            animacion::AnimacionPlugin,
            (escenario::EscenarioPlugin, mundo::MundoPlugin, cielo::CieloPlugin, prado::PradoPlugin, coliseo::ColiseoPlugin),
            camara::CamaraPlugin,
            lienzo::LienzoPlugin,
            entrada::EntradaPlugin,
            jugador::JugadorPlugin,
            efectos::EfectosPlugin,
            interfaz::InterfazPlugin,
            (marcas::MarcasPlugin, botin::BotinPlugin),
            (sonido::SonidoPlugin, flujo::FlujoPlugin),
            escucha::EscuchaPlugin,
            (captura::CapturaPlugin, red::RedPlugin, sala::SalaPlugin, navegador::NavegadorPlugin),
        ))
        .run();
}

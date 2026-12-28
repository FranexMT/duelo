use bevy::prelude::*;
use duelo3d::*;

/// Los modelos van junto al ejecutable si se distribuye; si no, en el proyecto.
fn carpeta_de_modelos() -> String {
    let junto = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("assets")));
    match junto {
        Some(p) if p.is_dir() => p.to_string_lossy().into_owned(),
        _ => concat!(env!("CARGO_MANIFEST_DIR"), "/assets").into(),
    }
}

fn main() {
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
            escenario::EscenarioPlugin,
            camara::CamaraPlugin,
            lienzo::LienzoPlugin,
            entrada::EntradaPlugin,
            jugador::JugadorPlugin,
            efectos::EfectosPlugin,
            interfaz::InterfazPlugin,
            sonido::SonidoPlugin,
            escucha::EscuchaPlugin,
            captura::CapturaPlugin,
        ))
        .run();
}

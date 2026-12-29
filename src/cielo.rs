//! Cielo y luz del valle: atmósfera, sol bajo, sombras largas y oclusión.
//! En la cripta se quita todo y vuelve su luna.
use crate::{
    camara::Camara,
    escenario::Luna,
    interfaz::{Fuentes, letra},
    partida::{Modo, Pantalla, Partida},
    registro::Opciones,
};
use bevy::{
    core_pipeline::prepass::NormalPrepass,
    light::{
        CascadeShadowConfig, CascadeShadowConfigBuilder, SunDisk,
    },
    pbr::{
        Atmosphere, AtmosphereSettings, ScatteringMedium, ScreenSpaceAmbientOcclusion,
        ScreenSpaceAmbientOcclusionQualityLevel,
    },
    prelude::*,
    render::{Render, RenderApp, RenderSystems, render_resource::PipelineCache},
};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

/// Hacia dónde está el sol: bajo y al noroeste, a un lado del camino al Trono.
const SOL: Vec3 = Vec3::new(-0.78, 0.46, -0.52);
pub(crate) const LUNA: Vec3 = Vec3::new(9.0, 19.0, 6.0);

pub struct CieloPlugin;

impl Plugin for CieloPlugin {
    fn build(&self, app: &mut App) {
        let cuenta = Compilando::default();
        app.insert_resource(cuenta.clone()).add_systems(Update, (cambiar, adornar, telon));
        if let Some(dibujo) = app.get_sub_app_mut(RenderApp) {
            dibujo.insert_resource(cuenta).add_systems(Render, contar.in_set(RenderSystems::Cleanup));
        }
    }
}

/// Sombreadores que la gráfica aún está preparando; lo comparten el juego y el dibujo.
#[derive(Resource, Clone, Default)]
struct Compilando(Arc<AtomicUsize>);

fn contar(cache: Res<PipelineCache>, c: Res<Compilando>) {
    c.0.store(cache.waiting_pipelines().count(), Ordering::Relaxed);
}

/// Tapa la entrada al valle mientras se preparan: lo que falta se vería como un hueco azul.
#[derive(Component, Default)]
struct Telon {
    t: f32,
    /// Cuadros seguidos sin nada pendiente.
    listos: u32,
}

fn telon(
    mut commands: Commands,
    p: Res<Partida>,
    pantalla: Res<State<Pantalla>>,
    f: Res<Fuentes>,
    real: Res<Time<Real>>,
    c: Res<Compilando>,
    mut fuera: Local<bool>,
    mut q: Query<(Entity, &mut Telon)>,
) {
    let exterior = p.modo == Modo::Mundo
        && match pantalla.get() {
            Pantalla::Juego => true,
            // Volver de una pausa no es entrar otra vez.
            Pantalla::Pausa | Pantalla::Opciones => *fuera,
            _ => false,
        };
    if std::mem::replace(&mut *fuera, exterior) != exterior && exterior {
        commands
            .spawn((
                Telon::default(),
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    height: percent(100),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(Color::srgb(0.024, 0.055, 0.077)),
                GlobalZIndex(i32::MAX),
            ))
            .with_child(letra(&f.titulo, "Valle del Eclipse", 46., Color::srgb(1., 0.8, 0.4)));
    }
    for (e, mut telon) in &mut q {
        telon.t += real.delta_secs();
        telon.listos = if c.0.load(Ordering::Relaxed) == 0 { telon.listos + 1 } else { 0 };
        // Los primeros cuadros aún no han pedido nada. Pase lo que pase, a los 8 s se abre.
        if !exterior || telon.t > 0.4 && telon.listos > 8 || telon.t > 8. {
            commands.entity(e).despawn();
        }
    }
}

/// Sombras de la cripta: cortas, que es donde está todo.
pub(crate) fn sombras_cripta() -> CascadeShadowConfig {
    CascadeShadowConfigBuilder { maximum_distance: 30.0, first_cascade_far_bound: 12.0, num_cascades: 2, ..default() }.build()
}

/// Al entrar y salir del valle.
pub(crate) fn cambiar(
    mut commands: Commands,
    p: Res<Partida>,
    mut fuera: Local<bool>,
    mut ambiente: ResMut<GlobalAmbientLight>,
    luna: Single<(Entity, &mut Transform), With<Luna>>,
) {
    let exterior = p.modo == Modo::Mundo;
    if std::mem::replace(&mut *fuera, exterior) == exterior {
        return;
    }
    let (luna, mut tf) = luna.into_inner();
    *tf = Transform::from_translation(if exterior { SOL } else { LUNA }).looking_at(Vec3::ZERO, Vec3::Y);
    (ambiente.color, ambiente.brightness) =
        if exterior { (Color::srgb(0.70, 0.78, 1.0), 1300.0) } else { (Color::srgb(0.55, 0.6, 1.0), 170.0) };
    if exterior {
        commands.entity(luna).insert((
            SunDisk { angular_size: 0.05, intensity: 0.05 },
            CascadeShadowConfigBuilder { maximum_distance: 95.0, first_cascade_far_bound: 13.0, num_cascades: 3, ..default() }.build(),
        ));
    } else {
        commands.entity(luna).insert(sombras_cripta()).remove::<SunDisk>();
    }
}

/// Lo que más cuesta depende del ajuste de calidad: el cielo, unos 4 ms por cuadro en una
/// RTX 3000, se quita en Baja; la oclusión solo se pone en Alta. Los rayos volumétricos de
/// Bevy costaban 21 ms: en su lugar la niebla se tiñe hacia el sol (`escenario::ambientar`).
fn adornar(
    mut commands: Commands,
    p: Res<Partida>,
    o: Res<Opciones>,
    mut antes: Local<(bool, bool)>,
    mut medios: ResMut<Assets<ScatteringMedium>>,
    cams: Query<(Entity, &Camara)>,
) {
    let exterior = p.modo == Modo::Mundo;
    let ahora = (exterior && o.calidad != 3, exterior && o.calidad == 1);
    if std::mem::replace(&mut *antes, ahora) == ahora {
        return;
    }
    // Bevy 0.18 solo admite una cámara con atmósfera; el valle es de una persona.
    let Some((cam, _)) = cams.iter().find(|c| c.1.de == 0) else { return };
    let mut cam = commands.entity(cam);
    if ahora.0 {
        cam.insert((
            Atmosphere::earthlike(medios.add(ScatteringMedium::default())),
            AtmosphereSettings {
                aerial_view_lut_max_distance: 400.0,
                aerial_view_lut_size: UVec3::splat(16),
                aerial_view_lut_samples: 4,
                sky_view_lut_size: UVec2::new(256, 128),
                sky_view_lut_samples: 12,
                transmittance_lut_samples: 20,
                multiscattering_lut_dirs: 32,
                multiscattering_lut_samples: 10,
                ..default()
            },
        ));
    } else {
        cam.remove::<(Atmosphere, AtmosphereSettings)>();
    }
    if ahora.1 {
        cam.insert(ScreenSpaceAmbientOcclusion {
            quality_level: ScreenSpaceAmbientOcclusionQualityLevel::Low,
            ..default()
        });
    } else {
        cam.remove::<(ScreenSpaceAmbientOcclusion, NormalPrepass)>();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use bevy::state::app::StatesPlugin;

    #[test]
    fn el_telon_sale_al_entrar_en_el_valle_y_no_al_quitar_la_pausa() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<Pantalla>()
            .insert_resource(Partida { modo: Modo::Mundo, ..default() })
            .insert_resource(Fuentes { titulo: default(), texto: default() })
            .init_resource::<Compilando>()
            .add_systems(Update, telon);
        let mut ir = |a: Pantalla| {
            app.world_mut().resource_mut::<NextState<Pantalla>>().set(a);
            app.update();
            let w = app.world_mut();
            let hay = w.query::<&Telon>().iter(w).count();
            // Se abre solo cuando no queda nada por preparar.
            for mut t in w.query::<&mut Telon>().iter_mut(w) {
                (t.t, t.listos) = (1., 20);
            }
            app.update();
            let w = app.world_mut();
            assert_eq!(w.query::<&Telon>().iter(w).count(), 0);
            hay
        };
        assert_eq!(ir(Pantalla::Menu), 0);
        assert_eq!(ir(Pantalla::Juego), 1);
        for p in [Pantalla::Pausa, Pantalla::Opciones, Pantalla::Pausa, Pantalla::Juego] {
            assert_eq!(ir(p), 0, "{p:?}");
        }
        assert_eq!(ir(Pantalla::Menu), 0);
        assert_eq!(ir(Pantalla::Juego), 1);
    }
}

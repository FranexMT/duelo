//! Cielo y luz del valle: atmósfera, sol bajo, sombras largas y oclusión.
//! En la cripta se quita todo y vuelve su luna.
use crate::{
    camara::Camara,
    escenario::Luna,
    partida::{Modo, Partida},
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
};

/// Hacia dónde está el sol: bajo y al noroeste, a un lado del camino al Trono.
const SOL: Vec3 = Vec3::new(-0.78, 0.46, -0.52);
const LUNA: Vec3 = Vec3::new(9.0, 19.0, 6.0);

pub struct CieloPlugin;

impl Plugin for CieloPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (cambiar, adornar));
    }
}

/// Sombras de la cripta: cortas, que es donde está todo.
pub(crate) fn sombras_cripta() -> CascadeShadowConfig {
    CascadeShadowConfigBuilder { maximum_distance: 30.0, first_cascade_far_bound: 12.0, num_cascades: 2, ..default() }.build()
}

/// Al entrar y salir del valle.
fn cambiar(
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

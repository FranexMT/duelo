//! Fluidez: la escena 3D se dibuja en una imagen que se encoge si la gráfica no
//! da abasto, y se limita el número de cuadros para no saturarla.

use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureFormat};
use bevy::window::PrimaryWindow;
use std::time::{Duration, Instant};

use crate::camara::Camara;
use crate::partida::Pantalla;
use crate::registro::Opciones;

const CUADROS_POR_SEGUNDO: f64 = 90.0;
/// Fracción de la ventana que se dibuja en cada nivel.
const ESCALAS: [f32; 4] = [1.0, 0.85, 0.72, 0.6];

#[derive(Resource, Default)]
pub struct Lienzo {
    pub nivel: usize,
    suma: f32,
    cuadros: u32,
    /// Segundos seguidos sin problemas y cuántos hacen falta para probar a subir.
    bien: u32,
    prueba: u32,
}

impl Lienzo {
    pub fn escala(&self) -> f32 {
        ESCALAS[self.nivel]
    }
}

pub struct LienzoPlugin;

impl Plugin for LienzoPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Lienzo>()
            .add_systems(PostStartup, colgar)
            .add_systems(Update, (vigilar.run_if(in_state(Pantalla::Juego)), medir_ventana).chain());
        // Las capturas avanzan a tiempo fijo: no hay nada que limitar.
        if std::env::var("DUELO_CAPTURA").is_err() {
            app.add_systems(Last, limitar);
        }
    }
}

fn colgar(mut commands: Commands, mut imagenes: ResMut<Assets<Image>>, cam: Single<Entity, With<Camara>>) {
    let lienzo = imagenes.add(Image::new_target_texture(1280, 720, TextureFormat::Rgba8UnormSrgb, None));
    commands.entity(*cam).insert((
        RenderTarget::Image(ImageRenderTarget { handle: lienzo.clone(), scale_factor: 1.0 }),
    ));
    commands.spawn((Camera2d, Msaa::Off, IsDefaultUiCamera, Camera { order: 1, ..default() }));
    commands.spawn((
        ImageNode::new(lienzo).with_mode(NodeImageMode::Stretch),
        Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
        GlobalZIndex(i32::MIN),
    ));
}

/// Mantiene la imagen a la medida de la ventana y del nivel de calidad.
fn medir_ventana(
    l: Res<Lienzo>,
    w: Single<&Window, With<PrimaryWindow>>,
    mut imagenes: ResMut<Assets<Image>>,
    mut destino: Single<&mut RenderTarget, With<Camara>>,
) {
    let (ancho, alto) = (w.physical_width(), w.physical_height());
    if ancho == 0 || alto == 0 {
        return;
    }
    let px = |n: u32| ((n as f32 * l.escala()) as u32).max(1);
    let (ancho, alto) = (px(ancho), px(alto));
    // Con esta escala la cámara mide en las mismas unidades que la ventana.
    let factor = ancho as f32 / w.width();
    let RenderTarget::Image(actual) = &**destino else { return };
    let handle = actual.handle.clone();
    let distinta = (actual.scale_factor - factor).abs() > 1e-4;
    if imagenes.get(&handle).is_none_or(|i| i.width() != ancho || i.height() != alto)
        && let Some(i) = imagenes.get_mut(&handle)
    {
        i.resize(Extent3d { width: ancho, height: alto, depth_or_array_layers: 1 });
    }
    if distinta {
        **destino = RenderTarget::Image(ImageRenderTarget { handle, scale_factor: factor });
    }
}

/// Baja un nivel cuando durante un segundo los cuadros tardan más de lo previsto,
/// y cada cierto tiempo sin problemas prueba a subirlo.
fn vigilar(real: Res<Time<Real>>, o: Res<Opciones>, mut l: ResMut<Lienzo>) {
    let dt = real.delta_secs();
    // Un parón suelto no dice nada de la gráfica.
    if dt > 0.12 {
        return;
    }
    l.suma += dt;
    l.cuadros += 1;
    if l.suma < 1.0 {
        return;
    }
    let media = l.suma / l.cuadros as f32;
    if o.calidad > 0 {
        l.nivel = [0, 0, 2, 3][o.calidad as usize];
    } else if media > 1.15 / CUADROS_POR_SEGUNDO as f32 {
        if l.nivel + 1 < ESCALAS.len() {
            l.nivel += 1;
        }
        // Si acababa de subir, no daba para tanto: tardará más en volver a probar.
        l.prueba = if l.bien < 4 { (l.prueba * 2).min(300) } else { l.prueba }.max(15);
        l.bien = 0;
    } else {
        l.bien += 1;
        if l.nivel > 0 && l.bien >= l.prueba.max(15) {
            l.nivel -= 1;
            l.bien = 0;
        }
    }
    (l.suma, l.cuadros) = (0.0, 0);
}

fn limitar(mut sigue: Local<Option<Instant>>) {
    let paso = Duration::from_secs_f64(1.0 / CUADROS_POR_SEGUNDO);
    let ahora = Instant::now();
    let meta = sigue.unwrap_or(ahora);
    if let Some(falta) = meta.checked_duration_since(ahora) {
        std::thread::sleep(falta);
    }
    // Si va atrasado no intenta recuperar los cuadros perdidos.
    *sigue = Some(meta.max(ahora) + paso);
}

//! Fluidez: la escena 3D se dibuja en una imagen que se encoge si la gráfica no
//! da abasto, y se limita el número de cuadros para no saturarla. Con dos jugadores
//! hay dos imágenes, una en cada mitad de la ventana.

use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureFormat};
use bevy::time::TimeUpdateStrategy;
use bevy::window::PrimaryWindow;
use std::time::{Duration, Instant};

use crate::camara::Camara;
use crate::partida::{De, Pantalla, Partida};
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

/// Lo que tardó de verdad el último cuadro y el tiempo que se le contó al juego.
#[derive(Resource, Default)]
pub struct Cuadro {
    pub real: f32,
    medio: f64,
    /// Segundos reales que el juego aún no ha avanzado.
    debe: f64,
    antes: Option<Instant>,
}

impl Cuadro {
    /// Reparte los tirones: el juego avanza a pasos casi iguales y recupera
    /// enseguida la diferencia con el reloj.
    fn paso(&mut self, real: f64) -> f64 {
        self.real = real as f32;
        if self.medio == 0.0 || real > 0.12 {
            (self.medio, self.debe) = (real.min(0.05), 0.0);
            return real;
        }
        self.medio += (real - self.medio) * 0.08;
        self.debe += real;
        let paso = (self.medio + (self.debe - self.medio) * 0.12).clamp(self.medio * 0.6, self.medio * 1.8);
        self.debe -= paso;
        paso
    }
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
            .add_systems(Update, (partir, vigilar.run_if(in_state(Pantalla::Juego)), medir_ventana).chain());
        // Las capturas avanzan a tiempo fijo: no hay nada que limitar.
        if std::env::var("DUELO_CAPTURA").is_err() || std::env::var_os("DUELO_PRUEBA_WEB").is_some() {
            app.init_resource::<Cuadro>().add_systems(Last, (limitar, igualar).chain());
        }
    }
}

/// Contenedores de lo que se dibuja sobre el mundo, uno por vista: recortan lo que
/// se sale, así que las marcas de un jugador no invaden la mitad del otro.
#[derive(Resource)]
pub struct Capas(pub [Entity; 2]);

/// Nodo que ocupa la vista de un jugador.
#[derive(Component)]
pub(crate) struct Mitad;

/// Línea entre las dos vistas.
#[derive(Component)]
struct Linea;

fn colgar(mut commands: Commands, mut imagenes: ResMut<Assets<Image>>, cams: Query<(Entity, &Camara)>) {
    commands.spawn((Camera2d, Msaa::Off, IsDefaultUiCamera, Camera { order: 1, ..default() }));
    let nodo = Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), overflow: Overflow::clip(), ..default() };
    for (e, c) in &cams {
        let lienzo = imagenes.add(Image::new_target_texture(1280, 720, TextureFormat::Rgba8UnormSrgb, None));
        commands.entity(e).insert(RenderTarget::Image(ImageRenderTarget { handle: lienzo.clone(), scale_factor: 1.0 }));
        commands.spawn((ImageNode::new(lienzo).with_mode(NodeImageMode::Stretch), nodo.clone(), GlobalZIndex(i32::MIN), Mitad, De(c.de)));
    }
    let capas = [0, 1].map(|j| commands.spawn((nodo.clone(), GlobalZIndex(-2), Mitad, De(j))).id());
    commands.insert_resource(Capas(capas));
    commands.spawn((
        Node { position_type: PositionType::Absolute, left: percent(50), width: px(4), height: percent(100), margin: UiRect::left(px(-2)), display: Display::None, ..default() },
        BackgroundColor(Color::srgb(0.02, 0.015, 0.04)),
        GlobalZIndex(-1),
        Linea,
    ));
}

/// Una vista ocupa toda la ventana; dos, media cada una.
fn partir(web: Option<Res<crate::navegador::Vista>>, p: Res<Partida>, mut antes: Local<std::ops::Range<usize>>, mut mitades: Query<(&De, &mut Node), With<Mitad>>, mut linea: Query<&mut Node, (With<Linea>, Without<Mitad>)>) {
    let vistas = p.vistas();
    if *antes == vistas {
        return;
    }
    let n = if web.is_some() { 1 } else { vistas.len() };
    let ver = |si| if si { Display::Flex } else { Display::None };
    for (de, mut nodo) in &mut mitades {
        let ancho = 100.0 / n as f32;
        (nodo.left, nodo.width, nodo.display) = (percent(ancho * (n-1) as f32 * (de.0 - vistas.start.min(de.0)) as f32), percent(ancho), ver(vistas.contains(&de.0)));
    }
    for mut nodo in &mut linea {
        nodo.display = ver(n > 1);
    }
    *antes = vistas;
}

/// Mantiene cada imagen a la medida de su parte de la ventana y del nivel de calidad.
fn medir_ventana(
    web: Option<Res<crate::navegador::Vista>>,
    l: Res<Lienzo>,
    p: Res<Partida>,
    w: Single<&Window, With<PrimaryWindow>>,
    mut imagenes: ResMut<Assets<Image>>,
    mut destinos: Query<(&mut RenderTarget, &Camara)>,
) {
    let n = if web.is_some() {1} else {p.vistas().len()};
    let (ancho, alto) = (w.physical_width() / n as u32, w.physical_height());
    if ancho == 0 || alto == 0 {
        return;
    }
    let px = |n: u32| ((n as f32 * l.escala()) as u32).max(1);
    let (ancho, alto) = (px(ancho), px(alto));
    // Con esta escala la cámara mide en las mismas unidades que la ventana.
    let factor = ancho as f32 / (w.width() / n as f32);
    for (mut destino, c) in &mut destinos {
        if !p.vistas().contains(&c.de) {
            continue;
        }
        let RenderTarget::Image(actual) = &*destino else { continue };
        let handle = actual.handle.clone();
        let (ancho, alto, factor) = if web.is_some() && c.de == 1 && p.mitades() {
            (px(640), px(360), px(640) as f32 / 1280.)
        } else { (ancho, alto, factor) };
        let distinta = (actual.scale_factor - factor).abs() > 1e-4;
        if imagenes.get(&handle).is_none_or(|i| i.width() != ancho || i.height() != alto)
            && let Some(i) = imagenes.get_mut(&handle)
        {
            i.resize(Extent3d { width: ancho, height: alto, depth_or_array_layers: 1 });
        }
        if distinta {
            *destino = RenderTarget::Image(ImageRenderTarget { handle, scale_factor: factor });
        }
    }
}

/// Baja un nivel cuando durante un segundo los cuadros tardan más de lo previsto,
/// y cada cierto tiempo sin problemas prueba a subirlo.
fn vigilar(cuadro: Option<Res<Cuadro>>, o: Res<Opciones>, mut l: ResMut<Lienzo>) {
    let Some(dt) = cuadro.map(|c| c.real) else { return };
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

fn igualar(mut c: ResMut<Cuadro>, mut como: ResMut<TimeUpdateStrategy>) {
    let ahora = Instant::now();
    let real = c.antes.replace(ahora).map_or(0.011, |a| (ahora - a).as_secs_f64());
    *como = TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(c.paso(real)));
}

fn limitar(mut sigue: Local<Option<Instant>>, mut libre: Local<Option<bool>>) {
    if *libre.get_or_insert_with(|| std::env::var_os("DUELO_SIN_LIMITE").is_some()) {
        return;
    }
    let paso = Duration::from_secs_f64(1.0 / CUADROS_POR_SEGUNDO);
    let ahora = Instant::now();
    let meta = sigue.unwrap_or(ahora);
    if let Some(falta) = meta.checked_duration_since(ahora) {
        std::thread::sleep(falta);
    }
    // Si va atrasado no intenta recuperar los cuadros perdidos.
    *sigue = Some(meta.max(ahora) + paso);
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reparte_los_tirones_sin_atrasarse() {
        let mut c = Cuadro::default();
        let (mut real, mut juego, mut previo, mut salto) = (0.0, 0.0, 0.011, 0.0f64);
        for i in 0..900 {
            // Uno de cada ocho cuadros tarda el triple.
            let dt = if i % 8 == 7 { 0.027 } else { 0.009 };
            let paso = c.paso(dt);
            (real, juego) = (real + dt, juego + paso);
            if i > 100 {
                salto = salto.max((paso - previo).abs());
                assert!((real - juego).abs() < 0.03, "se atrasa {:.3}", real - juego);
            }
            previo = paso;
        }
        assert!(salto < 0.005, "salta {salto:.4}");
    }
}

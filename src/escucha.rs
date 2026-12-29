//! Escucha en el propio equipo lo que suena en el reproductor (Spotify, YouTube
//! Music en el navegador...) y mantiene `Compas` al día. Usa las herramientas de
//! PulseAudio/PipeWire (`pactl`, `parec`) y `playerctl`; nada sale del equipo.

use bevy::prelude::*;
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::compas::{Compas, Fuente};
use crate::pulso::{Analizador, HZ, Pulso};
use crate::flujo::Flujo;
use crate::registro::Opciones;
use crate::sonido::Reproductor;

#[derive(Default)]
struct Oido {
    /// Pulso, y el instante real en que empezó a contar su audio.
    pulso: Option<(Pulso, Instant)>,
    energia: f32,
    /// Última vez que se oyó algo que no fuera silencio.
    sonando: Option<Instant>,
    cancion: String,
}

#[derive(Resource)]
pub struct Escucha {
    oido: Arc<Mutex<Oido>>,
    grabador: Arc<Mutex<Option<Child>>>,
    fin: Arc<AtomicBool>,
    /// Solo se escucha el equipo si el jugador lo pide en Opciones.
    activa: Arc<AtomicBool>,
    pub cancion: String,
    /// Suena algo fuera del juego, aunque aún no tenga pulso claro.
    pub oyendo: bool,
    /// Segundos que tarda el sonido en llegar a los oídos (Bluetooth, sobre todo).
    pub ajuste: f32,
    pub t_ajuste: f32,
    /// Correcciones para la canción actual: pulso doble o mitad, y desplazado.
    pub veces: f64,
    desfase: f64,
    /// Toques de la tecla T: posición en tiempos y segundos.
    pub toques: Vec<(f64, f64)>,
    t_toque: f32,
}

/// Toques necesarios para sincronizar.
pub const TOQUES: usize = 8;

/// Deduce de los toques del jugador cómo corregir el pulso detectado. Recibe
/// posiciones en tiempos sin corregir y devuelve (veces, desfase, retraso en segundos).
fn sincronizar(toques: &[f64], periodo: f64) -> Option<(f64, f64, f64)> {
    let n = toques.len() as f64;
    let paso = (toques.last()? - toques.first()?) / (n - 1.0);
    let veces = [0.5, 1.0, 2.0].into_iter().min_by(|a, b| (a * paso).ln().abs().total_cmp(&(b * paso).ln().abs()))?;
    if !(0.8..1.25).contains(&(veces * paso)) {
        return None;
    }
    // Media circular de la fase de cada toque.
    let (s, c) = toques.iter().map(|t| (t * veces * std::f64::consts::TAU).sin_cos()).fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
    if (s * s + c * c).sqrt() / n < 0.6 {
        return None;
    }
    let fase = s.atan2(c) / std::f64::consts::TAU;
    let t = periodo / veces;
    // Un desvío pequeño es retraso del sonido o de la mano; uno grande, un pulso mal elegido.
    let desfase = if (fase * t).abs() < 0.16 && fase.abs() < 0.35 { 0.0 } else { (fase * 4.0).round() / 4.0 };
    Some((veces, desfase, (fase - desfase) * t))
}

impl Drop for Escucha {
    fn drop(&mut self) {
        self.fin.store(true, Ordering::Relaxed);
        parar(&self.grabador);
    }
}

fn parar(g: &Mutex<Option<Child>>) {
    if let Some(mut h) = g.lock().unwrap().take() {
        let _ = h.kill();
        let _ = h.wait();
    }
}

pub struct EscuchaPlugin;

impl Plugin for EscuchaPlugin {
    fn build(&self, app: &mut App) {
        let oido = Arc::new(Mutex::new(Oido::default()));
        let grabador = Arc::new(Mutex::new(None));
        let fin = Arc::new(AtomicBool::new(false));
        let activa = Arc::new(AtomicBool::new(false));
        // Las capturas usan la música propia, salvo que se pida oír con DUELO_OIDO.
        if std::env::var("DUELO_CAPTURA").is_err() || std::env::var("DUELO_OIDO").is_ok() {
            let (o, g, f, a) = (oido.clone(), grabador.clone(), fin.clone(), activa.clone());
            std::thread::spawn(move || vigilar(o, g, f, a));
        }
        let ajuste = archivo_ajuste().and_then(|r| std::fs::read_to_string(r).ok()).and_then(|s| s.trim().parse().ok());
        app.insert_resource(Escucha {
            oido,
            grabador,
            fin,
            activa,
            cancion: String::new(),
            oyendo: false,
            ajuste: ajuste.unwrap_or(0.0f32).clamp(-0.4, 0.4),
            t_ajuste: 0.0,
            veces: 1.0,
            desfase: 0.0,
            toques: Vec::new(),
            t_toque: 0.0,
        })
        .add_systems(PreUpdate, (mandos.run_if(not(in_state(crate::partida::Pantalla::Red))), marcar, tocar).chain().after(bevy::input::InputSystems));
    }
}

fn archivo_ajuste() -> Option<std::path::PathBuf> {
    Some(crate::registro::carpeta()?.join("ajuste_audio"))
}

fn salida(orden: &str, args: &[&str]) -> Option<Vec<u8>> {
    let s = Command::new(orden).args(args).env("LC_ALL", "C.UTF-8").stderr(Stdio::null()).output().ok()?;
    s.status.success().then_some(s.stdout)
}

/// Elige qué flujo de audio escuchar: nunca el del juego ni llamadas de voz.
fn elegir_flujo(json: &[u8], propio: u32) -> Option<u64> {
    const IGNORAR: [&str; 9] = ["duelo3d", "rustdesk", "discord", "zoom", "teams", "telegram", "speech-dispatcher", "signal", "skype"];
    const MUSICA: [&str; 9] = ["spotify", "youtube", "brave", "chrom", "firefox", "vivaldi", "zen", "edge", "opera"];
    let lista: serde_json::Value = serde_json::from_slice(json).ok()?;
    lista
        .as_array()?
        .iter()
        .filter(|s| s["corked"] == false)
        .filter_map(|s| {
            let p = &s["properties"];
            let nombre = ["application.name", "application.process.binary", "node.name"]
                .map(|k| p[k].as_str().unwrap_or(""))
                .join(" ")
                .to_lowercase();
            let mio = p["application.process.id"].as_str() == Some(&propio.to_string());
            if mio || IGNORAR.iter().any(|i| nombre.contains(i)) {
                return None;
            }
            let orden = MUSICA.iter().position(|m| nombre.contains(m)).unwrap_or(MUSICA.len());
            Some((orden, s["index"].as_u64()?))
        })
        .min()
        .map(|x| x.1)
}

/// Hilo que sigue al reproductor: cambia de flujo cuando empieza, para o cambia.
fn vigilar(oido: Arc<Mutex<Oido>>, grabador: Arc<Mutex<Option<Child>>>, fin: Arc<AtomicBool>, activa: Arc<AtomicBool>) {
    let mut actual = None;
    while !fin.load(Ordering::Relaxed) {
        if !activa.load(Ordering::Relaxed) {
            if actual.take().is_some() {
                parar(&grabador);
                *oido.lock().unwrap() = Oido::default();
            }
            sleep(Duration::from_millis(200));
            continue;
        }
        let flujo = salida("pactl", &["-f", "json", "list", "sink-inputs"]).and_then(|j| elegir_flujo(&j, std::process::id()));
        let acabo = grabador.lock().unwrap().as_mut().is_some_and(|h| h.try_wait().is_ok_and(|s| s.is_some()));
        if flujo != actual || acabo {
            parar(&grabador);
            actual = None;
            if let Some(i) = flujo {
                let hijo = Command::new("parec")
                    .arg(format!("--monitor-stream={i}"))
                    .args(["--raw", "--format=float32le", "--channels=1", "--latency-msec=20", "--client-name=duelo3d"])
                    .arg(format!("--rate={}", HZ as u32))
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .spawn();
                if let Ok(mut h) = hijo {
                    let audio = h.stdout.take().unwrap();
                    *grabador.lock().unwrap() = Some(h);
                    let o = oido.clone();
                    std::thread::spawn(move || analizar(audio, o));
                    actual = Some(i);
                }
            }
        }
        let texto = salida("playerctl", &["-a", "metadata", "--format", "{{status}}\t{{artist}}\t{{title}}"]).unwrap_or_default();
        let texto = String::from_utf8_lossy(&texto);
        let cancion = texto.lines().find_map(|l| {
            let mut c = l.strip_prefix("Playing\t")?.splitn(2, '\t');
            let (artista, titulo) = (c.next()?, c.next()?);
            Some(if artista.is_empty() { titulo.to_string() } else { format!("{artista} - {titulo}") })
        });
        oido.lock().unwrap().cancion = cancion.unwrap_or_default();
        sleep(Duration::from_millis(700));
    }
    parar(&grabador);
}

fn analizar(mut audio: impl Read, oido: Arc<Mutex<Oido>>) {
    let mut a = Analizador::default();
    let mut bytes = [0u8; 2048];
    let (mut resto, mut leidas) = (0, 0u64);
    let mut inicio: Option<Instant> = None;
    while let Ok(n) = audio.read(&mut bytes[resto..]) {
        if n == 0 {
            break;
        }
        let total = resto + n;
        let muestras: Vec<f32> = bytes[..total / 4 * 4].chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        bytes.copy_within(total / 4 * 4..total, 0);
        resto = total % 4;
        leidas += muestras.len() as u64;
        a.alimentar(&muestras);

        // El audio llega a tirones: el trozo menos retrasado marca el origen real.
        let Some(origen) = Instant::now().checked_sub(Duration::from_secs_f64(leidas as f64 / HZ as f64)) else { continue };
        let i = inicio.get_or_insert(origen);
        let tarde = origen.saturating_duration_since(*i);
        if origen < *i || tarde > Duration::from_millis(300) {
            *i = origen;
        } else {
            *i += tarde.mul_f64(0.002);
        }
        let mut o = oido.lock().unwrap();
        o.energia = a.energia;
        if a.silencio < 0.3 {
            o.sonando = Some(Instant::now());
        }
        o.pulso = a.pulso().filter(|p| p.fiable()).map(|p| (p, *i));
    }
    oido.lock().unwrap().pulso = None;
}

/// N siguiente, B anterior, P pausa; coma y punto ajustan la sincronía.
fn mandos(teclas: Res<ButtonInput<KeyCode>>, real: Res<Time<Real>>, o: Res<Opciones>, mut e: ResMut<Escucha>) {
    e.activa.store(o.ajena, Ordering::Relaxed);
    for (tecla, orden) in [(KeyCode::KeyN, "next"), (KeyCode::KeyB, "previous"), (KeyCode::KeyP, "play-pause")] {
        if o.ajena && teclas.just_pressed(tecla) {
            std::thread::spawn(move || salida("playerctl", &[orden]));
        }
    }
    e.t_ajuste -= real.delta_secs();
    let d = teclas.just_pressed(KeyCode::Period) as i32 - teclas.just_pressed(KeyCode::Comma) as i32;
    if d != 0 {
        e.ajustar(d as f32 * 0.01);
    }
}

impl Escucha {
    /// Cambia el retraso del sonido y lo guarda.
    pub fn ajustar(&mut self, segundos: f32) {
        self.ajuste = (self.ajuste + segundos).clamp(-0.4, 0.4);
        guardar_ajuste(self);
    }
}

fn guardar_ajuste(e: &mut Escucha) {
    e.t_ajuste = 2.5;
    if let Some(r) = archivo_ajuste() {
        let _ = r.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(r, format!("{:.3}\n", e.ajuste));
    }
}

/// Tocar T siguiendo la música corrige el pulso y el retraso del sonido.
fn tocar(teclas: Res<ButtonInput<KeyCode>>, real: Res<Time<Real>>, c: Res<Compas>, mut e: ResMut<Escucha>) {
    let ahora = real.elapsed_secs_f64();
    if !e.toques.is_empty() {
        e.t_toque -= real.delta_secs();
        if e.t_toque <= 0.0 {
            e.toques.clear();
        }
    }
    if !teclas.just_pressed(KeyCode::KeyT) || !c.activo() {
        return;
    }
    e.t_toque = 2.5;
    let cruda = (c.pos + e.desfase) / e.veces;
    e.toques.push((cruda, ahora));
    if e.toques.len() < TOQUES {
        return;
    }
    // El primer toque suele ir perdido.
    let v: Vec<f64> = e.toques.drain(..).skip(1).map(|t| t.0).collect();
    let periodo = c.periodo as f64 * e.veces;
    if let Some((veces, desfase, retraso)) = sincronizar(&v, periodo) {
        // La música propia no tiene pulso que corregir, solo retraso.
        if c.fuente == Fuente::Externa {
            (e.veces, e.desfase) = (veces, desfase);
        }
        e.ajuste = (e.ajuste + retraso as f32).clamp(-0.4, 0.4);
        guardar_ajuste(&mut e);
    }
}

fn marcar(
    time: Res<Time<Virtual>>,
    mut c: ResMut<Compas>,
    mut e: ResMut<Escucha>,
    real: Res<Time<Real>>,
    musica: Option<Res<Reproductor>>,
    flujo: Res<Flujo>,
    opciones: Res<Opciones>,
    mut captura: Local<Option<bool>>,
) {
    let ahora = Instant::now();
    let (pulso, energia, oyendo, cancion) = {
        let o = e.oido.lock().unwrap();
        (o.pulso, o.energia, opciones.ajena && o.sonando.is_some_and(|t| ahora.duration_since(t).as_secs_f32() < 2.5), o.cancion.clone())
    };
    if e.oyendo != oyendo || e.cancion != cancion {
        // Las correcciones de pulso son de cada canción.
        (e.veces, e.desfase) = (1.0, 0.0);
        e.toques.clear();
        e.oyendo = oyendo;
        e.cancion = cancion;
    }
    let ajuste = e.ajuste as f64;
    let antes = c.pos;
    let captura = *captura.get_or_insert_with(|| std::env::var("DUELO_CAPTURA").is_ok());
    let (fuente, pos, periodo, energia) = match pulso {
        Some((p, inicio)) if oyendo => {
            let t = ahora.saturating_duration_since(inicio).as_secs_f64() - ajuste;
            let cruda = p.numero as f64 + (t - p.momento) / p.periodo;
            (Fuente::Externa, cruda * e.veces - e.desfase, (p.periodo / e.veces) as f32, energia)
        }
        // Mientras se busca el pulso de una canción nueva, no se juzga nada.
        _ if oyendo => (Fuente::Nada, antes, c.periodo, energia),
        _ => {
            let sonando = if captura { None } else { musica.and_then(|m| m.0.posicion()) };
            match sonando {
                Some((tiempos, periodo)) => (Fuente::Propia, tiempos - ajuste / periodo as f64, periodo, flujo.energia()),
                None => {
                    // En las capturas, o sin tarjeta de sonido, el compás sigue aunque
                    // no se oiga y toma el tempo que tendría la música.
                    let periodo = 60.0 / flujo.ppm();
                    let dt = if captura { time.delta_secs() } else { real.delta_secs() };
                    (Fuente::Propia, antes + (dt / periodo) as f64, periodo, flujo.energia())
                }
            }
        }
    };
    if fuente != c.fuente && fuente != Fuente::Nada {
        // Los números de tiempo de otra fuente no son comparables.
        c.notas.clear();
        c.cambiar_origen(pos);
        c.pos = pos;
    }
    (c.fuente, c.periodo, c.energia) = (fuente, periodo, energia);
    if captura {
        c.pos = pos;
    } else {
        c.seguir(pos, real.delta_secs());
    }
    // Si se corrigió el pulso a mano, los números del detector ya no sirven de guía.
    c.acento = match pulso {
        Some((p, _)) if fuente == Fuente::Externa && e.veces == 1.0 => p.primero - e.desfase.round() as i64,
        _ => 0,
    };
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Prueba de verdad: `cargo test --lib -- --ignored --nocapture`
    /// mientras suena música en cualquier reproductor.
    #[test]
    #[ignore = "necesita música sonando"]
    fn oye_lo_que_suena() {
        let (o, g, f) = (Arc::new(Mutex::new(Oido::default())), Arc::new(Mutex::new(None)), Arc::new(AtomicBool::new(false)));
        let hilo = std::thread::spawn({
            let (o, g, f) = (o.clone(), g.clone(), f.clone());
            move || vigilar(o, g, f, Arc::new(AtomicBool::new(true)))
        });
        let mut fiable = 0;
        for i in 1..=24 {
            sleep(Duration::from_millis(500));
            let o = o.lock().unwrap();
            if let Some((p, inicio)) = o.pulso {
                fiable += 1;
                let pos = p.numero as f64 + (inicio.elapsed().as_secs_f64() - p.momento) / p.periodo;
                println!("{:.1} s: {:.2} ppm, tiempo {pos:.2}, claridad {:.1}, energía {:.2}", i as f32 / 2.0, 60.0 / p.periodo, p.claridad, o.energia);
            } else {
                println!("{:.1} s: buscando (suena: {})", i as f32 / 2.0, o.sonando.is_some());
            }
        }
        f.store(true, Ordering::Relaxed);
        hilo.join().unwrap();
        assert!(fiable > 5);
    }

    #[test]
    fn los_toques_corrigen_el_pulso() {
        let toques = |inicio: f64, paso: f64| (0..7).map(|i| inicio + i as f64 * paso).collect::<Vec<_>>();
        // Siempre 50 ms tarde: es retraso.
        let (v, d, r) = sincronizar(&toques(0.1, 1.0), 0.5).unwrap();
        assert!(v == 1.0 && d == 0.0 && (r - 0.05).abs() < 1e-6);
        // A contratiempo: el detector eligió el hueco entre bombos.
        let (v, d, r) = sincronizar(&toques(0.5, 1.0), 0.5).unwrap();
        assert!(v == 1.0 && d.abs() == 0.5 && r.abs() < 1e-6);
        // Uno de cada dos: el tempo real es la mitad.
        assert_eq!(sincronizar(&toques(0.0, 2.0), 0.35).unwrap().0, 0.5);
        assert_eq!(sincronizar(&toques(0.0, 0.5), 0.8).unwrap().0, 2.0);
        // Toques sin relación con la música.
        assert!(sincronizar(&[0.0, 1.3, 2.1, 3.6, 4.4, 5.8, 6.2], 0.5).is_none());
    }

    #[test]
    fn elige_el_reproductor_y_nunca_el_juego() {
        let f = |i: u32, corked: bool, nombre: &str, pid: &str| {
            format!(r#"{{"index":{i},"corked":{corked},"properties":{{"application.name":"{nombre}","application.process.id":"{pid}"}}}}"#)
        };
        let j = |v: &[String]| format!("[{}]", v.join(","));
        let juego = f(1, false, "PipeWire ALSA [duelo3d]", "");
        let propio = f(2, false, "otro", "77");
        let voz = f(3, false, "Discord", "5");
        let brave = f(4, false, "Brave", "6");
        let spotify = f(5, false, "Spotify", "7");
        let parado = f(5, true, "Spotify", "7");
        let base = [juego, propio, voz];
        assert_eq!(elegir_flujo(j(&base).as_bytes(), 77), None);
        let con = |mas: &[&String]| j(&base.iter().chain(mas.iter().copied()).cloned().collect::<Vec<_>>());
        assert_eq!(elegir_flujo(con(&[&brave, &spotify]).as_bytes(), 77), Some(5));
        assert_eq!(elegir_flujo(con(&[&brave, &parado]).as_bytes(), 77), Some(4));
    }
}

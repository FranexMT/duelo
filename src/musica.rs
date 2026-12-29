//! Música del juego: 32 compases en re menor, sintetizados al arrancar en tres
//! capas que entran y salen según lo intensa que esté la pelea. El reproductor
//! cuenta las muestras que entrega, así que el juego sabe siempre en qué nota va.

use bevy::audio::{Decodable, Source};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::azar::Azar;

pub const PPM_PROPIA: f32 = 126.0;
pub const HZ_MUSICA: u32 = 44_100;
const HZ: f32 = HZ_MUSICA as f32;
/// Muestras por semicorchea: exacto, para que el bucle no se desfase nunca.
const PASO: usize = 5250;
const COMPASES: usize = 32;
const TOTAL: usize = PASO * 16 * COMPASES;
/// Volumen de cada capa (base, ritmo, melodía) según la intensidad.
const MEZCLA: [[f32; 3]; 3] = [[0.78, 0.0, 0.0], [0.97, 0.85, 0.0], [1.0, 0.98, 0.85]];

type Pista = Vec<[i16; 2]>;

/// Lo que comparten el juego y el hilo de audio.
#[derive(Default)]
pub struct Mando {
    pub intensidad: AtomicU32,
    /// Último bloque que pidió el sistema: cuándo, por qué muestra iba y cuánto
    /// medía el anterior.
    bloque: Mutex<Option<(Instant, u64, u64)>>,
}

impl Mando {
    /// Segundo de la música que se está oyendo; nada si aún no suena. El sistema
    /// la pide a bloques: entre uno y otro se cuenta con el reloj.
    pub fn segundos(&self) -> Option<f64> {
        let (cuando, base, largo) = (*self.bloque.lock().unwrap())?;
        // Lo recién pedido suena cuando acaba el bloque anterior.
        Some(cuando.elapsed().as_secs_f64() + (base as f64 - largo as f64) / HZ as f64)
    }
}

#[derive(Asset, TypePath, Clone)]
pub struct MusicaPropia {
    pistas: Arc<[Pista; 3]>,
    pub mando: Arc<Mando>,
}

impl Decodable for MusicaPropia {
    type DecoderItem = f32;
    type Decoder = Cabezal;
    fn decoder(&self) -> Cabezal {
        Cabezal { m: self.clone(), i: 0, derecha: None, vol: MEZCLA[0], visto: None, base: 0 }
    }
}

pub struct Cabezal {
    m: MusicaPropia,
    i: u64,
    derecha: Option<f32>,
    vol: [f32; 3],
    visto: Option<Instant>,
    base: u64,
}

impl Cabezal {
    /// Un hueco entre muestras indica que empieza otro bloque.
    fn fichar(&mut self) {
        let ahora = Instant::now();
        if self.visto.is_none_or(|v| ahora - v > Duration::from_micros(1500)) {
            *self.m.mando.bloque.lock().unwrap() = Some((ahora, self.i, self.i - self.base));
            self.base = self.i;
        }
        self.visto = Some(ahora);
    }
}

impl Iterator for Cabezal {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Some(d) = self.derecha.take() {
            return Some(d);
        }
        if self.i.is_multiple_of(64) {
            self.fichar();
        }
        let meta = MEZCLA[(self.m.mando.intensidad.load(Relaxed) as usize).min(2)];
        let en = (self.i % TOTAL as u64) as usize;
        let mut s = [0.0f32; 2];
        for (k, pista) in self.m.pistas.iter().enumerate() {
            // Las capas entran en un tercio de segundo, sin chasquidos.
            self.vol[k] += (meta[k] - self.vol[k]) * (3.0 / HZ);
            for c in 0..2 {
                s[c] += pista[en][c] as f32 / 32767.0 * self.vol[k];
            }
        }
        self.i += 1;
        self.derecha = Some(s[1].tanh());
        Some(s[0].tanh())
    }
}

impl Source for Cabezal {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        2
    }
    fn sample_rate(&self) -> u32 {
        HZ_MUSICA
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// Raíz en semitonos desde re y tercera de cada acorde, uno por compás.
const ACORDES: [(i32, i32); 8] = [(0, 3), (-4, 4), (3, 4), (-2, 4), (5, 3), (0, 3), (-4, 4), (-5, 4)];

fn acorde(compas: usize) -> (i32, i32) {
    // Ocho compases de la primera parte, ocho más, y la segunda igual.
    ACORDES[compas % 4 + if compas < 16 { 0 } else { 4 }]
}

/// Melodía de cada compás: (semicorchea, semitonos desde re, semicorcheas que dura).
const MELODIA: [&[(usize, i32, usize)]; 8] = [
    &[(0, 0, 3), (3, 3, 3), (6, 7, 4), (10, 5, 2), (12, 3, 4)],
    &[(0, 8, 6), (6, 7, 2), (8, 5, 4), (12, 3, 4)],
    &[(0, 7, 3), (3, 10, 3), (6, 12, 4), (10, 10, 2), (12, 7, 4)],
    &[(0, 5, 6), (6, 3, 2), (8, 2, 8)],
    &[(0, 12, 4), (4, 10, 2), (6, 8, 6), (12, 7, 4)],
    &[(0, 7, 6), (6, 5, 2), (8, 3, 4), (12, 0, 4)],
    &[(0, 8, 4), (4, 10, 4), (8, 12, 4), (12, 8, 4)],
    &[(0, 7, 4), (4, 11, 4), (8, 14, 8)],
];

fn nota(semi: i32, base: f32) -> f32 {
    base * 2f32.powf(semi as f32 / 12.0)
}

/// Sierra desafinada por un filtro que se cierra: sirve de bajo, arpegio y melodía.
fn cuerda(f: f32, dura: f32, brillo: f32, cierra: f32, voces: &[f32], caida: f32) -> Vec<f32> {
    let n = (dura * HZ) as usize;
    let (mut a, mut b) = (0.0f32, 0.0f32);
    (0..n)
        .map(|i| {
            let (t, k) = (i as f32 / HZ, i as f32 / n as f32);
            let s: f32 = voces.iter().map(|v| 2.0 * (t * f * v).fract() - 1.0).sum::<f32>() / voces.len() as f32;
            let corte = (f * 1.5 + brillo * (-t * cierra).exp()).min(12_000.0);
            let g = 1.0 - (-TAU * corte / HZ).exp();
            a += (s - a) * g;
            b += (a - b) * g;
            b * (i as f32 / 120.0).min(1.0) * (-t * caida).exp() * ((1.0 - k) * 12.0).min(1.0)
        })
        .collect()
}

/// Campana corta. Los parciales metálicos se apagan antes que la fundamental.
fn campana(f: f32) -> Vec<f32> {
    let mut voz = vec![0.0; HZ_MUSICA as usize];
    for (parcial, peso, caida) in [(1.0, 0.68, 5.0), (2.01, 0.24, 9.0), (3.86, 0.14, 18.0), (5.4, 0.07, 32.0)] {
        let paso = TAU * f * parcial / HZ;
        let mut amplitud = peso;
        let perdida = (-caida / HZ).exp();
        for (i, muestra) in voz.iter_mut().enumerate() {
            let borde = (i.min(HZ_MUSICA as usize - i) as f32 / 140.0).min(1.0);
            *muestra += (paso * i as f32).sin() * amplitud * borde;
            amplitud *= perdida;
        }
    }
    voz
}

/// Ruido sin graves, para platillos y caja.
fn ruido(dura: f32, caida: f32, semilla: u32) -> Vec<f32> {
    let mut azar = Azar::new(semilla);
    let (n, mut suave) = ((dura * HZ) as usize, 0.0f32);
    (0..n)
        .map(|i| {
            let x = azar.rango(-1.0, 1.0);
            suave += (x - suave) * 0.55;
            (x - suave) * (-(i as f32) / HZ * caida).exp() * (1.0 - i as f32 / n as f32)
        })
        .collect()
}

fn golpe(dura: f32, f0: f32, f1: f32, rapidez: f32, caida: f32) -> Vec<f32> {
    let mut fase = 0.0f32;
    (0..(dura * HZ) as usize)
        .map(|i| {
            let t = i as f32 / HZ;
            fase += (f1 + (f0 - f1) * (-t * rapidez).exp()) / HZ;
            (fase * TAU).sin() * (-t * caida).exp() * (1.0 - t / dura)
        })
        .collect()
}

struct Mesa(Vec<[f32; 2]>);

impl Mesa {
    fn nueva() -> Self {
        Mesa(vec![[0.0; 2]; TOTAL])
    }
    /// `lado`: de -1 (izquierda) a 1 (derecha).
    fn poner(&mut self, s: &[f32], paso: usize, vol: f32, lado: f32) {
        let (izq, der) = (((lado + 1.0) * PI / 4.0).cos() * vol, ((lado + 1.0) * PI / 4.0).sin() * vol);
        for (i, v) in s.iter().enumerate() {
            // Las colas del final vuelven al principio: el bucle no se nota.
            let m = &mut self.0[(paso * PASO + i) % TOTAL];
            m[0] += v * izq;
            m[1] += v * der;
        }
    }
    /// Baja el volumen en cada bombo: es lo que hace que la música empuje.
    fn bombear(&mut self, cuanto: f32) {
        for (i, m) in self.0.iter_mut().enumerate() {
            let t = (i % (PASO * 4)) as f32 / HZ;
            // Ataque corto para evitar un salto de amplitud en el pulso.
            let g = 1.0 - cuanto * (t / 0.004).min(1.0) * (-t / 0.11).exp();
            m[0] *= g;
            m[1] *= g;
        }
    }
    fn sumar(&mut self, otra: &Mesa) {
        for (a, b) in self.0.iter_mut().zip(&otra.0) {
            a[0] += b[0];
            a[1] += b[1];
        }
    }
    fn acabar(self, pico: f32) -> Pista {
        let max = self.0.iter().flatten().fold(1e-6f32, |m, x| m.max(x.abs()));
        self.0.iter().map(|m| m.map(|x| (x / max * pico * 32767.0) as i16)).collect()
    }
}

/// Bombo a cada tiempo, bajo profundo y acordes: suena siempre.
fn base() -> Pista {
    let (mut bat, mut cuerdas) = (Mesa::nueva(), Mesa::nueva());
    let bombo = golpe(0.32, 170.0, 46.0, 32.0, 7.0);
    // El ataque también marca el pulso en altavoces sin graves.
    let ataque = golpe(0.034, 1450.0, 260.0, 160.0, 85.0);
    // Un tambor medio refuerza los mismos acentos que usan los enemigos.
    let tambor = golpe(0.21, 265.0, 110.0, 32.0, 12.0);
    let campanas = [0, 2, 3, 5, 7, 8, 10, 11, 12].map(|s| campana(nota(s, 293.66)));
    let platillo = ruido(0.05, 70.0, 3);
    for c in 0..COMPASES {
        let (raiz, tercera) = acorde(c);
        for t in 0..4 {
            let pulso = c * 16 + t * 4;
            bat.poner(&bombo, pulso, [1.12, 0.98, 1.06, 0.98][t], 0.0);
            if t == 0 || t == 2 {
                bat.poner(&tambor, pulso, if t == 0 { 0.32 } else { 0.23 }, 0.0);
            }
            bat.poner(&ataque, pulso, [0.42, 0.25, 0.34, 0.25][t], 0.0);
            bat.poner(&platillo, c * 16 + t * 4 + 2, 0.22, 0.2);
        }
        // Pregunta y respuesta. La segunda mitad deja aire para la melodía.
        let motivo: &[(usize, usize)] = match (c >= 16, c % 4) {
            (false, 0) => &[(0, 4), (6, 2), (10, 0)],
            (false, 1) => &[(2, 2), (8, 5)],
            (false, 2) => &[(0, 8), (6, 4), (10, 2)],
            (false, _) => &[(2, 1), (8, 6)],
            (true, 0) => &[(0, 5), (10, 3)],
            (true, 1) => &[(6, 4), (12, 2)],
            (true, 2) => &[(0, 8), (10, 5)],
            (true, _) => &[(0, 4), (8, 7), (14, 1)],
        };
        for &(p, tono) in motivo {
            let lado = if c % 2 == 0 { -0.38 } else { 0.38 };
            bat.poner(&campanas[tono], c * 16 + p, 0.19, lado);
            bat.poner(&campanas[tono], c * 16 + p + 3, 0.045, -lado);
        }
        for p in [0, 6, 8, 14] {
            cuerdas.poner(&cuerda(nota(raiz, 73.42), 0.24, 500.0, 9.0, &[1.0, 0.5], 3.0), c * 16 + p, 0.55, 0.0);
        }
        for (semi, lado) in [(raiz, -0.5), (raiz + tercera, 0.5), (raiz + 7, 0.0), (raiz + 12, 0.3)] {
            let voz = cuerda(nota(semi, 146.83), PASO as f32 * 16.2 / HZ, 620.0, 0.4, &[0.995, 1.0, 1.006], 0.0);
            cuerdas.poner(&voz, c * 16, 0.135, lado);
        }
    }
    cuerdas.bombear(0.65);
    bat.sumar(&cuerdas);
    bat.acabar(0.73)
}

/// Caja, platillos y bajo a semicorcheas: entra al empezar la pelea.
fn ritmo() -> Pista {
    let (mut bat, mut bajo) = (Mesa::nueva(), Mesa::nueva());
    let mut caja = ruido(0.2, 20.0, 7);
    for (a, b) in caja.iter_mut().zip(golpe(0.2, 260.0, 180.0, 40.0, 18.0)) {
        *a = *a * 0.9 + b * 0.7;
    }
    let (cerrado, abierto) = (ruido(0.045, 80.0, 11), ruido(0.2, 16.0, 13));
    let toms = [230.0, 175.0, 130.0, 95.0].map(|f| golpe(0.26, f * 1.5, f, 25.0, 10.0));
    for c in 0..COMPASES {
        let raiz = acorde(c).0;
        for p in [4, 12] {
            bat.poner(&caja, c * 16 + p, 0.85, 0.0);
        }
        // Alterna frase entrecortada, respuesta y carrera antes del redoble.
        let patron: &[usize] = match c % 8 {
            0 | 2 | 4 => &[2, 3, 6, 7, 10, 13, 14],
            1 | 3 => &[2, 5, 6, 9, 10, 14, 15],
            7 => &[2, 3, 6, 7],
            _ => &[1, 2, 3, 5, 6, 7, 9, 10, 11, 13, 14, 15],
        };
        if c % 4 == 3 {
            bat.poner(&caja, c * 16 + 11, 0.23, -0.32);
        }
        for p in 0..16 {
            bat.poner(&cerrado, c * 16 + p, if p % 4 == 0 { 0.34 } else { 0.2 }, if p % 2 == 0 { -0.35 } else { 0.35 });
            if p % 4 == 2 {
                bat.poner(&abierto, c * 16 + p, 0.24, 0.25);
            }
            if patron.contains(&p) {
                let salta = matches!(p, 7 | 10 | 15) as i32 * 12;
                bajo.poner(&cuerda(nota(raiz + salta, 73.42), 0.13, 1500.0, 22.0, &[1.0, 1.007], 6.0), c * 16 + p, 0.55, 0.0);
            }
        }
        // Redoble al cerrar cada frase de ocho compases.
        if c % 8 == 7 {
            for (i, p) in [8, 10, 11, 12, 13, 14, 15].into_iter().enumerate() {
                bat.poner(&toms[i / 2], c * 16 + p, 0.8, i as f32 / 4.0 - 0.8);
            }
        }
    }
    bajo.bombear(0.5);
    bat.sumar(&bajo);
    bat.acabar(0.5)
}

/// Melodía con eco y arpegio: solo en lo más intenso.
fn melodia() -> Pista {
    let mut m = Mesa::nueva();
    let plato = ruido(1.6, 3.2, 17);
    for c in 0..COMPASES {
        let (raiz, tercera) = acorde(c);
        if c % 8 == 0 {
            m.poner(&plato, c * 16, 0.35, 0.0);
        }
        for &(p, semi, dura) in MELODIA[c % 4 + if c < 16 { 0 } else { 4 }] {
            // La segunda vuelta de cada parte sube una octava.
            let semi = semi + if c % 8 >= 4 { 12 } else { 0 };
            let voz = cuerda(nota(semi, 293.66), (dura * PASO) as f32 / HZ * 0.95, 2650.0, 6.0, &[0.994, 1.0, 1.006], 1.2);
            for (eco, vol, lado) in [(0, 0.6, 0.0), (3, 0.2, -0.7), (6, 0.1, 0.7)] {
                m.poner(&voz, c * 16 + p + eco, vol, lado);
            }
        }
        let tonos = [raiz, raiz + tercera, raiz + 7, raiz + 12];
        let orden = if c % 16 < 8 { [0, 2, 1, 3] } else { [3, 1, 2, 0] };
        let paso = if c % 8 < 4 { 2 } else { 1 };
        for p in (0..16).step_by(paso) {
            let voz = cuerda(nota(tonos[orden[(p / paso) % 4]], 293.66), 0.12, 3500.0, 25.0, &[1.0], 14.0);
            m.poner(&voz, c * 16 + p, 0.15, if (p / paso) % 2 == 0 { -0.6 } else { 0.6 });
        }
    }
    m.bombear(0.3);
    m.acabar(0.42)
}

pub fn componer() -> MusicaPropia {
    let pistas = std::thread::scope(|s| {
        let h = [s.spawn(base), s.spawn(ritmo), s.spawn(melodia)];
        h.map(|h| h.join().unwrap())
    });
    MusicaPropia { pistas: Arc::new(pistas), mando: Arc::default() }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::pulso::{Analizador, HZ as HZ_OIDO};

    #[test]
    fn suena_sin_saturar_y_se_le_oye_el_tempo() {
        let m = componer();
        for nivel in 0..3 {
            m.mando.intensidad.store(nivel, Relaxed);
            let v: Vec<f32> = m.decoder().take(HZ_MUSICA as usize * 2 * 24).collect();
            let pico = v.iter().fold(0.0f32, |a, x| a.max(x.abs()));
            let media = (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt();
            assert!(pico < 0.96 && media > 0.05, "nivel {nivel}: pico {pico}, media {media}");
            let paso = HZ / HZ_OIDO;
            let mono: Vec<f32> = (0..(24.0 * HZ_OIDO) as usize).map(|i| (i as f32 * paso) as usize).map(|i| (v[i * 2] + v[i * 2 + 1]) * 0.5).collect();
            let mut a = Analizador::default();
            mono.chunks(512).for_each(|c| a.alimentar(c));
            let ppm = 60.0 / a.pulso().expect("sin pulso").periodo as f32;
            println!("nivel {nivel}: pico {pico:.2}, media {media:.3}, {ppm:.1} ppm");
            assert!((ppm - PPM_PROPIA).abs() < 1.5, "nivel {nivel}: {ppm}");
        }
        assert!(m.mando.segundos().is_some());
    }

    #[test]
    fn el_paso_es_exacto() {
        assert_eq!(PASO as f32 * 4.0 / HZ, 60.0 / PPM_PROPIA);
    }
}

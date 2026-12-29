//! Música del juego, tocada en vivo: un secuenciador lee las partituras de `temas`
//! con los instrumentos de `instrumentos`. Cuanto mejor se sigue el compás, más
//! instrumentos entran y más corre; si se pierde, se frena y solo queda un latido.
//! Cuenta las muestras que entrega, así que el juego sabe siempre en qué nota va.

use bevy::audio::{Decodable, Source};
use bevy::prelude::*;
use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::azar::Azar;
use crate::instrumentos::{Banco, Toque, Voz};
use crate::temas::{FORMA, Seccion, Tema, leer};

pub const HZ_MUSICA: u32 = 44_100;
const HZ: f32 = HZ_MUSICA as f32;
/// Tempo en calma y el máximo. Por encima de 142 dejaría de haber contratiempos.
pub const PPM_BASE: f32 = 108.0;
pub const PPM_TOPE: f32 = 142.0;
/// Lo que puede cambiar el tempo de un compás al siguiente. Es poco a propósito: los
/// golpes que ya están en el aire se calcularon con el tempo anterior.
const ACELERA: f32 = 4.0;
const FRENA: f32 = 5.0;
/// Flujo por debajo del cual la música se para, y el que hace falta en cada nivel.
pub const CORTE: f32 = 0.12;
const NIVELES: [f32; 3] = [0.35, 0.58, 0.82];

/// Lo que comparten el juego y el hilo de audio.
pub struct Mando {
    flujo: AtomicU32,
    ppm: AtomicU32,
    pelea: AtomicBool,
    tema: AtomicU32,
    reloj: Mutex<Reloj>,
}

impl Default for Mando {
    fn default() -> Self {
        Mando {
            flujo: AtomicU32::new(0.5f32.to_bits()),
            ppm: AtomicU32::new(PPM_BASE.to_bits()),
            pelea: AtomicBool::new(false),
            tema: AtomicU32::new(0),
            reloj: Mutex::default(),
        }
    }
}

/// Desde qué muestra vale un tempo.
#[derive(Clone, Copy, Default)]
struct Tramo {
    desde: f64,
    paso: u64,
    /// Muestras por semicorchea.
    largo: f64,
}

#[derive(Default)]
struct Reloj {
    /// Los últimos bloques que pidió el sistema: cuándo y por qué muestra iba. Se
    /// usa el que llegó más puntual, porque algunos se piden con retraso.
    bloques: VecDeque<(Instant, u64)>,
    tramos: [Tramo; 4],
}

/// Deja sitio a los golpes, que suenan por encima.
const VOLUMEN: f32 = 0.5;
/// Bloques que se recuerdan para poner el reloj en hora: medio segundo, más o menos.
const BLOQUES: usize = 24;
/// Segundos que tarda en oírse un bloque de ese tamaño, por la cola que lleva delante.
/// Ajustado con tres medidas de `tests/latencia.rs`: 11, 21 y 32 ms por bloque tardan
/// 55, 65 y 105. Con auriculares inalámbricos es más: para eso está la tecla T.
fn espera(bloque: f64) -> f64 {
    (3.74 * (bloque / HZ as f64).min(0.04) - 0.0146).max(0.055)
}

impl Mando {
    /// Tamaños de los últimos bloques, para las mediciones.
    pub fn bloques(&self) -> Vec<u64> {
        let r = self.reloj.lock().unwrap();
        r.bloques.iter().zip(r.bloques.iter().skip(1)).map(|(a, b)| b.1.saturating_sub(a.1)).collect()
    }

    /// `flujo`: de 0 (perdió el compás) a 1. `ppm`: tempo al que se quiere llegar.
    pub fn dirigir(&self, flujo: f32, ppm: f32, pelea: bool, tema: Tema) {
        self.flujo.store(flujo.to_bits(), Relaxed);
        self.ppm.store(ppm.clamp(PPM_BASE, PPM_TOPE).to_bits(), Relaxed);
        self.pelea.store(pelea, Relaxed);
        self.tema.store(tema as u32, Relaxed);
    }

    /// Tiempos transcurridos de la música que se está oyendo y segundos por tiempo;
    /// nada si aún no suena. El sistema la pide a bloques: entre uno y otro se
    /// cuenta con el reloj.
    pub fn posicion(&self) -> Option<(f64, f32)> {
        let r = self.reloj.lock().unwrap();
        let x = r.bloques.iter().map(|(cuando, base)| *base as f64 + cuando.elapsed().as_secs_f64() * HZ as f64).max_by(f64::total_cmp)?;
        let (primero, ultimo) = (r.bloques.front()?.1, r.bloques.back()?.1);
        let bloque = (ultimo - primero) as f64 / (r.bloques.len() - 1).max(1) as f64;
        let x = x - espera(bloque) * HZ as f64;
        // El tempo nuevo ya está escrito, pero puede que aún no se oiga.
        let t = r.tramos.iter().filter(|t| t.largo > 0.0 && t.desde <= x).max_by(|a, b| a.desde.total_cmp(&b.desde)).or(r.tramos.iter().find(|t| t.largo > 0.0))?;
        Some(((t.paso as f64 + (x - t.desde) / t.largo) / 4.0, (t.largo * 4.0 / HZ as f64) as f32))
    }
}

struct Obra {
    banco: Banco,
    temas: [[Seccion; 3]; 3],
}

#[derive(Asset, TypePath, Clone)]
pub struct MusicaPropia {
    obra: Arc<Obra>,
    pub mando: Arc<Mando>,
}

/// Graba los instrumentos y deja la música lista para tocar.
pub fn componer() -> MusicaPropia {
    MusicaPropia { obra: Arc::new(Obra { banco: Banco::grabar(), temas: leer() }), mando: Arc::default() }
}

impl Decodable for MusicaPropia {
    type DecoderItem = f32;
    type Decoder = Cabezal;
    fn decoder(&self) -> Cabezal {
        Cabezal::nuevo(self.clone())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Son {
    /// Instrumento y número de grabación.
    Tono(Voz, usize),
    Golpe(Toque),
}

/// Cómo se trata cada nota al mezclar.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Grupo {
    /// Batería: directa.
    Bateria,
    /// Lo que se agacha con cada bombo.
    Fondo,
    /// Melodías: se agachan poco.
    Canto,
    /// Sigue sonando aunque la música se pare.
    Latido,
}

struct Sonando {
    son: Son,
    grupo: Grupo,
    en: f32,
    vel: f32,
    vol: [f32; 2],
    sala: f32,
    eco: f32,
    /// Muestras hasta soltar la nota, y volumen que le queda después.
    queda: f32,
    cola: f32,
}

/// Una nota por tocar.
#[derive(Clone, Copy)]
struct Toca {
    vol: f32,
    lado: f32,
    /// Cuánto va a la reverberación y al eco.
    sala: f32,
    eco: f32,
    /// Semicorcheas que se mantiene.
    dura: f32,
}

const SECO: Toca = Toca { vol: 1.0, lado: 0.0, sala: 0.0, eco: 0.0, dura: 64.0 };

pub struct Cabezal {
    m: MusicaPropia,
    i: u64,
    derecha: Option<f32>,
    visto: Option<Instant>,
    // Secuenciador.
    paso: u64,
    siguiente: f64,
    largo: f64,
    ppm: f32,
    tema: usize,
    /// Compás en que empezó el tema actual.
    inicio: u64,
    /// 0 parada, 1 a 4 en pelea; 5, en calma.
    nivel: u8,
    azar: Azar,
    voces: Vec<Sonando>,
    // Mezcla.
    /// Velocidad del «plato»: baja a cero cuando la música se para.
    giro: f32,
    agacha: f32,
    brillo: f32,
    filtro: [[f32; 2]; 2],
    sala: Sala,
    eco: Eco,
}

const PARADA: u8 = 0;
const CALMA: u8 = 5;

impl Cabezal {
    fn nuevo(m: MusicaPropia) -> Self {
        Cabezal {
            m,
            i: 0,
            derecha: None,
            visto: None,
            paso: 0,
            siguiente: 0.0,
            largo: (HZ * 15.0 / PPM_BASE) as f64,
            ppm: PPM_BASE,
            tema: 0,
            inicio: 0,
            nivel: CALMA,
            azar: Azar::new(77),
            voces: Vec::with_capacity(160),
            giro: 1.0,
            agacha: 0.0,
            brillo: 0.5,
            filtro: [[0.0; 2]; 2],
            sala: Sala::nueva(),
            eco: Eco::nuevo(),
        }
    }

    /// Un hueco entre muestras indica que empieza otro bloque.
    fn fichar(&mut self) {
        let ahora = Instant::now();
        if self.visto.is_none_or(|v| ahora - v > Duration::from_micros(1500)) {
            let mut r = self.m.mando.reloj.lock().unwrap();
            if r.bloques.len() == BLOQUES {
                r.bloques.pop_front();
            }
            r.bloques.push_back((ahora, self.i));
        }
        self.visto = Some(ahora);
    }

    fn golpe(&mut self, t: Toque, grupo: Grupo, n: Toca) {
        self.lanzar(Son::Golpe(t), 1.0, grupo, n);
    }

    fn tono(&mut self, v: Voz, midi: i32, grupo: Grupo, n: Toca) {
        let banco = &self.m.obra.banco;
        let (cual, vel) = (banco.cual(v, midi), banco.nota(v, midi).1);
        self.lanzar(Son::Tono(v, cual), vel, grupo, n);
    }

    fn lanzar(&mut self, son: Son, vel: f32, grupo: Grupo, n: Toca) {
        if self.voces.len() == self.voces.capacity() {
            self.voces.swap_remove(0);
        }
        let a = (n.lado + 1.0) * PI / 4.0;
        self.voces.push(Sonando { son, grupo, en: 0.0, vel, vol: [a.cos() * n.vol, a.sin() * n.vol], sala: n.sala, eco: n.eco, queda: n.dura * self.largo as f32, cola: 1.0 });
    }

    /// Nivel que pide el juego. Para bajar hace falta caer algo más que para subir.
    fn elegir_nivel(&self, flujo: f32) -> u8 {
        if !self.m.mando.pelea.load(Relaxed) {
            return CALMA;
        }
        if flujo < CORTE {
            return PARADA;
        }
        1 + NIVELES.iter().enumerate().filter(|(k, x)| flujo >= **x - if self.nivel != CALMA && self.nivel as usize > k + 1 { 0.06 } else { 0.0 }).count() as u8
    }

    fn dar_paso(&mut self) {
        let (p, compas) = ((self.paso % 16) as usize, self.paso / 16);
        let mando = self.m.mando.clone();
        if p == 0 {
            let falta = f32::from_bits(mando.ppm.load(Relaxed)) - self.ppm;
            self.ppm += falta.clamp(-FRENA, ACELERA);
            self.largo = (HZ * 15.0 / self.ppm) as f64;
            let tramo = Tramo { desde: self.siguiente, paso: self.paso, largo: self.largo };
            let mut r = mando.reloj.lock().unwrap();
            let k = (compas % 4) as usize;
            r.tramos[k] = tramo;
            drop(r);
            let tema = (mando.tema.load(Relaxed) as usize).min(2);
            if tema != self.tema {
                (self.tema, self.inicio) = (tema, compas);
            }
        }
        let mut entra = p == 0;
        if p.is_multiple_of(4) {
            let nivel = self.elegir_nivel(f32::from_bits(mando.flujo.load(Relaxed)));
            if nivel != self.nivel {
                if self.nivel == PARADA {
                    // Lo que quedó a medio frenar no vuelve a la vida.
                    self.voces.retain(|v| v.grupo == Grupo::Latido);
                    self.giro = 1.0;
                }
                // Subir se celebra con un platillo.
                if nivel != CALMA && (self.nivel == PARADA || self.nivel == CALMA || nivel > self.nivel) {
                    self.golpe(Toque::Plato, Grupo::Bateria, Toca { vol: 0.26, lado: -0.2, sala: 0.3, ..SECO });
                    if self.nivel == PARADA {
                        self.golpe(Toque::Taiko, Grupo::Bateria, Toca { vol: 0.7, sala: 0.4, ..SECO });
                    }
                }
                self.nivel = nivel;
                entra = true;
            }
        }
        self.tocar(p, compas - self.inicio, entra);
        self.paso += 1;
        self.siguiente += self.largo;
    }

    /// Toca lo que cae en esta semicorchea. `entra`: hay que poner los acordes largos.
    fn tocar(&mut self, p: usize, compas: u64, entra: bool) {
        use Grupo::*;
        let n = self.nivel;
        if n == PARADA {
            // Un corazón por tiempo: la guía para volver a entrar.
            if p.is_multiple_of(4) {
                self.golpe(Toque::Corazon, Latido, Toca { vol: if p == 0 { 1.25 } else { 1.0 }, ..SECO });
            }
            return;
        }
        let obra = self.m.obra.clone();
        let (seccion, c) = (FORMA[(compas / 8) as usize % FORMA.len()], (compas % 8) as usize);
        let s = &obra.temas[self.tema][seccion];
        let acorde = s.acordes[c];
        let valle = self.tema == Tema::Valle as usize;
        let calma = n == CALMA;
        let resto = (16 - p) as f32;
        let fuerza = |x: u8| -> f32 { match x {
            b'.' => 0.0,
            x if x.is_ascii_uppercase() => 1.0,
            _ => 0.62,
        }};
        let casi = 1.0 + self.azar.rango(-0.07, 0.07);

        // Acordes largos: en calma, solo las cuerdas.
        if entra {
            let vol = if calma { 0.15 } else { [0.10, 0.11, 0.12, 0.13][n as usize - 1] };
            for (k, m) in acorde.abrir(53).into_iter().enumerate() {
                self.tono(Voz::Cuerdas, m, Fondo, Toca { vol, lado: k as f32 * 0.6 - 0.6, sala: 0.45, dura: resto, ..SECO });
            }
            if n == 4 || (n == 3 && seccion == 1) {
                for (k, m) in acorde.abrir(62).into_iter().enumerate() {
                    self.tono(Voz::Coro, m, Fondo, Toca { vol: 0.12, lado: 0.7 - k as f32 * 0.7, sala: 0.6, dura: resto, ..SECO });
                }
            }
        }

        // El arpa: suelta en calma y a semicorcheas en pelea.
        let notas = acorde.abrir(62);
        let dibujo = if c % 2 == 0 { [0, 1, 2, 3, 4, 3, 2, 1] } else { [0, 2, 1, 3, 2, 4, 3, 5] };
        if calma || valle {
            if p.is_multiple_of(2) {
                let g = dibujo[p / 2];
                let vol = if p.is_multiple_of(8) { 0.24 } else { 0.17 };
                self.tono(Voz::Arpa, notas[g % 3] + 12 * (g / 3) as i32, Canto, Toca { vol: vol * casi, lado: if p.is_multiple_of(4) { -0.45 } else { 0.45 }, sala: 0.45, eco: 0.3, ..SECO });
            }
        } else if n >= 2 && !(seccion == 2 && p % 2 == 1) {
            let g = dibujo[p % 8];
            let vol = if p.is_multiple_of(4) { 0.17 } else { 0.11 };
            self.tono(Voz::Arpa, notas[g % 3] + 12 * (g / 3) as i32, Canto, Toca { vol: vol * casi, lado: if p.is_multiple_of(2) { -0.6 } else { 0.6 }, sala: 0.25, eco: 0.2, ..SECO });
        }

        // Melodía: en calma la insinúa el arpa, en pelea la canta el solista.
        for nota in s.melodia[c].iter().filter(|x| x.paso == p) {
            let dura = nota.dura as f32 * 0.94;
            if calma {
                if compas / 8 % 2 == 1 {
                    self.tono(Voz::Arpa, nota.midi, Canto, Toca { vol: 0.3, sala: 0.5, eco: 0.35, ..SECO });
                }
                continue;
            }
            if n >= 3 {
                self.tono(Voz::Lider, nota.midi, Canto, Toca { vol: 0.27 * casi, lado: 0.05, sala: 0.3, eco: 0.28, dura });
            } else if n == 2 && seccion != 0 {
                // El estribillo asoma antes de que entre el solista.
                self.tono(Voz::Trompa, nota.midi - 12, Canto, Toca { vol: 0.2, sala: 0.4, dura, ..SECO });
            }
            if n == 4 {
                self.tono(Voz::Lider, acorde.debajo(nota.midi), Canto, Toca { vol: 0.13, lado: -0.55, sala: 0.35, eco: 0.15, dura });
                self.tono(Voz::Cuerdas, (nota.midi - 12).min(76), Canto, Toca { vol: 0.12, lado: 0.55, sala: 0.4, dura, ..SECO });
            }
        }
        // La trompa contesta con notas largas del acorde.
        if n >= 3 && p.is_multiple_of(8) {
            let t = acorde.abrir(55);
            self.tono(Voz::Trompa, t[if (c + p / 8).is_multiple_of(2) { 2 } else { 1 }], Canto, Toca { vol: 0.15, lado: -0.35, sala: 0.45, dura: 7.0, ..SECO });
        }

        if calma {
            // El pulso no desaparece: así se entra a la pelea ya dentro.
            if p.is_multiple_of(4) {
                self.golpe(Toque::Corazon, Bateria, Toca { vol: if p == 0 { 0.36 } else { 0.27 }, ..SECO });
            }
            if p == 0 {
                self.tono(Voz::Bajo, 36 + (acorde.raiz - 36).rem_euclid(12), Fondo, Toca { vol: 0.2, dura: 12.0, ..SECO });
            }
            return;
        }

        // Bajo.
        let grave = 33 + (acorde.raiz - 33).rem_euclid(12);
        let sube = match s.bajo[p] {
            b'r' => Some(0),
            b'q' => Some(7),
            b'o' => Some(12),
            _ => None,
        };
        if let Some(k) = sube {
            let dura = if seccion == 2 { 6.0 } else { 1.6 };
            self.tono(Voz::Bajo, grave + k, Fondo, Toca { vol: 0.42 * casi, dura, ..SECO });
        }

        // Guitarras, una a cada lado.
        if n >= 2 {
            let raiz = 38 + (acorde.raiz - 38).rem_euclid(12);
            let (v, vol, dura) = if s.guitarra[p] == b'O' {
                let sigue = s.guitarra[p + 1..].iter().position(|x| *x != b'.').map_or(16 - p, |k| k + 1);
                (Voz::Abierta, 0.16, sigue as f32 * 0.92)
            } else {
                (Voz::Apagada, 0.17, 2.0)
            };
            if s.guitarra[p] != b'.' {
                let vol = vol * if valle { 0.55 } else { 1.0 } * if n == 2 { 0.75 } else { 1.0 };
                for lado in [-0.8, 0.8] {
                    self.tono(v, raiz, Fondo, Toca { vol: vol * casi, lado, sala: 0.08, dura, ..SECO });
                }
            }
        }

        // Batería. El último compás de cada sección prepara la siguiente.
        let redoble = c == 7 && p >= 8;
        let b = fuerza(s.bombo[p]);
        if b > 0.0 {
            self.golpe(Toque::Bombo, Bateria, Toca { vol: 0.62 * if p.is_multiple_of(4) { b.max(0.85) } else { b }, ..SECO });
            self.agacha = self.agacha.max(b);
        }
        let v = fuerza(s.caja[p]);
        if n >= 2 && v > 0.0 && !redoble {
            let vol = if v == 1.0 { 0.42 } else { 0.15 };
            self.golpe(Toque::Caja, Bateria, Toca { vol: vol * casi, sala: 0.16, ..SECO });
            if n >= 3 && v == 1.0 {
                self.golpe(Toque::Palmas, Bateria, Toca { vol: 0.24, lado: 0.15, sala: 0.25, ..SECO });
            }
        }
        if (n >= 3 || self.tema != 0) && !redoble {
            let v = fuerza(s.taiko[p]);
            if v > 0.0 {
                self.golpe(Toque::Taiko, Bateria, Toca { vol: v * if self.tema == 0 { 0.2 } else { 0.3 } * casi, lado: if p % 8 < 4 { -0.3 } else { 0.3 }, sala: 0.3, ..SECO });
            }
        }
        let cada = if n >= 3 && seccion != 2 { 1 } else { 2 };
        if p.is_multiple_of(cada) {
            let vol = [0.24, 0.1, 0.18, 0.1][p % 4] * if valle { 0.7 } else { 1.0 };
            self.golpe(Toque::Cerrado, Bateria, Toca { vol: vol * casi, lado: 0.3, ..SECO });
        }
        if n >= 2 && seccion == 1 && p % 4 == 2 {
            self.golpe(Toque::Abierto, Bateria, Toca { vol: 0.18, lado: -0.3, ..SECO });
        }
        if p == 0 && c == 0 && n >= 2 {
            self.golpe(Toque::Plato, Bateria, Toca { vol: 0.24, lado: 0.25, sala: 0.25, ..SECO });
        }
        if n >= 2 && redoble {
            const REDOBLE: [(Toque, f32); 8] = [
                (Toque::Caja, 0.3), (Toque::Caja, 0.18), (Toque::TomAlto, 0.4), (Toque::TomAlto, 0.32),
                (Toque::Caja, 0.36), (Toque::TomBajo, 0.42), (Toque::TomBajo, 0.36), (Toque::Taiko, 0.45),
            ];
            let (t, vol) = REDOBLE[p - 8];
            self.golpe(t, Bateria, Toca { vol, lado: (p as f32 - 11.5) / 7.0, sala: 0.2, ..SECO });
        }
        if n >= 3 && c == 7 && p == 0 {
            self.golpe(Toque::Subida, Bateria, Toca { vol: 0.13, sala: 0.2, ..SECO });
        }
    }

    fn mezclar(&mut self) -> [f32; 2] {
        while self.i as f64 >= self.siguiente {
            self.dar_paso();
        }
        if self.i.is_multiple_of(64) {
            self.fichar();
            let flujo = f32::from_bits(self.m.mando.flujo.load(Relaxed));
            // Perder el compás se oye antes de que se pare: todo se va apagando.
            let meta = if self.nivel == CALMA { 0.75 } else { ((flujo - 0.05) / 0.5).clamp(0.12, 1.0) };
            self.brillo += (meta - self.brillo) * 0.006;
        }
        if self.nivel == PARADA {
            // Como quien frena un disco con el dedo.
            self.giro = (self.giro - 1.0 / (HZ * 0.55)).max(0.0);
        }
        let banco = &self.m.obra.banco;
        let baja = 1.0 - 0.6 * self.agacha;
        self.agacha *= 1.0 - 1.0 / (HZ * 0.085);
        // Fondo y canto pasan por el filtro; batería y latido van aparte.
        let (mut tono, mut seco, mut a_sala, mut a_eco) = ([0.0f32; 2], [0.0f32; 2], 0.0f32, 0.0f32);
        let giro = self.giro;
        let suelta = 1.0 - 1.0 / (HZ * 0.045);
        self.voces.retain_mut(|v| {
            let datos = match v.son {
                Son::Tono(voz, cual) => banco.muestras(voz, cual),
                Son::Golpe(t) => banco.toque(t),
            };
            let k = v.en as usize;
            if k + 1 >= datos.len() || v.cola < 0.0005 {
                return false;
            }
            let gira = if v.grupo == Grupo::Latido { 1.0 } else { giro };
            if gira <= 0.0 {
                return false;
            }
            let x = (datos[k] + (datos[k + 1] - datos[k]) * (v.en - k as f32)) * v.cola * gira.sqrt();
            let x = match v.grupo {
                Grupo::Fondo => x * baja,
                Grupo::Canto => x * (0.5 + 0.5 * baja),
                _ => x,
            };
            v.en += v.vel * gira;
            v.queda -= 1.0;
            if v.queda <= 0.0 {
                v.cola *= suelta;
            }
            let bus = if matches!(v.grupo, Grupo::Fondo | Grupo::Canto) { &mut tono } else { &mut seco };
            bus[0] += x * v.vol[0];
            bus[1] += x * v.vol[1];
            let mono = x * (v.vol[0] + v.vol[1]) * 0.7;
            a_sala += mono * v.sala;
            a_eco += mono * v.eco;
            true
        });
        let corte = 350.0 * 45f32.powf(self.brillo);
        let g = (TAU * corte / HZ).min(0.95);
        let eco = self.eco.pasa(a_eco, self.largo as f32 * 3.0);
        let sala = self.sala.pasa(a_sala + (eco[0] + eco[1]) * 0.15);
        let mut s = [0.0; 2];
        for c in 0..2 {
            let f = &mut self.filtro[c];
            f[0] += (tono[c] + eco[c] - f[0]) * g;
            f[1] += (f[0] - f[1]) * g;
            s[c] = limitar((f[1] + seco[c] + sala[c]) * VOLUMEN);
        }
        self.i += 1;
        s
    }
}

/// Deja pasar lo normal tal cual y dobla los picos con suavidad.
fn limitar(x: f32) -> f32 {
    let a = x.abs();
    if a < 0.6 { x } else { x.signum() * (0.6 + 0.35 * ((a - 0.6) / 0.35).tanh()) }
}

impl Iterator for Cabezal {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Some(d) = self.derecha.take() {
            return Some(d);
        }
        let [izq, der] = self.mezclar();
        self.derecha = Some(der);
        Some(izq)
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

/// Reverberación de Schroeder: ecos cortos que se realimentan y se difuminan.
struct Sala {
    peines: [[(Vec<f32>, usize, f32); 6]; 2],
    difusores: [[(Vec<f32>, usize); 3]; 2],
}

impl Sala {
    fn nueva() -> Self {
        let lado = |d: usize| [1557, 1617, 1491, 1422, 1277, 1356].map(|n| (vec![0.0; n + d], 0, 0.0));
        let dif = |d: usize| [556, 341, 225].map(|n| (vec![0.0; n + d], 0));
        Sala { peines: [lado(0), lado(23)], difusores: [dif(0), dif(23)] }
    }

    fn pasa(&mut self, x: f32) -> [f32; 2] {
        let mut s = [0.0; 2];
        for (c, sale) in s.iter_mut().enumerate() {
            for (v, i, tapa) in &mut self.peines[c] {
                let y = v[*i];
                *tapa += (y - *tapa) * 0.68;
                // El sumando evita números diminutos, que frenan al procesador.
                v[*i] = x * 0.22 + *tapa * 0.86 + 1e-18;
                *i = (*i + 1) % v.len();
                *sale += y;
            }
            for (v, i) in &mut self.difusores[c] {
                let y = v[*i];
                v[*i] = *sale + y * 0.5;
                *sale = y - *sale;
                *i = (*i + 1) % v.len();
            }
        }
        s
    }
}

/// Eco de lado a lado, de tres semicorcheas.
struct Eco {
    v: [Vec<f32>; 2],
    i: usize,
    largo: f32,
}

impl Eco {
    fn nuevo() -> Self {
        Eco { v: [vec![0.0; HZ_MUSICA as usize], vec![0.0; HZ_MUSICA as usize]], i: 0, largo: HZ * 0.4 }
    }

    fn pasa(&mut self, x: f32, largo: f32) -> [f32; 2] {
        // Al cambiar el tempo el eco se estira poco a poco.
        self.largo += (largo.min(HZ * 0.9) - self.largo) * 0.0002;
        let n = self.v[0].len();
        let (d, k) = (self.largo as usize, self.largo.fract());
        let leer = |v: &[f32]| v[(self.i + n - d) % n] * (1.0 - k) + v[(self.i + n - d - 1) % n] * k;
        let s = [leer(&self.v[0]), leer(&self.v[1])];
        self.v[0][self.i] = x + s[1] * 0.42 + 1e-18;
        self.v[1][self.i] = s[0] * 0.75;
        self.i = (self.i + 1) % n;
        s
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::pulso::{Analizador, HZ as HZ_OIDO};

    fn tocar(c: &mut Cabezal, segundos: f32) -> Vec<f32> {
        c.take((segundos * HZ) as usize * 2).collect()
    }

    fn media(v: &[f32]) -> f32 {
        (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt()
    }

    #[test]
    fn suena_sin_saturar_y_se_le_oye_el_tempo() {
        let m = componer();
        for tema in [Tema::Cripta, Tema::Coliseo, Tema::Valle] {
            for (flujo, ppm) in [(0.25, 112.0), (0.5, 124.0), (0.7, 132.0), (1.0, 142.0)] {
                m.mando.dirigir(flujo, ppm, true, tema);
                let mut c = m.decoder();
                // Hasta que alcanza el tempo pedido.
                tocar(&mut c, 26.0);
                let v = tocar(&mut c, 24.0);
                let pico = v.iter().fold(0.0f32, |a, x| a.max(x.abs()));
                let paso = HZ / HZ_OIDO;
                let mono: Vec<f32> = (0..(24.0 * HZ_OIDO) as usize - 1).map(|i| (i as f32 * paso) as usize).map(|i| (v[i * 2] + v[i * 2 + 1]) * 0.5).collect();
                let mut a = Analizador::default();
                mono.chunks(512).for_each(|c| a.alimentar(c));
                let oido = 60.0 / a.pulso().expect("sin pulso").periodo as f32;
                println!("{tema:?} {flujo}: pico {pico:.2}, media {:.3}, {oido:.1} ppm", media(&v));
                assert!(pico < 0.96 && media(&v) > 0.05, "{tema:?} {flujo}");
                assert!((oido - ppm).abs() < 1.5, "{tema:?} {flujo}: {oido}");
            }
        }
        assert!(m.mando.posicion().is_some());
    }

    #[test]
    fn se_para_al_perder_el_compas_y_vuelve_entera() {
        let m = componer();
        m.mando.dirigir(0.7, 120.0, true, Tema::Cripta);
        let mut c = m.decoder();
        tocar(&mut c, 12.0);
        let viva = media(&tocar(&mut c, 4.0));
        m.mando.dirigir(0.0, PPM_BASE, true, Tema::Cripta);
        tocar(&mut c, 4.0);
        let v = tocar(&mut c, 4.0);
        assert!(media(&v) < viva * 0.5, "{} frente a {viva}", media(&v));
        assert!(media(&v) > 0.01, "el latido tiene que oírse para poder volver");
        m.mando.dirigir(0.4, 112.0, true, Tema::Cripta);
        tocar(&mut c, 0.6);
        assert!(media(&tocar(&mut c, 3.0)) > viva * 0.55);
    }

    #[test]
    fn el_reloj_no_salta_al_cambiar_de_tempo() {
        let m = componer();
        m.mando.dirigir(1.0, PPM_TOPE, true, Tema::Coliseo);
        let mut c = m.decoder();
        let mut antes = 0.0;
        for _ in 0..28 * HZ_MUSICA as u64 / 64 {
            for _ in 0..128 {
                c.next();
            }
            let r = c.m.mando.reloj.lock().unwrap();
            let t = *r.tramos.iter().filter(|t| t.largo > 0.0 && t.desde <= c.i as f64).max_by(|a, b| a.desde.total_cmp(&b.desde)).unwrap();
            let pos = (t.paso as f64 + (c.i as f64 - t.desde) / t.largo) / 4.0;
            let paso = pos - antes;
            assert!(paso > 0.0 && paso < 0.0036, "{antes} -> {pos}");
            antes = pos;
        }
        assert!((c.ppm - PPM_TOPE).abs() < 0.01);
    }

    /// Escribe una muestra para escucharla:
    /// `DUELO_MAQUETA=<archivo.wav> cargo test --lib maqueta -- --ignored`
    #[test]
    #[ignore = "escribe un archivo"]
    fn maqueta() {
        let m = componer();
        let mut c = m.decoder();
        let mut v = Vec::new();
        use Tema::*;
        for (flujo, ppm, pelea, tema, dura) in [
            (0.5, 108.0, false, Cripta, 9.0),
            (0.3, 114.0, true, Cripta, 9.0),
            (0.5, 122.0, true, Cripta, 11.0),
            (0.7, 131.0, true, Cripta, 15.0),
            (1.0, 142.0, true, Cripta, 21.0),
            (0.0, 108.0, true, Cripta, 6.0),
            (0.6, 124.0, true, Cripta, 9.0),
            (1.0, 142.0, true, Coliseo, 32.0),
            (0.5, 108.0, false, Valle, 14.0),
            (0.9, 132.0, true, Valle, 30.0),
        ] {
            m.mando.dirigir(flujo, ppm, pelea, tema);
            v.extend(tocar(&mut c, dura));
        }
        let n = v.len() as u32 * 2;
        let mut b = b"RIFF".to_vec();
        b.extend((36 + n).to_le_bytes());
        b.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
        b.extend(HZ_MUSICA.to_le_bytes());
        b.extend((HZ_MUSICA * 4).to_le_bytes());
        b.extend(b"\x04\0\x10\0data");
        b.extend(n.to_le_bytes());
        v.iter().for_each(|x| b.extend(((x * 32000.0) as i16).to_le_bytes()));
        std::fs::write(std::env::var("DUELO_MAQUETA").unwrap(), b).unwrap();
    }
}

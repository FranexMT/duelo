//! Los instrumentos de la música: cada nota se sintetiza una vez al arrancar y el
//! secuenciador de `musica` la toca cuando le conviene.

use std::f32::consts::{PI, TAU};

use crate::azar::Azar;
use crate::musica::HZ_MUSICA;

const HZ: f32 = HZ_MUSICA as f32;

pub fn hercios(midi: i32) -> f32 {
    440.0 * 2f32.powf((midi - 69) as f32 / 12.0)
}

/// Instrumentos con altura.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voz {
    Bajo,
    /// Quinta de guitarra apagada con la palma.
    Apagada,
    /// La misma quinta, dejada sonar.
    Abierta,
    Arpa,
    Cuerdas,
    Coro,
    Lider,
    Trompa,
}

impl Voz {
    /// Primera y última nota (MIDI) que se graban.
    const RANGOS: [(Voz, i32, i32); 8] = [
        (Voz::Bajo, 31, 57),
        (Voz::Apagada, 38, 52),
        (Voz::Abierta, 38, 52),
        (Voz::Arpa, 52, 90),
        (Voz::Cuerdas, 48, 76),
        (Voz::Coro, 55, 79),
        (Voz::Lider, 58, 92),
        (Voz::Trompa, 50, 72),
    ];

    fn grabar(self, f: f32) -> Vec<f32> {
        match self {
            Voz::Bajo => bajo(f),
            Voz::Apagada => guitarra(f, 0.28, 0.965),
            Voz::Abierta => guitarra(f, 2.7, 0.9985),
            Voz::Arpa => arpa(f),
            Voz::Cuerdas => cuerdas(f),
            Voz::Coro => coro(f),
            Voz::Lider => lider(f),
            Voz::Trompa => trompa(f),
        }
    }
}

/// Percusión y efectos, sin altura.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toque {
    Bombo,
    /// Lo único que queda cuando se pierde el compás.
    Corazon,
    Caja,
    Palmas,
    Cerrado,
    Abierto,
    Plato,
    Taiko,
    TomAlto,
    TomBajo,
    Subida,
}

const TOQUES: usize = 11;
/// Se graba una nota de cada tres; las de en medio se tocan algo más rápido o lento.
const CADA: i32 = 3;

pub struct Banco {
    voces: [(i32, Vec<Vec<f32>>); 8],
    toques: [Vec<f32>; TOQUES],
}

impl Banco {
    pub fn grabar() -> Self {
        std::thread::scope(|s| {
            let voces = Voz::RANGOS.map(|(v, desde, hasta)| {
                s.spawn(move || (desde, (desde..=hasta + 1).step_by(CADA as usize).map(|m| normal(v.grabar(hercios(m)))).collect()))
            });
            let toques = s.spawn(percusion);
            Banco { voces: voces.map(|h| h.join().unwrap()), toques: toques.join().unwrap() }
        })
    }

    /// Muestras y velocidad a la que hay que leerlas para que den esa nota.
    pub fn nota(&self, v: Voz, midi: i32) -> (&[f32], f32) {
        let (desde, i) = (self.voces[v as usize].0, self.cual(v, midi));
        (self.muestras(v, i), 2f32.powf((midi - desde - i as i32 * CADA) as f32 / 12.0))
    }

    /// Número de la grabación más cercana a una nota.
    pub fn cual(&self, v: Voz, midi: i32) -> usize {
        let (desde, notas) = &self.voces[v as usize];
        ((midi - desde + 1).max(0) / CADA).min(notas.len() as i32 - 1) as usize
    }

    pub fn muestras(&self, v: Voz, cual: usize) -> &[f32] {
        &self.voces[v as usize].1[cual]
    }

    pub fn toque(&self, t: Toque) -> &[f32] {
        &self.toques[t as usize]
    }
}

/// Deja el pico en 1.
fn normal(mut v: Vec<f32>) -> Vec<f32> {
    let pico = v.iter().fold(1e-6f32, |a, x| a.max(x.abs()));
    v.iter_mut().for_each(|x| *x /= pico);
    v
}

fn muestras(dura: f32) -> usize {
    (dura * HZ) as usize
}

/// Diente de sierra sin el siseo que dejan los saltos bruscos en lo digital.
struct Sierra {
    fase: f32,
}

impl Sierra {
    fn sigue(&mut self, f: f32) -> f32 {
        let paso = f / HZ;
        self.fase = (self.fase + paso).fract();
        let t = self.fase;
        let quita = if t < paso {
            let x = t / paso;
            x + x - x * x - 1.0
        } else if t > 1.0 - paso {
            let x = (t - 1.0) / paso;
            x * x + x + x + 1.0
        } else {
            0.0
        };
        2.0 * t - 1.0 - quita
    }
}

/// Filtro de estado variable: da a la vez graves, medios y agudos.
#[derive(Default)]
struct Filtro {
    a: f32,
    b: f32,
}

impl Filtro {
    fn pasa(&mut self, x: f32, corte: f32, eco: f32) -> [f32; 3] {
        let g = (PI * corte.min(HZ * 0.45) / HZ).tan();
        let k = 1.0 / eco;
        let h = (x - self.b - (g + k) * self.a) / (1.0 + g * (g + k));
        let m = self.a + g * h;
        let l = self.b + g * m;
        self.a = m + g * h;
        self.b = l + g * m;
        [l, m, h]
    }
    fn grave(&mut self, x: f32, corte: f32) -> f32 {
        self.pasa(x, corte, 0.707)[0]
    }
    fn agudo(&mut self, x: f32, corte: f32) -> f32 {
        self.pasa(x, corte, 0.707)[2]
    }
}

/// Varias sierras un poco desafinadas, cada una con su vibrato: suena a sección.
fn seccion(f: f32, desafina: &[f32], hondo: f32, i: usize, sierras: &mut [Sierra]) -> f32 {
    let t = i as f32 / HZ;
    let n = sierras.len() as f32;
    sierras
        .iter_mut()
        .zip(desafina)
        .enumerate()
        .map(|(k, (s, d))| {
            let vibra = (t * (4.6 + 0.37 * k as f32) * TAU + k as f32 * 1.9).sin() * hondo * (t * 2.0).min(1.0);
            s.sigue(f * 2f32.powf((d + vibra) / 1200.0))
        })
        .sum::<f32>()
        / n
}

fn sierras(n: usize) -> Vec<Sierra> {
    (0..n).map(|k| Sierra { fase: (k as f32 * 0.381).fract() }).collect()
}

/// Cuerda pulsada (Karplus-Strong): un pellizco de ruido que se va puliendo.
fn cuerda_pulsada(f: f32, dura: f32, suave: f32, aguanta: f32, semilla: u32) -> Vec<f32> {
    let mut azar = Azar::new(semilla);
    let retardo = HZ / f - 0.5;
    let n = muestras(dura);
    let mut v = vec![0.0f32; n];
    let mut previo = 0.0;
    for i in 0..n {
        let pellizco = if (i as f32) < retardo {
            previo += (azar.rango(-1.0, 1.0) - previo) * (1.0 - suave);
            previo
        } else {
            0.0
        };
        let leer = |d: f32| {
            let x = i as f32 - d;
            if x < 1.0 { 0.0 } else { let k = x as usize; v[k] + (v[k + 1] - v[k]) * x.fract() }
        };
        // `retardo` queda siempre por encima de 2: solo se lee lo ya escrito.
        let vuelve = (leer(retardo) + leer(retardo + 1.0)) * 0.5 * aguanta;
        v[i] = pellizco + vuelve;
    }
    let cola = muestras(0.05);
    for i in 0..cola.min(n) {
        v[n - 1 - i] *= i as f32 / cola as f32;
    }
    v
}

/// El pellizco deja un empujón grave que dura más que la nota: se quita.
fn arpa(f: f32) -> Vec<f32> {
    let mut filtro = Filtro::default();
    cuerda_pulsada(f, 1.4, 0.35, 0.9965, 5).into_iter().map(|x| filtro.agudo(x, f * 0.5)).collect()
}

/// Quinta con octava por un amplificador saturado y su altavoz.
fn guitarra(f: f32, dura: f32, aguanta: f32) -> Vec<f32> {
    let cuerdas = [(1.0, 21), (1.4983, 22), (2.0, 23), (1.003, 24)].map(|(k, s)| cuerda_pulsada(f * k, dura, 0.45, aguanta, s));
    let (mut antes, mut caja, mut fondo, mut medio) = (Filtro::default(), Filtro::default(), Filtro::default(), Filtro::default());
    (0..cuerdas[0].len())
        .map(|i| {
            let x: f32 = cuerdas.iter().map(|c| c[i]).sum::<f32>() * 0.5;
            // Los graves se recortan antes de saturar para que no se emborrone.
            let x = (antes.agudo(x, 130.0) * 9.0).tanh();
            let x = x + medio.pasa(x, 1500.0, 1.2)[1] * 0.5;
            let x = caja.grave(x, 4200.0);
            fondo.agudo(x, 75.0) * (i as f32 / 40.0).min(1.0)
        })
        .collect()
}

fn bajo(f: f32) -> Vec<f32> {
    let mut s = sierras(2);
    let mut filtro = Filtro::default();
    let n = muestras(1.0);
    (0..n)
        .map(|i| {
            let t = i as f32 / HZ;
            let x = seccion(f, &[-5.0, 6.0], 0.0, i, &mut s);
            let x = filtro.pasa(x, f * 2.5 + 1900.0 * (-t * 11.0).exp(), 1.6)[0];
            let sub = (TAU * f * t).sin();
            ((x * 1.5 + sub * 0.7) * 1.5).tanh() * (i as f32 / 90.0).min(1.0) * (-t * 1.6).exp() * ((n - i) as f32 / 2000.0).min(1.0)
        })
        .collect()
}

/// Sube despacio y se sostiene: el fundido de salida lo pone el secuenciador.
fn arco(i: usize, sube: f32) -> f32 {
    let t = i as f32 / HZ;
    (t / sube).min(1.0).powf(0.7)
}

const LARGA: f32 = 2.8;

fn cuerdas(f: f32) -> Vec<f32> {
    let mut s = sierras(6);
    let (mut a, mut b) = (Filtro::default(), Filtro::default());
    (0..muestras(LARGA))
        .map(|i| {
            let x = seccion(f, &[-13.0, -7.0, -2.0, 4.0, 8.0, 14.0], 7.0, i, &mut s);
            b.agudo(a.grave(x, 1400.0 + f * 2.5), f * 0.7) * arco(i, 0.11)
        })
        .collect()
}

/// Voces cantando una «a»: sierras por las resonancias de la boca.
fn coro(f: f32) -> Vec<f32> {
    let mut s = sierras(6);
    let mut boca = [(700.0, 7.0, 1.0), (1120.0, 9.0, 0.55), (2500.0, 11.0, 0.28), (3300.0, 11.0, 0.12)].map(|p| (Filtro::default(), p));
    let mut pecho = Filtro::default();
    (0..muestras(LARGA))
        .map(|i| {
            let x = seccion(f, &[-16.0, -9.0, -3.0, 5.0, 10.0, 17.0], 14.0, i, &mut s);
            let voz: f32 = boca.iter_mut().map(|(fi, (hz, eco, peso))| fi.pasa(x, *hz, *eco)[1] * *peso / *eco * 4.0).sum();
            (voz + pecho.grave(x, f * 1.3) * 0.5) * arco(i, 0.16)
        })
        .collect()
}

fn lider(f: f32) -> Vec<f32> {
    let (mut s, mut octava) = (sierras(5), Sierra { fase: 0.2 });
    let (mut a, mut b) = (Filtro::default(), Filtro::default());
    (0..muestras(LARGA))
        .map(|i| {
            let t = i as f32 / HZ;
            // El vibrato entra cuando la nota ya está puesta, como en un violín.
            let canta = (t * 5.6 * TAU).sin() * 16.0 * ((t - 0.16) * 4.0).clamp(0.0, 1.0);
            let f = f * 2f32.powf(canta / 1200.0);
            let x = seccion(f, &[-11.0, -5.0, 0.0, 6.0, 12.0], 0.0, i, &mut s) + octava.sigue(f * 0.5) * 0.18;
            let x = a.pasa(x, 1700.0 + f + 3800.0 * (-t * 7.0).exp(), 0.9)[0];
            b.agudo((x * 1.7).tanh(), f * 0.45) * (i as f32 / 260.0).min(1.0) * (0.72 + 0.28 * (-t * 5.0).exp())
        })
        .collect()
}

/// Metal: cuanto más fuerte sopla, más brilla.
fn trompa(f: f32) -> Vec<f32> {
    let mut s = sierras(4);
    let mut a = Filtro::default();
    (0..muestras(LARGA))
        .map(|i| {
            let t = i as f32 / HZ;
            let soplo = (t / 0.09).min(1.0) * (0.75 + 0.25 * (-t * 3.0).exp());
            let x = seccion(f, &[-6.0, -2.0, 3.0, 7.0], 6.0, i, &mut s);
            (a.pasa(x, f * 1.5 + 1700.0 * soplo * soplo, 1.0)[0] * 1.8).tanh() * soplo
        })
        .collect()
}

/// Tono que cae: la base de cualquier tambor.
fn parche(dura: f32, f0: f32, f1: f32, rapidez: f32, caida: f32) -> Vec<f32> {
    let mut fase = 0.0f32;
    (0..muestras(dura))
        .map(|i| {
            let t = i as f32 / HZ;
            fase += (f1 + (f0 - f1) * (-t * rapidez).exp()) / HZ;
            (fase * TAU).sin() * (-t * caida).exp() * (1.0 - t / dura) * (i as f32 / 25.0).min(1.0)
        })
        .collect()
}

/// Ruido entre dos frecuencias.
fn soplido(dura: f32, bajo: f32, alto: f32, caida: f32, semilla: u32) -> Vec<f32> {
    let mut azar = Azar::new(semilla);
    let (mut a, mut b) = (Filtro::default(), Filtro::default());
    (0..muestras(dura))
        .map(|i| {
            let t = i as f32 / HZ;
            b.grave(a.agudo(azar.rango(-1.0, 1.0), bajo), alto) * (-t * caida).exp() * (1.0 - t / dura)
        })
        .collect()
}

/// Seis tonos cuadrados que no casan entre sí: el brillo metálico de un platillo.
fn metal(dura: f32, corte: f32, caida: f32, semilla: u32) -> Vec<f32> {
    let mut filtro = Filtro::default();
    let ruido = soplido(dura, corte, 16_000.0, caida, semilla);
    ruido
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let t = i as f32 / HZ;
            let x: f32 = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0].iter().map(|f| (t * f * 1.93 * TAU).sin().signum()).sum::<f32>() / 6.0;
            filtro.agudo(x, corte) * (-t * caida).exp() * (1.0 - t / dura) + r * 0.9
        })
        .collect()
}

fn mezclar(partes: &[(Vec<f32>, f32, f32)]) -> Vec<f32> {
    let n = partes.iter().map(|(v, _, desde)| v.len() + muestras(*desde)).max().unwrap_or(0);
    let mut s = vec![0.0; n];
    for (v, peso, desde) in partes {
        for (a, b) in s[muestras(*desde)..].iter_mut().zip(v) {
            *a += b * peso;
        }
    }
    s
}

fn percusion() -> [Vec<f32>; TOQUES] {
    let satura = |v: Vec<f32>, x: f32| v.into_iter().map(|m| (m * x).tanh()).collect::<Vec<_>>();
    [
        // El chasquido marca el pulso también en altavoces sin graves.
        satura(mezclar(&[(parche(0.34, 210.0, 47.0, 38.0, 7.5), 1.0, 0.0), (parche(0.03, 1900.0, 300.0, 180.0, 90.0), 0.5, 0.0), (soplido(0.02, 2000.0, 9000.0, 150.0, 2), 0.4, 0.0)]), 1.7),
        mezclar(&[(parche(0.3, 105.0, 50.0, 26.0, 9.0), 1.0, 0.0), (parche(0.06, 900.0, 170.0, 70.0, 45.0), 0.6, 0.0)]),
        satura(mezclar(&[(parche(0.18, 330.0, 185.0, 50.0, 17.0), 0.8, 0.0), (soplido(0.26, 900.0, 9500.0, 17.0, 7), 1.1, 0.0), (soplido(0.02, 2500.0, 14_000.0, 120.0, 8), 0.8, 0.0)]), 1.5),
        mezclar(&[(soplido(0.02, 900.0, 5000.0, 120.0, 31), 0.7, 0.0), (soplido(0.02, 900.0, 5000.0, 120.0, 32), 0.7, 0.011), (soplido(0.24, 1000.0, 6000.0, 20.0, 33), 1.0, 0.022)]),
        metal(0.07, 7500.0, 60.0, 11),
        metal(0.34, 6800.0, 11.0, 13),
        mezclar(&[(metal(2.2, 4200.0, 2.4, 17), 0.8, 0.0), (soplido(1.4, 1500.0, 12_000.0, 3.6, 18), 0.8, 0.0)]),
        satura(mezclar(&[(parche(0.8, 125.0, 62.0, 18.0, 5.0), 1.0, 0.0), (parche(0.5, 205.0, 110.0, 25.0, 9.0), 0.35, 0.0), (soplido(0.07, 300.0, 3500.0, 55.0, 19), 0.6, 0.0)]), 1.4),
        mezclar(&[(parche(0.34, 300.0, 175.0, 24.0, 9.0), 1.0, 0.0), (soplido(0.03, 1000.0, 7000.0, 90.0, 21), 0.35, 0.0)]),
        mezclar(&[(parche(0.42, 190.0, 98.0, 22.0, 7.5), 1.0, 0.0), (soplido(0.03, 900.0, 6000.0, 90.0, 22), 0.35, 0.0)]),
        subida(),
    ]
    .map(normal)
}

/// Ruido que se va abriendo: anuncia que viene lo fuerte.
fn subida() -> Vec<f32> {
    let mut azar = Azar::new(41);
    let mut f = Filtro::default();
    let n = muestras(1.7);
    (0..n)
        .map(|i| {
            let k = i as f32 / n as f32;
            f.pasa(azar.rango(-1.0, 1.0), 300.0 * 24f32.powf(k), 2.5)[1] * k * k * ((n - i) as f32 / 900.0).min(1.0)
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Frecuencia que más se repite, por autocorrelación alrededor de la esperada.
    fn afinacion(v: &[f32], f: f32) -> f32 {
        let trozo = &v[6000..16_000];
        let mejor = |d: usize| -> f32 { trozo[..6000].iter().zip(&trozo[d..]).map(|(a, b)| a * b).sum() };
        // Varios ciclos de una vez, para afinar más.
        let ciclos = (2500.0 * f / HZ).floor().clamp(1.0, 24.0);
        let espera = HZ / f * ciclos;
        let d = ((espera * 0.985) as usize..(espera * 1.015) as usize + 2).max_by(|&a, &b| mejor(a).total_cmp(&mejor(b))).unwrap();
        HZ * ciclos / d as f32
    }

    #[test]
    fn todo_suena_y_esta_afinado() {
        let b = Banco::grabar();
        for (v, desde, hasta) in Voz::RANGOS {
            for m in desde..=hasta {
                let (s, vel) = b.nota(v, m);
                assert!((0.88..1.13).contains(&vel), "{v:?} {m}: {vel}");
                assert!(s.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
                if s.len() > 20_000 {
                    let f = hercios(m);
                    let cents = 1200.0 * (afinacion(s, f / vel) * vel / f).log2();
                    // Las secciones tiemblan a propósito.
                    let margen = if matches!(v, Voz::Cuerdas | Voz::Coro) { 30.0 } else { 14.0 };
                    assert!(cents.abs() < margen, "{v:?} {m}: {cents} centésimas");
                }
            }
        }
        for t in &b.toques {
            assert!(t.len() > 1000 && t.iter().all(|x| x.is_finite()));
        }
    }
}

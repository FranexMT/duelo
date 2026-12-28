//! Encuentra el tempo y el pulso de una canción a partir de su audio, en vivo.

use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};

pub const HZ: f32 = 22050.0;
const SALTO: usize = 256;
const N: usize = 1024;
const FPS: f32 = HZ / SALTO as f32;
const BANDAS: usize = 24;
/// Cuadros entre análisis.
const CADA: u64 = 16;
/// Cuánto pesa la claridad de los tiempos frente a la repetición al elegir tempo.
const PESO_PEINE: f32 = 1.0;
/// Memoria del análisis: ocho segundos.
const MEMORIA: usize = (FPS * 8.0) as usize;
/// Cuadros entre un ataque y el máximo que provoca en la envolvente (medido).
const RETRASO: f32 = -0.7;

/// Pulso estimado, en segundos de audio desde el inicio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pulso {
    /// Momento de un tiempo reciente y su número de orden.
    pub momento: f64,
    pub numero: i64,
    /// Cuál de cada cuatro tiempos parece abrir el compás (resto de `numero` entre 4).
    pub primero: i64,
    pub periodo: f64,
    /// Cuánto destacan los tiempos sobre el resto; el ruido da 1.7.
    pub claridad: f32,
    /// Análisis seguidos que coinciden, hasta 8.
    pub firmeza: u32,
}

pub struct Analizador {
    pendientes: VecDeque<f32>,
    ventana: Vec<f32>,
    cortes: [usize; BANDAS + 1],
    previa: [f32; BANDAS],
    tope: f32,
    ataques: VecDeque<f32>,
    /// Golpe de bajo y cambio de notas en cada cuadro: delatan el inicio del compás.
    graves: VecDeque<(f32, f32)>,
    /// Nivel de referencia que se olvida despacio: distingue estrofa de estribillo.
    techo: f32,
    /// Votos acumulados por cada resto entre 4 y último tiempo votado.
    votos: [f32; 4],
    votado: i64,
    contados: u32,
    cuadros: u64,
    pulso: Option<Pulso>,
    /// Análisis seguidos que contradicen el pulso actual.
    dudas: u32,
    /// Fuerza de la música y del bajo ahora mismo, de 0 a 1.
    pub energia: f32,
    pub bajo: f32,
    pub silencio: f32,
}

impl Default for Analizador {
    fn default() -> Self {
        let cortes = std::array::from_fn(|i| {
            let f = 40.0 * (8000.0f32 / 40.0).powf(i as f32 / BANDAS as f32);
            ((f * N as f32 / HZ).round() as usize).max(i + 1)
        });
        Analizador {
            pendientes: VecDeque::new(),
            ventana: (0..N).map(|i| 0.5 - 0.5 * (TAU * i as f32 / N as f32).cos()).collect(),
            cortes,
            previa: [0.0; BANDAS],
            tope: 1e-3,
            ataques: VecDeque::new(),
            graves: VecDeque::new(),
            techo: 1e-5,
            votos: [0.0; 4],
            votado: i64::MIN,
            contados: 0,
            cuadros: 0,
            pulso: None,
            dudas: 0,
            energia: 0.0,
            bajo: 0.0,
            silencio: 0.0,
        }
    }
}

impl Pulso {
    pub fn fiable(&self) -> bool {
        self.claridad > 2.3 && self.firmeza >= 4
    }
}

impl Analizador {
    pub fn alimentar(&mut self, audio: &[f32]) {
        self.pendientes.extend(audio);
        while self.pendientes.len() >= N {
            self.cuadro();
            self.pendientes.drain(..SALTO);
        }
    }

    pub fn pulso(&self) -> Option<Pulso> {
        self.pulso
    }

    fn cuadro(&mut self) {
        let mut re: Vec<f32> = self.pendientes.iter().take(N).zip(&self.ventana).map(|(a, v)| a * v).collect();
        let mut im = vec![0.0; N];
        let rms = (re.iter().map(|x| x * x).sum::<f32>() / N as f32).sqrt();
        self.silencio = if rms < 1e-5 { self.silencio + 1.0 / FPS } else { 0.0 };
        // Se normaliza por el nivel reciente: da igual el volumen del reproductor.
        self.tope = (self.tope * 0.997).max(rms).max(1e-5);
        self.techo = (self.techo * 0.9997).max(self.tope * 0.8).max(1e-5);
        self.energia += ((rms / self.techo).min(1.0) - self.energia) * 0.015;
        fft(&mut re, &mut im);
        let mut flujo = 0.0;
        let mut bajo = 0.0;
        let (mut grave, mut cambio) = (0.0, 0.0);
        for b in 0..BANDAS {
            let (i, j) = (self.cortes[b], self.cortes[b + 1].max(self.cortes[b] + 1));
            let m = (i..j).map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt()).sum::<f32>() / (j - i) as f32;
            let l = (1.0 + m / self.tope * 0.6).ln();
            // El bombo y el bajo marcan el pulso mejor que los platos.
            let peso = if b < 7 { 2.0 } else { 1.0 };
            flujo += (l - self.previa[b]).max(0.0) * peso;
            if b < 7 {
                bajo += l / 7.0;
            }
            if b < 4 {
                grave += (l - self.previa[b]).max(0.0);
            } else if b < 16 {
                cambio += (l - self.previa[b]).abs();
            }
            self.previa[b] = l;
        }
        self.bajo += ((bajo / 3.5).min(1.0) - self.bajo) * 0.4;
        self.ataques.push_back(flujo);
        self.graves.push_back((grave, cambio));
        if self.ataques.len() > MEMORIA {
            self.ataques.pop_front();
            self.graves.pop_front();
        }
        self.cuadros += 1;
        if self.cuadros.is_multiple_of(CADA) && self.ataques.len() as f32 > FPS * 2.8 {
            self.estimar();
            self.votar();
        }
    }

    /// El primer tiempo suele llevar el bombo más fuerte y el cambio de acorde.
    fn votar(&mut self) {
        let Some(p) = self.pulso.filter(|p| p.fiable()) else {
            self.votado = i64::MIN;
            return;
        };
        let total = self.graves.len() as i64;
        let cuadro_de = |n: i64| {
            let t = p.momento + (n - p.numero) as f64 * p.periodo;
            // El centro de la ventana de análisis va medio tramo por detrás.
            (t * HZ as f64 - N as f64 / 2.0) / SALTO as f64 - (self.cuadros as i64 - total) as f64
        };
        // Solo tiempos ya oídos enteros.
        let ultimo = p.numero + ((total as f64 - 6.0 - cuadro_de(p.numero)) / (p.periodo * FPS as f64)).floor() as i64;
        let desde = if self.votado == i64::MIN { ultimo - 7 } else { self.votado + 1 };
        for n in desde..=ultimo {
            let c = cuadro_de(n).round() as i64;
            let maximo = |f: fn(&(f32, f32)) -> f32| {
                (c - 3..=c + 4).filter_map(|i| self.graves.get(usize::try_from(i).ok()?)).map(f).fold(0.0, f32::max)
            };
            let v = maximo(|g| g.0) + 0.35 * maximo(|g| g.1);
            for x in &mut self.votos {
                *x *= 0.993;
            }
            self.votos[n.rem_euclid(4) as usize] += v;
            self.contados += 1;
        }
        self.votado = ultimo.max(self.votado);
        let mejor = (0..4).max_by(|&a, &b| self.votos[a].total_cmp(&self.votos[b])).unwrap() as i64;
        // Al principio decide deprisa; después no cambia por una diferencia mínima.
        let ventaja = if self.contados < 24 { 1.0 } else { 1.06 };
        if self.votos[mejor as usize] > self.votos[p.primero.rem_euclid(4) as usize] * ventaja
            && let Some(p) = &mut self.pulso
        {
            p.primero = mejor;
        }
    }

    /// Resta la media local para que solo queden los ataques.
    fn picos(&self) -> Vec<f32> {
        let v: Vec<f32> = self.ataques.iter().copied().collect();
        let mut suma = vec![0.0; v.len() + 1];
        for i in 0..v.len() {
            suma[i + 1] = suma[i] + v[i];
        }
        let r = (FPS * 0.2) as usize;
        (0..v.len())
            .map(|i| {
                let (a, b) = (i.saturating_sub(r), (i + r + 1).min(v.len()));
                (v[i] - (suma[b] - suma[a]) / (b - a) as f32).max(0.0)
            })
            .collect()
    }

    fn estimar(&mut self) {
        let v = self.picos();
        let n = v.len();
        let media = v.iter().sum::<f32>() / n as f32;
        if media < 1e-4 {
            self.pulso = None;
            return;
        }
        let tope = (FPS * 4.1) as usize;
        let auto: Vec<f32> =
            (0..tope.min(n - 1)).map(|d| (0..n - d).map(|i| v[i] * v[i + d]).sum::<f32>() / (n - d) as f32).collect();
        let en = |s: &[f32], x: f32| {
            let i = x as usize;
            if i + 1 >= s.len() { 0.0 } else { s[i] + (s[i + 1] - s[i]) * x.fract() }
        };
        let actual = self.pulso.map(|p| p.periodo as f32 * FPS);
        let puntuar = |ppm: f32| {
            let t = 60.0 / ppm * FPS;
            let mut s = 0.0;
            for (m, w) in [(1.0, 1.0), (2.0, 0.8), (3.0, 0.5), (4.0, 0.6)] {
                s += en(&auto, t * m) * w;
            }
            // Preferencia por tempos cómodos de seguir, y por no cambiar sin motivo.
            s *= (-0.5 * ((ppm / 118.0).log2() / 0.55).powi(2)).exp();
            if actual.is_some_and(|a| (a / t - 1.0).abs() < 0.03) {
                s *= 1.2;
            }
            s
        };
        let notas: Vec<f32> = (0..=240).map(|i| puntuar(60.0 + i as f32 * 0.5)).collect();
        let mut picos: Vec<(f32, f32)> = (1..240)
            .filter(|&i| notas[i] >= notas[i - 1] && notas[i] > notas[i + 1])
            .map(|i| (notas[i], 60.0 / (60.0 + i as f32 * 0.5) * FPS))
            .collect();
        picos.sort_by(|a, b| b.0.total_cmp(&a.0));
        picos.truncate(4);
        // Afina periodo y fase a la vez con un peine sobre toda la memoria.
        let peine = |t: f32, fase: f32| {
            let (mut x, mut s, mut c) = (n as f32 - 2.0 - fase, 0.0, 0.0);
            while x >= 1.0 {
                s += en(&v, x) + 0.5 * (en(&v, x - 1.0) + en(&v, x + 1.0));
                c += 2.0;
                x -= t;
            }
            s / c
        };
        // Los mejores candidatos compiten por lo bien que sus tiempos caen en ataques.
        let mut mejor = (0.0, 0.0, FPS * 0.5, 0.0);
        for (nota, tau) in picos {
            let mut suyo = (0.0, tau, 0.0);
            for i in -10..=10 {
                let tt = tau * (1.0 + i as f32 * 0.002);
                for f in 0..tt as usize {
                    let s = peine(tt, f as f32);
                    if s > suyo.0 {
                        suyo = (s, tt, f as f32);
                    }
                }
            }
            let total = nota * suyo.0.powf(PESO_PEINE);
            if total > mejor.0 {
                mejor = (total, suyo.0, suyo.1, suyo.2);
            }
        }
        let (_, mut puntos, mut t, mut fase) = mejor;
        let (t0, f0) = (t, fase);
        for i in -4..=4 {
            for f in -3..=3 {
                let (tt, ff) = (t0 * (1.0 + i as f32 * 0.0005), (f0 + f as f32 * 0.33).max(0.0));
                let s = peine(tt, ff);
                if s > puntos {
                    (puntos, t, fase) = (s, tt, ff);
                }
            }
        }
        let claridad = puntos / media;
        let periodo = (t / FPS) as f64;
        let cuadro = self.cuadros as f64 - 1.0 - (1.0 + fase + RETRASO) as f64;
        let momento = (cuadro * SALTO as f64 + N as f64 / 2.0) / HZ as f64;
        let Some(p) = &mut self.pulso else {
            self.pulso = Some(Pulso { momento, numero: 0, primero: 0, periodo, claridad, firmeza: 0 });
            return;
        };
        p.claridad += (claridad - p.claridad) * 0.3;
        // Trae la referencia al tiempo más cercano al recién medido.
        let pasan = ((momento - p.momento) / p.periodo).round();
        let previsto = p.momento + pasan * p.periodo;
        let error = momento - previsto;
        let parecido = (periodo / p.periodo - 1.0).abs() < 0.03;
        if parecido && error.abs() < p.periodo * 0.2 {
            self.dudas = 0;
            p.firmeza = (p.firmeza + 1).min(8);
            p.periodo += (periodo - p.periodo) * 0.3;
            p.momento = previsto + error * 0.35;
            p.numero += pasan as i64;
        } else {
            self.dudas += 1;
            p.firmeza = p.firmeza.saturating_sub(1);
            if self.dudas >= 5 {
                self.dudas = 0;
                *p = Pulso { momento, numero: p.numero + pasan as i64, primero: p.primero, periodo, claridad, firmeza: 0 };
                (self.votos, self.contados) = ([0.0; 4], 0);
            }
        }
    }
}

/// Transformada de Fourier de base 2, en el sitio.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut b = n >> 1;
        while j & b != 0 {
            j ^= b;
            b >>= 1;
        }
        j |= b;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut l = 2;
    while l <= n {
        for k in 0..l / 2 {
            let (s, c) = (-2.0 * PI * k as f32 / l as f32).sin_cos();
            for i in (k..n).step_by(l) {
                let m = i + l / 2;
                let (x, y) = (re[m] * c - im[m] * s, re[m] * s + im[m] * c);
                (re[m], im[m]) = (re[i] - x, im[i] - y);
                re[i] += x;
                im[i] += y;
            }
        }
        l *= 2;
    }
}

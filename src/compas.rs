//! Combate a ritmo: juzga cada acción contra el pulso de la música, lleva la
//! racha, las cargas y los puntos, y lanza los remates musicales. No sabe de
//! dónde viene la música. Las casillas se cuentan en medios tiempos.

use bevy::prelude::*;

use crate::actor::*;
use crate::partida::{De, Jugador, Partida};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fuente {
    #[default]
    Nada,
    /// La música del propio juego.
    Propia,
    /// Spotify, YouTube Music o cualquier otro reproductor.
    Externa,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Juicio {
    Perfecto,
    Bien,
    Fuera,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remate {
    /// Onda expansiva alrededor del héroe.
    Crescendo,
    /// Cura y recarga energía.
    Armonia,
    /// Meteoros sobre los enemigos más cercanos.
    Sincopa,
}

use Accion::{Esquivar, Fuerte, Ligero};

/// Secuencias que hay que tocar en tiempos seguidos.
pub const REMATES: [(Remate, &str, [Accion; 4]); 3] = [
    (Remate::Crescendo, "Crescendo", [Ligero, Ligero, Ligero, Fuerte]),
    (Remate::Armonia, "Armonía", [Ligero, Fuerte, Ligero, Fuerte]),
    (Remate::Sincopa, "Síncopa", [Ligero, Ligero, Esquivar, Fuerte]),
];

/// Racha necesaria, letra y multiplicador de daño.
pub const RANGOS: [(u32, &str, f32); 6] =
    [(0, "", 1.0), (4, "C", 1.15), (9, "B", 1.3), (16, "A", 1.45), (26, "S", 1.65), (40, "SS", 1.9)];

pub const RADIO_ESTALLIDO: f32 = 3.6;
pub const CARGAS_MAX: u32 = 3;
/// Daño del golpe fuerte según las cargas que gasta: los ligeros a tiempo las
/// acumulan, así que repetir el fuerte rinde poco.
const DANO_CARGA: [f32; 4] = [0.4, 0.75, 1.15, 1.7];
/// Por debajo de este periodo no da tiempo a tocar a contratiempo.
const PERIODO_MEDIOS: f32 = 0.42;

/// Casillas doradas de un compás (bit = medio tiempo), según lo fuerte que suene.
const FRASES: [[u8; 4]; 3] = [
    [0b0000_0001, 0b0001_0000, 0b0000_0001, 0b0001_0001],
    [0b0000_1001, 0b0010_0001, 0b1000_0100, 0b0100_1000],
    [0b0010_1001, 0b0100_1001, 0b1001_0010, 0b1010_0101],
];

/// Un golpe a tiempo que aún no ha alcanzado a nadie.
struct Pendiente {
    id: u64,
    caduca: f64,
    racha: u32,
    puntos: u32,
}

#[derive(Resource)]
pub struct Compas {
    pub fuente: Fuente,
    /// Tiempos transcurridos; la parte entera cuenta y la decimal es la fase.
    pub pos: f64,
    pub periodo: f32,
    /// Intensidad de la música, de 0 a 1.
    pub energia: f32,
    /// Un tiempo que es el primero de su compás.
    pub acento: i64,
    /// El héroe toca dos golpes por tiempo.
    pub doble: bool,
    /// Ensancha o estrecha las ventanas: dificultad y mejoras.
    pub margen: f32,
    /// Vida que devuelve cada golpe perfecto que acierta.
    pub vampiro: f32,
    /// Fuerza y alcance de los estallidos.
    pub eco: f32,
    pub cargas: u32,
    pub puntos: u32,
    pub racha: u32,
    pub racha_max: u32,
    pub perfectos: u32,
    pub buenas: u32,
    pub fallos: u32,
    pub juicio: Option<(Juicio, f64)>,
    /// Últimas acciones a tiempo: (casilla, acción).
    pub notas: Vec<(i64, Accion)>,
    /// Remate, tiempo en que cae e identificador de su última nota.
    remate: Option<(Remate, f64, u64)>,
    /// Enemigos rematados a ritmo: (tiempo en que estallan, lugar).
    estallidos: Vec<(f64, Vec3)>,
    pendientes: Vec<Pendiente>,
    ultima: u64,
    impactos: Vec<u64>,
    pub pronto: u32,
    pub tarde: u32,
    pub(crate) usado: i64,
    frases: [u8; 3],
    compas: i64,
    previo: f64,
    /// Tiempos de pelea sin acertar un golpe.
    ocio: f64,
}

impl Default for Compas {
    fn default() -> Self {
        Compas {
            fuente: Fuente::Nada,
            pos: 0.0,
            periodo: 0.5,
            energia: 0.5,
            acento: 0,
            doble: false,
            margen: 1.0,
            vampiro: 0.0,
            eco: 1.0,
            cargas: 0,
            puntos: 0,
            racha: 0,
            racha_max: 0,
            perfectos: 0,
            buenas: 0,
            fallos: 0,
            juicio: None,
            notas: Vec::new(),
            remate: None,
            estallidos: Vec::new(),
            pendientes: Vec::new(),
            impactos: Vec::new(),
            ultima: 0,
            pronto: 0,
            tarde: 0,
            usado: i64::MIN / 2,
            frases: [0; 3],
            compas: i64::MIN / 2,
            previo: 0.0,
            ocio: 0.0,
        }
    }
}

impl Compas {
    /// Avanza con el reloj del cuadro y se corrige poco a poco hacia `medida`:
    /// el audio informa de su posición a escalones y seguirlos se ve a tirones.
    pub fn seguir(&mut self, medida: f64, dt: f32) {
        let previsto = self.pos + (dt / self.periodo) as f64;
        let error = medida - previsto;
        self.pos = if error.abs() * self.periodo as f64 > 0.12 {
            medida
        } else {
            // Nunca retrocede.
            (previsto + error * (1.0 - (-3.0 * dt as f64).exp())).max(self.pos)
        };
    }

    pub fn activo(&self) -> bool {
        self.fuente != Fuente::Nada
    }

    /// Segundos hasta el tiempo más cercano; negativo si falta para llegar.
    pub fn error(&self) -> f32 {
        (self.pos - self.pos.round()) as f32 * self.periodo
    }

    /// 1 justo en el tiempo y baja hasta 0: para que la escena lata.
    pub fn latido(&self) -> f32 {
        if self.activo() { (1.0 - self.pos.rem_euclid(1.0) as f32).powi(3) } else { 0.0 }
    }

    /// Rapidez de los enemigos dentro del tiempo: arrancan con el golpe de la
    /// música y casi se paran antes del siguiente. La media es 1.
    pub fn zancada(&self) -> f32 {
        if self.activo() { 0.4 + 2.4 * self.latido() } else { 1.0 }
    }

    pub fn rango(&self) -> usize {
        RANGOS.iter().rposition(|r| self.racha >= r.0).unwrap_or(0)
    }

    /// De 0 (tramo suave) a 2 (lo más fuerte de la canción).
    pub fn nivel(&self) -> usize {
        (self.energia > 0.38) as usize + (self.energia > 0.66) as usize
    }

    pub fn medios(&self) -> bool {
        self.periodo >= PERIODO_MEDIOS
    }

    /// Segundos entre golpes seguidos del héroe.
    pub fn hueco(&self) -> f32 {
        if self.doble && self.medios() { self.periodo * 0.5 } else { self.periodo }
    }

    /// Nota dorada: vale el doble. Puede caer a contratiempo.
    pub fn dorada(&self, casilla: i64) -> bool {
        let t = casilla - self.acento * 2;
        let cual = t.div_euclid(8) - self.compas + 1;
        (0..3).contains(&cual)
            && self.frases[cual as usize] >> t.rem_euclid(8) & 1 == 1
            && (casilla.rem_euclid(2) == 0 || self.medios())
    }

    pub(crate) fn valida(&self, casilla: i64) -> bool {
        casilla.rem_euclid(2) == 0 || self.medios() && (self.doble || self.dorada(casilla))
    }

    /// Casilla más cercana en la que se puede tocar y segundos de error.
    pub fn casilla(&self) -> (i64, f32) {
        let x = self.pos * 2.0;
        let b = x.floor() as i64;
        let h = (b - 1..=b + 2)
            .filter(|&h| self.valida(h))
            .min_by(|&p, &q| (x - p as f64).abs().total_cmp(&(x - q as f64).abs()))
            .unwrap_or(b);
        (h, (x - h as f64) as f32 * 0.5 * self.periodo)
    }

    /// Elige las notas doradas de este compás y del siguiente.
    fn frasear(&mut self) {
        let c = (self.pos.floor() as i64 - self.acento).div_euclid(4);
        if c == self.compas {
            return;
        }
        // La figura se repite cuatro compases: da tiempo a aprenderla.
        let elegir = |c: i64| FRASES[self.nivel()][c.div_euclid(4).wrapping_mul(7).wrapping_add(c.div_euclid(16)).rem_euclid(4) as usize];
        // La última subdivisión también determina el margen al entrar al compás.
        self.frases = if c == self.compas + 1 {
            [self.frases[1], self.frases[2], elegir(c + 1)]
        } else {
            [elegir(c - 1), elegir(c), elegir(c + 1)]
        };
        self.compas = c;
    }

    fn encajar_en(&self, segundos: f32, paso: f32) -> f32 {
        let falta = (1.0 - (self.pos / paso as f64).rem_euclid(1.0)) as f32 * paso * self.periodo;
        let largo = paso * self.periodo;
        // Se acorta poco: el jugador necesita ver venir el golpe.
        falta + ((segundos * 0.75 - falta) / largo).ceil().max(0.0) * largo
    }

    /// Acomoda una espera para que termine justo en un tiempo de la música.
    pub fn encajar(&self, segundos: f32) -> f32 {
        if !self.activo() {
            return segundos;
        }
        // En canciones lentas también valen los medios tiempos.
        self.encajar_en(segundos, if self.periodo > 0.7 { 0.5 } else { 1.0 })
    }

    /// Los ataques normales siguen el bombo. Para los fuertes se busca el
    /// primer o tercer pulso, siempre que la preparación no quede demasiado larga.
    pub fn ataque_enemigo(&self, natural: f32, fuerte: bool) -> f32 {
        if !self.activo() { return natural; }
        let periodo = self.periodo as f64;
        let minimo = (natural as f64 * 0.75).max(periodo * 0.5);
        let pulso = (self.pos + minimo / periodo).ceil();
        let espera = (pulso - self.pos) * periodo;
        let sin_acento = (pulso as i64 - self.acento).rem_euclid(2) != 0;
        let acentuado = espera + periodo;
        if fuerte && sin_acento && acentuado <= natural as f64 + 0.70 {
            acentuado as f32
        } else {
            espera as f32
        }
    }

    /// Como `encajar`, pero también vale caer a contratiempo.
    pub fn encajar_medio(&self, segundos: f32) -> f32 {
        if self.activo() { self.encajar_en(segundos, 0.5) } else { segundos }
    }

    /// Segundos hasta el impacto de una acción tocada a ritmo: los golpes ligeros
    /// caen en el mismo tiempo que se pulsa y los fuertes, medio tiempo después.
    /// `lejos`: hay que dar un paso para alcanzar, y eso lleva algo más.
    pub fn hasta_impacto(&self, fuerte: bool, lejos: bool) -> f32 {
        let falta = -self.casilla().1 + if fuerte { self.periodo * 0.5 } else { 0.0 };
        // Lo justo para que se vea venir el golpe: más se nota fuera de compás.
        falta.max(if lejos { 0.07 } else { 0.04 })
    }

    /// Partida nueva: conserva la música y olvida todo lo demás.
    pub fn reiniciar(&mut self) {
        let Compas { fuente, pos, periodo, energia, acento, .. } = *self;
        *self = Compas { fuente, pos, periodo, energia, acento, ultima: self.ultima, previo: pos, ..default() };
    }

    /// La música cambió de fuente: conserva la racha y olvida la numeración vieja.
    pub fn cambiar_origen(&mut self, pos: f64) {
        self.usado = (pos * 2.0).floor() as i64 - 2;
        self.compas = i64::MIN / 2;
        self.previo = pos;
        self.juicio = None;
        self.remate = None;
        self.notas.clear();
        self.estallidos.clear();
        self.pendientes.clear();
        self.impactos.clear();
    }

    /// La diana y el combate consultan la misma ventana, incluso a contratiempo.
    pub(crate) fn ventana(&self) -> (i64, f32, Juicio) {
        let (h, error) = self.casilla();
        let e = error.abs();
        let t = self.periodo;
        let (mut perfecto, mut bien) = ((t * 0.15).min(0.07) * self.margen, (t * 0.28).min(0.135) * self.margen);
        if self.valida(if error < 0.0 { h - 1 } else { h + 1 }) {
            // Con una casilla al lado las ventanas se tocarían.
            (perfecto, bien) = (perfecto.min(t * 0.14), bien.min(t * 0.19));
        }
        let juicio = if e >= bien {
            Juicio::Fuera
        } else if e < perfecto {
            Juicio::Perfecto
        } else {
            Juicio::Bien
        };
        (h, error, juicio)
    }

    pub(crate) fn disponible(&self, h: i64) -> bool {
        h != self.usado && self.valida(h)
    }

    pub fn repetidos(&self) -> u32 {
        self.fallos.saturating_sub(self.pronto + self.tarde)
    }

    pub fn consejo(&self) -> Option<&'static str> {
        let repetidos = self.repetidos();
        if self.fallos < 3 { return None; }
        if repetidos > self.pronto.max(self.tarde) {
            Some("Espera el siguiente aro antes de volver a pulsar.")
        } else if self.pronto > self.tarde {
            Some("Espera un poco más a que se cierre el aro.")
        } else if self.tarde > self.pronto {
            Some("Anticípate un poco al cierre del aro.")
        } else {
            Some("Sigue el bombo con un golpe ligero por pulso.")
        }
    }

    pub(crate) fn aviso_fallo(&self) -> &'static str {
        let (h, error, juicio) = self.ventana();
        if h == self.usado && juicio != Juicio::Fuera {
            "Pulso repetido"
        } else if error < 0.0 {
            "Muy pronto"
        } else {
            "Tarde"
        }
    }

    /// Valora una acción hecha ahora mismo. Devuelve también lo que multiplica su daño.
    fn juzgar(&mut self, accion: Accion) -> (Juicio, bool, f32) {
        let (h, error, precision) = self.ventana();
        let j = if self.disponible(h) { precision } else { Juicio::Fuera };
        let t = self.periodo;
        if j == Juicio::Fuera {
            // Esquivar es defensa: hacerlo a destiempo no castiga.
            if accion != Esquivar {
                // El ritmo premia; fallarlo corta la secuencia, pero no arruina la pelea.
                self.racha = self.racha.saturating_sub(1);
                self.fallos += 1;
                if precision == Juicio::Fuera {
                    if error < 0.0 { self.pronto += 1; } else { self.tarde += 1; }
                }
                self.notas.clear();
                self.juicio = Some((j, self.pos));
            }
            // Un segundo ataque sobre la misma nota no debe competir con
            // seguir el pulso, especialmente en canciones lentas.
            let factor = if precision != Juicio::Fuera { 0.6 } else { 0.75 };
            return (j, false, factor);
        }
        let dorada = self.dorada(h);
        // El daño depende del tiempo que ocupa el golpe: la canción no decide la
        // dificultad, y tocar el doble de rápido no pega el doble.
        let ocupa = (h - self.usado).clamp(1, 2) as f32 * 0.5 * t / 0.5;
        let mut x = ocupa * RANGOS[self.rango()].2;
        x *= if j == Juicio::Perfecto { 1.25 } else { 1.1 };
        x *= if dorada { 1.5 } else { 1.0 };
        match accion {
            Ligero => self.cargas = (self.cargas + 1).min(CARGAS_MAX),
            Fuerte => x *= DANO_CARGA[std::mem::take(&mut self.cargas) as usize],
            _ => {}
        }
        self.ultima += 1;
        self.usado = h;
        self.perfectos += (j == Juicio::Perfecto) as u32;
        self.buenas += (j == Juicio::Bien) as u32;
        if accion != Esquivar {
            let base = if j == Juicio::Perfecto { 100 } else { 60 };
            self.pendientes.push(Pendiente {
                id: self.ultima,
                caduca: self.pos + 3.0,
                racha: 1 + dorada as u32,
                puntos: base * (1 + dorada as u32),
            });
        }
        if self.notas.last().is_some_and(|n| h - n.0 > 4) {
            self.notas.clear();
        }
        self.notas.push((h, accion));
        if self.notas.len() > 4 {
            self.notas.remove(0);
        }
        if let Some(r) = REMATES.iter().find(|r| self.notas.iter().map(|n| n.1).eq(r.2)) {
            self.remate = Some((r.0, (h as f64 / 2.0).floor() + 1.0, self.ultima));
            self.notas.clear();
        }
        self.juicio = Some((j, self.pos));
        (j, dorada, x)
    }

    fn premiar(&mut self, racha: u32, puntos: u32) {
        self.racha += racha;
        self.racha_max = self.racha_max.max(self.racha);
        self.puntos += puntos * (1 + self.rango() as u32);
        self.ocio = 0.0;
    }

    /// Notas ya tocadas de una secuencia, contando desde su principio.
    pub fn avance(&self, secuencia: &[Accion; 4]) -> usize {
        let n = &self.notas;
        (0..=n.len().min(3)).rev().find(|&k| n[n.len() - k..].iter().map(|x| x.1).eq(secuencia[..k].iter().copied())).unwrap_or(0)
    }
}

/// Lo que hace falta para juzgar a quien toca con la música de otro equipo.
#[derive(Clone, Copy, Debug)]
pub struct Pulso {
    pub suena: bool,
    pub pos: f64,
    pub periodo: f32,
    pub energia: f32,
    pub acento: i64,
    pub frases: [u8; 3],
    pub compas: i64,
}

impl Pulso {
    /// Llega de fuera: unos números absurdos no son de este juego.
    pub fn sensato(&self) -> bool {
        let cerca = |x: i64| x.unsigned_abs() < 1 << 40;
        (0.1..5.0).contains(&self.periodo) && self.pos.abs() < 1e12 && cerca(self.acento) && cerca(self.compas)
    }
}

/// Por qué no contó una pulsación.
pub const MOTIVOS: [&str; 3] = ["Pulso repetido", "Muy pronto", "Tarde"];

/// El ritmo de cada luchador en un duelo entre jugadores: la racha, las cargas y las
/// notas son suyas y el reloj lo pone la música que él oye.
#[derive(Component, Default)]
pub struct Oido {
    pub c: Compas,
    /// Tiempos de retraso con los que ve la partida (en el navegador).
    pub retraso: f64,
    /// Motivo del último fallo, de `MOTIVOS`.
    pub motivo: u8,
}

impl Oido {
    pub fn nuevo(de: usize) -> Self {
        // Cada uno numera sus notas aparte: los aciertos de uno no son del otro.
        Oido { c: Compas { ultima: (de as u64) << 32, ..default() }, ..default() }
    }
}

impl Compas {
    pub fn pulso(&self) -> Pulso {
        let Compas { pos, periodo, energia, acento, frases, compas, .. } = *self;
        Pulso { suena: self.activo(), pos, periodo, energia, acento, frases, compas }
    }

    /// Pone el reloj en hora sin tocar la racha.
    pub fn en_hora(&mut self, p: &Pulso) {
        let fuente = if p.suena { Fuente::Propia } else { Fuente::Nada };
        if fuente != self.fuente || (p.pos - self.pos).abs() > 4.0 {
            self.cambiar_origen(p.pos);
        }
        (self.fuente, self.pos, self.periodo, self.energia, self.acento) = (fuente, p.pos, p.periodo, p.energia, p.acento);
        (self.frases, self.compas) = (p.frases, p.compas);
    }
}

/// Lleva el reloj común a los dos luchadores. Al que juega desde otro equipo se lo
/// pone en hora `red`, con la música que oye él.
pub fn afinar(mut c: ResMut<Compas>, p: Res<Partida>, mut oidos: Query<(&mut Oido, &De)>) {
    if c.activo() {
        c.frasear();
    }
    let pulso = c.pulso();
    for (mut o, de) in &mut oidos {
        if p.vista != Some(0) || de.0 == 0 {
            o.c.en_hora(&pulso);
        }
    }
}

/// Daño de una acción en un duelo entre jugadores. Va acotado: el ritmo da ventaja,
/// pero no decide él solo.
fn factor_duelo(j: Juicio, dorada: bool, rango: usize, cargas: u32) -> f32 {
    let base = match j {
        Juicio::Fuera => return 0.9,
        Juicio::Bien => 1.05,
        Juicio::Perfecto => 1.12,
    };
    base + 0.03 * rango as f32 + 0.1 * dorada as u32 as f32 + 0.08 * cargas as f32
}

/// Como `juzgar`, para dos personas que se enfrentan.
pub fn juzgar_duelo(
    mut commands: Commands,
    mut aciertos: MessageReader<NotaAcertada>,
    mut leer: ParamSet<(MessageReader<Suceso>, MessageWriter<Suceso>)>,
    mut danos: MessageWriter<Dano>,
    mut q: Query<(Entity, &mut Actor, &mut Oido, &Transform)>,
) {
    let sucesos: Vec<Suceso> = leer.p0().read().copied().collect();
    let aciertos: Vec<u64> = aciertos.read().map(|n| n.0).collect();
    let sitios: Vec<(Entity, Vec3, bool)> = q.iter().map(|(e, a, _, t)| (e, t.translation, a.vivo())).collect();
    let mut ev = leer.p1();
    for (yo, mut a, mut o, tf) in &mut q {
        let Oido { c, retraso, motivo } = &mut *o;
        let pos = tf.translation;
        if a.intencion.accion.is_some() {
            a.en_espera = Some(RitmoAccion { nota: None, factor: 1.0, lanza: false });
        }
        if !c.activo() {
            a.ritmo_x = 1.0;
            continue;
        }
        let ahora = c.pos;
        let pasa = (ahora - c.previo).clamp(0.0, 0.5);
        c.previo = ahora;
        c.pendientes.retain(|p| p.caduca > ahora);
        let ultima = c.ultima;
        c.impactos.retain(|&id| id + 8 >= ultima);
        for &id in &aciertos {
            if let Some(i) = c.pendientes.iter().position(|p| p.id == id) {
                let p = c.pendientes.swap_remove(i);
                c.impactos.push(id);
                c.premiar(p.racha, p.puntos);
            }
        }
        let mio = a.bando == Bando::Heroe;
        for s in &sucesos {
            match *s {
                Suceso::Impacto { victima, .. } if victima == yo => c.racha = c.racha * 2 / 3,
                Suceso::Parada { heroe, .. } | Suceso::EsquivaPerfecta { heroe, .. } if heroe == mio => {
                    c.premiar(2, 0);
                    c.cargas = (c.cargas + 1).min(CARGAS_MAX);
                }
                _ => {}
            }
        }
        c.ocio += pasa;
        if c.ocio > 10.0 {
            c.ocio -= 1.0;
            c.racha = c.racha.saturating_sub(1);
        }
        let puede = matches!(a.estado, Estado::Libre | Estado::Bloqueo | Estado::Ataque { .. } | Estado::Esquivar { .. } | Estado::Deslizar { .. });
        if let Some(accion) = a.intencion.accion
            && puede
            && !accion.es_movimiento()
            && !(accion == Accion::Especial && a.energia < COSTO_ESPECIAL)
        {
            let cargas = if accion == Fuerte { c.cargas } else { 0 };
            // Se juzga lo que veía al pulsar.
            c.pos = ahora - *retraso;
            *motivo = MOTIVOS.iter().position(|m| *m == c.aviso_fallo()).unwrap_or(0) as u8;
            let (j, dorada, _) = c.juzgar(accion);
            c.pos = ahora;
            if let Some(x) = &mut c.juicio {
                // La diana enseña el resultado desde ahora.
                x.1 = ahora;
            }
            let nota = (j != Juicio::Fuera).then_some(c.ultima);
            a.en_espera = Some(RitmoAccion { nota, factor: factor_duelo(j, dorada, c.rango(), cargas), lanza: false });
            // Esquivar a destiempo no se castiga: tampoco se anuncia.
            if nota.is_some() || accion != Esquivar {
                ev.write(Suceso::Nota { pos, juicio: j, dorada });
            }
        }
        let Some((remate, _, ultima)) = c.remate.filter(|r| ahora >= r.1) else { continue };
        c.remate = None;
        if !a.vivo() || a.estado == Estado::Victoria || c.impactos.iter().filter(|id| (ultima - 3..=ultima).contains(*id)).count() < 2 {
            continue;
        }
        ev.write(Suceso::Remate { pos, remate });
        let rival = sitios.iter().find(|r| r.0 != yo && r.2);
        let color = a.color();
        match remate {
            Remate::Crescendo => {
                ev.write(Suceso::Onda { pos, radio: 5.5, color });
                if let Some(&(victima, ..)) = rival.filter(|r| r.1.distance(pos) < 6.0) {
                    danos.write(Dano { nota: None, victima, atacante: yo, cantidad: 18.0, origen: pos, empuje: 9.0, cuerpo_a_cuerpo: false, lanza: false, directo: false, elemento: None });
                }
            }
            Remate::Armonia => {
                a.vida = (a.vida + a.vida_max * 0.08).min(a.vida_max);
                a.dar_energia(20.0);
                ev.write(Suceso::Cura { pos });
            }
            Remate::Sincopa => {
                if let Some(&(_, p, _)) = rival {
                    commands.spawn((
                        Meteoro { nota: None, bando: a.bando, dueno: yo, t: 0.0, dura: c.encajar(0.8), radio: 2.4, dano: 24.0, empuje: 8.0, color },
                        crate::partida::DePartida,
                        Transform::from_translation(p.with_y(0.0)),
                        Visibility::default(),
                    ));
                }
            }
        }
    }
}

/// Corre después de que se decidan las acciones y antes de que se ejecuten.
pub fn juzgar(
    mut commands: Commands,
    mut c: ResMut<Compas>,
    mut aciertos: MessageReader<NotaAcertada>,
    mut leer: ParamSet<(MessageReader<Suceso>, MessageWriter<Suceso>)>,
    mut danos: MessageWriter<Dano>,
    mut heroe: Query<(Entity, &mut Actor, &Transform), With<Jugador>>,
    otros: Query<(Entity, &Actor, &Transform), Without<Jugador>>,
) {
    let (mut golpes, mut rematados, mut defensas) = (0, Vec::new(), Vec::new());
    for s in leer.p0().read() {
        match *s {
            Suceso::Impacto { a_heroe: true, .. } => golpes += 1,
            Suceso::Muerte { pos, a_ritmo: true, .. } => rematados.push(pos),
            // Los golpes enemigos caen en el pulso: pararlos o esquivarlos en el
            // último instante también es tocar a tiempo.
            Suceso::Parada { heroe: true, pos } | Suceso::EsquivaPerfecta { heroe: true, pos } => defensas.push(pos),
            _ => {}
        }
    }
    let Ok((yo, mut a, tf)) = heroe.single_mut() else { return };
    c.doble = a.estilo().doble;
    if a.intencion.accion.is_some() {
        a.en_espera = Some(RitmoAccion { nota: None, factor: 1.0, lanza: false });
    }
    // Un salto grande es una pausa o un cambio de canción, no tiempo de pelea.
    let pasa = (c.pos - c.previo).clamp(0.0, 0.5);
    c.previo = c.pos;
    if !c.activo() {
        // Sin pulso no hay racha ni cargas (un pódcast, por ejemplo): se pega como
        // con una racha media para que la partida siga siendo ganable.
        if let Some(r) = &mut a.en_espera { r.factor = RANGOS[2].2; }
        (a.ritmo_x, a.a_ritmo) = (RANGOS[2].2, false);
        return;
    }
    c.frasear();
    let mut ev = leer.p1();
    let pos = tf.translation;
    let ahora = c.pos;
    if golpes > 0 {
        c.racha = c.racha * 2 / 3;
    }
    // La racha exige acertar: el golpe a tiempo cuenta cuando alcanza a alguien.
    c.pendientes.retain(|p| p.caduca > ahora);
    let ultima = c.ultima;
    c.impactos.retain(|&id| id + 8 >= ultima);
    for &NotaAcertada(id) in aciertos.read() {
        if let Some(i) = c.pendientes.iter().position(|p| p.id == id) {
            let p = c.pendientes.swap_remove(i);
            c.impactos.push(id);
            c.premiar(p.racha, p.puntos);
            if p.puntos.is_multiple_of(100) && a.vivo() {
                a.vida = (a.vida + c.vampiro).min(a.vida_max);
            }
        }
    }
    for p in defensas {
        c.premiar(2, 150);
        c.cargas = (c.cargas + 1).min(CARGAS_MAX);
        ev.write(Suceso::Nota { pos: p.with_y(0.0), juicio: Juicio::Perfecto, dorada: false });
    }
    if otros.iter().any(|(_, o, _)| o.vivo()) {
        c.ocio += pasa;
    }
    if c.ocio > 10.0 {
        c.ocio -= 1.0;
        c.racha = c.racha.saturating_sub(1);
    }
    let puede = matches!(a.estado, Estado::Libre | Estado::Bloqueo | Estado::Ataque { .. } | Estado::Esquivar { .. } | Estado::Deslizar { .. });
    if let Some(accion) = a.intencion.accion
        && puede
        && !accion.es_movimiento()
        && !(accion == Accion::Especial && a.energia < COSTO_ESPECIAL)
    {
        // Con las tres cargas, el fuerte levanta al enemigo.
        let cargado = accion == Fuerte && c.cargas == CARGAS_MAX;
        let (j, dorada, x) = c.juzgar(accion);
        let nota = (j != Juicio::Fuera).then_some(c.ultima);
        let factor = match (accion, nota.is_some()) {
            (Accion::Especial, true) => RANGOS[c.rango()].2,
            (Accion::Especial, false) => 0.85,
            (_, true) => x * a.estilo().ritmo_x,
            (_, false) => x,
        };
        a.en_espera = Some(RitmoAccion { nota, factor, lanza: cargado && nota.is_some() });
        if j == Juicio::Perfecto {
            a.dar_energia(3.0);
        }
        ev.write(Suceso::Nota { pos, juicio: j, dorada });
    }

    // Matar a tiempo cura un poco y hace estallar al enemigo en el tiempo siguiente;
    // si el estallido mata a otro, la cadena sigue al compás.
    let cae = ahora.round() + 1.0;
    for p in rematados {
        c.estallidos.push((cae, p));
        if a.vivo() {
            a.vida = (a.vida + a.vida_max * 0.03).min(a.vida_max);
        }
        a.dar_energia(6.0);
        c.puntos += 250 * (1 + c.rango() as u32);
    }
    let fuerza = RANGOS[c.rango()].2 * c.eco;
    let radio = RADIO_ESTALLIDO * c.eco.sqrt();
    c.estallidos.retain(|&(cuando, p)| {
        if ahora < cuando {
            return true;
        }
        ev.write(Suceso::Estallido { pos: p });
        for (e, _, t) in otros.iter().filter(|(_, o, t)| o.vivo() && t.translation.distance(p) < radio) {
            let origen = if t.translation.distance(p) > 0.1 { p } else { pos };
            danos.write(Dano { nota: Some(NOTA_EN_CADENA), victima: e, atacante: yo, cantidad: 16.0 * fuerza, origen, empuje: 6.0, cuerpo_a_cuerpo: false, lanza: false, directo: false, elemento: None });
        }
        false
    });

    // El remate cae en el tiempo siguiente al último golpe de la secuencia, y solo
    // si al menos dos de sus golpes alcanzaron a alguien.
    let Some((remate, _, ultima)) = c.remate.filter(|r| ahora >= r.1) else { return };
    c.remate = None;
    if !a.vivo() || c.impactos.iter().filter(|id| (ultima - 3..=ultima).contains(*id)).count() < 2 {
        return;
    }
    let color = a.color();
    let x = RANGOS[c.rango()].2;
    c.puntos += 400 * (1 + c.rango() as u32);
    ev.write(Suceso::Remate { pos, remate });
    let mut cerca: Vec<_> = otros.iter().filter(|(_, o, _)| o.vivo()).map(|(e, _, t)| (e, t.translation)).collect();
    cerca.sort_by(|p, q| p.1.distance_squared(pos).total_cmp(&q.1.distance_squared(pos)));
    match remate {
        Remate::Crescendo => {
            ev.write(Suceso::Onda { pos, radio: 5.5, color });
            for (e, _) in cerca.into_iter().filter(|(_, p)| p.distance(pos) < 6.0) {
                danos.write(Dano { nota: None, victima: e, atacante: yo, cantidad: 34.0 * x, origen: pos, empuje: 11.0, cuerpo_a_cuerpo: false, lanza: false, directo: false, elemento: None });
            }
        }
        Remate::Armonia => {
            a.vida = (a.vida + a.vida_max * 0.12).min(a.vida_max);
            a.dar_energia(25.0);
            ev.write(Suceso::Cura { pos });
        }
        Remate::Sincopa => {
            for (i, (_, p)) in cerca.into_iter().take(3).enumerate() {
                commands.spawn((
                    Meteoro {
                        nota: None,
                        bando: Bando::Heroe,
                        dueno: yo,
                        t: 0.0,
                        // Uno por tiempo, en cascada.
                        dura: c.encajar(0.8) + i as f32 * c.periodo,
                        radio: 2.4,
                        dano: 30.0 * x,
                        empuje: 8.0,
                        color,
                    },
                    Transform::from_translation(p.with_y(0.0)),
                    Visibility::default(),
                ));
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn enemigos_siguen_el_bombo_y_el_acento_de_la_cancion() {
        let mut c = Compas::default();
        assert_eq!(c.ataque_enemigo(0.31, true), 0.31);
        c.fuente = Fuente::Externa;
        for ppm in [75.0, 126.0, 175.0] {
            c.periodo = 60.0 / ppm;
            for acento in [0, 1] {
                c.acento = acento;
                for i in -10..100 {
                    c.pos = i as f64 / 10.0;
                    let normal = c.ataque_enemigo(0.9, false);
                    let fuerte = c.ataque_enemigo(0.9, true);
                    for espera in [normal, fuerte] {
                        let cae = c.pos + (espera / c.periodo) as f64;
                        assert!((cae - cae.round()).abs() < 1e-5);
                        assert!(espera >= 0.675 - 1e-5);
                    }
                    if normal + c.periodo < 1.599 {
                        let cae = c.pos + (fuerte / c.periodo) as f64;
                        assert_eq!((cae.round() as i64 - acento).rem_euclid(2), 0);
                    }
                }
            }
        }
    }

    #[test]
    fn el_contratiempo_solo_estrecha_su_lado() {
        let mut c = Compas::default();
        c.frasear(); // La casilla 3 es dorada.
        assert!(c.dorada(3));
        c.pos = 0.78;
        assert_eq!(c.ventana().2, Juicio::Bien);
        c.pos = 1.22;
        assert_eq!(c.ventana().2, Juicio::Fuera);
        assert_eq!(c.aviso_fallo(), "Tarde");
        c.pos = 1.28;
        assert_eq!(c.aviso_fallo(), "Muy pronto");
        c.pos = 1.5;
        assert_eq!(c.juzgar(Ligero).0, Juicio::Perfecto);
        assert!(!c.disponible(3));
        assert_eq!(c.juzgar(Ligero).0, Juicio::Fuera);
        assert_eq!(c.aviso_fallo(), "Pulso repetido");
    }

    #[test]
    fn el_resumen_separa_adelantos_retrasos_y_repeticiones() {
        let mut c = Compas::default();
        for pos in [0.6, 1.6, 2.6, 3.4, 4.0, 4.0] {
            c.pos = pos;
            c.juzgar(Ligero);
        }
        assert_eq!((c.pronto, c.tarde, c.repetidos()), (3, 1, 1));
        assert!(c.consejo().unwrap().starts_with("Espera un poco"));
        c.reiniciar();
        assert_eq!((c.pronto, c.tarde, c.repetidos()), (0, 0, 0));
    }

    #[test]
    fn al_cambiar_de_compas_se_recuerda_la_ultima_dorada() {
        let mut c = Compas { pos: 35.5, ..default() };
        c.frasear();
        assert!(c.dorada(71));
        c.energia = 0.1;
        c.pos = 36.0;
        c.frasear();
        assert!(c.dorada(71));
    }
}

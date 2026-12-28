//! Combate a ritmo: juzga cada acción contra el pulso de la música, lleva la
//! racha, las cargas y los puntos, y lanza los remates musicales. No sabe de
//! dónde viene la música. Las casillas se cuentan en medios tiempos.

use bevy::prelude::*;

use crate::actor::*;
use crate::partida::Jugador;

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
    /// Remate, tiempo en que cae y tiempo en que empezó su secuencia.
    remate: Option<(Remate, f64, f64)>,
    /// Enemigos rematados a ritmo: (tiempo en que estallan, lugar).
    estallidos: Vec<(f64, Vec3)>,
    pendientes: Vec<Pendiente>,
    impactos: Vec<f64>,
    usado: i64,
    frases: [u8; 2],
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
            usado: i64::MIN / 2,
            frases: [0; 2],
            compas: i64::MIN / 2,
            previo: 0.0,
            ocio: 0.0,
        }
    }
}

impl Compas {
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
        let cual = t.div_euclid(8) - self.compas;
        (0..2).contains(&cual)
            && self.frases[cual as usize] >> t.rem_euclid(8) & 1 == 1
            && (casilla.rem_euclid(2) == 0 || self.medios())
    }

    fn valida(&self, casilla: i64) -> bool {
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
        self.frases = [if c == self.compas + 1 { self.frases[1] } else { elegir(c) }, elegir(c + 1)];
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

    /// Como `encajar`, pero también vale caer a contratiempo.
    pub fn encajar_medio(&self, segundos: f32) -> f32 {
        if self.activo() { self.encajar_en(segundos, 0.5) } else { segundos }
    }

    /// Segundos hasta el impacto de una acción tocada a ritmo: los golpes ligeros
    /// caen en el mismo tiempo que se pulsa y los fuertes, medio tiempo después.
    pub fn hasta_impacto(&self, fuerte: bool) -> f32 {
        let falta = -self.casilla().1 + if fuerte { self.periodo * 0.5 } else { 0.0 };
        falta.max(0.07)
    }

    /// Partida nueva: conserva la música y olvida todo lo demás.
    pub fn reiniciar(&mut self) {
        let Compas { fuente, pos, periodo, energia, acento, .. } = *self;
        *self = Compas { fuente, pos, periodo, energia, acento, previo: pos, ..default() };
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

    /// Valora una acción hecha ahora mismo. Devuelve también lo que multiplica su daño.
    fn juzgar(&mut self, accion: Accion) -> (Juicio, bool, f32) {
        let (h, e) = self.casilla();
        let e = e.abs();
        let t = self.periodo;
        let (mut perfecto, mut bien) = ((t * 0.15).min(0.07) * self.margen, (t * 0.28).min(0.135) * self.margen);
        if self.valida(h - 1) || self.valida(h + 1) {
            // Con una casilla al lado las ventanas se tocarían.
            (perfecto, bien) = (perfecto.min(t * 0.14), bien.min(t * 0.19));
        }
        let j = if h == self.usado || e >= bien {
            // Repetir en la misma casilla es aporrear el botón, no ir a ritmo.
            Juicio::Fuera
        } else if e < perfecto {
            Juicio::Perfecto
        } else {
            Juicio::Bien
        };
        if j == Juicio::Fuera {
            // Esquivar es defensa: hacerlo a destiempo no castiga.
            if accion != Esquivar {
                self.racha = self.racha.saturating_sub(3);
                self.cargas = self.cargas.saturating_sub(1);
                self.fallos += 1;
                self.notas.clear();
                self.juicio = Some((j, self.pos));
            }
            return (j, false, 0.6);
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
        self.usado = h;
        self.perfectos += (j == Juicio::Perfecto) as u32;
        self.buenas += (j == Juicio::Bien) as u32;
        if accion != Esquivar {
            let base = if j == Juicio::Perfecto { 100 } else { 60 };
            self.pendientes.push(Pendiente {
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
            self.remate = Some((r.0, (h as f64 / 2.0).floor() + 1.0, self.notas[0].0 as f64 / 2.0));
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

/// Corre después de que se decidan las acciones y antes de que se ejecuten.
pub fn juzgar(
    mut commands: Commands,
    mut c: ResMut<Compas>,
    mut leer: ParamSet<(MessageReader<Suceso>, MessageWriter<Suceso>)>,
    mut danos: MessageWriter<Dano>,
    mut heroe: Query<(Entity, &mut Actor, &Transform), With<Jugador>>,
    otros: Query<(Entity, &Actor, &Transform), Without<Jugador>>,
) {
    let (mut golpes, mut aciertos, mut rematados, mut defensas) = (0, 0, Vec::new(), Vec::new());
    for s in leer.p0().read() {
        match *s {
            Suceso::Impacto { a_heroe: true, .. } => golpes += 1,
            Suceso::Impacto { a_heroe: false, .. } => aciertos += 1,
            Suceso::Muerte { pos, a_ritmo: true, .. } => rematados.push(pos),
            // Los golpes enemigos caen en el pulso: pararlos o esquivarlos en el
            // último instante también es tocar a tiempo.
            Suceso::Parada { heroe: true, pos } | Suceso::EsquivaPerfecta { heroe: true, pos } => defensas.push(pos),
            _ => {}
        }
    }
    let Ok((yo, mut a, tf)) = heroe.single_mut() else { return };
    c.doble = a.clase.ficha().doble;
    // Un salto grande es una pausa o un cambio de canción, no tiempo de pelea.
    let pasa = (c.pos - c.previo).clamp(0.0, 0.5);
    c.previo = c.pos;
    if !c.activo() {
        // Sin pulso no hay racha ni cargas (un pódcast, por ejemplo): se pega como
        // con una racha media para que la partida siga siendo ganable.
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
    c.impactos.retain(|t| ahora - t < 12.0);
    if aciertos > 0 {
        c.impactos.push(ahora);
        if !c.pendientes.is_empty() {
            let p = c.pendientes.remove(0);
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
    let puede = matches!(a.estado, Estado::Libre | Estado::Bloqueo | Estado::Ataque { .. } | Estado::Esquivar { .. });
    if let Some(accion) = a.intencion.accion
        && puede
        && !(accion == Accion::Especial && a.energia < COSTO_ESPECIAL)
    {
        let (j, dorada, x) = c.juzgar(accion);
        a.a_ritmo = j != Juicio::Fuera;
        a.ritmo_x = x * if a.a_ritmo { a.clase.ficha().ritmo_x } else { 1.0 };
        if accion == Accion::Especial {
            // Cuesta media barra: vale lo mismo en cualquier canción.
            a.ritmo_x = if a.a_ritmo { RANGOS[c.rango()].2 } else { 0.85 };
        }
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
            danos.write(Dano { victima: e, atacante: yo, cantidad: 16.0 * fuerza, origen, empuje: 6.0, cuerpo_a_cuerpo: false });
        }
        false
    });

    // El remate cae en el tiempo siguiente al último golpe de la secuencia, y solo
    // si al menos dos de sus golpes alcanzaron a alguien.
    let Some((remate, _, desde)) = c.remate.filter(|r| ahora >= r.1) else { return };
    c.remate = None;
    if !a.vivo() || c.impactos.iter().filter(|t| **t > desde - 0.3).count() < 2 {
        return;
    }
    let color = a.clase.ficha().color;
    let x = RANGOS[c.rango()].2;
    c.puntos += 400 * (1 + c.rango() as u32);
    ev.write(Suceso::Remate { pos, remate });
    let mut cerca: Vec<_> = otros.iter().filter(|(_, o, _)| o.vivo()).map(|(e, _, t)| (e, t.translation)).collect();
    cerca.sort_by(|p, q| p.1.distance_squared(pos).total_cmp(&q.1.distance_squared(pos)));
    match remate {
        Remate::Crescendo => {
            ev.write(Suceso::Onda { pos, radio: 5.5, color });
            for (e, _) in cerca.into_iter().filter(|(_, p)| p.distance(pos) < 6.0) {
                danos.write(Dano { victima: e, atacante: yo, cantidad: 34.0 * x, origen: pos, empuje: 11.0, cuerpo_a_cuerpo: false });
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

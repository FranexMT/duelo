//! Combate a ritmo: juzga cada acción contra el pulso de la música, lleva la
//! racha y lanza los remates musicales. No sabe de dónde viene la música.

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

#[derive(Resource)]
pub struct Compas {
    pub fuente: Fuente,
    /// Tiempos transcurridos; la parte entera cuenta y la decimal es la fase.
    pub pos: f64,
    pub periodo: f32,
    /// Intensidad de la música, de 0 a 1.
    pub energia: f32,
    pub racha: u32,
    pub racha_max: u32,
    pub perfectos: u32,
    pub juicio: Option<(Juicio, f64)>,
    /// Últimas acciones a tiempo: (tiempo, acción).
    pub notas: Vec<(i64, Accion)>,
    remate: Option<(Remate, i64)>,
    /// Enemigos rematados a ritmo: (tiempo en que estallan, lugar).
    estallidos: Vec<(f64, Vec3)>,
    usado: i64,
}

impl Default for Compas {
    fn default() -> Self {
        Compas {
            fuente: Fuente::Nada,
            pos: 0.0,
            periodo: 0.5,
            energia: 0.5,
            racha: 0,
            racha_max: 0,
            perfectos: 0,
            juicio: None,
            notas: Vec::new(),
            remate: None,
            estallidos: Vec::new(),
            usado: i64::MIN,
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

    /// Acomoda una espera para que termine justo en un tiempo de la música.
    pub fn encajar(&self, segundos: f32) -> f32 {
        if !self.activo() {
            return segundos;
        }
        // En canciones lentas también valen los medios tiempos.
        let paso = if self.periodo > 0.7 { 0.5 } else { 1.0 };
        let falta = (1.0 - (self.pos / paso).rem_euclid(1.0)) as f32 * paso as f32 * self.periodo;
        let largo = paso as f32 * self.periodo;
        // Se acorta poco: el jugador necesita ver venir el golpe.
        falta + ((segundos * 0.75 - falta) / largo).ceil().max(0.0) * largo
    }

    /// Segundos hasta el impacto de una acción tocada a ritmo: los golpes ligeros
    /// caen en el mismo tiempo que se pulsa y los fuertes, medio tiempo después.
    pub fn hasta_impacto(&self, fuerte: bool) -> f32 {
        let falta = -self.error() + if fuerte { self.periodo * 0.5 } else { 0.0 };
        falta.max(0.07)
    }

    pub fn reiniciar(&mut self) {
        (self.racha, self.racha_max, self.perfectos) = (0, 0, 0);
        self.juicio = None;
        self.remate = None;
        self.estallidos.clear();
        self.notas.clear();
        self.usado = i64::MIN;
    }

    /// La música cambió de fuente: conserva la racha y olvida la numeración vieja.
    pub fn cambiar_origen(&mut self, pos: f64) {
        self.usado = pos.floor() as i64 - 1;
        self.juicio = None;
        self.remate = None;
        self.estallidos.clear();
    }

    /// Valora una acción hecha ahora mismo.
    fn juzgar(&mut self, accion: Accion) -> Juicio {
        let e = self.error().abs();
        let tiempo = self.pos.round() as i64;
        let j = if tiempo == self.usado {
            // Aporrear el botón no cuenta como ir a ritmo.
            Juicio::Fuera
        } else if e < (self.periodo * 0.15).min(0.07) {
            Juicio::Perfecto
        } else if e < (self.periodo * 0.28).min(0.135) {
            Juicio::Bien
        } else {
            Juicio::Fuera
        };
        if j == Juicio::Fuera {
            // Esquivar es defensa: hacerlo a destiempo no castiga.
            if accion == Esquivar {
                return j;
            }
            self.racha = self.racha.saturating_sub(3);
            self.notas.clear();
        } else {
            self.usado = tiempo;
            self.racha += 1;
            self.racha_max = self.racha_max.max(self.racha);
            self.perfectos += (j == Juicio::Perfecto) as u32;
            if self.notas.last().is_some_and(|n| tiempo - n.0 > 2) {
                self.notas.clear();
            }
            self.notas.push((tiempo, accion));
            if self.notas.len() > 4 {
                self.notas.remove(0);
            }
            if let Some(r) = REMATES.iter().find(|r| self.notas.iter().map(|n| n.1).eq(r.2)) {
                self.notas.clear();
                self.remate = Some((r.0, tiempo + 1));
            }
        }
        self.juicio = Some((j, self.pos));
        j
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
    let (mut golpes, mut rematados) = (0, Vec::new());
    for s in leer.p0().read() {
        match *s {
            Suceso::Impacto { a_heroe: true, .. } => golpes += 1,
            Suceso::Muerte { pos, a_ritmo: true, .. } => rematados.push(pos),
            _ => {}
        }
    }
    let Ok((yo, mut a, tf)) = heroe.single_mut() else { return };
    if !c.activo() {
        (a.ritmo_x, a.a_ritmo) = (1.0, false);
        return;
    }
    if golpes > 0 {
        c.racha = c.racha * 2 / 3;
    }
    if c.racha > 0 && c.pos - c.usado as f64 > 10.0 && c.usado != i64::MIN {
        c.racha -= 1;
        c.usado += 1;
    }
    let mut ev = leer.p1();
    let pos = tf.translation;
    let puede = matches!(a.estado, Estado::Libre | Estado::Bloqueo | Estado::Ataque { .. } | Estado::Esquivar { .. });
    if let Some(accion) = a.intencion.accion
        && puede
        && !(accion == Accion::Especial && a.energia < COSTO_ESPECIAL)
    {
        let j = c.juzgar(accion);
        a.a_ritmo = j != Juicio::Fuera;
        let extra = match j {
            Juicio::Perfecto => 1.25,
            Juicio::Bien => 1.1,
            Juicio::Fuera => 0.85,
        };
        a.ritmo_x = RANGOS[c.rango()].2 * extra;
        if j == Juicio::Perfecto {
            a.energia = (a.energia + 3.0).min(ENERGIA_MAX);
        }
        ev.write(Suceso::Nota { pos, juicio: j });
    }

    // Matar a tiempo cura un poco y hace estallar al enemigo en el tiempo siguiente;
    // si el estallido mata a otro, la cadena sigue al compás.
    let cae = c.pos.round() + 1.0;
    for p in rematados {
        c.estallidos.push((cae, p));
        if a.vivo() {
            a.vida = (a.vida + a.vida_max * 0.03).min(a.vida_max);
        }
        a.energia = (a.energia + 6.0).min(ENERGIA_MAX);
    }
    let fuerza = RANGOS[c.rango()].2;
    let ahora = c.pos;
    c.estallidos.retain(|&(cuando, p)| {
        if ahora < cuando {
            return true;
        }
        ev.write(Suceso::Estallido { pos: p });
        for (e, _, t) in otros.iter().filter(|(_, o, t)| o.vivo() && t.translation.distance(p) < RADIO_ESTALLIDO) {
            let origen = if t.translation.distance(p) > 0.1 { p } else { pos };
            danos.write(Dano { victima: e, atacante: yo, cantidad: 16.0 * fuerza, origen, empuje: 6.0, cuerpo_a_cuerpo: false });
        }
        false
    });

    // El remate cae en el tiempo siguiente al último golpe de la secuencia.
    let Some((remate, _)) = c.remate.filter(|r| c.pos >= r.1 as f64) else { return };
    c.remate = None;
    if !a.vivo() {
        return;
    }
    let color = a.clase.ficha().color;
    let x = RANGOS[c.rango()].2;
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
            a.energia = (a.energia + 25.0).min(ENERGIA_MAX);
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

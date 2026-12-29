//! Cuánto se está siguiendo el compás, de 0 a 1. Es lo que mueve la música: al
//! acertar entran instrumentos y sube el tempo; al fallar, recibir golpes o quedarse
//! quieto en plena pelea se va apagando hasta que se para. Un golpe a tiempo la
//! devuelve. Solo mira el resultado de `compas`, así que vale también en red.

use bevy::prelude::*;

use crate::actor::{Actor, Bando};
use crate::compas::{Compas, Fuente, Juicio, Oido};
use crate::musica::{CORTE, PPM_BASE, PPM_TOPE};
use crate::partida::*;
use crate::sonido::Reproductor;
use crate::temas::Tema;

/// Con el que se entra a una pelea y el que devuelve un acierto con la música parada.
const ENTRADA: f32 = 0.4;
const VUELTA: f32 = 0.36;
/// Tiempos sin tocar a tiempo antes de que empiece a apagarse, y lo que pierde en cada uno.
const PACIENCIA: f64 = 6.0;
const OLVIDO: f32 = 0.055;
/// A esta distancia un enemigo cuenta como pelea.
const CERCA: f32 = 20.0;

/// Lo que se recuerda de un luchador para notar qué ha cambiado.
#[derive(Clone, Copy, Debug)]
struct Seguido {
    flujo: f32,
    juicio: f64,
    racha: u32,
    /// Último tiempo en que hizo algo bien.
    acierto: f64,
    pos: f64,
}

impl Default for Seguido {
    fn default() -> Self {
        Seguido { flujo: ENTRADA, juicio: f64::MIN, racha: 0, acierto: 0.0, pos: 0.0 }
    }
}

impl Seguido {
    fn mirar(&mut self, c: &Compas, pelea: bool) {
        let pasa = c.pos - self.pos;
        self.pos = c.pos;
        // Un salto así es otra partida u otra música, no tiempo jugado.
        if !(0.0..2.0).contains(&pasa) {
            (self.acierto, self.juicio, self.racha) = (c.pos, c.juicio.map_or(f64::MIN, |j| j.1), c.racha);
            return;
        }
        if !pelea {
            self.acierto = c.pos;
            self.flujo += (ENTRADA.max(self.flujo * 0.9) - self.flujo) * (pasa as f32 * 0.03).min(1.0);
        }
        let antes = self.flujo;
        // En red el instante del juicio llega con algo de temblor: solo vale si avanza.
        if let Some((j, cuando)) = c.juicio
            && cuando > self.juicio + 0.15
        {
            self.juicio = cuando;
            self.flujo += match j {
                Juicio::Perfecto => 0.09,
                Juicio::Bien => 0.06,
                Juicio::Fuera => -0.13,
            };
            if j != Juicio::Fuera {
                self.acierto = c.pos;
                if antes < CORTE {
                    self.flujo = VUELTA;
                }
            }
        }
        if c.racha + 1 < self.racha {
            // Perder un tercio de la racha de golpe es haber recibido uno.
            self.flujo -= 0.12;
        } else if c.racha > self.racha {
            // Acertar a alguien, un parry o una esquiva perfecta.
            self.flujo += 0.015 * (c.racha - self.racha).min(3) as f32;
            self.acierto = c.pos;
        }
        self.racha = c.racha;
        if pelea && c.pos - self.acierto > PACIENCIA {
            self.flujo -= OLVIDO * pasa as f32;
        }
        self.flujo = self.flujo.clamp(0.0, 1.0);
    }
}

#[derive(Resource)]
pub struct Flujo {
    valor: f32,
    /// Tempo que sube con el avance de la partida: el suelo del que se parte.
    suelo: f32,
    ppm: f32,
    pelea: bool,
    de: [Seguido; 2],
}

impl Default for Flujo {
    fn default() -> Self {
        Flujo { valor: ENTRADA, suelo: PPM_BASE, ppm: PPM_BASE, pelea: false, de: default() }
    }
}

impl Flujo {
    pub fn valor(&self) -> f32 {
        self.valor
    }

    /// Tempo que se le pide a la música.
    pub fn ppm(&self) -> f32 {
        self.ppm
    }

    /// Lo fuerte que suena: decide las notas doradas y lo que aprietan los enemigos.
    pub fn energia(&self) -> f32 {
        if self.pelea { 0.3 + 0.6 * self.valor } else { 0.3 }
    }

    /// La música se ha parado y espera un golpe a tiempo.
    pub fn parada(&self) -> bool {
        self.pelea && self.valor < CORTE
    }

    fn pedir(&mut self, pelea: bool) {
        self.pelea = pelea;
        self.ppm = if pelea { self.suelo + (PPM_TOPE - self.suelo) * self.valor } else { PPM_BASE };
    }
}

pub struct FlujoPlugin;

impl Plugin for FlujoPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Flujo>().add_systems(Update, medir.after(Simulacion));
    }
}

fn medir(
    c: Res<Compas>,
    p: Res<Partida>,
    pantalla: Res<State<Pantalla>>,
    oidos: Query<(&Oido, &De)>,
    actores: Query<(&Actor, &Transform)>,
    musica: Option<Res<Reproductor>>,
    mut f: ResMut<Flujo>,
) {
    let f = &mut *f;
    match pantalla.get() {
        // Con el juego parado se queda como estaba.
        Pantalla::Pausa | Pantalla::Opciones => {
            f.de.iter_mut().for_each(|s| (s.acierto, s.pos) = (s.acierto + c.pos - s.pos, c.pos));
        }
        Pantalla::Juego => {
            let heroes: Vec<Vec3> = actores.iter().filter(|(a, _)| a.es_jugable() && a.bando == Bando::Heroe && a.vivo()).map(|x| x.1.translation).collect();
            let cerca = |t: &Transform| heroes.iter().any(|h| h.distance(t.translation) < CERCA);
            let rivales = actores.iter().filter(|(a, t)| a.vivo() && a.bando == Bando::Enemigo && cerca(t));
            let (mut cuantos, mut jefe) = (0, false);
            for (a, _) in rivales {
                cuantos += 1;
                jefe |= a.clase.es_jefe();
            }
            let pelea = cuantos > 0 && p.t_final.is_none() && p.entre.is_none();
            // Cada oleada y cada ronda arrancan algo más deprisa.
            f.suelo = PPM_BASE + (p.oleada.saturating_sub(1) as f32 * if p.versus() { 6.0 } else { 2.0 }).min(18.0);
            if p.versus() {
                for (o, de) in &oidos {
                    f.de[de.0].mirar(&o.c, pelea);
                }
                // Con que uno de los dos siga el compás, la música sigue.
                f.valor = match p.vista {
                    Some(v) => f.de[v].flujo,
                    None => f.de[0].flujo.max(f.de[1].flujo),
                };
            } else if p.local || c.fuente != Fuente::Propia {
                // Aquí nadie juzga el compás: manda lo reñida que esté la pelea.
                let meta: f32 = if jefe { 0.9 } else { 0.35 + 0.1 * cuantos.min(5) as f32 };
                f.valor += (meta - f.valor) * 0.01;
            } else {
                f.de[0].mirar(&c, pelea);
                if p.modo == Modo::Practica {
                    // Mientras se aprende no se castiga.
                    f.de[0].flujo = f.de[0].flujo.max(ENTRADA);
                }
                f.valor = f.de[0].flujo;
            }
            f.pedir(pelea);
        }
        _ => {
            *f = Flujo::default();
            // Las rachas viejas no son de la partida siguiente.
            f.de.iter_mut().for_each(|s| s.pos = c.pos);
        }
    }
    let jefe = actores.iter().any(|(a, _)| a.vivo() && a.clase.es_jefe() && a.bando == Bando::Enemigo);
    let tema = match p.modo {
        Modo::Mundo => Tema::Valle,
        Modo::Duelo => Tema::Coliseo,
        _ if jefe => Tema::Coliseo,
        _ => Tema::Cripta,
    };
    if let Some(m) = musica {
        m.0.dirigir(f.valor, f.ppm, f.pelea, tema);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn seguir(s: &mut Seguido, c: &mut Compas, tiempos: usize, juicio: Option<Juicio>) {
        for i in 0..tiempos * 20 {
            c.pos += 0.05;
            if let Some(j) = juicio
                && i % 20 == 0
            {
                c.juicio = Some((j, c.pos));
            }
            s.mirar(c, true);
        }
    }

    #[test]
    fn crece_al_acertar_y_se_apaga_al_dejarlo() {
        let (mut s, mut c) = (Seguido::default(), Compas::default());
        seguir(&mut s, &mut c, 10, Some(Juicio::Perfecto));
        assert!(s.flujo > 0.95, "{}", s.flujo);
        // Un respiro de un compás no cuesta nada.
        seguir(&mut s, &mut c, 4, None);
        assert!(s.flujo > 0.95);
        // De lo más alto a parada, unos veinte tiempos sin tocar.
        seguir(&mut s, &mut c, 12, None);
        assert!(s.flujo > CORTE);
        seguir(&mut s, &mut c, 10, None);
        assert!(s.flujo < CORTE, "{}", s.flujo);
        // Un solo golpe a tiempo la devuelve.
        seguir(&mut s, &mut c, 1, Some(Juicio::Bien));
        assert!(s.flujo >= VUELTA);
    }

    #[test]
    fn fallar_seguido_la_para_y_un_fallo_suelto_no() {
        let (mut s, mut c) = (Seguido::default(), Compas::default());
        seguir(&mut s, &mut c, 1, Some(Juicio::Fuera));
        assert!(s.flujo > CORTE);
        seguir(&mut s, &mut c, 3, Some(Juicio::Fuera));
        assert!(s.flujo < CORTE);
    }

    #[test]
    fn sin_enemigos_no_se_apaga() {
        let (mut s, mut c) = (Seguido::default(), Compas::default());
        for _ in 0..2000 {
            c.pos += 0.05;
            s.mirar(&c, false);
        }
        assert!((s.flujo - ENTRADA).abs() < 0.05);
    }
}

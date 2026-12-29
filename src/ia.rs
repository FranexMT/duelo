use bevy::prelude::*;

use crate::actor::*;
use crate::azar::Azar;
use crate::compas::{CARGAS_MAX, Compas};
use crate::datos::*;
use crate::partida::Dificultad;

/// Mueve a un actor sin jugador: enemigos, rival de duelo o piloto automático.
#[derive(Component, Default)]
pub struct Ia {
    espera: f32,
    /// Sentido en que rodea al objetivo.
    lado: f32,
    cambia: f32,
    /// Serie del último ataque rival ante el que decidió si defenderse.
    visto: u32,
    bloqueo: f32,
    seguir: bool,
    invocaciones: u8,
}

struct Vista {
    pos: Vec3,
    bando: Bando,
    atacando: bool,
    t_golpe: f32,
    serie: u32,
}

/// Enemigos que pueden atacar a la vez: los demás rodean y esperan turno.
const TURNOS: usize = 2;

#[allow(clippy::too_many_arguments)]
pub fn pensar(
    time: Res<Time>,
    mut azar: ResMut<Azar>,
    compas: Res<Compas>,
    partida: Res<crate::partida::Partida>,
    mut toque: Local<i64>,
    mut ev: MessageWriter<Suceso>,
    mut q: Query<(Entity, &mut Actor, &Transform, Option<&mut Ia>)>,
) {
    let dt = time.delta_secs();
    let vistas: Vec<Vista> = q
        .iter()
        .filter(|(_, a, ..)| a.vivo() && a.estado != Estado::Aparecer)
        .map(|(_, a, tf, _)| Vista {
            pos: tf.translation,
            bando: a.bando,
            atacando: matches!(a.estado, Estado::Ataque { atq, .. } if a.t < atq.hasta),
            t_golpe: if let Estado::Ataque { atq, .. } = a.estado { (atq.desde - a.t) / atq.vel / a.tempo } else { 0.0 },
            serie: a.serie,
        })
        .collect();
    // El piloto automático también toca a ritmo: una acción por tiempo.
    let (tiempo, error) = compas.casilla();
    let a_tiempo = !compas.activo() || (error.abs() < 0.05 && *toque != tiempo);
    let en_pulso = !compas.activo() || error.abs() < 0.05;
    // La música intensa trae ataques más seguidos y, en lo más fuerte, uno más a la vez.
    let prisa = if compas.activo() { 0.75 + 0.5 * compas.energia } else { 1.0 };
    let turnos = TURNOS + (compas.activo() && compas.nivel() == 2) as usize + (partida.dificultad == Dificultad::Dificil) as usize + partida.local as usize;
    let mut ocupados = vistas.iter().filter(|v| v.bando == Bando::Enemigo && v.atacando).count();

    for (yo, mut a, tf, ia) in &mut q {
        let Some(mut ia) = ia else { continue };
        let pos = tf.translation;
        a.intencion = Intencion::default();
        if !a.vivo() || a.estado == Estado::Aparecer {
            continue;
        }
        let Some(v) = vistas
            .iter()
            .filter(|v| v.bando != a.bando)
            .min_by(|x, y| x.pos.distance_squared(pos).total_cmp(&y.pos.distance_squared(pos)))
        else {
            continue;
        };
        // Los ataques son los del arma que lleve.
        let (propia, f) = (a.clase.ficha(), a.estilo());
        let d = (v.pos - pos).with_y(0.0);
        let dist = d.length();
        let dir = d.normalize_or(Vec3::Z);
        a.intencion.mirar = Some(v.pos);
        a.intencion.apuntar = Some(v.pos);

        ia.espera -= dt * if a.bando == Bando::Enemigo { prisa } else { 1.0 };
        ia.cambia -= dt;
        ia.bloqueo -= dt;
        if ia.cambia <= 0.0 {
            ia.cambia = azar.rango(1.0, 2.6);
            ia.lado = if azar.prob(0.5) { 1.0 } else { -1.0 };
        }

        // Defensa: decide una vez por ataque, poco antes de que llegue.
        if v.atacando && dist < 5.0 && ia.visto != v.serie && v.t_golpe < 0.3 {
            ia.visto = v.serie;
            if azar.prob(propia.habilidad) {
                let escudo = matches!(a.clase, Clase::Guerrero | Clase::Caballero);
                if escudo && azar.prob(0.7) {
                    ia.bloqueo = azar.rango(0.4, 0.9);
                } else if !a.clase.es_esqueleto() || a.clase == Clase::Acechador {
                    let l = dir.cross(Vec3::Y) * ia.lado - dir * 0.6;
                    a.intencion.mover = Vec2::new(l.x, l.z);
                    a.intencion.accion = Some(Accion::Esquivar);
                    continue;
                }
            }
        }
        if ia.bloqueo > 0.0 {
            a.intencion.bloquear = true;
            continue;
        }

        // Los jefes invocan ayuda al bajar de dos tercios y de un tercio de la vida.
        if a.clase.es_jefe() && a.estado == Estado::Libre {
            let tramo = if a.vida < a.vida_max * 0.33 { 2 } else { (a.vida < a.vida_max * 0.66) as u8 };
            if tramo > ia.invocaciones {
                ia.invocaciones = tramo;
                a.atacar(yo, pos, &INVOCACION, 90, &compas, &mut ev);
                continue;
            }
        }

        if let Estado::Ataque { atq, paso } = a.estado {
            if a.t < dt * 1.5 {
                ia.seguir = azar.prob(0.35 + f.habilidad * 0.6);
            }
            let quedan = paso + 1 < f.ligeros.len() || (paso < 90 && compas.activo() && a.bando == Bando::Heroe && !a.local);
            // La acción se guarda un instante, así que puede pedirse antes de acabar el golpe.
            let ritmo = compas.activo() && a.bando == Bando::Heroe && !a.local;
            let listo = if ritmo { a_tiempo && a.t > atq.desde } else { a.t > atq.hasta && (!a.duelo || en_pulso) };
            if (ia.seguir || ritmo) && quedan && listo && dist < atq.alcance + 1.5 {
                a.intencion.accion = Some(if ritmo && compas.cargas == CARGAS_MAX { Accion::Fuerte } else { Accion::Ligero });
                if ritmo {
                    *toque = tiempo;
                }
            }
            // Los torbellinos persiguen.
            a.intencion.mover = Vec2::new(dir.x, dir.z);
            continue;
        }

        let corto = f.ligeros[0].alcance * 0.85;
        let (cerca, lejos) = if f.distancia { (4.5, 9.0) } else { (corto * 0.6, corto) };
        let turno = a.bando == Bando::Heroe || ocupados < turnos || a.clase.es_jefe() || matches!(a.clase, Clase::Bomba | Clase::Tambor);
        let lado = dir.cross(Vec3::Y) * ia.lado;
        let mut mover = Vec3::ZERO;
        if ia.espera <= 0.0 && turno && (!a.duelo || en_pulso) && (a.bando == Bando::Enemigo || a.local || a_tiempo || dist > lejos) {
            let salto = matches!(f.fuerte.efecto, Efecto::Onda) && f.fuerte.avance > 4.0;
            if dist <= lejos {
                let dado = azar.unidad();
                let accion = if a.energia >= COSTO_ESPECIAL && (a.clase == Clase::Rey || !a.clase.es_esqueleto()) && dado < 0.6 {
                    Accion::Especial
                } else if compas.activo() && a.bando == Bando::Heroe && !a.local {
                    if compas.cargas == CARGAS_MAX { Accion::Fuerte } else { Accion::Ligero }
                } else if dado > 0.72 {
                    Accion::Fuerte
                } else {
                    Accion::Ligero
                };
                if a.clase == Clase::Rey && a.vida < a.vida_max * 0.5 && azar.prob(0.35) {
                    // Herido, el rey hace llover fuego al compás.
                    a.atacar(yo, pos, &CATACLISMO, 90, &compas, &mut ev);
                    ia.espera = azar.rango(1.5, 2.5);
                    continue;
                }
                a.intencion.accion = Some(accion);
                if a.bando == Bando::Heroe {
                    *toque = tiempo;
                }
                ia.espera = match a.bando {
                    Bando::Heroe => azar.rango(0.05, 0.3),
                    _ if a.clase == Clase::Tambor => azar.rango(3.0, 4.5),
                    _ => azar.rango(0.9, 2.4) * (1.2 - f.habilidad * 0.7),
                };
                ocupados += (a.bando == Bando::Enemigo) as usize;
            } else if salto && dist < f.fuerte.alcance + 1.5 && azar.prob(0.6 * dt) {
                a.intencion.accion = Some(Accion::Fuerte);
                ia.espera = azar.rango(1.2, 2.4);
            } else {
                mover = dir;
            }
        } else if dist < cerca {
            mover = -dir * 0.7 + lado * 0.4;
        } else if dist > lejos + 2.6 {
            mover = dir + lado * 0.2;
        } else {
            mover = lado * 0.5;
        }
        // Rodea las columnas en vez de empujar contra ellas.
        for (x, z, r) in partida.obstaculos().iter().copied() {
            let o = Vec3::new(x - pos.x, 0.0, z - pos.z);
            if o.length() < r + propia.radio + 0.8 && mover.dot(o) > 0.0 {
                let o = o.normalize();
                let tangente = o.cross(Vec3::Y);
                mover = tangente * if tangente.dot(dir) >= 0.0 { 1.0 } else { -1.0 } - o * 0.2;
            }
        }
        a.intencion.mover = Vec2::new(mover.x, mover.z);
    }
}

//! Lecciones jugables: una cosa cada vez, contra un muñeco que no cae.

use bevy::prelude::*;

use crate::actor::*;
use crate::compas::*;
use crate::datos::Clase;
use crate::ia::Ia;
use crate::partida::*;
use crate::registro::Registro;

#[derive(Resource, Default)]
pub struct Leccion {
    pub paso: usize,
    pub hechas: u32,
    /// Pausa entre lecciones, para leer que se consiguió.
    descanso: f32,
}

/// Qué se pide y cuántas veces. `{L}`, `{F}`, `{E}` y `{B}` son los botones.
pub const LECCIONES: [(&str, u32); 9] = [
    ("Muévete con {M} y acércate al esqueleto", 1),
    ("Salta con {S} y vuelve a pulsar en el aire: doble salto", 2),
    ("Deslízate con {D} mientras corres", 2),
    ("Pega con {L} cuando el aro que rodea al enemigo se cierre", 6),
    ("Llena los tres puntos con golpes a tiempo y lánzalo por los aires con {F}", 2),
    ("Los aros dorados valen el doble. Acierta en ellos", 2),
    ("Esquiva con {E} cuando se cierre la señal roja sobre su cabeza", 2),
    ("Pulsa {B} cuando la señal se ponga dorada: es un parry", 2),
    ("Toca Crescendo: {L}, {L}, {L}, {F}, un golpe por tiempo", 1),
];

pub struct PracticaPlugin;

impl Plugin for PracticaPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Leccion>().add_systems(Update, ensenar.after(Simulacion).run_if(in_state(Pantalla::Juego)));
    }
}

#[allow(clippy::too_many_arguments)]
fn ensenar(
    time: Res<Time>,
    mut commands: Commands,
    mut p: ResMut<Partida>,
    mut l: ResMut<Leccion>,
    mut c: ResMut<Compas>,
    mut r: ResMut<Registro>,
    mut sucesos: MessageReader<Suceso>,
    mut heroe: Query<(&mut Actor, &Transform), With<Jugador>>,
    mut muneco: Query<(Entity, &mut Actor, &Transform, Has<Ia>), Without<Jugador>>,
    mut cargado: Local<bool>,
) {
    if p.modo != Modo::Practica {
        sucesos.clear();
        return;
    }
    let Ok((mut h, tf)) = heroe.single_mut() else { return };
    if muneco.is_empty() {
        *l = Leccion::default();
        *cargado = false;
        sucesos.clear();
        c.margen = 1.3;
        let mut a = Actor::new(Clase::Esbirro, Bando::Enemigo);
        a.dano_x = 0.5;
        commands.spawn((a, DePartida, Transform::from_xyz(0.0, 0.0, -4.0), Visibility::default()));
        return;
    }
    let Ok((e, mut a, donde, piensa)) = muneco.single_mut() else { return };
    // Nadie cae en la práctica.
    h.vida = h.vida.max(h.vida_max * 0.5);
    a.vida_max = 9999.0;
    a.vida = a.vida_max;
    let ataca = matches!(l.paso, 6 | 7);
    if ataca && !piensa {
        commands.entity(e).insert(Ia::default());
    } else if !ataca && piensa {
        commands.entity(e).remove::<Ia>();
        a.intencion = Intencion::default();
    }

    let mut hecho = 0;
    for s in sucesos.read() {
        hecho += match (l.paso, *s) {
            (1, Suceso::Salto { doble: true, .. }) => 1,
            (2, Suceso::Desliza { inicio: true, .. }) => 1,
            (3, Suceso::Nota { juicio, .. }) if juicio != Juicio::Fuera => 1,
            (5, Suceso::Nota { dorada: true, .. }) => 1,
            (6, Suceso::EsquivaPerfecta { heroe: true, .. }) => 1,
            (7, Suceso::Parada { heroe: true, .. }) => 1,
            (8, Suceso::Remate { remate: Remate::Crescendo, .. }) => 1,
            _ => 0,
        };
    }
    match l.paso {
        0 if donde.translation.distance(tf.translation) < 3.5 => hecho = 1,
        4 => {
            // Cuenta el fuerte que gasta la carga completa.
            if *cargado && c.cargas == 0 {
                hecho = 1;
            }
            *cargado = c.cargas == CARGAS_MAX;
        }
        _ => {}
    }
    if l.paso >= LECCIONES.len() {
        l.descanso -= time.delta_secs();
        if l.descanso <= 0.0 && p.t_final.is_none() {
            p.victoria = true;
            p.t_final = Some(0.0);
            h.cambiar(Estado::Victoria);
            r.aprender();
        }
        return;
    }
    if l.descanso > 0.0 {
        l.descanso -= time.delta_secs();
        if l.descanso <= 0.0 {
            l.paso += 1;
            l.hechas = 0;
            *cargado = false;
            if l.paso == LECCIONES.len() {
                l.descanso = 0.5;
            }
        }
        return;
    }
    l.hechas += hecho;
    if l.hechas >= LECCIONES[l.paso].1 {
        l.descanso = 1.2;
    }
}

impl Leccion {
    pub fn lograda(&self) -> bool {
        self.descanso > 0.0
    }
}

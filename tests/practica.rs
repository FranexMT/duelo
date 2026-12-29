//! Las lecciones se pueden completar de principio a fin jugando de verdad.

use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;
use duelo3d::{actor::*, compas::*, datos::*, partida::*, practica::*, registro::Registro};
use std::time::Duration;

fn terminar(heroe: Clase) {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, Reglas, PracticaPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)))
        .insert_resource(Registro::abrir(None))
        .add_systems(First, |t: Res<Time>, mut c: ResMut<Compas>| {
            (c.fuente, c.periodo) = (Fuente::Propia, 0.5);
            c.pos += t.delta_secs_f64() * 2.0;
        });
    let mut p = app.world_mut().resource_mut::<Partida>();
    (p.heroe, p.modo) = (heroe, Modo::Practica);
    app.world_mut().run_system_cached(empezar).unwrap();
    app.world_mut().resource_mut::<NextState<Pantalla>>().set(Pantalla::Juego);
    let (mut ultima, mut n, mut paso) = (0, 0, 0);
    for _ in 0..60 * 180 {
        app.update();
        let w = app.world_mut();
        let l = w.resource::<Leccion>().paso;
        if l != paso {
            (paso, n) = (l, 0);
        }
        let c = w.resource::<Compas>();
        let (casilla, error) = c.casilla();
        let llenas = c.cargas == CARGAS_MAX;
        let toca = casilla != ultima && casilla.rem_euclid(2) == 0 && (0.0..0.05).contains(&error);
        let enemigo = w.query_filtered::<(&Actor, &Transform), Without<Jugador>>().iter(w).next().map(|(a, t)| {
            let falta = match a.estado {
                Estado::Ataque { atq, .. } => (atq.desde - a.t) / atq.vel / a.tempo,
                _ => 9.0,
            };
            (t.translation, (0.0..0.1).contains(&falta))
        });
        let Some((donde, pega)) = enemigo else { continue };
        let (mut a, t) = w.query_filtered::<(&mut Actor, &Transform), With<Jugador>>().single_mut(w).unwrap();
        let d = donde - t.translation;
        a.intencion = Intencion { mirar: Some(donde), apuntar: Some(donde), ..default() };
        if d.length() > 2.0 {
            a.intencion.mover = Vec2::new(d.x, d.z).normalize();
        }
        a.intencion.bloquear = paso == 7 && pega;
        a.intencion.accion = match paso {
            1 if toca || n > 0 && a.alto > 0.5 => Some(Accion::Saltar),
            2 if toca => Some(Accion::Deslizar),
            6 if pega => Some(Accion::Esquivar),
            3 | 5 if toca => Some(Accion::Ligero),
            4 if toca => Some(if llenas { Accion::Fuerte } else { Accion::Ligero }),
            8 if toca => Some(REMATES[0].2[n % 4]),
            _ => None,
        };
        if toca {
            (ultima, n) = (casilla, n + 1);
        }
        if w.resource::<Partida>().t_final.is_some() {
            assert!(w.resource::<Partida>().victoria && w.resource::<Registro>().aprendido());
            return;
        }
    }
    let l = app.world().resource::<Leccion>();
    panic!("{heroe:?} se atasca en la lección {} con {} hechas", l.paso + 1, l.hechas);
}

#[test]
fn todos_los_heroes_completan_las_lecciones() {
    std::thread::scope(|s| {
        for h in HEROES {
            s.spawn(move || terminar(h));
        }
    });
}

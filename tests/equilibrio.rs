//! Que tocar bien rinda más que repetir o aporrear, con cualquier héroe y canción.

use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;
use duelo3d::{actor::*, azar::Azar, compas::*, datos::*, partida::*};
use std::time::Duration;

#[derive(Resource)]
struct Ppm(f64);

fn app(ppm: f64, semilla: u32) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, Reglas))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)))
        .insert_resource(Azar::new(semilla))
        .insert_resource(Ppm(ppm))
        .add_systems(First, |t: Res<Time>, p: Res<Ppm>, mut c: ResMut<Compas>| {
            if p.0 > 0.0 {
                c.fuente = Fuente::Externa;
                c.periodo = (60.0 / p.0) as f32;
                c.pos += t.delta_secs_f64() * p.0 / 60.0;
            }
        });
    app.world_mut().resource_mut::<Partida>().espera = 1e6;
    app.world_mut().resource_mut::<NextState<Pantalla>>().set(Pantalla::Juego);
    app.update();
    app
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Estilo {
    Aporrear(Accion),
    Repetir(Accion),
    Crescendo,
}

/// Daño por segundo contra un muñeco que no se mueve.
fn rinde(clase: Clase, ppm: f64, estilo: Estilo) -> f32 {
    const SEGUNDOS: usize = 32;
    let mut app = app(ppm, 1);
    let mut a = Actor::new(clase, Bando::Heroe);
    a.giro = std::f32::consts::PI;
    let h = app.world_mut().spawn((a, Jugador, Transform::default(), Visibility::default())).id();
    let mut b = Actor::new(Clase::Rey, Bando::Enemigo);
    b.estado = Estado::Libre;
    (b.vida, b.vida_max) = (1e6, 1e6);
    let lejos = Vec3::new(0.0, 0.0, -2.4);
    let e = app.world_mut().spawn((b, Transform::from_translation(lejos), Visibility::default())).id();
    let (mut ultima, mut n) = (i64::MIN, 0);
    for i in 0..60 * SEGUNDOS {
        let c = app.world().resource::<Compas>();
        let (casilla, error) = c.casilla();
        let suya = casilla.rem_euclid(2) == 0 || c.doble && c.medios();
        let toca = casilla != ultima && suya && (-0.01..0.1).contains(&error);
        let accion = match estilo {
            Estilo::Aporrear(a) => (i % 6 == 0).then_some(a),
            _ if !toca => None,
            Estilo::Repetir(a) => Some(a),
            Estilo::Crescendo => Some(REMATES[0].2[n % 4]),
        };
        if toca {
            (ultima, n) = (casilla, n + 1);
        }
        let mut a = app.world_mut().get_mut::<Actor>(h).unwrap();
        a.intencion.accion = accion;
        a.intencion.apuntar = Some(lejos);
        a.energia = 0.0;
        app.world_mut().get_mut::<Transform>(h).unwrap().translation = Vec3::ZERO;
        app.world_mut().get_mut::<Transform>(e).unwrap().translation = lejos;
        app.update();
    }
    (1e6 - app.world().get::<Actor>(e).unwrap().vida) / SEGUNDOS as f32
}

#[test]
fn tocar_combos_rinde_mas_que_repetir_y_que_aporrear() {
    use Accion::{Fuerte, Ligero};
    let mut mal = Vec::new();
    for ppm in [75.0, 120.0, 175.0] {
        let v = HEROES.map(|c| {
            let [combo, ligero, fuerte, a, b] = [
                Estilo::Crescendo,
                Estilo::Repetir(Ligero),
                Estilo::Repetir(Fuerte),
                Estilo::Aporrear(Ligero),
                Estilo::Aporrear(Fuerte),
            ]
            .map(|e| std::thread::spawn(move || rinde(c, ppm, e)))
            .map(|h| h.join().unwrap());
            println!("{ppm:>3} {c:?}: combo {combo:.0}, ligero {ligero:.0}, fuerte {fuerte:.0}, aporrear {a:.0} y {b:.0}");
            if combo < ligero * 1.15 || combo < fuerte * 1.15 || ligero < a.max(b) * 1.1 {
                mal.push(format!("{ppm} {c:?}"));
            }
            combo
        });
        let (min, max) = v.iter().fold((f32::MAX, 0.0f32), |m, x| (m.0.min(*x), m.1.max(*x)));
        if max > min * 1.5 {
            mal.push(format!("{ppm}: de {min:.0} a {max:.0}"));
        }
    }
    assert!(mal.is_empty(), "{mal:#?}");
}

/// La IA juega la partida entera con música.
fn partida(heroe: Clase, modo: Modo, dificultad: Dificultad, ppm: f64, semilla: u32) -> (bool, f32, usize, u32) {
    let mut app = app(ppm, semilla);
    let mut p = app.world_mut().resource_mut::<Partida>();
    (p.heroe, p.modo, p.dificultad, p.automatico) = (heroe, modo, dificultad, true);
    app.world_mut().run_system_cached(empezar).unwrap();
    for _ in 0..60 * 1200 {
        app.update();
        if app.world().resource::<Partida>().t_final.is_some() {
            break;
        }
    }
    let (p, c) = (app.world().resource::<Partida>(), app.world().resource::<Compas>());
    assert!(p.t_final.is_some(), "{heroe:?} {modo:?} no termina");
    (p.victoria, p.tiempo, p.oleada, c.puntos)
}

#[test]
fn todas_las_partidas_terminan_con_musica() {
    std::thread::scope(|s| {
        let mut hilos = Vec::new();
        for heroe in HEROES {
            for (modo, dif) in [(Modo::Cripta, Dificultad::Normal), (Modo::Cripta, Dificultad::Dificil), (Modo::SinFin, Dificultad::Normal)] {
                hilos.push((heroe, modo, dif, s.spawn(move || (0..3).map(|i| partida(heroe, modo, dif, [90.0, 120.0, 165.0][i % 3], i as u32 + 1)).collect::<Vec<_>>())));
            }
        }
        for (h, m, d, hilo) in hilos {
            let r = hilo.join().unwrap();
            let media = |f: fn(&(bool, f32, usize, u32)) -> f32| r.iter().map(f).sum::<f32>() / r.len() as f32;
            println!(
                "{m:?} {d:?} {h:?}: gana {}/3, {:.0} s, {:.0} puntos, oleadas {:?}",
                r.iter().filter(|x| x.0).count(), media(|x| x.1), media(|x| x.3 as f32), r.iter().map(|x| x.2).collect::<Vec<_>>()
            );
            assert!(r.iter().all(|x| x.3 > 0));
        }
    });
}

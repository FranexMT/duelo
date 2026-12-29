//! ¿Se puede jugar perfecto? Un jugador que pulsa justo en cada tiempo, con el tempo
//! de la música subiendo, y otro con el pulso de una persona.

use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;
use duelo3d::actor::*;
use duelo3d::azar::Azar;
use duelo3d::compas::*;
use duelo3d::datos::*;
use duelo3d::flujo::*;
use duelo3d::musica::*;
use duelo3d::partida::*;
use std::time::Duration;

/// Tiempo de la música y suceso.
#[derive(Resource, Default)]
struct Diario(Vec<(f64, Suceso)>);

#[derive(Debug)]
struct Informe {
    pulsadas: usize,
    perfectas: usize,
    bien: usize,
    fuera: usize,
    racha: u32,
    ppm: f32,
    /// Segundos entre el momento en que debía caer cada golpe y el impacto.
    retrasos: Vec<f32>,
    sin_impacto: usize,
}

fn jugar(clase: Clase, cuadros: f64, temblor: f32, secuencia: &[Accion], golpes: usize) -> Informe {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, Reglas, FlujoPlugin))
        .init_resource::<Diario>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / cuadros)))
        .add_systems(First, |t: Res<Time>, f: Res<Flujo>, mut c: ResMut<Compas>, mut cuenta: Local<f64>| {
            c.fuente = Fuente::Propia;
            c.energia = f.energia();
            let ppm = if *cuenta == 0.0 { PPM_BASE } else { 60.0 / c.periodo };
            if c.pos >= *cuenta {
                *cuenta = (c.pos / 4.0).floor() * 4.0 + 4.0;
                c.periodo = 60.0 / (ppm + (f.ppm() - ppm).clamp(-5.0, 4.0));
            }
            let paso = t.delta_secs() / c.periodo;
            c.pos += paso as f64;
        })
        .add_systems(Last, |c: Res<Compas>, mut s: MessageReader<Suceso>, mut d: ResMut<Diario>| {
            d.0.extend(s.read().map(|s| (c.pos, *s)));
        });
    app.world_mut().resource_mut::<Partida>().espera = 1e6;
    app.world_mut().resource_mut::<NextState<Pantalla>>().set(Pantalla::Juego);
    app.update();
    let mut a = Actor::new(clase, Bando::Heroe);
    (a.estado, a.giro) = (Estado::Libre, std::f32::consts::PI);
    let yo = app.world_mut().spawn((a, Jugador, Transform::default(), Visibility::default())).id();
    let mut m = Actor::new(Clase::Rey, Bando::Enemigo);
    (m.estado, m.vida, m.vida_max) = (Estado::Libre, 1e7, 1e7);
    let sitio = Vec3::new(0.0, 0.0, -2.2);
    let rival = app.world_mut().spawn((m, Transform::from_translation(sitio), Visibility::default())).id();
    let mut azar = Azar::new(5);
    let mut metas = Vec::new();
    for n in 0..golpes {
        let accion = secuencia[n % secuencia.len()];
        let tiempo = 4.0 + n as f64;
        // Suma de tres uniformes: casi una campana de desviación `temblor`.
        let error = (azar.rango(-1.0, 1.0) + azar.rango(-1.0, 1.0) + azar.rango(-1.0, 1.0)) * temblor;
        let periodo = |app: &App| app.world().resource::<Compas>().periodo;
        loop {
            // El rival no se va: aquí se mide el ritmo, no la puntería.
            app.world_mut().get_mut::<Transform>(rival).unwrap().translation = sitio;
            app.world_mut().get_mut::<Actor>(yo).unwrap().intencion.apuntar = Some(sitio);
            let falta = (tiempo - app.world().resource::<Compas>().pos) as f32 * periodo(&app) + error;
            // La pulsación entra en el cuadro que se está empezando.
            if falta <= 1.0 / cuadros as f32 {
                break;
            }
            app.update();
        }
        app.world_mut().get_mut::<Actor>(yo).unwrap().intencion.accion = Some(accion);
        app.update();
        metas.push((tiempo + if accion == Accion::Fuerte { 0.5 } else { 0.0 }, periodo(&app)));
    }
    for _ in 0..cuadros as usize {
        app.update();
    }
    let d = &app.world().resource::<Diario>().0;
    let notas = |j: Juicio| d.iter().filter(|(_, s)| matches!(s, Suceso::Nota { juicio, .. } if *juicio == j)).count();
    let impactos: Vec<f64> = d.iter().filter(|(_, s)| matches!(s, Suceso::Impacto { a_heroe: false, .. })).map(|x| x.0).collect();
    let (mut retrasos, mut sin_impacto) = (Vec::new(), 0);
    for (meta, periodo) in metas {
        // El primero que cae en su sitio; los estallidos y remates van aparte.
        match impactos.iter().find(|t| (-0.2..0.45).contains(&(**t - meta))) {
            Some(t) => retrasos.push((*t - meta) as f32 * periodo),
            None => sin_impacto += 1,
        }
    }
    let c = app.world().resource::<Compas>();
    Informe { pulsadas: golpes, perfectas: notas(Juicio::Perfecto), bien: notas(Juicio::Bien), fuera: notas(Juicio::Fuera), racha: c.racha_max, ppm: 60.0 / c.periodo, retrasos, sin_impacto }
}

fn contar(que: &str, i: &Informe) {
    let mut r = i.retrasos.clone();
    r.sort_by(f32::total_cmp);
    let en = |k: f32| r.get((r.len() as f32 * k) as usize).map_or(f32::NAN, |x| x * 1000.0);
    println!(
        "{que}: {} pulsadas, {} perfectas, {} bien, {} fuera, racha {}, {:.0} ppm; impacto a {:.0} ms (de {:.0} a {:.0}), {} sin impacto",
        i.pulsadas, i.perfectas, i.bien, i.fuera, i.racha, i.ppm, en(0.5), en(0.02), en(0.98), i.sin_impacto
    );
}

use Accion::{Fuerte, Ligero};

#[test]
fn se_puede_jugar_perfecto() {
    for clase in HEROES {
        for cuadros in [60.0, 144.0] {
            for (nombre, sec) in [("ligeros", &[Ligero][..]), ("crescendo", &[Ligero, Ligero, Ligero, Fuerte]), ("armonía", &[Ligero, Fuerte, Ligero, Fuerte])] {
                let i = jugar(clase, cuadros, 0.0, sec, 64);
                contar(&format!("{clase:?} {cuadros} {nombre}"), &i);
                assert_eq!((i.perfectas, i.fuera, i.sin_impacto), (64, 0, 0));
                assert!(i.ppm > PPM_TOPE - 1.0);
                // Ningún golpe se nota fuera del compás, ni con el tempo cambiando.
                // El primero lleva además el paso para acercarse.
                assert!(i.retrasos[1..].iter().all(|r| (-0.02..0.08).contains(r)), "{:?}", i.retrasos);
            }
        }
    }
}

#[test]
fn una_persona_con_buen_pulso_llega_arriba() {
    for ms in [15.0, 25.0, 35.0] {
        let i = jugar(Clase::Caballero, 90.0, ms / 1000.0, &[Ligero, Ligero, Ligero, Fuerte], 200);
        contar(&format!("pulso de ±{ms} ms"), &i);
        assert!(i.perfectas >= 170 && i.fuera <= 5 && i.sin_impacto == 0);
    }
}

/// Los golpes que ya están en el aire se calcularon con el tempo anterior: aun así
/// tienen que caer en el tiempo para poder pararlos de oído.
#[test]
fn los_enemigos_pegan_a_tiempo_mientras_la_musica_acelera() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, Reglas))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)))
        .add_systems(First, |t: Res<Time>, mut c: ResMut<Compas>| {
            c.fuente = Fuente::Propia;
            // Sube 4 por compás hasta el tope y vuelve a empezar.
            let compas = (c.pos / 4.0) as u32 % 9;
            c.periodo = 60.0 / (PPM_BASE + 4.0 * compas as f32).min(PPM_TOPE);
            let paso = t.delta_secs() / c.periodo;
            c.pos += paso as f64;
        });
    app.world_mut().resource_mut::<Partida>().espera = 1e6;
    app.world_mut().resource_mut::<NextState<Pantalla>>().set(Pantalla::Juego);
    app.update();
    let mut a = Actor::new(Clase::Guerrero, Bando::Enemigo);
    a.estado = Estado::Libre;
    let e = app.world_mut().spawn((a, Transform::default(), Visibility::default())).id();
    let (mut antes, mut errores) = (true, Vec::new());
    for _ in 0..60 * 90 {
        let mut a = app.world_mut().get_mut::<Actor>(e).unwrap();
        if a.estado == Estado::Libre {
            a.intencion.accion = Some(Ligero);
        }
        app.update();
        let a = app.world().get::<Actor>(e).unwrap();
        let ya = matches!(a.estado, Estado::Ataque { atq, .. } if a.t >= atq.desde);
        if ya && !antes {
            errores.push(app.world().resource::<Compas>().error().abs() * 1000.0);
        }
        antes = ya;
    }
    let peor = errores.iter().fold(0.0f32, |m, x| m.max(*x));
    println!("{} golpes enemigos; el peor, a {peor:.0} ms del tiempo", errores.len());
    assert!(errores.len() > 40 && peor < 50.0);
}

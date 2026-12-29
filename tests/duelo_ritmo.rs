//! El ritmo en un duelo entre dos personas: cada una con su racha sobre la misma música.

use bevy::{prelude::*, state::app::StatesPlugin, time::TimeUpdateStrategy};
use duelo3d::{actor::*, compas::*, datos::Clase, partida::*};
use std::time::Duration;

const PPM: f64 = 120.0;

fn duelo(musica: bool) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, Reglas))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)))
        .insert_resource(Partida { local: true, modo: Modo::Duelo, heroe: Clase::Caballero, rival: Clase::Caballero, ..default() });
    if musica {
        app.add_systems(First, |t: Res<Time>, mut c: ResMut<Compas>| {
            (c.fuente, c.periodo, c.energia) = (Fuente::Propia, (60.0 / PPM) as f32, 0.2);
            c.pos += t.delta_secs_f64() * PPM / 60.0;
        });
    }
    app.world_mut().resource_mut::<NextState<Pantalla>>().set(Pantalla::Juego);
    app.world_mut().run_system_cached(empezar).unwrap();
    app.update();
    let w = app.world_mut();
    for (mut a, mut t) in w.query::<(&mut Actor, &mut Transform)>().iter_mut(w) {
        (a.vida, a.vida_max) = (1e5, 1e5);
        t.translation.x *= 0.3;
    }
    app
}

fn de(app: &mut App, j: usize) -> Entity {
    let w = app.world_mut();
    w.query_filtered::<(Entity, &De), With<Actor>>().iter(w).find(|x| x.1.0 == j).unwrap().0
}

fn oido(app: &mut App, j: usize) -> &Oido {
    let e = de(app, j);
    app.world().get::<Oido>(e).unwrap()
}

fn vida(app: &mut App, j: usize) -> f32 {
    let e = de(app, j);
    app.world().get::<Actor>(e).unwrap().vida
}

/// Pulsa `desfase` segundos después del siguiente tiempo.
fn tocar(app: &mut App, j: usize, accion: Accion, desfase: f64) {
    let e = de(app, j);
    let meta = app.world().resource::<Compas>().pos.round() + 1.0 + desfase * PPM / 60.0;
    while app.world().resource::<Compas>().pos < meta - 1.0 / 30.0 {
        app.update();
    }
    let mut a = app.world_mut().get_mut::<Actor>(e).unwrap();
    let lado = [1.0, -1.0][j];
    a.intencion = Intencion { accion: Some(accion), apuntar: Some(Vec3::X * lado), mirar: Some(Vec3::X * lado), ..default() };
    app.update();
}

fn esperar(app: &mut App, cuadros: usize) {
    for _ in 0..cuadros {
        app.update();
    }
}

#[test]
fn cada_uno_lleva_su_racha_y_sus_cargas() {
    let mut app = duelo(true);
    for _ in 0..3 {
        tocar(&mut app, 0, Accion::Ligero, 0.0);
    }
    esperar(&mut app, 40);
    let (racha, cargas) = { let c = &oido(&mut app, 0).c; (c.racha, c.cargas) };
    assert!(racha >= 2, "racha {racha}");
    assert_eq!(cargas, CARGAS_MAX);
    let c = &oido(&mut app, 1).c;
    assert_eq!((c.racha, c.cargas, c.perfectos), (0, 0, 0), "los aciertos de uno no son del otro");
    // El segundo también puntúa, con su propia numeración, y su golpe recorta la racha ajena.
    tocar(&mut app, 1, Accion::Ligero, 0.0);
    esperar(&mut app, 40);
    assert!(oido(&mut app, 1).c.racha >= 1);
    assert!(oido(&mut app, 0).c.racha < racha);
}

#[test]
fn a_tiempo_pega_mas_pero_sin_decidir_el_duelo() {
    let golpe = |musica: bool, desfase: f64, racha: u32, cargas: u32, accion| {
        let mut app = duelo(musica);
        let e = de(&mut app, 0);
        let mut o = app.world_mut().get_mut::<Oido>(e).unwrap();
        (o.c.racha, o.c.cargas) = (racha, cargas);
        let antes = vida(&mut app, 1);
        if musica {
            tocar(&mut app, 0, accion, desfase);
        } else {
            app.world_mut().get_mut::<Actor>(e).unwrap().intencion = Intencion { accion: Some(accion), apuntar: Some(Vec3::X), mirar: Some(Vec3::X), ..default() };
        }
        esperar(&mut app, 60);
        antes - vida(&mut app, 1)
    };
    for accion in [Accion::Ligero, Accion::Fuerte] {
        let base = golpe(false, 0.0, 0, 0, accion);
        assert!(base > 0.0);
        let x = |racha, cargas, desfase| golpe(true, desfase, racha, cargas, accion) / base;
        let (mal, bien, mejor) = (x(0, 0, 0.25), x(0, 0, 0.0), x(100, CARGAS_MAX, 0.0));
        assert!((0.85..1.0).contains(&mal), "{accion:?} a destiempo {mal}");
        assert!(bien > 1.0 && mejor > bien, "{accion:?} {bien} {mejor}");
        assert!(mejor <= 1.65, "{accion:?} se dispara: {mejor}");
    }
}

#[test]
fn se_juzga_lo_que_veia_quien_juega_con_retraso() {
    for (retraso, cuenta) in [(0.0, false), (0.36, true)] {
        let mut app = duelo(true);
        let e = de(&mut app, 1);
        app.world_mut().get_mut::<Oido>(e).unwrap().retraso = retraso;
        // Pulsa 180 ms tarde, que son 0,36 tiempos.
        tocar(&mut app, 1, Accion::Ligero, 0.18);
        let o = oido(&mut app, 1);
        assert_eq!(o.c.perfectos + o.c.buenas == 1, cuenta, "retraso {retraso}");
        if !cuenta {
            assert_eq!(MOTIVOS[o.motivo as usize], "Tarde");
        }
    }
}

#[test]
fn el_remate_alcanza_al_rival_y_la_ronda_nueva_empieza_de_cero() {
    let mut app = duelo(true);
    for a in [Accion::Ligero, Accion::Ligero, Accion::Ligero, Accion::Fuerte] {
        tocar(&mut app, 0, a, 0.0);
    }
    let mut remates = 0;
    let mut lector = app.world().resource::<Messages<Suceso>>().get_cursor_current();
    for _ in 0..60 {
        app.update();
        remates += lector.read(app.world().resource::<Messages<Suceso>>()).filter(|s| matches!(s, Suceso::Remate { remate: Remate::Crescendo, .. })).count();
    }
    assert_eq!(remates, 1);
    let e = de(&mut app, 1);
    let mut a = app.world_mut().get_mut::<Actor>(e).unwrap();
    a.vida = 0.0;
    a.cambiar(Estado::Muerto);
    app.update();
    while app.world().resource::<Partida>().entre.is_some() {
        app.update();
    }
    assert_eq!(app.world().resource::<Partida>().oleada, 2);
    let c = &oido(&mut app, 0).c;
    assert_eq!((c.racha, c.cargas), (0, 0));
}

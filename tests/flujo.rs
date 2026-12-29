//! La música responde a cómo se juega, con partidas completas y su tempo variable.

use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;
use duelo3d::actor::*;
use duelo3d::compas::*;
use duelo3d::datos::*;
use duelo3d::flujo::*;
use duelo3d::musica::*;
use duelo3d::partida::*;
use std::time::Duration;

fn app(automatico: bool, modo: Modo) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, Reglas, FlujoPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)))
        .add_systems(First, |t: Res<Time>, f: Res<Flujo>, mut c: ResMut<Compas>, mut cuenta: Local<f64>| {
            // Como la música: el tempo cambia al empezar un compás y poco a poco.
            c.fuente = Fuente::Propia;
            c.energia = f.energia();
            let ppm = if *cuenta == 0.0 { PPM_BASE } else { 60.0 / c.periodo };
            if c.pos >= *cuenta {
                *cuenta = (c.pos / 4.0).floor() * 4.0 + 4.0;
                c.periodo = 60.0 / (ppm + (f.ppm() - ppm).clamp(-5.0, 4.0));
            }
            let paso = t.delta_secs() / c.periodo;
            c.pos += paso as f64;
        });
    let mut p = app.world_mut().resource_mut::<Partida>();
    (p.heroe, p.automatico, p.modo) = (Clase::Caballero, automatico, modo);
    app.world_mut().resource_mut::<NextState<Pantalla>>().set(Pantalla::Juego);
    app.update();
    app.world_mut().run_system_cached(empezar).unwrap();
    app
}

#[test]
fn jugar_a_ritmo_la_hace_crecer_y_correr() {
    for modo in [Modo::Cripta, Modo::Duelo] {
        let mut app = app(true, modo);
        let (mut alto, mut rapido, mut parada, mut cuadros) = (0.0f32, 0.0f32, 0, 0);
        while app.world().resource::<Partida>().t_final.is_none() && cuadros < 60 * 600 {
            app.update();
            cuadros += 1;
            let f = app.world().resource::<Flujo>();
            alto = alto.max(f.valor());
            parada += f.parada() as u32;
            let ppm = 60.0 / app.world().resource::<Compas>().periodo;
            assert!((PPM_BASE - 0.1..PPM_TOPE + 0.1).contains(&ppm));
            rapido = rapido.max(ppm);
        }
        println!("{modo:?}: {} s, flujo máximo {alto:.2}, {rapido:.0} ppm, parada {:.1} s", cuadros / 60, parada as f32 / 60.0);
        assert!(app.world().resource::<Partida>().t_final.is_some());
        assert!(alto > 0.8 && rapido > PPM_BASE + 12.0);
        assert!(parada * 10 < cuadros, "quien toca a ritmo casi nunca la oye pararse");
    }
}

#[test]
fn quedarse_quieto_la_para_y_un_golpe_la_devuelve() {
    let mut app = app(false, Modo::Duelo);
    let heroe = app.world_mut().query_filtered::<Entity, With<Jugador>>().single(app.world()).unwrap();
    let mut cuadros = 0;
    while !app.world().resource::<Flujo>().parada() {
        app.world_mut().get_mut::<Actor>(heroe).unwrap().vida = 100.0;
        app.update();
        cuadros += 1;
        assert!(cuadros < 60 * 15, "tarda demasiado en pararse");
    }
    assert!(cuadros > 60 * 3, "se para demasiado pronto: {cuadros} cuadros");
    // Un golpe en el pulso, cuando pueda moverse.
    for _ in 0..60 * 10 {
        let c = app.world().resource::<Compas>();
        let ya = c.error().abs() < 0.02;
        let mut a = app.world_mut().get_mut::<Actor>(heroe).unwrap();
        a.vida = 100.0;
        if ya && matches!(a.estado, Estado::Libre) {
            a.intencion.accion = Some(Accion::Ligero);
        }
        app.update();
        if !app.world().resource::<Flujo>().parada() {
            return;
        }
    }
    panic!("la música no volvió");
}

use bevy::{prelude::*, state::app::StatesPlugin, time::TimeUpdateStrategy};
use duelo3d::{actor::*, datos::Clase, ia::Ia, jugador::controlar_local, partida::*};
use std::time::Duration;

fn duelo() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, Reglas))
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)))
        .insert_resource(Partida { local: true, modo: Modo::Duelo, heroe: Clase::Caballero, rival: Clase::Caballero, ..default() })
        .add_systems(Update, controlar_local.before(Simulacion));
    app.world_mut().resource_mut::<NextState<Pantalla>>().set(Pantalla::Juego);
    app.world_mut().run_system_cached(empezar).unwrap();
    app.update();
    app
}

#[test]
fn ambos_pueden_ganar_y_repetir_sin_ia() {
    for (tecla, gana_j1) in [(KeyCode::KeyE, true), (KeyCode::KeyJ, false)] {
        let mut app = duelo();
        for ronda in 1..=RONDAS_GANAR {
            let w = app.world_mut();
            assert_eq!(w.resource::<Partida>().oleada, ronda as usize);
            assert_eq!(w.query::<&Ia>().iter(w).count(), 0);
            for (mut a, mut t, de) in w.query::<(&mut Actor, &mut Transform, &De)>().iter_mut(w) {
                // Cada ronda empieza de cero, y cada uno en su sitio.
                assert!(a.vivo() && a.duelo && a.local);
                assert_eq!((a.vida, a.dano_x), (a.clase.ficha().vida, 1.0));
                assert_eq!(t.translation, Vec3::X * [-3.0, 3.0][de.0]);
                t.translation.x *= 0.3;
                a.vida = 1.0;
            }
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(tecla);
            app.update();
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset_all();
            for _ in 0..70 { app.update(); }
            let p = app.world().resource::<Partida>();
            assert_eq!(p.rondas, if gana_j1 { [ronda, 0] } else { [0, ronda] });
            assert_eq!((p.t_final.is_some(), p.entre.is_some()), (ronda == RONDAS_GANAR, ronda < RONDAS_GANAR));
            while app.world().resource::<Partida>().entre.is_some() { app.update(); }
        }
        let p = app.world().resource::<Partida>();
        assert!(!p.empate);
        assert_eq!(p.victoria, gana_j1);
        let w = app.world_mut();
        w.run_system_cached(empezar).unwrap();
        let p = w.resource::<Partida>();
        assert!(p.local && p.t_final.is_none() && p.rondas == [0, 0]);
        assert_eq!(w.query::<&Actor>().iter(w).filter(|a| a.vivo()).count(), 2);
    }
}

#[test]
fn si_caen_los_dos_la_ronda_cuenta_para_ambos_y_no_queda_nada_en_el_aire() {
    let mut app = duelo();
    let tumbar = |app: &mut App| {
        for j in [0, 1] {
            let mut a = heroe(app, j);
            a.vida = 0.0;
            a.cambiar(Estado::Muerto);
        }
        app.update();
    };
    tumbar(&mut app);
    let p = app.world().resource::<Partida>();
    assert_eq!((p.rondas, p.t_final), ([1, 1], None));
    app.world_mut().spawn((
        Meteoro { nota: None, bando: Bando::Enemigo, dueno: Entity::PLACEHOLDER, t: 0.0, dura: 99.0, radio: 1.0, dano: 1.0, empuje: 0.0, color: [1.0; 3] },
        Transform::default(),
    ));
    while app.world().resource::<Partida>().entre.is_some() { app.update(); }
    let w = app.world_mut();
    assert_eq!(w.query::<&Meteoro>().iter(w).count(), 0);
    assert!([0, 1].iter().all(|j| heroe(&mut app, *j).vivo()));
    tumbar(&mut app);
    let p = app.world().resource::<Partida>();
    assert!(p.t_final.is_some() && p.empate && !p.victoria);
}

#[test]
fn movimiento_simultaneo_independiente() {
    let mut app = duelo();
    let mut teclas = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    // Cada uno se mueve según su vista: adelante es hacia el rival.
    teclas.press(KeyCode::KeyW);
    teclas.press(KeyCode::ArrowUp);
    for _ in 0..8 { app.update(); }
    let w = app.world_mut();
    for (a, t) in w.query::<(&Actor, &Transform)>().iter(w) {
        assert!(t.translation.x.abs() < 3.0);
        assert_eq!(a.bando == Bando::Heroe, t.translation.x < 0.0);
    }
}

/// Los dos contra las oleadas; `automatico` pone a la IA a manejarlos.
fn juntos(automatico: bool, semilla: u32) -> App {
    let mut app = duelo();
    app.insert_resource(duelo3d::azar::Azar::new(semilla));
    *app.world_mut().resource_mut::<Partida>() =
        Partida { local: true, juntos: true, automatico, modo: Modo::Cripta, heroe: Clase::Caballero, rival: Clase::Barbaro, ..default() };
    app.world_mut().run_system_cached(empezar).unwrap();
    app.update();
    app
}

fn heroe(app: &mut App, j: usize) -> Mut<'_, Actor> {
    let w = app.world_mut();
    let e = w.query::<(Entity, &De, &Actor)>().iter(w).find(|x| x.1.0 == j).unwrap().0;
    w.get_mut::<Actor>(e).unwrap()
}

fn poner(app: &mut App, j: usize, donde: Vec3) {
    let w = app.world_mut();
    for (de, mut t) in w.query_filtered::<(&De, &mut Transform), With<Actor>>().iter_mut(w) {
        if de.0 == j {
            t.translation = donde;
        }
    }
}

#[test]
fn juntos_no_se_hieren_y_cada_uno_elige_su_mejora() {
    let mut app = juntos(false, 1);
    assert!([0, 1].iter().all(|j| heroe(&mut app, *j).bando == Bando::Heroe));
    app.world_mut().resource_mut::<Partida>().espera = 1e6;
    poner(&mut app, 0, Vec3::new(-0.6, 0.0, 0.0));
    poner(&mut app, 1, Vec3::new(0.6, 0.0, 0.0));
    for tecla in [KeyCode::KeyE, KeyCode::KeyJ, KeyCode::KeyR, KeyCode::KeyK] {
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(tecla);
        app.update();
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset_all();
        for _ in 0..70 { app.update(); }
    }
    assert!([0, 1].iter().all(|j| { let a = heroe(&mut app, *j); a.vida == a.vida_max }), "sin fuego amigo");

    // Oleada limpia: la siguiente espera a que hayan elegido los dos.
    let mut p = app.world_mut().resource_mut::<Partida>();
    (p.oleada, p.en_pelea) = (1, true);
    app.update();
    let oferta = app.world().resource::<Partida>().oferta.unwrap();
    assert!(oferta.iter().all(|m| !m.musical()));
    app.world_mut().resource_mut::<Partida>().elige = Some(0);
    for _ in 0..5 { app.update(); }
    assert!(app.world().resource::<Partida>().oferta.is_some());
    app.world_mut().resource_mut::<Partida>().elige2 = Some(2);
    app.update();
    let p = app.world().resource::<Partida>();
    assert!(p.oferta.is_none());
    assert_eq!((&p.mejoras, &p.mejoras2), (&vec![oferta[0]], &vec![oferta[2]]));
}

#[test]
fn el_companero_levanta_al_caido_y_solo_se_pierde_si_caen_los_dos() {
    let mut app = juntos(false, 1);
    app.world_mut().resource_mut::<Partida>().espera = 1e6;
    let tumbar = |app: &mut App, j| {
        let mut a = heroe(app, j);
        a.vida = 0.0;
        a.cambiar(Estado::Muerto);
    };
    poner(&mut app, 0, Vec3::new(-8.0, 0.0, 0.0));
    poner(&mut app, 1, Vec3::new(8.0, 0.0, 0.0));
    tumbar(&mut app, 1);
    for _ in 0..200 { app.update(); }
    assert!(!heroe(&mut app, 1).vivo(), "de lejos no se levanta");
    assert!(app.world().resource::<Partida>().t_final.is_none(), "queda uno en pie");
    poner(&mut app, 0, Vec3::new(7.0, 0.0, 0.0));
    for _ in 0..(60.0 * LEVANTAR) as usize + 5 { app.update(); }
    let a = heroe(&mut app, 1);
    assert!(a.vivo() && a.vida > 0.0 && a.vida < a.vida_max);
    tumbar(&mut app, 0);
    tumbar(&mut app, 1);
    app.update();
    let p = app.world().resource::<Partida>();
    assert!(p.t_final.is_some() && !p.victoria);
}

#[test]
fn cada_uno_recoge_lo_suyo_del_cofre() {
    let mut app = juntos(false, 1);
    app.world_mut().resource_mut::<Partida>().espera = 1e6;
    poner(&mut app, 0, Vec3::new(-1.4, 0.0, 0.0));
    poner(&mut app, 1, Vec3::new(1.4, 0.0, 0.0));
    app.world_mut().spawn((duelo3d::objetos::Cofre::default(), Transform::default()));
    for _ in 0..240 { app.update(); }
    let p = app.world().resource::<Partida>();
    let n = p.mejoras.len() + p.mejoras2.len();
    assert_eq!(n, 2, "una reliquia por jugador");
    assert!(p.mejoras.iter().all(|m| !p.mejoras2.contains(m)));
}

#[test]
fn la_partida_de_dos_termina() {
    let finales: Vec<_> = std::thread::scope(|s| {
        let hilos: Vec<_> = (1..=4).map(|semilla| s.spawn(move || {
            let mut app = juntos(true, semilla);
            for _ in 0..60 * 1200 {
                app.update();
                if app.world().resource::<Partida>().t_final.is_some() { break; }
            }
            let p = app.world().resource::<Partida>();
            (p.t_final.is_some(), p.victoria, p.oleada, p.bajas, p.tiempo)
        })).collect();
        hilos.into_iter().map(|h| h.join().unwrap()).collect()
    });
    println!("{finales:?}");
    assert!(finales.iter().all(|f| f.0 && f.2 >= 3), "{finales:?}");
}

#[test]
fn un_mando_es_para_el_segundo_y_dos_para_cada_uno() {
    for (mandos, pulsa, salta) in [(1, 0, 1), (2, 0, 0), (2, 1, 1)] {
        let mut app = duelo();
        let v: Vec<_> = (0..mandos).map(|_| app.world_mut().spawn(Gamepad::default()).id()).collect();
        app.world_mut().get_mut::<Gamepad>(v[pulsa]).unwrap().digital_mut().press(GamepadButton::South);
        app.update();
        assert!([0, 1].iter().all(|j| heroe(&mut app, *j).en_aire() == (*j == salta)), "{mandos} mandos, pulsa el {pulsa}");
    }
}

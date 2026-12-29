//! Salto, carrera y golpes aéreos.

use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;
use duelo3d::{actor::*, compas::*, datos::*, partida::*};
use std::time::Duration;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, Reglas))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)))
        .add_systems(First, |t: Res<Time>, mut c: ResMut<Compas>| {
            (c.fuente, c.periodo) = (Fuente::Propia, 0.5);
            c.pos += t.delta_secs_f64() * 2.0;
        });
    app.world_mut().resource_mut::<Partida>().espera = 1e6;
    app.world_mut().resource_mut::<NextState<Pantalla>>().set(Pantalla::Juego);
    app.update();
    app
}

fn poner(app: &mut App, clase: Clase, bando: Bando, z: f32) -> Entity {
    let mut a = Actor::new(clase, bando);
    a.estado = Estado::Libre;
    a.giro = if bando == Bando::Heroe { std::f32::consts::PI } else { 0.0 };
    let e = app.world_mut().spawn((a, Transform::from_xyz(0.0, 0.0, z), Visibility::default())).id();
    if bando == Bando::Heroe {
        app.world_mut().entity_mut(e).insert(Jugador);
    }
    e
}

fn a(app: &App, e: Entity) -> &Actor {
    app.world().get::<Actor>(e).unwrap()
}

fn ordenar(app: &mut App, e: Entity, accion: Accion) {
    app.world_mut().get_mut::<Actor>(e).unwrap().intencion.accion = Some(accion);
}

#[test]
fn salta_vuelve_al_suelo_y_no_toca_la_racha() {
    let mut app = app();
    let h = poner(&mut app, Clase::Caballero, Bando::Heroe, 0.0);
    ordenar(&mut app, h, Accion::Saltar);
    let (mut alto, mut n) = (0.0f32, 0);
    app.update();
    while a(&app, h).en_aire() {
        alto = alto.max(a(&app, h).alto);
        n += 1;
        app.update();
    }
    assert!((1.4..2.3).contains(&alto) && (35..60).contains(&n), "{alto} m en {n} cuadros");
    let c = app.world().resource::<Compas>();
    assert_eq!((c.fallos, c.juicio), (0, None));
    assert_eq!(app.world().get::<Transform>(h).unwrap().translation.y, 0.0);
}

#[test]
fn corre_y_responde_al_momento() {
    let mut app = app();
    let h = poner(&mut app, Clase::Caballero, Bando::Heroe, 0.0);
    let mover = |app: &mut App, n| {
        for _ in 0..n {
            app.world_mut().get_mut::<Actor>(h).unwrap().intencion.mover = Vec2::X;
            app.update();
        }
    };
    mover(&mut app, 8);
    assert!(a(&app, h).vel.x > 7.0, "a los 0.13 s va a {}", a(&app, h).vel.x);
    // Atacar no lo clava en el sitio.
    ordenar(&mut app, h, Accion::Ligero);
    mover(&mut app, 6);
    assert!(a(&app, h).vel.x > 2.5, "atacando va a {}", a(&app, h).vel.x);
}

#[test]
fn se_saltan_las_ondas_enemigas() {
    for salta in [true, false] {
        let mut app = app();
        let h = poner(&mut app, Clase::Caballero, Bando::Heroe, 0.0);
        let e = poner(&mut app, Clase::Rey, Bando::Enemigo, -2.5);
        let fuerte = &Clase::Rey.ficha().fuerte;
        assert_eq!(fuerte.efecto, Efecto::Onda);
        ordenar(&mut app, e, Accion::Fuerte);
        for _ in 0..240 {
            if let Estado::Ataque { atq, .. } = a(&app, e).estado {
                let falta = (atq.desde - a(&app, e).t) / atq.vel / a(&app, e).tempo;
                if salta && (0.0..0.2).contains(&falta) && !a(&app, h).en_aire() {
                    ordenar(&mut app, h, Accion::Saltar);
                }
            }
            app.update();
        }
        assert_eq!(a(&app, h).vida == a(&app, h).vida_max, salta);
        assert_eq!(app.world().resource::<Compas>().racha > 0, salta, "saltarla premia");
    }
}

#[test]
fn con_tres_cargas_el_fuerte_levanta_y_se_puede_rematar_en_el_aire() {
    let mut app = app();
    let h = poner(&mut app, Clase::Caballero, Bando::Heroe, 0.0);
    let e = poner(&mut app, Clase::Esbirro, Bando::Enemigo, -2.0);
    app.world_mut().get_mut::<Actor>(e).unwrap().vida = 5000.0;
    app.world_mut().resource_mut::<Compas>().cargas = CARGAS_MAX;
    while app.world().resource::<Compas>().error().abs() > 0.01 {
        app.update();
    }
    ordenar(&mut app, h, Accion::Fuerte);
    let mut alto = 0.0f32;
    for _ in 0..60 {
        app.update();
        alto = alto.max(a(&app, e).alto);
    }
    assert!(alto > 1.2, "sube {alto}");
    for _ in 0..90 {
        app.update();
    }
    assert!(!a(&app, e).en_aire());
}

#[test]
fn el_fuerte_en_el_aire_cae_en_picado() {
    for clase in HEROES {
        let mut app = app();
        let h = poner(&mut app, clase, Bando::Heroe, 0.0);
        // Detrás: solo lo alcanza la onda.
        let e = poner(&mut app, Clase::Guerrero, Bando::Enemigo, 2.5);
        ordenar(&mut app, h, Accion::Saltar);
        for _ in 0..14 {
            app.update();
        }
        ordenar(&mut app, h, Accion::Fuerte);
        for _ in 0..45 {
            app.update();
        }
        assert!(!a(&app, h).en_aire() && a(&app, e).vida < a(&app, e).vida_max, "{clase:?}");
    }
}

#[test]
fn el_doble_salto_sube_mas_y_gira_y_no_hay_tercero() {
    let mut app = app();
    let h = poner(&mut app, Clase::Luchador, Bando::Heroe, 0.0);
    let (mut alto, mut n) = (0.0f32, 0);
    ordenar(&mut app, h, Accion::Saltar);
    app.update();
    while a(&app, h).en_aire() {
        if n == 18 {
            app.world_mut().get_mut::<Actor>(h).unwrap().intencion.mover = Vec2::X;
            ordenar(&mut app, h, Accion::Saltar);
        } else if n == 30 {
            assert!(a(&app, h).saltos == 2 && a(&app, h).vel.x > 6.0, "gira en el aire: {}", a(&app, h).vel);
            ordenar(&mut app, h, Accion::Saltar);
        }
        alto = alto.max(a(&app, h).alto);
        n += 1;
        app.update();
    }
    assert!((2.8..4.2).contains(&alto) && n < 100, "{alto} m en {n} cuadros");
    assert_eq!(a(&app, h).saltos, 0);
}

#[test]
fn soltar_pronto_el_salto_sube_menos() {
    let subida = |corta| {
        let mut app = app();
        let h = poner(&mut app, Clase::Luchador, Bando::Heroe, 0.0);
        ordenar(&mut app, h, Accion::Saltar);
        let mut alto = 0.0f32;
        for i in 0..60 {
            app.world_mut().get_mut::<Actor>(h).unwrap().intencion.corta_salto = corta && i > 4;
            app.update();
            alto = alto.max(a(&app, h).alto);
        }
        alto
    };
    assert!(subida(true) < subida(false) * 0.75);
}

#[test]
fn deslizarse_es_mas_rapido_que_correr_y_el_salto_conserva_el_impulso() {
    let avance = |deslizar: bool| {
        let mut app = app();
        let h = poner(&mut app, Clase::Luchador, Bando::Heroe, 0.0);
        app.world_mut().get_mut::<Transform>(h).unwrap().translation.x = -12.0;
        for i in 0..75 {
            app.world_mut().get_mut::<Actor>(h).unwrap().intencion.mover = Vec2::X;
            match i {
                10 if deslizar => ordenar(&mut app, h, Accion::Deslizar),
                30 => ordenar(&mut app, h, Accion::Saltar),
                _ => {}
            }
            app.update();
            if deslizar && i == 20 {
                assert!(matches!(a(&app, h).estado, Estado::Deslizar { .. }));
            }
        }
        let c = app.world().resource::<Compas>();
        assert_eq!((c.fallos, c.juicio), (0, None), "moverse no se juzga");
        app.world().get::<Transform>(h).unwrap().translation.x
    };
    let (corre, desliza) = (avance(false), avance(true));
    assert!(desliza > corre + 2.0, "{corre} y {desliza}");
}

#[test]
fn los_proyectiles_pasan_por_encima_al_deslizarse() {
    for desliza in [true, false] {
        let mut app = app();
        let h = poner(&mut app, Clase::Luchador, Bando::Heroe, 0.0);
        let e = poner(&mut app, Clase::Hechicero, Bando::Enemigo, -6.0);
        app.world_mut().spawn((
            Proyectil { nota: None, forma: Forma::Bola, elemento: None, golpeados: Vec::new(), bando: Bando::Enemigo, dueno: e, vel: Vec3::Z * 10.0, dano: 10.0, empuje: 1.0, radio: 0.4, vida: 2.0, color: [1.0; 3] },
            Transform::from_xyz(0.0, 1.15, -4.0),
        ));
        if desliza {
            ordenar(&mut app, h, Accion::Deslizar);
        }
        for _ in 0..40 {
            app.update();
        }
        assert_eq!(a(&app, h).vida == a(&app, h).vida_max, desliza);
    }
}

#[test]
fn la_barrida_levanta_y_se_sigue_en_el_aire() {
    let mut app = app();
    let h = poner(&mut app, Clase::Luchador, Bando::Heroe, 0.0);
    let e = poner(&mut app, Clase::Esbirro, Bando::Enemigo, -4.0);
    app.world_mut().get_mut::<Actor>(e).unwrap().vida = 5000.0;
    ordenar(&mut app, h, Accion::Deslizar);
    let mut alto = 0.0f32;
    for i in 0..60 {
        if i == 14 {
            ordenar(&mut app, h, Accion::Ligero);
        }
        app.update();
        alto = alto.max(a(&app, e).alto);
    }
    assert!(alto > 1.2, "sube {alto}");
}

#[test]
fn el_luchador_pega_a_puno_y_da_patadas_en_el_aire() {
    let mut app = app();
    let h = poner(&mut app, Clase::Luchador, Bando::Heroe, 0.0);
    let e = poner(&mut app, Clase::Rey, Bando::Enemigo, -2.0);
    app.world_mut().get_mut::<Actor>(e).unwrap().vida = 5000.0;
    let anim = |app: &App| if let Estado::Ataque { atq, .. } = a(app, h).estado { atq.anim } else { "" };
    let mut vistos = Vec::new();
    for i in 0..160 {
        if i % 6 == 0 {
            ordenar(&mut app, h, Accion::Ligero);
        }
        app.update();
        if !anim(&app).is_empty() && vistos.last() != Some(&anim(&app)) {
            vistos.push(anim(&app));
        }
    }
    assert!(vistos.starts_with(&["Jab", "Cruzado", "Gancho", "Giratoria"]), "{vistos:?}");
    for _ in 0..60 {
        app.update();
    }
    ordenar(&mut app, h, Accion::Saltar);
    for _ in 0..10 {
        app.update();
    }
    ordenar(&mut app, h, Accion::Ligero);
    app.update();
    assert_eq!(anim(&app), "Voladora");
}

//! Reglas del combate a ritmo, con un compás que avanza a mano.

use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;
use duelo3d::actor::*;
use duelo3d::compas::*;
use duelo3d::datos::*;
use duelo3d::partida::*;
use std::time::Duration;

const PPM: f64 = 120.0;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, Reglas))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)))
        .add_systems(First, |t: Res<Time>, mut c: ResMut<Compas>| {
            c.fuente = Fuente::Externa;
            c.periodo = (60.0 / PPM) as f32;
            // Tramo suave: ninguna nota dorada cae a contratiempo.
            c.energia = 0.2;
            c.pos += t.delta_secs_f64() * PPM / 60.0;
        });
    // Sin oleadas: solo están los actores que ponga cada prueba.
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

/// Avanza hasta `desfase` segundos después del siguiente tiempo y pulsa.
fn tocar(app: &mut App, e: Entity, accion: Accion, desfase: f64) {
    let meta = app.world().resource::<Compas>().pos.round() + 1.0 + desfase * PPM / 60.0;
    while app.world().resource::<Compas>().pos < meta - 1.0 / 30.0 {
        app.update();
    }
    app.world_mut().get_mut::<Actor>(e).unwrap().intencion.accion = Some(accion);
    app.update();
}

fn compas(app: &App) -> &Compas {
    app.world().resource::<Compas>()
}

/// Enemigo que aguanta todo y no se aparta.
fn muneco(app: &mut App, z: f32) -> Entity {
    let e = poner(app, Clase::Rey, Bando::Enemigo, z);
    let mut a = app.world_mut().get_mut::<Actor>(e).unwrap();
    (a.vida, a.vida_max) = (1e6, 1e6);
    e
}

#[test]
fn acertar_a_ritmo_sube_la_racha_y_pegar_al_aire_no() {
    for hay in [true, false] {
        let mut app = app();
        let h = poner(&mut app, Clase::Caballero, Bando::Heroe, 0.0);
        if hay {
            muneco(&mut app, -2.4);
        }
        for _ in 0..10 {
            app.world_mut().get_mut::<Transform>(h).unwrap().translation = Vec3::ZERO;
            tocar(&mut app, h, Accion::Ligero, 0.0);
            assert_eq!(compas(&app).juicio.unwrap().0, Juicio::Perfecto);
        }
        let racha = compas(&app).racha;
        assert!(if hay { racha >= 9 } else { racha == 0 }, "con enemigo {hay}: {racha}");
        if hay {
            tocar(&mut app, h, Accion::Ligero, 0.085);
            assert_eq!(compas(&app).juicio.unwrap().0, Juicio::Bien);
            for _ in 0..10 {
                app.update();
            }
            let antes = compas(&app).racha;
            assert!(antes > racha);
            app.world_mut().get_mut::<Actor>(h).unwrap().intencion.accion = Some(Accion::Ligero);
            app.update();
            assert_eq!(compas(&app).juicio.unwrap().0, Juicio::Fuera);
            assert_eq!(compas(&app).racha, antes - 1);
        }
    }
}

#[test]
fn la_pausa_no_quita_racha() {
    let mut app = app();
    let h = poner(&mut app, Clase::Caballero, Bando::Heroe, 0.0);
    muneco(&mut app, -2.4);
    for _ in 0..12 {
        app.world_mut().get_mut::<Transform>(h).unwrap().translation = Vec3::ZERO;
        tocar(&mut app, h, Accion::Ligero, 0.0);
    }
    for _ in 0..20 {
        app.update();
    }
    let antes = compas(&app).racha;
    assert!(antes >= 11);
    app.world_mut().resource_mut::<NextState<Pantalla>>().set(Pantalla::Pausa);
    for _ in 0..60 * 20 {
        app.update();
    }
    app.world_mut().resource_mut::<NextState<Pantalla>>().set(Pantalla::Juego);
    for _ in 0..30 {
        app.update();
    }
    assert_eq!(compas(&app).racha, antes);
}

#[test]
fn el_picaro_toca_dos_golpes_por_tiempo() {
    for (clase, cabe) in [(Clase::Picaro, true), (Clase::Barbaro, false)] {
        let mut app = app();
        let h = poner(&mut app, clase, Bando::Heroe, 0.0);
        app.update();
        // Una casilla intermedia sin nota dorada.
        while {
            let c = compas(&app);
            let casilla = (c.pos * 2.0).round() as i64;
            (c.pos * 2.0 - casilla as f64).abs() > 0.05 || casilla % 2 == 0 || c.dorada(casilla)
        } {
            app.update();
        }
        app.world_mut().get_mut::<Actor>(h).unwrap().intencion.accion = Some(Accion::Ligero);
        app.update();
        assert_eq!(compas(&app).juicio.unwrap().0 != Juicio::Fuera, cabe, "{clase:?}");
    }
}

#[test]
fn las_notas_doradas_dan_mas() {
    let mut app = app();
    let h = poner(&mut app, Clase::Caballero, Bando::Heroe, 0.0);
    let (mut con, mut sin) = (0.0f32, 0.0f32);
    for _ in 0..24 {
        let siguiente = compas(&app).pos.round() as i64 + 1;
        tocar(&mut app, h, Accion::Ligero, 0.0);
        let x = app.world().get::<Actor>(h).unwrap().ritmo_x;
        if compas(&app).dorada(siguiente * 2) { con = con.max(x) } else { sin = sin.max(x) }
    }
    assert!(sin > 0.0 && con > sin * 1.4, "{con} {sin}");
}

#[test]
fn los_proyectiles_llegan_a_tiempo() {
    for (clase, bando, z) in [(Clase::Maga, Bando::Heroe, -8.0), (Clase::Hechicero, Bando::Enemigo, 8.0)] {
        let mut app = app();
        let otro = if bando == Bando::Heroe { Bando::Enemigo } else { Bando::Heroe };
        let quien = poner(&mut app, clase, bando, 0.0);
        let blanco = poner(&mut app, if bando == Bando::Heroe { Clase::Guerrero } else { Clase::Caballero }, otro, z);
        app.world_mut().get_mut::<Actor>(quien).unwrap().intencion.apuntar = Some(Vec3::new(0.0, 0.0, z));
        tocar(&mut app, quien, Accion::Ligero, 0.0);
        while app.world().get::<Actor>(blanco).unwrap().vida == app.world().get::<Actor>(blanco).unwrap().vida_max {
            app.update();
        }
        let x = compas(&app).pos * 2.0;
        assert!((x - x.round()).abs() * 0.25 < 0.07, "{clase:?} llega a {:.2} tiempos", x / 2.0);
    }
}

#[test]
fn una_parada_del_jugador_cuenta_para_el_ritmo() {
    let mut app = app();
    let h = poner(&mut app, Clase::Caballero, Bando::Heroe, 0.0);
    let e = poner(&mut app, Clase::Esbirro, Bando::Enemigo, -2.0);
    app.world_mut().get_mut::<Actor>(h).unwrap().intencion.bloquear = true;
    app.update();
    app.world_mut().write_message(Dano { nota: None, victima: h, atacante: e, cantidad: 9.0, origen: Vec3::new(0.0, 0.0, -2.0), empuje: 4.0, cuerpo_a_cuerpo: true, lanza: false, directo: true, elemento: None });
    app.update();
    app.update();
    assert_eq!((compas(&app).racha, compas(&app).cargas), (2, 1));
}

#[test]
fn se_elige_mejora_y_cambia_la_sala() {
    let mut app = app();
    let mut p = app.world_mut().resource_mut::<Partida>();
    (p.oleada, p.en_pelea) = (5, true);
    let h = poner(&mut app, Clase::Caballero, Bando::Heroe, 0.0);
    for _ in 0..200 {
        app.update();
    }
    let p = app.world().resource::<Partida>();
    assert!(p.oferta.is_some() && p.oleada == 5 && p.sala == 1, "la oleada espera a la elección");
    let m = p.oferta.unwrap()[2];
    app.world_mut().resource_mut::<Partida>().elige = Some(2);
    for _ in 0..200 {
        app.update();
    }
    let p = app.world().resource::<Partida>();
    assert_eq!((p.mejoras.clone(), p.oleada), (vec![m], 6));
    let _ = h;
}

#[test]
fn el_golpe_cae_donde_se_pulsa() {
    for clase in HEROES {
        for (accion, meta) in [(Accion::Ligero, 0.0), (Accion::Fuerte, 0.25)] {
            for desfase in [-0.05, 0.0, 0.03] {
                let mut app = app();
                let h = poner(&mut app, clase, Bando::Heroe, 0.0);
                for _ in 0..3 {
                    tocar(&mut app, h, accion, desfase);
                    let tiempo = compas(&app).pos.round();
                    loop {
                        let a = app.world().get::<Actor>(h).unwrap();
                        if matches!(a.estado, Estado::Ataque { atq, .. } if a.t >= atq.desde) {
                            break;
                        }
                        app.update();
                    }
                    let cae = (compas(&app).pos - tiempo) * 60.0 / PPM - meta;
                    assert!((-0.02..0.13).contains(&cae), "{clase:?} {accion:?} {desfase}: cae a {cae:.3} s");
                }
            }
        }
    }
}

#[test]
fn a_ritmo_el_golpe_alcanza_a_quien_esta_cerca() {
    let mut app = app();
    let h = poner(&mut app, Clase::Caballero, Bando::Heroe, 0.0);
    let e = poner(&mut app, Clase::Guerrero, Bando::Enemigo, -4.5);
    app.world_mut().get_mut::<Actor>(h).unwrap().intencion.apuntar = Some(Vec3::new(0.0, 0.0, -4.5));
    tocar(&mut app, h, Accion::Ligero, 0.0);
    for _ in 0..15 {
        app.update();
    }
    let e = app.world().get::<Actor>(e).unwrap();
    assert!(e.vida < e.vida_max);
}

#[test]
fn cabe_un_golpe_por_tiempo() {
    for clase in HEROES {
        let mut app = app();
        let h = poner(&mut app, clase, Bando::Heroe, 0.0);
        let mut series = Vec::new();
        for _ in 0..6 {
            tocar(&mut app, h, Accion::Ligero, 0.0);
            for _ in 0..12 {
                app.update();
            }
            series.push(app.world().get::<Actor>(h).unwrap().serie);
        }
        assert!(series.windows(2).all(|w| w[1] > w[0]), "{clase:?}: {series:?}");
    }
}

#[test]
fn aporrear_no_da_racha() {
    let mut app = app();
    let h = poner(&mut app, Clase::Picaro, Bando::Heroe, 0.0);
    for i in 0..400 {
        if i % 5 == 0 {
            app.world_mut().get_mut::<Actor>(h).unwrap().intencion.accion = Some(Accion::Ligero);
        }
        app.update();
    }
    assert!(compas(&app).racha_max <= 1, "{}", compas(&app).racha_max);
}

#[test]
fn los_tres_remates_funcionan() {
    for (remate, _, notas) in REMATES {
        let mut app = app();
        let h = poner(&mut app, Clase::Caballero, Bando::Heroe, 0.0);
        // Detrás: solo le alcanza el remate.
        let e = poner(&mut app, Clase::Guerrero, Bando::Enemigo, 3.2);
        // Delante, para que los golpes de la secuencia acierten.
        muneco(&mut app, -2.6);
        app.world_mut().get_mut::<Actor>(h).unwrap().vida = 50.0;
        for n in notas {
            app.world_mut().get_mut::<Transform>(h).unwrap().translation = Vec3::ZERO;
            tocar(&mut app, h, n, 0.0);
        }
        for _ in 0..150 {
            // El golpe de escudo lo aleja varios metros.
            app.world_mut().get_mut::<Transform>(h).unwrap().translation = Vec3::ZERO;
            app.update();
        }
        let (h, e) = (app.world().get::<Actor>(h).unwrap(), app.world().get::<Actor>(e).unwrap());
        match remate {
            Remate::Armonia => assert!(h.vida > 60.0),
            _ => assert!(e.vida < e.vida_max, "{remate:?} no alcanza"),
        }
    }
}

#[test]
fn los_golpes_enemigos_caen_a_tiempo() {
    for retraso in 0..30 {
        let mut app = app();
        for _ in 0..retraso {
            app.update();
        }
        let e = poner(&mut app, Clase::Guerrero, Bando::Enemigo, 0.0);
        app.world_mut().get_mut::<Actor>(e).unwrap().intencion.accion = Some(Accion::Ligero);
        loop {
            app.update();
            let a = app.world().get::<Actor>(e).unwrap();
            let Estado::Ataque { atq, .. } = a.estado else { panic!("no ataca") };
            if a.t >= atq.desde {
                break;
            }
        }
        assert!(compas(&app).error().abs() < 0.035, "retraso {retraso}: {}", compas(&app).error());
    }
}

#[test]
fn el_piloto_automatico_toca_a_ritmo_y_termina() {
    std::thread::scope(|s| {
        for heroe in HEROES {
            s.spawn(move || {
                let mut app = app();
                let mut p = app.world_mut().resource_mut::<Partida>();
                (p.heroe, p.automatico) = (heroe, true);
                app.world_mut().run_system_cached(empezar).unwrap();
                for _ in 0..60 * 600 {
                    app.update();
                    if app.world().resource::<Partida>().t_final.is_some() {
                        break;
                    }
                }
                let p = app.world().resource::<Partida>();
                println!("{heroe:?}: gana {} oleada {} en {:.0} s, racha máx. {}", p.victoria, p.oleada, p.tiempo, compas(&app).racha_max);
                assert!(p.t_final.is_some());
                assert!(compas(&app).racha_max >= 8);
            });
        }
    });
}

#[test]
fn los_enemigos_salen_de_uno_en_uno_y_a_tiempo() {
    let mut app = app();
    poner(&mut app, Clase::Caballero, Bando::Heroe, 0.0);
    app.world_mut().resource_mut::<Partida>().espera = 0.3;
    let (mut vistos, mut salidas, mut listos) = (0, Vec::new(), 0);
    for _ in 0..60 * 5 {
        app.update();
        let mut q = app.world_mut().query::<&Actor>();
        let enemigos: Vec<bool> = q.iter(app.world()).filter(|a| a.bando == Bando::Enemigo).map(|a| a.estado != Estado::Aparecer).collect();
        let error = compas(&app).error().abs();
        if enemigos.len() > vistos {
            assert_eq!(enemigos.len(), vistos + 1);
            assert!(error < 0.035, "sale a {error}");
            salidas.push(compas(&app).pos.round());
            vistos += 1;
        }
        let n = enemigos.iter().filter(|x| **x).count();
        if n > listos {
            assert!(error < 0.035, "termina de salir a {error}");
            listos = n;
        }
    }
    assert_eq!((vistos, listos), (3, 3));
    assert!(salidas.windows(2).all(|w| w[1] - w[0] == 1.0), "{salidas:?}");
}

#[test]
fn rematar_a_ritmo_hace_estallar_en_el_tiempo_siguiente() {
    for (desfase, estalla) in [(0.0, true), (0.25, false)] {
        let mut app = app();
        let h = poner(&mut app, Clase::Caballero, Bando::Heroe, 0.0);
        let victima = poner(&mut app, Clase::Esbirro, Bando::Enemigo, -2.0);
        // Fuera del alcance de la espada, pero junto a la víctima.
        let otro = poner(&mut app, Clase::Guerrero, Bando::Enemigo, -5.2);
        app.world_mut().get_mut::<Actor>(victima).unwrap().vida = 1.0;
        tocar(&mut app, h, Accion::Ligero, desfase);
        while app.world().get::<Actor>(victima).unwrap().vivo() {
            app.update();
        }
        let muere = compas(&app).pos.round();
        let mut cuando = None;
        for _ in 0..60 {
            app.update();
            let o = app.world().get::<Actor>(otro).unwrap();
            if cuando.is_none() && o.vida < o.vida_max {
                cuando = Some(compas(&app).pos);
            }
        }
        assert_eq!(cuando.is_some(), estalla, "desfase {desfase}");
        if let Some(c) = cuando {
            assert!((c - muere - 1.0).abs() < 0.1, "estalla {} tiempos después", c - muere);
        }
    }
}

#[test]
fn los_enemigos_avanzan_con_el_compas_sin_ser_mas_rapidos() {
    let mut app = app();
    let e = poner(&mut app, Clase::Esbirro, Bando::Enemigo, -10.0);
    let (mut min, mut max) = (f32::MAX, 0.0f32);
    for i in 0..60 * 5 {
        app.world_mut().get_mut::<Actor>(e).unwrap().intencion.mover = Vec2::Y;
        app.update();
        if i > 60 {
            let v = app.world().get::<Actor>(e).unwrap().vel.length();
            (min, max) = (min.min(v), max.max(v));
        }
    }
    let media = (app.world().get::<Transform>(e).unwrap().translation.z + 10.0) / 5.0;
    let normal = Clase::Esbirro.ficha().velocidad;
    assert!((media / normal - 1.0).abs() < 0.08, "media {media} frente a {normal}");
    assert!(max > min * 2.0, "no se nota el paso: {min} a {max}");
}

#[test]
fn un_golpe_tardio_no_cobra_el_perfecto_que_fallo() {
    let mut app = app();
    let h = poner(&mut app, Clase::Caballero, Bando::Heroe, 0.0);
    tocar(&mut app, h, Accion::Ligero, 0.0);
    for _ in 0..18 { app.update(); }
    let e = muneco(&mut app, -1.8);
    let antes = app.world().get::<Actor>(e).unwrap().vida;
    tocar(&mut app, h, Accion::Ligero, 0.17);
    assert_eq!(compas(&app).juicio.unwrap().0, Juicio::Fuera);
    for _ in 0..26 { app.update(); }
    assert!(app.world().get::<Actor>(e).unwrap().vida < antes);
    assert_eq!(compas(&app).puntos, 0);
    assert_eq!(compas(&app).racha, 0);
}

#[test]
fn dos_victimas_del_mismo_tajo_solo_dan_un_acierto() {
    let mut app = app();
    let h = poner(&mut app, Clase::Caballero, Bando::Heroe, 0.0);
    let blancos = [muneco(&mut app, -2.1), muneco(&mut app, -2.1)];
    for (e, x) in blancos.into_iter().zip([-0.9, 0.9]) {
        app.world_mut().get_mut::<Transform>(e).unwrap().translation.x = x;
    }
    tocar(&mut app, h, Accion::Ligero, 0.0);
    for _ in 0..14 { app.update(); }
    for e in blancos {
        let a = app.world().get::<Actor>(e).unwrap();
        assert!(a.vida < a.vida_max);
    }
    assert_eq!((compas(&app).puntos, compas(&app).racha), (100, 1));
}

#[test]
fn un_proyectil_conserva_su_nota_al_pulsar_de_nuevo() {
    let mut app = app();
    let h = poner(&mut app, Clase::Maga, Bando::Heroe, 0.0);
    let e = muneco(&mut app, -11.0);
    app.world_mut().get_mut::<Actor>(h).unwrap().intencion.apuntar = Some(Vec3::NEG_Z * 11.0);
    tocar(&mut app, h, Accion::Ligero, 0.0);
    for _ in 0..10 { app.update(); }
    assert_eq!(compas(&app).puntos, 0);
    app.world_mut().get_mut::<Actor>(h).unwrap().intencion.accion = Some(Accion::Ligero);
    for _ in 0..60 { app.update(); }
    assert!(app.world().get::<Actor>(e).unwrap().vida < 1e6);
    assert_eq!(compas(&app).puntos, 100);
    assert_eq!(compas(&app).tarde, 1);
}

#[test]
fn pulsar_antes_del_impacto_no_cambia_el_golpe_en_curso() {
    let mut app = app();
    let h = poner(&mut app, Clase::Caballero, Bando::Heroe, 0.0);
    app.world_mut().resource_mut::<Compas>().cargas = CARGAS_MAX;
    tocar(&mut app, h, Accion::Fuerte, 0.0);
    let antes = app.world().get::<Actor>(h).unwrap().ritmo_x;
    app.world_mut().get_mut::<Actor>(h).unwrap().intencion.accion = Some(Accion::Ligero);
    app.update();
    let a = app.world().get::<Actor>(h).unwrap();
    assert!(a.a_ritmo && a.lanza);
    assert_eq!(a.ritmo_x, antes);
    assert_eq!(compas(&app).repetidos(), 1);
}

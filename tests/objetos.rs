//! Acrobacias, cofres, reliquias, armas, parry y consumibles.

use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;
use duelo3d::{actor::*, azar::Azar, compas::Compas, datos::*, objetos::*, partida::*};
use std::time::Duration;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, Reglas)).insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
    app.world_mut().resource_mut::<Partida>().espera = 1e6;
    app.world_mut().resource_mut::<NextState<Pantalla>>().set(Pantalla::Juego);
    app.update();
    app
}

fn poner(app: &mut App, clase: Clase, pos: Vec3) -> Entity {
    let heroe = !clase.es_esqueleto();
    let mut a = Actor::new(clase, if heroe { Bando::Heroe } else { Bando::Enemigo });
    a.estado = Estado::Libre;
    a.giro = if heroe { std::f32::consts::PI } else { 0.0 };
    if !heroe {
        (a.vida, a.vida_max) = (5000.0, 5000.0);
    }
    let e = app.world_mut().spawn((a, Transform::from_translation(pos), Visibility::default())).id();
    if heroe {
        app.world_mut().entity_mut(e).insert(Jugador);
    }
    e
}

fn a(app: &App, e: Entity) -> &Actor {
    app.world().get::<Actor>(e).unwrap()
}

fn a_mut(app: &mut App, e: Entity) -> Mut<'_, Actor> {
    app.world_mut().get_mut::<Actor>(e).unwrap()
}

fn pasar(app: &mut App, n: usize) {
    for _ in 0..n {
        app.update();
    }
}

fn dar(app: &mut App, h: Entity, m: Mejora) {
    app.world_mut().resource_scope(|w, mut c: Mut<Compas>| m.aplicar(&mut w.get_mut::<Actor>(h).unwrap(), &mut c));
}

fn dano(app: &App, e: Entity) -> f32 {
    a(app, e).vida_max - a(app, e).vida
}

#[test]
fn se_impulsa_en_la_pared_sin_trepar_para_siempre() {
    let mut app = app();
    let h = poner(&mut app, Clase::Luchador, Vec3::new(ARENA - 0.6, 0.0, 0.0));
    a_mut(&mut app, h).intencion.accion = Some(Accion::Saltar);
    pasar(&mut app, 14);
    a_mut(&mut app, h).intencion.accion = Some(Accion::Saltar);
    app.update();
    assert!(a(&app, h).vel.x < -6.0 && a(&app, h).saltos == 1, "sale despedido: {:?}", a(&app, h).vel);
    // Insistiendo contra la pared acaba cayendo.
    let mut n = 0;
    while a(&app, h).en_aire() && n < 900 {
        let mut x = a_mut(&mut app, h);
        x.intencion.mover = Vec2::X;
        if n % 12 == 0 {
            x.intencion.accion = Some(Accion::Saltar);
        }
        app.update();
        n += 1;
    }
    assert!(n < 400, "sigue en el aire tras {n} cuadros");
}

#[test]
fn cae_sobre_un_enemigo_y_rebota() {
    let mut app = app();
    let h = poner(&mut app, Clase::Luchador, Vec3::ZERO);
    let e = poner(&mut app, Clase::Esbirro, Vec3::new(0.0, 0.0, -0.2));
    app.world_mut().get_mut::<Transform>(h).unwrap().translation.y = 3.0;
    let mut x = a_mut(&mut app, h);
    (x.alto, x.vy, x.saltos) = (3.0, -1.0, 2);
    let mut rebota = false;
    for _ in 0..40 {
        app.update();
        rebota |= a(&app, h).vy > 8.0;
    }
    assert!(rebota && dano(&app, e) > 5.0);
}

#[test]
fn la_voltereta_depende_de_hacia_donde_se_salta() {
    for (mover, clip) in [(Vec2::new(0.0, -1.0), "Mortal"), (Vec2::new(0.0, 1.0), "MortalAtras"), (Vec2::new(-1.0, 0.0), "RuedaIzq"), (Vec2::new(1.0, 0.0), "RuedaDer")] {
        let mut app = app();
        let h = poner(&mut app, Clase::Luchador, Vec3::ZERO);
        a_mut(&mut app, h).intencion.mirar = Some(Vec3::new(0.0, 0.0, -9.0));
        a_mut(&mut app, h).intencion.accion = Some(Accion::Saltar);
        pasar(&mut app, 10);
        let mut x = a_mut(&mut app, h);
        x.intencion.mover = mover;
        x.intencion.accion = Some(Accion::Saltar);
        app.update();
        assert_eq!(a(&app, h).pirueta.0, clip);
    }
}

#[test]
fn las_botas_dan_un_tercer_salto() {
    for (botas, esperados) in [(false, 2), (true, 3)] {
        let mut app = app();
        let h = poner(&mut app, Clase::Luchador, Vec3::ZERO);
        if botas {
            dar(&mut app, h, Mejora::Alas);
        }
        let mut max = 0;
        for i in 0..70 {
            if i % 16 == 0 && i < 60 {
                a_mut(&mut app, h).intencion.accion = Some(Accion::Saltar);
            }
            app.update();
            max = max.max(a(&app, h).saltos);
        }
        assert_eq!(max, esperados);
    }
}

#[test]
fn el_cofre_da_una_reliquia_nueva_y_se_recoge_al_acercarse() {
    let mut app = app();
    let h = poner(&mut app, Clase::Luchador, Vec3::ZERO);
    for n in 1..=8 {
        app.world_mut().spawn((Cofre::default(), Transform::from_xyz(1.2, 0.0, 0.0)));
        pasar(&mut app, 240);
        let p = app.world().resource::<Partida>();
        assert_eq!(p.mejoras.len(), n);
    }
    // Ocho cofres, ocho distintas: antes de repetir salen todas.
    let p = app.world().resource::<Partida>();
    assert!(Mejora::RELIQUIAS.iter().all(|m| p.mejoras.contains(m)));
    assert!(a(&app, h).dones.alas == 1 && a(&app, h).dones.fenix == 1);
}

#[test]
fn la_oleada_trae_un_cofre_lejos_de_las_columnas() {
    for semilla in 1..40 {
        let mut app = app();
        app.insert_resource(Azar::new(semilla));
        poner(&mut app, Clase::Luchador, Vec3::ZERO);
        app.world_mut().resource_mut::<Partida>().oleada = 1;
        pasar(&mut app, 5);
        let w = app.world_mut();
        let t = *w.query_filtered::<&Transform, With<Cofre>>().single(w).expect("un solo cofre");
        assert!(t.translation.length() > 5.0);
        assert!(SALAS[0].iter().all(|&(x, z, r)| Vec2::new(t.translation.x - x, t.translation.z - z).length() > r + 1.0));
    }
}

#[test]
fn los_consumibles_hacen_lo_suyo() {
    for que in [Que::Pocion, Que::Estrella, Que::Furia] {
        let mut app = app();
        let h = poner(&mut app, Clase::Luchador, Vec3::ZERO);
        a_mut(&mut app, h).vida = 40.0;
        app.world_mut().resource_scope(|w, mut az: Mut<Azar>| {
            tirar(&mut w.commands(), que, Vec3::X, &mut az);
            w.flush();
        });
        pasar(&mut app, 90);
        let x = a(&app, h);
        assert_eq!((x.vida > 60.0, x.energia > 40.0, x.dones.furia > 5.0), (que == Que::Pocion, que == Que::Estrella, que == Que::Furia));
    }
}

/// Pega `n` ligeros a un enemigo a dos metros y devuelve lo que le hizo.
fn pegar(m: Option<Mejora>, n: usize) -> (App, Entity, Entity) {
    let mut app = app();
    let h = poner(&mut app, Clase::Luchador, Vec3::ZERO);
    let e = poner(&mut app, Clase::Rey, Vec3::new(0.0, 0.0, -2.0));
    if let Some(m) = m {
        dar(&mut app, h, m);
    }
    for _ in 0..n {
        a_mut(&mut app, h).intencion.accion = Some(Accion::Ligero);
        pasar(&mut app, 30);
    }
    (app, h, e)
}

#[test]
fn el_fuego_quema_el_hielo_frena_y_el_anillo_lanza_rayos() {
    let base = |m, n| {
        let (mut app, _, e) = pegar(m, n);
        pasar(&mut app, 240);
        dano(&app, e)
    };
    assert!((14.0..17.0).contains(&(base(Some(Mejora::Fuego), 1) - base(None, 1))), "3 s de fuego");
    assert!(base(Some(Mejora::Trueno), 4) > base(None, 4) + 10.0);
    assert!((base(Some(Mejora::Trueno), 3) - base(None, 3)).abs() < 0.1, "el rayo es cada cuatro");
    let (app, _, e) = pegar(Some(Mejora::Hielo), 1);
    assert!(a(&app, e).frio > 1.0);
}

#[test]
fn la_capa_arrolla_y_la_pluma_corta() {
    for (m, accion) in [(Mejora::Cometa, Accion::Deslizar), (Mejora::Tornado, Accion::Esquivar)] {
        for lleva in [true, false] {
            let mut app = app();
            let h = poner(&mut app, Clase::Luchador, Vec3::ZERO);
            let e = poner(&mut app, Clase::Esbirro, Vec3::new(0.0, 0.0, -2.2));
            if lleva {
                dar(&mut app, h, m);
            }
            a_mut(&mut app, h).intencion.accion = Some(accion);
            pasar(&mut app, 40);
            assert_eq!(dano(&app, e) > 5.0, lleva, "{m:?}");
        }
    }
}

#[test]
fn el_escudo_para_un_golpe_y_el_fenix_levanta_una_vez() {
    let mut app = app();
    let h = poner(&mut app, Clase::Luchador, Vec3::ZERO);
    let e = poner(&mut app, Clase::Esbirro, Vec3::new(0.0, 0.0, -2.0));
    dar(&mut app, h, Mejora::Escudo);
    dar(&mut app, h, Mejora::Fenix);
    let golpe = |app: &mut App, cantidad| {
        app.world_mut().write_message(Dano { nota: None, victima: h, atacante: e, cantidad, origen: Vec3::NEG_Z, empuje: 1.0, cuerpo_a_cuerpo: false, lanza: false, directo: true, elemento: None });
        pasar(app, 40);
    };
    golpe(&mut app, 30.0);
    assert_eq!(a(&app, h).vida, a(&app, h).vida_max, "lo para el escudo");
    golpe(&mut app, 30.0);
    assert_eq!(a(&app, h).vida, a(&app, h).vida_max - 30.0, "aún se recarga");
    golpe(&mut app, 9999.0);
    assert!(a(&app, h).vivo() && a(&app, h).vida == a(&app, h).vida_max * 0.5);
    pasar(&mut app, 120);
    a_mut(&mut app, h).dones.t_escudo = 99.0;
    golpe(&mut app, 9999.0);
    assert!(!a(&app, h).vivo(), "solo una vez");
}

#[test]
fn no_se_queda_rebotando_sobre_el_mismo_enemigo() {
    let mut app = app();
    let h = poner(&mut app, Clase::Luchador, Vec3::ZERO);
    poner(&mut app, Clase::Esbirro, Vec3::new(0.0, 0.0, -0.2));
    let mut x = a_mut(&mut app, h);
    (x.alto, x.vy, x.saltos) = (3.0, -1.0, 2);
    pasar(&mut app, 300);
    assert!(!a(&app, h).en_aire());
}

fn armar(app: &mut App, h: Entity, arma: Arma) {
    a_mut(app, h).arma = Some((arma, arma.usos()));
}

#[test]
fn el_arma_se_recoge_se_gasta_y_se_rompe() {
    let mut app = app();
    let h = poner(&mut app, Clase::Luchador, Vec3::ZERO);
    for arma in [Arma::Espada, Arma::Hacha] {
        app.world_mut().resource_scope(|w, mut az: Mut<Azar>| {
            tirar(&mut w.commands(), Que::Arma(arma), Vec3::ZERO, &mut az);
            w.flush();
        });
        // Suben con impulso lateral: las pone a los pies.
        pasar(&mut app, 60);
        let mut q = app.world_mut().query::<(&Caido, &mut Transform)>();
        for (_, mut t) in q.iter_mut(app.world_mut()) {
            t.translation = Vec3::Y * 0.8;
        }
        pasar(&mut app, 40);
    }
    assert_eq!(a(&app, h).arma, Some((Arma::Espada, 26)), "con las manos llenas, la otra se queda en el suelo");
    let e = poner(&mut app, Clase::Rey, Vec3::new(0.0, 0.0, -2.0));
    a_mut(&mut app, h).arma = Some((Arma::Espada, 1));
    a_mut(&mut app, h).intencion.accion = Some(Accion::Ligero);
    pasar(&mut app, 30);
    assert!(dano(&app, e) > 0.0);
    assert!(a(&app, h).arma.is_none_or(|x| x.0 == Arma::Hacha), "se rompe con el último golpe");
}

#[test]
fn cada_arma_acaba_el_combo_con_su_elemento() {
    for arma in Arma::TODAS {
        let mut app = app();
        let h = poner(&mut app, Clase::Luchador, Vec3::ZERO);
        let e = poner(&mut app, Clase::Rey, Vec3::new(0.0, 0.0, -2.2));
        // Otro detrás, fuera del alcance del arma.
        let lejos = poner(&mut app, Clase::Rey, Vec3::new(0.0, 0.0, -5.2));
        armar(&mut app, h, arma);
        for _ in 0..arma.estilo().ligeros.len() {
            let mut x = a_mut(&mut app, h);
            x.intencion.accion = Some(Accion::Ligero);
            x.intencion.apuntar = Some(Vec3::new(0.0, 0.0, -2.2));
            pasar(&mut app, 38);
        }
        pasar(&mut app, 30);
        assert!(dano(&app, e) > 40.0, "{arma:?}: {}", dano(&app, e));
        if arma != Arma::Hacha {
            assert!(dano(&app, lejos) > 0.0 || arma == Arma::Baculo, "{arma:?} no llega al de detrás");
        }
        match arma {
            Arma::Hacha => assert!(a(&app, e).quema.0 > 0.0),
            Arma::Baculo => assert!(a(&app, e).frio > 0.0),
            _ => {}
        }
    }
}

#[test]
fn el_arma_lanzada_atraviesa_y_se_pierde() {
    let mut app = app();
    let h = poner(&mut app, Clase::Luchador, Vec3::ZERO);
    let filas = [-3.0, -6.0].map(|z| poner(&mut app, Clase::Rey, Vec3::new(0.0, 0.0, z)));
    armar(&mut app, h, Arma::Hacha);
    a_mut(&mut app, h).intencion.accion = Some(Accion::Lanzar);
    pasar(&mut app, 70);
    assert!(a(&app, h).arma.is_none());
    assert!(filas.iter().all(|e| dano(&app, *e) > 40.0));
}

#[test]
fn el_parry_aturde_y_el_contraataque_pega_doble_una_vez() {
    let golpe = |parry: bool| {
        let mut app = app();
        let h = poner(&mut app, Clase::Luchador, Vec3::ZERO);
        let e = poner(&mut app, Clase::Rey, Vec3::new(0.0, 0.0, -2.0));
        if parry {
            // A mitad de la preparación de un golpe: el parry lo corta.
            a_mut(&mut app, h).intencion.accion = Some(Accion::Ligero);
            pasar(&mut app, 3);
            let mut x = a_mut(&mut app, h);
            (x.intencion.bloquear, x.intencion.para) = (true, true);
            app.update();
            app.world_mut().write_message(Dano { nota: None, victima: h, atacante: e, cantidad: 30.0, origen: Vec3::NEG_Z, empuje: 1.0, cuerpo_a_cuerpo: true, lanza: false, directo: true, elemento: None });
            pasar(&mut app, 2);
            assert_eq!(a(&app, h).vida, a(&app, h).vida_max);
            assert!(matches!(a(&app, e).estado, Estado::Golpeado { .. }) && a(&app, h).contra > 0.0);
            let mut x = a_mut(&mut app, h);
            (x.intencion.bloquear, x.intencion.para) = (false, false);
            app.world_mut().get_mut::<Transform>(e).unwrap().translation = Vec3::new(0.0, 0.0, -2.0);
            a_mut(&mut app, e).vel = Vec3::ZERO;
        }
        a_mut(&mut app, h).intencion.accion = Some(Accion::Fuerte);
        pasar(&mut app, 40);
        assert!(a(&app, h).contra <= 0.0);
        dano(&app, e)
    };
    let (normal, contra) = (golpe(false), golpe(true));
    assert!((contra / normal - 2.0).abs() < 0.01, "{normal} y {contra}");
}

#[test]
fn el_parry_devuelve_los_proyectiles() {
    let mut app = app();
    let h = poner(&mut app, Clase::Luchador, Vec3::ZERO);
    let e = poner(&mut app, Clase::Hechicero, Vec3::new(0.0, 0.0, -8.0));
    a_mut(&mut app, e).intencion.accion = Some(Accion::Ligero);
    for _ in 0..200 {
        let mut x = a_mut(&mut app, h);
        x.intencion.bloquear = true;
        x.t = 0.0;
        app.update();
    }
    assert_eq!(a(&app, h).vida, a(&app, h).vida_max);
    assert!(dano(&app, e) > 20.0);
}

#[test]
fn el_ultimo_punetazo_suelta_el_elemento_de_las_reliquias() {
    let ultimo = |m| {
        let (app, _, e) = pegar(m, 4);
        (dano(&app, e), a(&app, e).frio)
    };
    let (base, _) = ultimo(None);
    let (hielo, frio) = ultimo(Some(Mejora::Hielo));
    assert!(hielo > 40.0 && base > 40.0 && frio > 2.0, "{base} {hielo} {frio}");
}

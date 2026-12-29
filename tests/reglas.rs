//! Pruebas del combate sin ventana: la aplicación avanza a tiempo fijo.

use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;
use duelo3d::actor::*;
use duelo3d::azar::Azar;
use duelo3d::datos::*;
use duelo3d::partida::*;
use std::time::Duration;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, Reglas))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
    app.world_mut().resource_mut::<NextState<Pantalla>>().set(Pantalla::Juego);
    app.update();
    app
}

fn poner(app: &mut App, clase: Clase, bando: Bando, z: f32) -> Entity {
    let mut a = Actor::new(clase, bando);
    a.estado = Estado::Libre;
    // Los héroes miran hacia -Z y los enemigos hacia +Z.
    a.giro = if bando == Bando::Heroe { std::f32::consts::PI } else { 0.0 };
    app.world_mut().spawn((a, Transform::from_xyz(0.0, 0.0, z), Visibility::default())).id()
}

fn actor(app: &App, e: Entity) -> &Actor {
    app.world().get::<Actor>(e).unwrap()
}

fn ordenar(app: &mut App, e: Entity, accion: Accion) {
    app.world_mut().get_mut::<Actor>(e).unwrap().intencion.accion = Some(accion);
}

fn pasar(app: &mut App, segundos: f32) {
    for _ in 0..(segundos * 60.0) as u32 {
        app.update();
    }
}

#[test]
fn la_espada_solo_alcanza_de_cerca_y_de_frente() {
    for (z, dana) in [(-2.0, true), (-6.0, false), (2.0, false)] {
        let mut app = app();
        let h = poner(&mut app, Clase::Caballero, Bando::Heroe, 0.0);
        let e = poner(&mut app, Clase::Esbirro, Bando::Enemigo, z);
        ordenar(&mut app, h, Accion::Ligero);
        pasar(&mut app, 0.8);
        assert_eq!(actor(&app, e).vida < 55.0, dana, "enemigo en z = {z}");
    }
}

#[test]
fn un_tajo_dana_una_sola_vez_y_el_torbellino_varias() {
    let mut app = app();
    let h = poner(&mut app, Clase::Caballero, Bando::Heroe, 0.0);
    let e = poner(&mut app, Clase::Guerrero, Bando::Enemigo, -2.0);
    ordenar(&mut app, h, Accion::Ligero);
    pasar(&mut app, 0.8);
    assert_eq!(actor(&app, e).vida, 140.0 - 20.0);

    let h = poner(&mut app, Clase::Barbaro, Bando::Heroe, -4.0);
    app.world_mut().get_mut::<Actor>(h).unwrap().energia = 100.0;
    app.world_mut().get_mut::<Actor>(e).unwrap().vida = 140.0;
    ordenar(&mut app, h, Accion::Especial);
    pasar(&mut app, 2.0);
    assert!(actor(&app, e).vida <= 140.0 - 60.0);
}

#[test]
fn el_combo_recorre_todos_los_golpes_y_vuelve_a_empezar() {
    let mut app = app();
    let h = poner(&mut app, Clase::Caballero, Bando::Heroe, 0.0);
    let mut pasos = Vec::new();
    for _ in 0..170 {
        ordenar(&mut app, h, Accion::Ligero);
        app.update();
        if let Estado::Ataque { paso, .. } = actor(&app, h).estado
            && pasos.last() != Some(&paso)
        {
            pasos.push(paso);
        }
    }
    assert_eq!(pasos[..4], [0, 1, 2, 0]);
}

fn recibir(app: &mut App, victima: Entity, atacante: Entity) {
    app.world_mut().write_message(Dano {
        nota: None,
        victima,
        atacante,
        cantidad: 20.0,
        origen: Vec3::new(0.0, 0.0, -2.0),
        empuje: 4.0,
        cuerpo_a_cuerpo: true,
        lanza: false, directo: true, elemento: None,
    });
    app.update();
}

#[test]
fn bloqueo_parada_y_espalda() {
    let mut app = app();
    let h = poner(&mut app, Clase::Caballero, Bando::Heroe, 0.0);
    let e = poner(&mut app, Clase::Esbirro, Bando::Enemigo, -2.0);
    app.world_mut().get_mut::<Actor>(h).unwrap().intencion.bloquear = true;
    pasar(&mut app, 0.05);
    recibir(&mut app, h, e);
    assert!(matches!(actor(&app, e).estado, Estado::Golpeado { .. }), "la parada aturde");
    assert_eq!(actor(&app, h).aguante, 100.0);

    pasar(&mut app, 0.5);
    recibir(&mut app, h, e);
    assert_eq!(actor(&app, h).vida, 140.0);
    assert!(actor(&app, h).aguante < 100.0, "bloquear tarde gasta aguante");

    app.world_mut().get_mut::<Actor>(h).unwrap().giro = 0.0;
    recibir(&mut app, h, e);
    assert_eq!(actor(&app, h).vida, 120.0, "por la espalda no se bloquea");
}

#[test]
fn esquivar_evita_el_dano_y_premia_una_vez() {
    let mut app = app();
    let h = poner(&mut app, Clase::Picaro, Bando::Heroe, 0.0);
    let e = poner(&mut app, Clase::Esbirro, Bando::Enemigo, -2.0);
    ordenar(&mut app, h, Accion::Esquivar);
    pasar(&mut app, 0.05);
    recibir(&mut app, h, e);
    recibir(&mut app, h, e);
    assert_eq!(actor(&app, h).vida, 115.0);
    assert_eq!(actor(&app, h).energia, 15.0);
    pasar(&mut app, 0.6);
    recibir(&mut app, h, e);
    assert!(actor(&app, h).vida < 115.0);
}

#[test]
fn proyectil_y_meteoro_alcanzan_de_lejos() {
    let mut app = app();
    let h = poner(&mut app, Clase::Maga, Bando::Heroe, 5.0);
    let e = poner(&mut app, Clase::Guerrero, Bando::Enemigo, -3.0);
    ordenar(&mut app, h, Accion::Ligero);
    pasar(&mut app, 1.2);
    assert_eq!(actor(&app, e).vida, 140.0 - 18.0);

    ordenar(&mut app, h, Accion::Especial);
    pasar(&mut app, 0.3);
    assert!(!matches!(actor(&app, h).estado, Estado::Ataque { .. }), "sin energía no hay especial");
    let mut a = app.world_mut().get_mut::<Actor>(h).unwrap();
    a.energia = 60.0;
    a.intencion.apuntar = Some(Vec3::new(0.0, 0.0, -3.0));
    ordenar(&mut app, h, Accion::Especial);
    pasar(&mut app, 2.5);
    assert_eq!(actor(&app, e).vida, 2.0);
}

#[test]
fn nadie_sale_de_la_arena_ni_entra_en_las_columnas() {
    let mut app = app();
    let h = poner(&mut app, Clase::Picaro, Bando::Heroe, 0.0);
    for i in 0..1200 {
        let ang = (i / 90) as f32 * 2.4;
        let mut a = app.world_mut().get_mut::<Actor>(h).unwrap();
        a.intencion.mover = Vec2::from_angle(ang);
        if i % 50 == 0 {
            a.intencion.accion = Some(Accion::Esquivar);
        }
        app.update();
        let p = app.world().get::<Transform>(h).unwrap().translation;
        assert!(p.x.abs() <= ARENA && p.z.abs() <= ARENA && p.is_finite());
    }
}

/// La IA juega la partida entera. Devuelve si ganó y cuánto tardó.
fn partida(heroe: Clase, modo: Modo, semilla: u32) -> (bool, f32, usize) {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, Reglas))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)))
        .insert_resource(Azar::new(semilla));
    let mut p = app.world_mut().resource_mut::<Partida>();
    (p.heroe, p.modo, p.automatico) = (heroe, modo, true);
    p.rival = HEROES[(heroe as usize + 1 + semilla as usize % 3) % HEROES.len()];
    app.world_mut().run_system_cached(empezar).unwrap();
    app.world_mut().resource_mut::<NextState<Pantalla>>().set(Pantalla::Juego);
    for _ in 0..60 * 900 {
        app.update();
        let p = app.world().resource::<Partida>();
        if p.t_final.is_some() {
            return (p.victoria, p.tiempo, p.oleada);
        }
    }
    panic!("{heroe:?} en {modo:?} no termina");
}

#[test]
fn las_partidas_terminan_y_todos_los_heroes_pueden_ganar() {
    std::thread::scope(|s| {
        let hilos: Vec<_> = [Modo::Cripta, Modo::Duelo]
            .into_iter()
            .flat_map(|m| HEROES.map(|h| (m, h)))
            .map(|(m, h)| (m, h, s.spawn(move || (0..12).map(|i| partida(h, m, i + 1)).collect::<Vec<_>>())))
            .collect();
        let mut malos = Vec::new();
        for (m, h, hilo) in hilos {
            let r = hilo.join().unwrap();
            let ganadas = r.iter().filter(|x| x.0).count();
            let media = r.iter().map(|x| x.1).sum::<f32>() / 12.0;
            println!("{m:?} {h:?}: gana {ganadas}/12, {media:.0} s, oleadas {:?}", r.iter().map(|x| x.2).collect::<Vec<_>>());
            if ganadas == 0 {
                malos.push((h, m));
            }
        }
        assert!(malos.is_empty(), "nunca ganan: {malos:?}");
    });
}

fn duelista(app: &mut App) -> Entity {
    let h = poner(app, Clase::Caballero, Bando::Heroe, 0.0);
    let mut a = app.world_mut().get_mut::<Actor>(h).unwrap();
    a.local = true;
    a.duelo = true;
    h
}

#[test]
fn duelo_fintar_cuesta_y_no_regala_parry() {
    let mut app = app();
    let h = duelista(&mut app);
    let e = poner(&mut app, Clase::Esbirro, Bando::Enemigo, -2.0);
    ordenar(&mut app, h, Accion::Fuerte);
    pasar(&mut app, 0.08);
    {
        let mut a = app.world_mut().get_mut::<Actor>(h).unwrap();
        a.intencion.para = true;
        a.intencion.bloquear = true;
    }
    app.update();
    assert_eq!(actor(&app, h).estado, Estado::Bloqueo);
    assert_eq!(actor(&app, h).aguante, 88.);
    recibir(&mut app, h, e);
    assert_eq!(actor(&app, h).vida, 140.);
    assert!(actor(&app, h).contra <= 0.);
}

#[test]
fn duelo_esquiva_precisa_devuelve_aguante_y_permite_castigar() {
    let mut app = app();
    let h = duelista(&mut app);
    let e = poner(&mut app, Clase::Esbirro, Bando::Enemigo, -2.0);
    ordenar(&mut app, h, Accion::Esquivar);
    pasar(&mut app, 0.10);
    recibir(&mut app, h, e);
    recibir(&mut app, h, e);
    assert_eq!(actor(&app, h).aguante, 88.);
    ordenar(&mut app, h, Accion::Ligero);
    pasar(&mut app, 0.05);
    assert!(matches!(actor(&app, h).estado, Estado::Ataque { .. }));
}

#[test]
fn duelo_escape_solo_en_impactos_normales_y_con_reserva() {
    for (dura, aguante, permitido) in [(0.4, 60., true), (0.4, 40., false), (0.85, 100., false), (1.1, 100., false)] {
        let mut app = app();
        let h = duelista(&mut app);
        {
            let mut a = app.world_mut().get_mut::<Actor>(h).unwrap();
            a.cambiar(Estado::Golpeado { dura });
            a.t = 0.2;
            a.aguante = aguante;
        }
        ordenar(&mut app, h, Accion::Esquivar);
        app.update();
        assert_eq!(matches!(actor(&app, h).estado, Estado::Esquivar { .. }), permitido);
        if permitido { assert!((actor(&app, h).aguante - 16.).abs() < 1.); }
    }
}

#[test]
fn duelo_fallar_fuerte_deja_una_ventana_de_castigo() {
    let mut app = app();
    let h = duelista(&mut app);
    ordenar(&mut app, h, Accion::Fuerte);
    pasar(&mut app, 0.56);
    ordenar(&mut app, h, Accion::Esquivar);
    app.update();
    assert!(matches!(actor(&app, h).estado, Estado::Ataque { .. }));
    pasar(&mut app, 0.22);
    assert!(matches!(actor(&app, h).estado, Estado::Esquivar { .. }));
}

#[test]
fn duelo_repetir_guardia_no_renueva_la_parada() {
    let mut app = app();
    let h = duelista(&mut app);
    let e = poner(&mut app, Clase::Esbirro, Bando::Enemigo, -2.0);
    for bloquear in [true, false, true] {
        app.world_mut().get_mut::<Actor>(h).unwrap().intencion.bloquear = bloquear;
        app.update();
    }
    recibir(&mut app, h, e);
    assert!(actor(&app, h).contra <= 0.);
    assert!(actor(&app, h).aguante < 100.);
    app.world_mut().get_mut::<Actor>(h).unwrap().intencion.bloquear = false;
    pasar(&mut app, 0.5);
    app.world_mut().get_mut::<Actor>(h).unwrap().intencion.bloquear = true;
    recibir(&mut app, h, e);
    assert!(actor(&app, h).contra > 0.);
}

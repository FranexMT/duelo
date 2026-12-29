//! Dos copias del juego, sin ventana, conectadas de verdad por la red de este equipo.

use bevy::{prelude::*, state::app::StatesPlugin};
use duelo3d::{actor::*, compas::{Compas, Fuente, Oido}, datos::*, ia::Ia, objetos::*, partida::*, red::*, sala::de_anfitrion};
use std::time::{Duration, Instant};

fn equipo() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, Reglas, RedPlugin));
    app.world_mut().resource_mut::<NextState<Pantalla>>().set(Pantalla::Red);
    app.update();
    app
}

/// Lo que hace la pantalla del vestíbulo del invitado.
fn escuchar(mut red: ResMut<Red>, mut commands: Commands, mut p: ResMut<Partida>, v: Query<Entity, With<DePartida>>, mut s: ResMut<NextState<Pantalla>>) {
    red.presentarse(Clase::Barbaro);
    escuchar_sala(&mut red, &mut commands, &mut p, &v, &mut s);
}

struct Par {
    a: App,
    b: App,
    trato: Trato,
}

impl Par {
    fn paso(&mut self) {
        std::thread::sleep(Duration::from_millis(8));
        if pantalla(&self.a) == Pantalla::Red && self.a.world().resource::<Red>().creada() {
            self.a.world_mut().resource_mut::<Red>().atender(self.trato);
        }
        if pantalla(&self.b) == Pantalla::Red {
            self.b.world_mut().run_system_cached(escuchar).unwrap();
        }
        self.a.update();
        self.b.update();
    }

    fn hasta(&mut self, que: &str, mut f: impl FnMut(&mut App, &mut App) -> bool) {
        let t = Instant::now();
        while !f(&mut self.a, &mut self.b) {
            assert!(t.elapsed() < Duration::from_secs(15), "no llega: {que}");
            self.paso();
        }
    }

    fn empezar(&mut self) {
        let amigo = self.a.world().resource::<Red>().amigo.unwrap();
        let w = self.a.world_mut();
        *w.resource_mut::<Partida>() = de_anfitrion(self.trato, amigo);
        w.run_system_cached(empezar).unwrap();
        w.resource_mut::<NextState<Pantalla>>().set(Pantalla::Juego);
        self.hasta("los dos héroes", |_, b| actores(b).len() >= 2);
    }
}

fn conectar(juntos: bool) -> Par {
    let mut par = Par { a: equipo(), b: equipo(), trato: Trato { juntos, dificultad: Dificultad::Normal, anfitrion: Clase::Caballero } };
    par.a.world_mut().resource_mut::<Red>().crear_en(0).unwrap();
    let puerto = par.a.world().resource::<Red>().puerto().unwrap();
    par.b.world_mut().resource_mut::<Red>().unirse(&format!("127.0.0.1:{puerto}"));
    par.hasta("la presentación", |a, b| a.world().resource::<Red>().unidos() && b.world().resource::<Red>().unidos());
    assert_eq!(par.b.world().resource::<Red>().trato, Some(par.trato));
    par
}

fn pantalla(app: &App) -> Pantalla {
    *app.world().resource::<State<Pantalla>>().get()
}

fn actores(app: &mut App) -> Vec<(Entity, Option<usize>, Clase, Vec3, f32)> {
    let w = app.world_mut();
    w.query::<(Entity, &Actor, &Transform, Option<&De>)>().iter(w).map(|(e, a, t, d)| (e, d.map(|d| d.0), a.clase, t.translation, a.vida)).collect()
}

fn heroe(app: &mut App, j: usize) -> (Entity, Vec3, f32) {
    let x = actores(app).into_iter().find(|x| x.1 == Some(j)).unwrap();
    (x.0, x.3, x.4)
}

#[test]
fn el_invitado_mueve_y_golpea_en_la_partida_del_otro() {
    let mut par = conectar(false);
    par.empezar();
    let (suyo, antes, _) = heroe(&mut par.b, 1);
    for _ in 0..50 {
        par.b.world_mut().get_mut::<Actor>(suyo).unwrap().intencion = Intencion { mover: Vec2::new(0.0, 1.0), ..default() };
        par.paso();
    }
    let (_, en_a, _) = heroe(&mut par.a, 1);
    assert!(en_a.z > antes.z + 1.0, "no se movió: {en_a}");
    let quieto = heroe(&mut par.a, 0).1;
    assert!((quieto.x + 3.0).abs() < 0.1 && quieto.z.abs() < 0.1, "el otro no debía moverse");
    // Uno al lado del otro: el golpe, pulsado un solo cuadro, llega y se ve en los dos.
    let w = par.a.world_mut();
    for (d, mut t) in w.query_filtered::<(&De, &mut Transform), With<Actor>>().iter_mut(w) {
        t.translation = Vec3::X * d.0 as f32 * 1.5;
    }
    let vida = heroe(&mut par.a, 0).2;
    par.b.world_mut().get_mut::<Actor>(suyo).unwrap().intencion = Intencion { accion: Some(Accion::Ligero), apuntar: Some(Vec3::ZERO), ..default() };
    par.paso();
    par.b.world_mut().get_mut::<Actor>(suyo).unwrap().intencion = Intencion { apuntar: Some(Vec3::ZERO), ..default() };
    par.hasta("el golpe", |a, b| heroe(a, 0).2 < vida && heroe(b, 0).2 < vida);
    par.hasta("la misma posición", |a, b| heroe(a, 1).1.distance(heroe(b, 1).1) < 0.05);
}

#[test]
fn al_invitado_se_le_juzga_por_la_musica_que_oye_el() {
    let mut par = conectar(false);
    // Suenan desfasados medio tiempo: lo que en un equipo es a tiempo, en el otro no.
    for (app, fase) in [(&mut par.a, 0.5), (&mut par.b, 0.0)] {
        let inicio = Instant::now();
        app.add_systems(First, move |mut c: ResMut<Compas>| {
            (c.fuente, c.periodo, c.energia) = (Fuente::Propia, 0.6, 0.2);
            c.pos = inicio.elapsed().as_secs_f64() / 0.6 + fase;
        });
    }
    par.empezar();
    for _ in 0..10 { par.paso(); }
    let (suyo, ..) = heroe(&mut par.b, 1);
    par.hasta("su tiempo", |_, b| {
        let f = b.world().resource::<Compas>().pos.fract();
        !(0.02..0.97).contains(&f)
    });
    par.b.world_mut().get_mut::<Actor>(suyo).unwrap().intencion = Intencion { accion: Some(Accion::Ligero), ..default() };
    par.paso();
    par.b.world_mut().get_mut::<Actor>(suyo).unwrap().intencion = Intencion::default();
    let (e, ..) = heroe(&mut par.a, 1);
    par.hasta("que se juzgue", |a, _| { let c = &a.world().get::<Oido>(e).unwrap().c; c.perfectos + c.buenas + c.fallos > 0 });
    let c = &par.a.world().get::<Oido>(e).unwrap().c;
    assert_eq!((c.perfectos + c.buenas, c.fallos), (1, 0));
    par.hasta("la carga en su pantalla", |_, b| b.world().get::<Oido>(suyo).unwrap().c.cargas == 1);
}

#[test]
fn el_invitado_ve_las_rondas_y_sigue_peleando() {
    let mut par = conectar(false);
    par.empezar();
    let (e, ..) = heroe(&mut par.a, 0);
    let mut a = par.a.world_mut().get_mut::<Actor>(e).unwrap();
    a.vida = 0.0;
    a.cambiar(Estado::Muerto);
    par.hasta("la ronda ganada", |_, b| {
        let p = b.world().resource::<Partida>();
        p.rondas == [0, 1] && p.entre.is_some()
    });
    par.hasta("la segunda ronda", |_, b| b.world().resource::<Partida>().oleada == 2);
    par.hasta("los dos en pie en su sitio", |_, b| {
        let (x, y) = (heroe(b, 0), heroe(b, 1));
        x.2 > 0.0 && y.2 > 0.0 && (x.1.x + 3.0).abs() < 0.1 && (y.1.x - 3.0).abs() < 0.1
    });
}

#[test]
fn el_invitado_ve_lo_mismo_elige_y_puede_repetir() {
    let mut par = conectar(true);
    par.empezar();
    let w = par.a.world_mut();
    for e in w.query_filtered::<Entity, Heroico>().iter(w).collect::<Vec<_>>() {
        w.entity_mut(e).insert(Ia::default());
        w.get_mut::<Actor>(e).unwrap().dano_x = 0.1;
    }
    w.spawn((Cofre::default(), DePartida, Transform::from_xyz(9.0, 0.0, 9.0), Visibility::default()));
    w.spawn((Meteoro { nota: None, bando: Bando::Enemigo, dueno: Entity::PLACEHOLDER, t: 0.0, dura: 2.0, radio: 1.0, dano: 1.0, empuje: 0.0, color: [1.0; 3] }, DePartida, Transform::from_xyz(-9.0, 0.0, 9.0), Visibility::default()));
    par.hasta("enemigos en los dos", |a, b| actores(a).len() > 4 && actores(a).len() == actores(b).len());
    let w = par.b.world_mut();
    assert_eq!((w.query::<&Cofre>().iter(w).count(), w.query::<&Meteoro>().iter(w).count()), (1, 1));
    par.hasta("que el meteoro desaparezca", |_, b| {
        let w = b.world_mut();
        w.query::<&Meteoro>().iter(w).count() == 0
    });
    // Sin enemigos llega la oferta, y cada uno elige en su equipo.
    par.hasta("la oferta", |a, b| {
        let w = a.world_mut();
        w.resource_mut::<Partida>().cola.clear();
        for mut x in w.query_filtered::<&mut Actor, Ajeno>().iter_mut(w) {
            x.vida = 0.0;
            x.cambiar(Estado::Muerto);
        }
        b.world().resource::<Partida>().oferta.is_some()
    });
    par.b.world_mut().resource_mut::<Partida>().elige2 = Some(2);
    par.hasta("la elección del invitado", |a, _| a.world().resource::<Partida>().elige2 == Some(2));
    par.a.world_mut().resource_mut::<Partida>().elige = Some(0);
    par.hasta("la mejora en el invitado", |_, b| b.world().resource::<Partida>().mejoras2.len() == 1);
    // Repetir: el invitado estrena partida sin restos de la anterior.
    par.empezar();
    par.hasta("la partida nueva", |a, b| b.world().resource::<Partida>().mejoras2.is_empty() && actores(b).len() == actores(a).len());
}

#[test]
fn si_uno_se_va_el_otro_vuelve_al_vestibulo() {
    for se_va_el_anfitrion in [true, false] {
        let mut par = conectar(true);
        par.empezar();
        let (va, queda) = if se_va_el_anfitrion { (&mut par.a, &mut par.b) } else { (&mut par.b, &mut par.a) };
        va.world_mut().resource_mut::<Red>().colgar();
        let t = Instant::now();
        while pantalla(queda) != Pantalla::Red {
            assert!(t.elapsed() < Duration::from_secs(5), "no se entera");
            std::thread::sleep(Duration::from_millis(5));
            queda.update();
        }
        assert!(!queda.world().resource::<Red>().aviso.is_empty());
    }
}

#[test]
fn un_extrano_no_rompe_la_partida_ni_ocupa_el_sitio() {
    use std::io::Write;
    let mut par = Par { a: equipo(), b: equipo(), trato: Trato { juntos: true, dificultad: Dificultad::Facil, anfitrion: Clase::Maga } };
    par.a.world_mut().resource_mut::<Red>().crear_en(0).unwrap();
    let puerto = par.a.world().resource::<Red>().puerto().unwrap();
    // Uno manda basura y otro se queda callado: ninguno impide que entre el amigo.
    let mut basura = std::net::TcpStream::connect(("127.0.0.1", puerto)).unwrap();
    basura.write_all(b"GET / HTTP/1.1\r\n\r\n").unwrap();
    let _callado = std::net::TcpStream::connect(("127.0.0.1", puerto)).unwrap();
    par.b.world_mut().resource_mut::<Red>().unirse(&format!("127.0.0.1:{puerto}"));
    par.hasta("que entre el amigo", |a, b| a.world().resource::<Red>().unidos() && b.world().resource::<Red>().unidos());
}

#[test]
fn las_direcciones_propias_sirven_para_entrar() {
    let mut app = equipo();
    app.world_mut().resource_mut::<Red>().crear_en(0).unwrap();
    let puerto = app.world().resource::<Red>().puerto().unwrap();
    for (red, ip) in direcciones() {
        assert!(std::net::TcpStream::connect((ip.as_str(), puerto)).is_ok(), "no se llega por {red}");
        println!("{red}: responde");
    }
}

#[test]
fn la_partida_aparece_sola_en_la_red_local() {
    let mut par = Par { a: equipo(), b: equipo(), trato: Trato { juntos: true, dificultad: Dificultad::Normal, anfitrion: Clase::Maga } };
    par.a.world_mut().resource_mut::<Red>().crear_en(0).unwrap();
    par.b.world_mut().resource_mut::<Red>().buscar();
    par.hasta("el anuncio", |_, b| b.world().resource::<Red>().cerca.is_some());
}

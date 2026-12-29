//! Con DUELO_CAPTURA=<carpeta> el juego se juega solo a tiempo fijo, guarda
//! imágenes y sale. DUELO_ESCENA=<héroe>,<oleada>[,duelo|,oferta|,fin] elige qué mostrar;
//! DUELO_ESCENA=teclas maneja el juego con el teclado (teclas2, a dos jugadores) y DUELO_ESCENA=gestos,<héroe>
//! repasa las animaciones de un héroe. Acabar en `,objetos` reparte reliquias y cofres;
//! en `,espada`, `,hacha`, `,dagas` o `,baculo`, da esa arma, en `,parry` los fuerza
//! y en `,punos` pelea sin armas con los tres elementos. `,local` y `,juntos` muestran
//! a dos jugadores, uno contra otro o contra las oleadas; `,crea` y `,une`, en dos procesos a la vez, juegan en red (con `,teclas`, desde el menú y por teclado); `,juntos,caido` tumba a uno. Con DUELO_MEDIR=<segundos>
//! se juega solo a velocidad real y escribe cuánto tardan; con DUELO_ESCENA=mundo y DUELO_VISTA=<n>, en una vista
//! fija del valle, y con DUELO_SIN_LIMITE=1, sin tope de cuadros por segundo.

use bevy::input::{ButtonState, keyboard::{Key, KeyboardInput}};
use bevy::prelude::*;
use bevy::render::view::window::screenshot::{Screenshot, save_to_disk};
use bevy::time::TimeUpdateStrategy;
use std::time::Duration;

use crate::actor::{Actor, Estado, direccion};
use crate::datos::{Ataque, BARRIDA, HEROES};
use crate::partida::*;

#[derive(Resource)]
pub struct Guion {
    carpeta: String,
    heroe: usize,
    oleada: usize,
    duelo: bool,
    /// Dos jugadores con la pantalla partida.
    dos: bool,
    /// En red: si crea la partida o se une.
    red: Option<bool>,
    /// Recorre menús y controles con pulsaciones de teclado.
    teclas: Option<&'static [(u32, KeyCode, u32)]>,
    /// Muestra la elección de mejoras tras la oleada pedida.
    oferta: bool,
    /// Muestra la pantalla final.
    fin: bool,
    /// Todas las reliquias puestas y objetos por el suelo.
    objetos: bool,
    /// Arma con la que empieza, y si se enseña el parry.
    arma: Option<crate::datos::Arma>,
    parry: bool,
    /// Puños con los tres elementos y sin armas, con más fotos.
    punos: bool,
    cuadro: u32,
}

pub struct CapturaPlugin;

impl Plugin for CapturaPlugin {
    fn build(&self, app: &mut App) {
        if let Some(n) = std::env::var("DUELO_CALIDAD").ok().and_then(|s| s.parse().ok()) {
            app.add_systems(Startup, move |mut o: ResMut<crate::registro::Opciones>| o.calidad = n);
        }
        if let Some(dura) = std::env::var("DUELO_MEDIR").ok().and_then(|s| s.parse().ok()) {
            app.insert_resource(Medida { dura, t: 0.0, cuadros: Vec::new(), saltos: Vec::new() })
                .insert_resource(crate::sonido::Silencio(std::env::var_os("DUELO_CAPTURA_AUDIO").is_none()))
                .add_systems(Update, medir);
        }
        let Ok(carpeta) = std::env::var("DUELO_CAPTURA") else { return };
        let escena = std::env::var("DUELO_ESCENA").unwrap_or_default();
        let mut it = escena.split(',');
        let mut num = || it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let (heroe, oleada) = (num(), num());
        app.insert_resource(Guion { carpeta, heroe, oleada, red: if escena.contains(",crea") { Some(true) } else if escena.contains(",une") { Some(false) } else { None }, duelo: escena.ends_with("duelo") || escena.contains("local"), dos: escena.contains("local") || escena.contains("juntos"), teclas: if escena == "teclas" { Some(TECLAS) } else if escena == "dueloweb" { Some(TECLAS_WEB) } else if escena == "teclas2" { Some(TECLAS_DOS) } else if escena.ends_with("crea,teclas") { Some(TECLAS_CREA) } else if escena.ends_with("une,teclas") { Some(TECLAS_UNE) } else { None }, oferta: escena.ends_with("oferta"), fin: escena.ends_with("fin"), objetos: escena.ends_with("objetos"), arma: crate::datos::Arma::TODAS.into_iter().find(|a| escena.ends_with(a.icono())), parry: escena.ends_with("parry"), punos: escena.ends_with("punos"), cuadro: 0 })
            .insert_resource(crate::sonido::Silencio(std::env::var_os("DUELO_CAPTURA_AUDIO").is_none()))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)))
            .add_systems(Update, dirigir_captura.after(crate::ia::pensar).before(crate::actor::avanzar_actores))
            .add_systems(PreUpdate, teclear.before(bevy::input::InputSystems));
        if let Some(h) = escena.strip_prefix("gestos") {
            let heroe = h.trim_start_matches(',').parse().unwrap_or(0);
            app.insert_resource(Pase { heroe, cuadro: 0 }).add_systems(Update, posar.after(dirigir_captura));
        }
    }
}

#[derive(Resource)]
struct Medida {
    dura: f32,
    t: f32,
    cuadros: Vec<f32>,
    /// Milisegundos de desvío del reloj musical en cada cuadro.
    saltos: Vec<f32>,
}

#[allow(clippy::too_many_arguments)]
fn medir(
    mut commands: Commands,
    mut m: ResMut<Medida>,
    mut p: ResMut<Partida>,
    real: Res<Time<Real>>,
    pantalla: Res<State<Pantalla>>,
    mut sig: ResMut<NextState<Pantalla>>,
    mut w: Single<&mut Window>,
    lienzo: Res<crate::lienzo::Lienzo>,
    compas: Res<crate::compas::Compas>,
    cuadro: Res<crate::lienzo::Cuadro>,
    mut antes: Local<f64>,
    mut salir: MessageWriter<AppExit>,
) {
    if *pantalla.get() == Pantalla::Menu && m.t == 0.0 {
        m.t = 0.001;
        w.resolution.set(1900.0, 1000.0);
        w.position = WindowPosition::At(IVec2::new(1930, 40));
        p.automatico = true;
        if std::env::var("DUELO_ESCENA").is_ok_and(|s| s.ends_with("mundo")) {
            p.modo = Modo::Mundo;
        } else if std::env::var("DUELO_ESCENA").is_ok_and(|s| s.ends_with("duelo")) {
            p.modo = Modo::Duelo;
            p.local = std::env::var("DUELO_ESCENA").is_ok_and(|s| s.contains("local"));
        }
        commands.run_system_cached(empezar);
        commands.queue(|w: &mut World| w.resource_mut::<Partida>().oleada = 3);
        sig.set(Pantalla::Juego);
        return;
    }
    if m.t == 0.0 {
        return;
    }
    m.t += real.delta_secs();
    // Los primeros segundos compilan sombreadores.
    if m.t > 5.0 {
        let paso = compas.pos - *antes;
        // Cuánto se aparta el compás de un avance uniforme.
        let ideal = (real.delta_secs() / compas.periodo) as f64;
        m.saltos.push(((paso - ideal).abs() * compas.periodo as f64 * 1000.0) as f32);
        m.cuadros.push(cuadro.real * 1000.0);
    }
    *antes = compas.pos;
    if let Some(i) = std::env::var("DUELO_VISTA").ok().and_then(|v| v.parse().ok()) {
        // Siempre la misma vista, para comparar antes y después.
        commands.queue(move |w: &mut World| pasear(w, i));
    }
    if m.t > 5.0 + m.dura {
        m.cuadros.sort_by(f32::total_cmp);
        let (n, c) = (m.cuadros.len(), &m.cuadros);
        let media = c.iter().sum::<f32>() / n as f32;
        println!(
            "{} x {} al {:.0} %: media {media:.2} ms ({:.0} por segundo), mediana {:.2}, 99 % {:.2}, peor {:.2}",
            w.physical_width(), w.physical_height(), lienzo.escala() * 100.0, 1000.0 / media, c[n / 2], c[n * 99 / 100], c[n - 1]
        );
        m.saltos.sort_by(f32::total_cmp);
        println!("reloj musical: desvío mediano {:.2} ms, 99 % {:.2}", m.saltos[n / 2], m.saltos[n * 99 / 100]);
        salir.write(AppExit::Success);
    }
}

fn dirigir_captura(
    mut commands: Commands,
    mut g: ResMut<Guion>,
    mut p: ResMut<Partida>,
    pantalla: Res<State<Pantalla>>,
    mut sig: ResMut<NextState<Pantalla>>,
    mut heroe: Query<&mut crate::actor::Actor, Heroico>,
    mut salir: MessageWriter<AppExit>,
) {
    if *pantalla.get() == Pantalla::Carga {
        return;
    }
    g.cuadro += 1;
    let c = g.cuadro;
    if let (Some(_), Some(crea)) = (g.teclas, g.red) {
        fotografiar(&mut commands, crea, c, &g.carpeta, &mut salir);
        return;
    }
    if let Some(teclas) = g.teclas {
        let dos = std::ptr::eq(teclas, TECLAS_DOS);
        if std::ptr::eq(teclas, TECLAS_WEB) && c == 575 && p.versus() {
            if let Some(mut rival) = heroe.iter_mut().find(|a| a.bando == crate::actor::Bando::Enemigo) { p.rondas[0] = RONDAS_GANAR - 1; rival.vida = 0.; rival.cambiar(crate::actor::Estado::Muerto); }
        }
        if FOTOS.contains(&c) && !dos || dos && c.is_multiple_of(40) {
            let ruta = format!("{}/teclas_{c:04}.png", g.carpeta);
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(ruta));
        }
        if c > 1340 {
            salir.write(AppExit::Success);
        }
        return;
    }
    if let Some(crea) = g.red.filter(|_| g.teclas.is_none()) {
        red_de_prueba(&mut commands, crea, c, &g.carpeta, &mut salir);
        return;
    }
    if c == 60 {
        p.heroe = HEROES[g.heroe % HEROES.len()];
        p.rival = HEROES[(g.heroe + 1) % HEROES.len()];
        let mundo = std::env::var("DUELO_ESCENA").is_ok_and(|s| s.ends_with(",mundo"));
        p.modo = if mundo { Modo::Mundo } else if g.duelo { Modo::Duelo } else { Modo::Cripta };
        (p.local, p.juntos) = (g.dos, g.dos && !g.duelo);
        p.automatico = !g.oferta && !mundo;
        commands.run_system_cached(empezar);
        sig.set(Pantalla::Juego);
    }
    if c == 63 && !p.versus() && p.modo != Modo::Mundo {
        p.oleada = g.oleada;
        p.sala = g.oleada / 5 % 2;
        p.en_pelea = g.oferta;
        p.espera = 0.5;
        for mut h in &mut heroe {
            h.energia = 100.0;
        }
    }
    if g.objetos && c == 64 {
        commands.queue(|w: &mut World| {
            w.run_system_cached(repartir).ok();
        });
    }
    if let Some(a) = g.arma
        && c == 64
    {
        for mut h in &mut heroe {
            h.arma = Some((a, 250));
        }
    }
    if g.punos {
        for mut h in &mut heroe {
            h.arma = None;
            (h.dones.fuego, h.dones.trueno, h.dones.hielo) = (1, 1, 1);
            // Enseña los finales de combo, uno tras otro.
            if c > 200 && c.is_multiple_of(48) {
                use crate::datos::Elemento::*;
                h.dones.remate = Some([Some(Fuego), Some(Hielo), Some(Rayo), Some(Luna), None][(c / 48 % 5) as usize]);
            }
        }
    }
    if g.parry {
        for mut h in &mut heroe {
            // Bloqueo recién pulsado todo el rato: cualquier golpe acaba en parry.
            if h.contra <= 0.0 && c % 300 > 40 && matches!(h.estado, Estado::Libre | Estado::Bloqueo) {
                h.intencion.accion = None;
                h.intencion.bloquear = true;
                h.t = 0.0;
            }
        }
    }
    if std::env::var("DUELO_ESCENA").is_ok_and(|s| s.contains("paseo")) && c > 80 && c % 40 == 1 {
        if c == 521 {
            // Y de vuelta a la cripta: debe recuperar su luz.
            p.modo = Modo::Cripta;
            commands.run_system_cached(empezar);
        }
        commands.queue(move |w: &mut World| pasear(w, (c / 40 - 2) as usize));
    } else if p.modo == Modo::Mundo && !std::env::var("DUELO_ESCENA").is_ok_and(|s| s.contains("paseo")) {
        if c == 200 || c == 360 { p.viaje.grande = c == 200; }
        if c == 400 {
            commands.queue(|w: &mut World| {
                if let Ok(mut t) = w.query_filtered::<&mut Transform, With<Jugador>>().single_mut(w) {
                    t.translation = crate::mundo::SITIOS[0].1 + Vec3::Z * 10.0;
                }
            });
        }
    }
    if g.dos && c == 300 && std::env::var("DUELO_ESCENA").is_ok_and(|s| s.ends_with("caido")) {
        // El segundo cae: se ve cómo pide ayuda.
        for mut h in heroe.iter_mut().skip(1) {
            h.vida = 0.0;
            h.cambiar(Estado::Muerto);
        }
    }
    if g.fin && c == 500 {
        (p.victoria, p.t_final) = (true, Some(0.0));
    }
    if (c == 50 || (c > 100 && c.is_multiple_of(if g.punos { 8 } else { 40 }))) && std::env::var_os("DUELO_PRUEBA_WEB").is_none() {
        let ruta = format!("{}/{}-{}{}_{c:04}.png", g.carpeta, g.heroe, g.oleada, if g.oferta { "of" } else { "" });
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(ruta));
    }
    if c > if g.oferta { 150 } else { 900 } {
        salir.write(AppExit::Success);
    }
}

/// Vistas del valle: dónde se pone el héroe, hacia dónde mira la cámara y su inclinación.
fn pasear(w: &mut World, i: usize) {
    let s = |i: usize| crate::mundo::SITIOS[i].1;
    let vistas = [
        (Vec3::Z * 8.0, Vec3::ZERO, 0.05),
        (Vec3::Z * 8.0, Vec3::new(-78.0, 0.0, -52.0), -0.12),
        (s(0) * 0.62, s(0), 0.12),
        (s(1) * 0.62, s(1), 0.12),
        (s(2) * 0.62, s(2), 0.12),
        (s(3) * 0.66, s(3), 0.12),
        (Vec3::new(-40.0, 0.0, 36.0), Vec3::new(-40.0, 0.0, 80.0), 0.0),
        (Vec3::new(60.0, 0.0, 40.0), Vec3::ZERO, 0.0),
        (Vec3::new(30.0, 0.0, -50.0), Vec3::new(80.0, 0.0, -70.0), 0.0),
    ];
    // `pinar`: solo esa zona, desde el camino, entre los árboles y a ras de hierba.
    let pinar = [
        (s(0) * 0.62, s(0), 0.12),
        (Vec3::new(-30.0, 0.0, -6.0), Vec3::new(-60.0, 0.0, 4.0), 0.1),
        (Vec3::new(-52.0, 0.0, 8.0), Vec3::new(-30.0, 0.0, -20.0), 0.02),
        (Vec3::new(-22.0, 0.0, -4.0), Vec3::new(-48.0, 0.0, -28.0), 0.3),
        (Vec3::new(-10.0, 0.0, -4.0), Vec3::new(-40.0, 0.0, -10.0), 0.08),
    ];
    // `sala`: la arena desde el centro, desde un lado y mirando arriba.
    let sala = [
        (Vec3::Z * 9.0, Vec3::ZERO, -0.12),
        (Vec3::new(9.0, 0.0, 3.0), Vec3::new(-9.0, 0.0, -3.0), 0.05),
        (Vec3::new(-3.0, 0.0, -9.0), Vec3::Z * 9.0, 0.25),
        (Vec3::new(3.0, 0.0, 11.0), Vec3::ZERO, 0.75),
    ];
    let escena = std::env::var("DUELO_ESCENA").unwrap_or_default();
    let vistas = if escena.contains("pinar") { &pinar[..] } else if escena.contains("sala") { &sala[..] } else { &vistas[..] };
    let Some(&(de, a, inclina)) = vistas.get(i) else { return };
    if let Ok(mut t) = w.query_filtered::<&mut Transform, With<Jugador>>().single_mut(w) {
        t.translation = de;
    }
    for mut cam in w.query::<&mut crate::camara::Camara>().iter_mut(w) {
        (cam.giro, cam.inclina, cam.foco) = (crate::actor::angulo(a - de), inclina, de + Vec3::Y);
    }
}

/// Dos copias del juego en este equipo, por la red de verdad y con la IA a los mandos.
fn red_de_prueba(commands: &mut Commands, crea: bool, c: u32, carpeta: &str, salir: &mut MessageWriter<AppExit>) {
    use crate::red::*;
    let duelo = std::env::var("DUELO_ESCENA").is_ok_and(|s| s.contains("duelo"));
    commands.queue(move |w: &mut World| {
        let pantalla = *w.resource::<State<Pantalla>>().get();
        if c == 60 {
            w.resource_mut::<NextState<Pantalla>>().set(Pantalla::Red);
        }
        if c == 100 && crea {
            w.resource_mut::<Red>().crear().expect("puerto libre");
        }
        if !crea && c > 160 && c.is_multiple_of(60) && pantalla == Pantalla::Red && !w.resource::<Red>().llamando() && !w.resource::<Red>().unidos() {
            w.resource_mut::<Red>().unirse("127.0.0.1");
        }
        // Deja ver un rato el vestíbulo con los dos dentro.
        if crea && pantalla == Pantalla::Red && w.resource::<Red>().unidos() && c.is_multiple_of(200) {
            let t = Trato { juntos: !duelo, dificultad: Dificultad::Normal, anfitrion: HEROES[0] };
            *w.resource_mut::<Partida>() = crate::sala::de_anfitrion(t, w.resource::<Red>().amigo.unwrap_or(HEROES[1]));
            w.run_system_cached(empezar).ok();
            w.resource_mut::<NextState<Pantalla>>().set(Pantalla::Juego);
        }
        if crea && pantalla == Pantalla::Juego {
            let mut q = w.query_filtered::<Entity, (Heroico, Without<crate::ia::Ia>)>();
            for e in q.iter(w).collect::<Vec<_>>() {
                w.entity_mut(e).insert(crate::ia::Ia::default());
            }
        }
    });
    fotografiar(commands, crea, c, carpeta, salir);
}

fn fotografiar(commands: &mut Commands, crea: bool, c: u32, carpeta: &str, salir: &mut MessageWriter<AppExit>) {
    if c.is_multiple_of(40) {
        let ruta = format!("{carpeta}/{}_{c:04}.png", if crea { "crea" } else { "une" });
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(ruta));
    }
    if c > 1200 {
        salir.write(AppExit::Success);
    }
}

fn repartir(mut commands: Commands, mut p: ResMut<Partida>, mut c: ResMut<crate::compas::Compas>, mut azar: ResMut<crate::azar::Azar>, mut h: Single<&mut Actor, With<Jugador>>) {
    use crate::objetos::*;
    for m in Mejora::RELIQUIAS {
        m.aplicar(&mut h, &mut c);
        p.mejoras.push(m);
    }
    p.mejoras.extend([Mejora::Filo, Mejora::Filo, Mejora::Eco]);
    for (i, que) in [Que::Reliquia(Mejora::Trueno), Que::Pocion, Que::Estrella, Que::Furia].into_iter().enumerate() {
        tirar(&mut commands, que, Vec3::new(i as f32 * 2.2 - 3.3, 0.0, -1.0), &mut azar);
    }
    commands.spawn((Cofre::default(), DePartida, Transform::from_xyz(2.6, 0.0, 3.6), Visibility::default()));
}

#[derive(Resource)]
struct Pase {
    heroe: usize,
    cuadro: u32,
}

/// Cuadros que dura cada gesto en el pase.
const POSE: u32 = 48;

/// Coloca al héroe del menú en cada gesto, uno tras otro, sin interfaz.
fn posar(
    mut commands: Commands,
    mut pase: ResMut<Pase>,
    mut g: ResMut<Guion>,
    pantalla: Res<State<Pantalla>>,
    mut q: Query<(&mut Actor, &mut Transform)>,
    mut interfaz: Query<&mut Visibility, (With<Node>, With<DespawnOnExit<Pantalla>>)>,
    mut salir: MessageWriter<AppExit>,
) {
    // El guion normal no debe empezar la partida.
    g.cuadro = 0;
    if *pantalla.get() != Pantalla::Menu {
        return;
    }
    for mut v in &mut interfaz {
        *v = Visibility::Hidden;
    }
    let clase = HEROES[pase.heroe % HEROES.len()];
    let Some((mut a, mut tf)) = q.iter_mut().next() else { return };
    pase.cuadro += 1;
    if pase.cuadro < 40 {
        return;
    }
    let f = clase.ficha();
    let mut ataques: Vec<&'static Ataque> = f.ligeros.iter().collect();
    ataques.extend([&f.fuerte, &f.especial, &BARRIDA, clase.caida(), &clase.aereos()[0]]);
    let c = pase.cuadro - 40;
    let (n, t) = ((c / POSE) as usize, c % POSE);
    const PIRUETAS: [&str; 6] = ["MortalAtras", "Tirabuzon", "RuedaIzq", "RuedaDer", "Rodar", "Flic"];
    if n >= ataques.len() + 4 + PIRUETAS.len() {
        salir.write(AppExit::Success);
        return;
    }
    a.giro = 1.6;
    tf.rotation = Quat::from_rotation_y(a.giro);
    if t == 0 {
        (a.saltos, a.alto) = (0, 0.0);
        let estado = match n.checked_sub(ataques.len()) {
            None => Estado::Ataque { atq: ataques[n], paso: 0 },
            Some(0) => Estado::Deslizar { dir: direccion(1.6) },
            Some(1) => {
                (a.saltos, a.alto) = (2, 0.01);
                a.pirueta = ("Mortal", 0.46);
                Estado::Libre
            }
            Some(2) => Estado::Bloqueo,
            _ => Estado::Libre,
        };
        a.cambiar(estado);
        if n >= ataques.len() + 4 {
            a.pirueta = (PIRUETAS[n - ataques.len() - 4], 0.8);
        } else if n != ataques.len() + 1 {
            a.pirueta.1 = 0.0;
        }
    }
    let vel = if let Estado::Ataque { atq, .. } = a.estado { atq.vel } else { 1.0 };
    a.t = t as f32 / 60.0 * vel;
    if t.is_multiple_of(4) {
        let ruta = format!("{}/g{n:02}_{t:02}.png", g.carpeta);
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(ruta));
    }
}

use KeyCode::*;

/// (cuadro, tecla, cuadros que se mantiene).
const TECLAS: &[(u32, KeyCode, u32)] = &[
    (30, ArrowRight, 3),
    (60, Enter, 3), // Aprender a jugar: es la fila inicial sin registro.
    (90, KeyW, 90),
    (240, Space, 14), // Doble salto, dos veces.
    (260, Space, 14),
    (340, Space, 14),
    (360, Space, 14),
    (500, KeyC, 3),
    (560, KeyC, 3), // Barrida desde el deslizamiento.
    (572, KeyJ, 3),
    (700, KeyJ, 3),
    (728, KeyJ, 3),
    (757, KeyJ, 3),
    (785, KeyK, 3),
    (820, Escape, 3),
    (850, ArrowDown, 3),
    (860, Enter, 3), // Opciones.
    (890, ArrowDown, 3),
    (900, ArrowLeft, 3),
    (940, Escape, 3),
    (970, ArrowUp, 3),
    (980, Enter, 3), // Salir al menú.
    (1020, ArrowUp, 3),
    (1030, ArrowRight, 3), // Dificultad.
    (1040, ArrowUp, 3),
    (1050, ArrowRight, 3), // Rival.
    (1080, Enter, 3),
];
const FOTOS: &[u32] = &[50, 170, 250, 264, 270, 278, 506, 516, 526, 566, 580, 588, 700, 762, 835, 920, 955, 1065, 1310];

/// Crea un duelo en red, espera al otro y pelea.
const TECLAS_CREA: &[(u32, KeyCode, u32)] = &[
    (20, ArrowDown, 3), (26, ArrowDown, 3), (32, ArrowDown, 3), (38, ArrowDown, 3), (44, ArrowDown, 3), (60, Enter, 3),
    (90, Enter, 3), // Crear.
    (110, ArrowRight, 3), // Duelo.
    (120, ArrowDown, 3), (126, ArrowDown, 3), (132, ArrowDown, 3), // Empezar.
    (400, Enter, 3),
    (700, KeyJ, 3), (730, KeyJ, 3), (760, KeyF, 60),
    (960, Escape, 3), (1080, Escape, 3),
];

/// Escribe la dirección, cambia de héroe y pelea.
const TECLAS_UNE: &[(u32, KeyCode, u32)] = &[
    (20, ArrowDown, 3), (26, ArrowDown, 3), (32, ArrowDown, 3), (38, ArrowDown, 3), (44, ArrowDown, 3), (60, Enter, 3),
    (90, ArrowDown, 3), // Unirse.
    (110, Digit1, 3), (116, Digit2, 3), (122, Digit7, 3), (128, Period, 3), (134, Digit0, 3), (140, Period, 3), (146, Digit0, 3), (152, Period, 3), (158, Digit1, 3),
    (240, Enter, 3),
    (300, ArrowRight, 3), (310, ArrowRight, 3), // Hroda.
    (520, KeyW, 40),
    (580, KeyJ, 3), (610, KeyJ, 3), (640, KeyJ, 3), (670, KeyK, 3), (740, KeyJ, 3), (770, KeyJ, 3), (800, Space, 20), (830, KeyC, 3),
    (860, Escape, 3), (920, Escape, 3),
];

// DUELO_ESCENA=dueloweb con --web. Intentar antes de confirmar, iniciar y pedir revancha.
const TECLAS_WEB: &[(u32, KeyCode, u32)] = &[(120, Enter, 3), (200, KeyD, 3), (400, Enter, 3), (970, KeyD, 3), (1110, Enter, 3)];

/// Lo mismo con dos jugadores: oleadas, pausa y duelo. Arrancar con `--local`.
const TECLAS_DOS: &[(u32, KeyCode, u32)] = &[
    (30, ArrowRight, 3), // J2 cambia de héroe.
    (45, ArrowDown, 3),
    (60, Enter, 3),
    (90, KeyW, 50), // Cada uno por su lado.
    (90, ArrowRight, 70),
    (190, Space, 14),
    (200, KeyI, 14),
    (300, KeyH, 3),
    (320, Tab, 3),
    (330, KeyE, 3),
    (330, KeyJ, 3),
    (360, KeyE, 3),
    (360, KeyJ, 3),
    (390, KeyR, 3),
    (390, KeyL, 3),
    (430, KeyF, 40),
    (430, KeyU, 40),
    (500, Escape, 3),
    (560, ArrowUp, 3),
    (570, Enter, 3), // Salir al menú.
    (620, ArrowUp, 3),
    (660, Enter, 3),
    (690, KeyW, 60),
    (690, ArrowUp, 60),
    (770, KeyE, 3),
    (800, KeyJ, 3),
    (840, KeyK, 3),
    (900, KeyD, 60),
    (900, ShiftRight, 3),
    (1000, KeyR, 3),
];

fn teclear(g: Res<Guion>, ventana: Single<Entity, With<bevy::window::PrimaryWindow>>, mut salida: MessageWriter<KeyboardInput>) {
    let Some(teclas) = g.teclas else { return };
    for &(cuando, key_code, dura) in teclas {
        let state = if g.cuadro == cuando {
            ButtonState::Pressed
        } else if g.cuadro == cuando + dura {
            ButtonState::Released
        } else {
            continue;
        };
        salida.write(KeyboardInput {
            key_code,
            logical_key: match key_code {
                Digit0 | Digit1 | Digit2 | Digit7 | Period => Key::Character(match key_code { Digit0 => "0", Digit1 => "1", Digit2 => "2", Digit7 => "7", _ => "." }.into()),
                _ => Key::Dead(None),
            },
            state,
            text: None,
            repeat: false,
            window: *ventana,
        });
    }
}

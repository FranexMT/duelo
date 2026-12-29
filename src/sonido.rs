//! Efectos y música sintetizados al arrancar.

use bevy::audio::{AddAudioSource, Volume};
use bevy::prelude::*;
use std::f32::consts::TAU;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

use crate::actor::{Actor, Bando, Estado, Suceso};
use crate::azar::Azar;
use crate::datos::{Efecto, Elemento};
use crate::objetos::Que;
use crate::compas::{Compas, Juicio};
use crate::musica::{Mando, MusicaPropia, componer};
use crate::partida::*;
use crate::registro::Opciones;

const HZ: f32 = 22050.0;

fn volumen_musica(nivel: u8) -> Volume {
    Volume::Linear(0.68 * nivel as f32 / 8.0)
}

#[derive(Resource)]
struct Banco {
    aviso: Handle<AudioSource>,
    tajo: Handle<AudioSource>,
    tajo_grave: Handle<AudioSource>,
    golpe: Handle<AudioSource>,
    golpazo: Handle<AudioSource>,
    metal: Handle<AudioSource>,
    parada: Handle<AudioSource>,
    explosion: Handle<AudioSource>,
    magia: Handle<AudioSource>,
    especial: Handle<AudioSource>,
    muerte: Handle<AudioSource>,
    dolor: Handle<AudioSource>,
    cura: Handle<AudioSource>,
    palma: Handle<AudioSource>,
    puno: Handle<AudioSource>,
    filo: Handle<AudioSource>,
    fuego: Handle<AudioSource>,
    rayo: Handle<AudioSource>,
    hielo: Handle<AudioSource>,
    luna: Handle<AudioSource>,
    aire: Handle<AudioSource>,
    contra: Handle<AudioSource>,
    rompe: Handle<AudioSource>,
    saca: Handle<AudioSource>,
}

impl Banco {
    fn elemento(&self, e: Elemento) -> &Handle<AudioSource> {
        match e {
            Elemento::Fuego => &self.fuego,
            Elemento::Rayo => &self.rayo,
            Elemento::Hielo => &self.hielo,
            Elemento::Luna => &self.luna,
        }
    }
}

#[derive(Component)]
pub struct Musica;

/// Acceso al reproductor de la música propia.
#[derive(Resource, Clone)]
pub struct Reproductor(pub Arc<Mando>);

/// De 0 (calma) a 2: decide qué capas suenan y cuántas notas doradas hay.
#[derive(Resource, Default)]
pub struct Intensidad(pub usize);

/// Se alterna con la tecla M.
#[derive(Resource, Default)]
pub struct Silencio(pub bool);

pub struct SonidoPlugin;

impl Plugin for SonidoPlugin {
    fn build(&self, app: &mut App) {
        app.add_audio_source::<MusicaPropia>()
            .init_resource::<Silencio>()
            .init_resource::<Intensidad>()
            .add_systems(Startup, preparar)
            .add_systems(Update, (sonar.after(Simulacion).run_if(in_state(Pantalla::Juego)), avisar.after(Simulacion).run_if(in_state(Pantalla::Juego)), silenciar, animar_musica));
    }
}

fn wav(muestras: &[f32]) -> Vec<u8> {
    let n = muestras.len() as u32 * 2;
    let hz = HZ as u32;
    let mut b = Vec::with_capacity(44 + n as usize);
    b.extend(b"RIFF");
    b.extend((36 + n).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(hz.to_le_bytes());
    b.extend((hz * 2).to_le_bytes());
    b.extend(2u16.to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(b"data");
    b.extend(n.to_le_bytes());
    for m in muestras {
        b.extend(((m.clamp(-1.0, 1.0) * 32000.0) as i16).to_le_bytes());
    }
    b
}

/// Tono con barrido de frecuencia más ruido filtrado, ambos con caída exponencial.
fn sintetizar(dura: f32, f0: f32, f1: f32, tono: f32, ruido: f32, filtro: f32, caida: f32, cuadrada: bool) -> Vec<f32> {
    let mut azar = Azar::new(31);
    let (mut fase, mut suave) = (0.0f32, 0.0f32);
    let n = (dura * HZ) as usize;
    (0..n)
        .map(|i| {
            let k = i as f32 / n as f32;
            fase += (f0 * (f1 / f0).powf(k)) / HZ;
            let mut s = (fase * TAU).sin();
            if cuadrada {
                s = s.signum() * 0.5;
            }
            suave += (azar.rango(-1.0, 1.0) - suave) * filtro;
            let entrada = (i as f32 / 60.0).min(1.0);
            (s * tono + suave * ruido) * (-k * caida).exp() * entrada * (1.0 - k)
        })
        .collect()
}

fn sumar(mut a: Vec<f32>, b: Vec<f32>, desde: f32) -> Vec<f32> {
    let d = (desde * HZ) as usize;
    if a.len() < d + b.len() {
        a.resize(d + b.len(), 0.0);
    }
    for (i, m) in b.into_iter().enumerate() {
        a[d + i] += m;
    }
    a
}

/// Más capas cuanto más arde la pelea. Cambia al empezar un compás.
fn animar_musica(
    c: Res<Compas>,
    r: Res<Reproductor>,
    pantalla: Res<State<Pantalla>>,
    p: Res<Partida>,
    actores: Query<&Actor>,
    mut i: ResMut<Intensidad>,
    mut ultimo: Local<i64>,
    mut hasta: Local<i64>,
) {
    let compas = (c.pos / 4.0).floor() as i64;
    if compas == *ultimo {
        return;
    }
    *ultimo = compas;
    let vivos = actores.iter().filter(|a| a.vivo() && a.bando == Bando::Enemigo).count();
    let jefe = p.modo == Modo::Duelo || actores.iter().any(|a| a.vivo() && a.clase.es_jefe() && a.bando == Bando::Enemigo);
    let quiere = match pantalla.get() {
        Pantalla::Juego if vivos == 0 => 0,
        Pantalla::Juego if jefe || vivos >= 4 || c.rango() >= 2 => 2,
        Pantalla::Juego => 1,
        _ => 0,
    };
    // Sube al momento; para bajar espera dos compases.
    if quiere >= i.0 {
        *hasta = compas + 2;
    }
    if quiere > i.0 || (quiere < i.0 && compas >= *hasta) {
        i.0 = quiere;
        r.0.intensidad.store(quiere as u32, Relaxed);
    }
}

fn preparar(opciones: Res<Opciones>, mut commands: Commands, mut fuentes: ResMut<Assets<AudioSource>>, mut musicas: ResMut<Assets<MusicaPropia>>) {
    let musica = componer();
    commands.insert_resource(Reproductor(musica.mando.clone()));
    let s = sintetizar;
    let mut f = |m: Vec<f32>| fuentes.add(AudioSource { bytes: wav(&m).into() });
    commands.insert_resource(Banco {
        aviso: f(sumar(s(0.105, 920.0, 440.0, 0.72, 0.16, 0.7, 5.0, false),
            s(0.075, 1420.0, 1100.0, 0.28, 0.12, 0.8, 5.0, false), 0.0)),
        tajo: f(s(0.18, 700.0, 250.0, 0.0, 1.0, 0.35, 2.0, false)),
        tajo_grave: f(s(0.3, 300.0, 90.0, 0.12, 1.2, 0.16, 1.8, false)),
        golpe: f(s(0.17, 260.0, 80.0, 0.8, 0.9, 0.5, 4.0, false)),
        golpazo: f(s(0.4, 170.0, 36.0, 1.2, 1.0, 0.3, 4.0, false)),
        metal: f(sumar(s(0.25, 1250.0, 1180.0, 0.35, 0.5, 0.8, 5.0, true), s(0.25, 1890.0, 1870.0, 0.25, 0.0, 0.1, 5.0, false), 0.0)),
        // Campanazo largo con un golpe grave debajo: el parry tiene que sonar a premio.
        parada: f(sumar(
            sumar(s(0.9, 1660.0, 1650.0, 0.45, 0.45, 0.9, 4.5, false), s(0.9, 2490.0, 2480.0, 0.32, 0.0, 0.1, 4.0, false), 0.012),
            s(0.22, 220.0, 60.0, 0.6, 0.3, 0.4, 4.0, false),
            0.0,
        )),
        puno: f(sumar(s(0.16, 190.0, 52.0, 1.0, 0.5, 0.3, 4.5, false), s(0.05, 900.0, 300.0, 0.15, 1.0, 0.8, 5.0, false), 0.0)),
        filo: f(sumar(s(0.24, 2300.0, 1500.0, 0.22, 0.9, 0.85, 5.0, false), s(0.16, 210.0, 70.0, 0.6, 0.4, 0.4, 4.0, false), 0.01)),
        fuego: f(sumar(s(0.5, 130.0, 48.0, 0.5, 1.5, 0.2, 2.6, false), s(0.3, 700.0, 160.0, 0.0, 0.7, 0.6, 3.0, false), 0.0)),
        rayo: f(sumar(s(0.28, 1700.0, 70.0, 0.45, 1.2, 0.95, 4.0, true), s(0.14, 2600.0, 300.0, 0.3, 0.9, 0.9, 5.0, true), 0.07)),
        hielo: f([(2093.0, 0.0), (2637.0, 0.035), (3520.0, 0.07), (4186.0, 0.11)]
            .into_iter()
            .fold(s(0.12, 3000.0, 2000.0, 0.0, 0.8, 0.95, 5.0, false), |a, (hz, desde)| sumar(a, s(0.42, hz, hz * 0.995, 0.2, 0.05, 0.9, 5.0, false), desde))),
        luna: f(sumar(s(0.5, 880.0, 1318.0, 0.3, 0.25, 0.5, 3.0, false), s(0.5, 1322.0, 1980.0, 0.2, 0.0, 0.1, 3.0, false), 0.03)),
        aire: f(sumar(s(0.3, 420.0, 90.0, 0.2, 1.4, 0.25, 2.5, false), s(0.2, 120.0, 45.0, 0.9, 0.0, 0.1, 3.0, false), 0.0)),
        contra: f(sumar(s(0.5, 150.0, 34.0, 1.2, 0.9, 0.3, 3.6, false), s(0.7, 1318.0, 1310.0, 0.35, 0.1, 0.8, 4.0, false), 0.0)),
        rompe: f(sumar(s(0.3, 1500.0, 500.0, 0.3, 1.2, 0.95, 4.0, true), s(0.4, 2800.0, 2300.0, 0.25, 0.5, 0.95, 4.0, false), 0.06)),
        saca: f(sumar(s(0.3, 1200.0, 2500.0, 0.15, 0.8, 0.8, 2.0, false), s(0.7, 2500.0, 2490.0, 0.3, 0.0, 0.1, 4.0, false), 0.16)),
        explosion: f(sumar(s(0.9, 120.0, 26.0, 1.2, 1.4, 0.16, 3.4, false), s(0.4, 500.0, 60.0, 0.3, 0.8, 0.6, 4.0, false), 0.0)),
        magia: f(s(0.35, 480.0, 1100.0, 0.3, 0.3, 0.2, 3.0, false)),
        especial: f(sumar(s(0.7, 110.0, 880.0, 0.4, 0.35, 0.15, 0.8, false), s(0.7, 111.5, 1320.0, 0.15, 0.0, 0.1, 0.8, true), 0.0)),
        muerte: f(sumar(s(0.5, 240.0, 40.0, 0.7, 1.0, 0.4, 3.0, false), s(0.4, 900.0, 200.0, 0.1, 0.7, 0.9, 3.0, true), 0.08)),
        dolor: f(s(0.28, 210.0, 90.0, 0.7, 0.7, 0.25, 3.0, true)),
        palma: f(sumar(s(0.12, 1900.0, 1200.0, 0.1, 1.0, 0.75, 6.0, false), s(0.1, 220.0, 120.0, 0.5, 0.3, 0.4, 6.0, false), 0.0)),
        cura: f(sumar(s(0.5, 523.0, 523.0, 0.4, 0.0, 0.1, 3.0, false), s(0.7, 784.0, 784.0, 0.4, 0.0, 0.1, 3.0, false), 0.13)),
    });
    commands.spawn((
        AudioPlayer(musicas.add(musica)),
        PlaybackSettings { volume: volumen_musica(opciones.musica), ..PlaybackSettings::LOOP },
        Musica,
    ));
}

// Un solo toque de madera medio pulso antes de un ataque físico cercano.
// No se dispara para proyectiles, invocaciones o golpes entre jugadores.
fn avisar(
    mut commands: Commands, tiempo: Res<Time>, compas: Res<Compas>,
    banco: Res<Banco>, silencio: Res<Silencio>, opciones: Res<Opciones>,
    actores: Query<(&Actor, &Transform)>, mut ultimo: Local<Option<i64>>,
) {
    if silencio.0 || opciones.efectos == 0 || !compas.activo() { return; }
    let proximo = compas.pos.ceil() as i64;
    if *ultimo == Some(proximo) { return; }
    let aviso = compas.periodo * 0.5;
    let peligro = actores.iter().any(|(a, tf)| {
        let Estado::Ataque { atq, .. } = a.estado else { return false };
        if a.es_jugable() || !matches!(atq.efecto, Efecto::Tajo | Efecto::Onda | Efecto::Sombra | Efecto::Reventar) {
            return false;
        }
        let falta = (atq.desde - a.t) / atq.vel / a.tempo;
        if falta <= 0.0 || falta > aviso || falta + tiempo.delta_secs() <= aviso { return false; }
        actores.iter().any(|(h, t)| h.bando == Bando::Heroe && h.vivo()
            && t.translation.distance(tf.translation) < atq.alcance + 3.0)
    });
    if peligro {
        *ultimo = Some(proximo);
        let volumen = 0.35 * opciones.efectos as f32 / 8.0;
        commands.spawn((AudioPlayer(banco.aviso.clone()), PlaybackSettings {
            volume: Volume::Linear(volumen), ..PlaybackSettings::DESPAWN
        }));
    }
}

fn sonar(
    mut commands: Commands,
    banco: Res<Banco>,
    silencio: Res<Silencio>,
    opciones: Res<Opciones>,
    mut azar: Local<Azar>,
    mut sucesos: MessageReader<Suceso>,
) {
    // Varios impactos en el mismo cuadro no deben tapar el bombo.
    let mut voces = 0u32;
    let mut tocar = |h: &Handle<AudioSource>, vol: f32| {
        voces += 1;
        let vol = vol * opciones.efectos as f32 / 8.0 / (voces as f32).sqrt();
        if silencio.0 || vol <= 0.0 {
            return;
        }
        // Tono algo distinto cada vez, para que no suene a repetición.
        let ajuste = PlaybackSettings { volume: Volume::Linear(vol), speed: azar.rango(0.9, 1.12), ..PlaybackSettings::DESPAWN };
        commands.spawn((AudioPlayer(h.clone()), ajuste));
    };
    for s in sucesos.read() {
        // Sobre el golpe suena además su elemento.
        if let Suceso::Impacto { elemento: Some(e), a_heroe: false, .. } = *s {
            tocar(banco.elemento(e), 0.35);
        }
        let (h, vol) = match *s {
            Suceso::Impacto { a_heroe: true, .. } => (&banco.dolor, 0.7),
            Suceso::Impacto { dano, .. } if dano > 34.0 => (&banco.golpazo, 0.75),
            Suceso::Impacto { filo: true, .. } => (&banco.filo, 0.6),
            Suceso::Impacto { .. } => (&banco.puno, 0.7),
            Suceso::Bloqueo { .. } | Suceso::GuardiaRota { .. } => (&banco.metal, 0.5),
            Suceso::Parada { .. } => (&banco.parada, 0.8),
            Suceso::EsquivaPerfecta { .. } => (&banco.magia, 0.6),
            Suceso::Silbido { grave: true } => (&banco.tajo_grave, 0.55),
            Suceso::Salto { doble, .. } => (&banco.tajo, if doble { 0.4 } else { 0.2 }),
            Suceso::Desliza { inicio: true, .. } => (&banco.tajo_grave, 0.35),
            Suceso::Aterriza { .. } => (&banco.golpe, 0.16),
            Suceso::Silbido { .. } | Suceso::Esquiva { .. } => (&banco.tajo, 0.35),
            Suceso::Onda { .. } => (&banco.explosion, 0.7),
            Suceso::Explosion { radio, .. } => (&banco.explosion, if radio > 1.5 { 0.9 } else { 0.25 }),
            Suceso::Disparo { .. } => (&banco.magia, 0.45),
            Suceso::Especial { .. } | Suceso::Invocar { .. } => (&banco.especial, 0.6),
            Suceso::Muerte { .. } => (&banco.muerte, 0.65),
            Suceso::Cura { .. } => (&banco.cura, 0.5),
            Suceso::Nota { dorada: true, .. } => (&banco.cura, 0.4),
            Suceso::Nota { juicio: Juicio::Perfecto, .. } => (&banco.palma, 0.5),
            Suceso::Estallido { .. } => (&banco.golpazo, 0.8),
            Suceso::Remate { .. } => (&banco.parada, 0.7),
            Suceso::Pisoton { .. } => (&banco.golpe, 0.6),
            Suceso::Corte { .. } => (&banco.tajo, 0.55),
            Suceso::Rayo { .. } => (&banco.rayo, 0.65),
            Suceso::Contra { .. } => (&banco.contra, 0.9),
            Suceso::Rompe { .. } => (&banco.rompe, 0.8),
            Suceso::Final { elemento, .. } => (elemento.map_or(&banco.aire, |e| banco.elemento(e)), 0.85),
            Suceso::Escudo { .. } => (&banco.parada, 0.6),
            Suceso::Fenix { .. } => (&banco.explosion, 0.9),
            Suceso::Cofre { .. } => (&banco.magia, 0.5),
            Suceso::CofreAbre { .. } => (&banco.especial, 0.55),
            Suceso::Recoge { que: Que::Arma(_), .. } => (&banco.saca, 0.8),
            Suceso::Recoge { .. } => (&banco.cura, 0.75),
            Suceso::Quemadura { .. } | Suceso::Desliza { .. } | Suceso::Aviso { .. } | Suceso::Aparicion { .. } | Suceso::Arenga { .. } | Suceso::Nota { .. } => continue,
        };
        tocar(h, vol);
    }
}

#[allow(clippy::type_complexity)]
fn silenciar(
    teclas: Res<ButtonInput<KeyCode>>,
    escucha: Res<crate::escucha::Escucha>,
    opciones: Res<Opciones>,
    mut s: ResMut<Silencio>,
    mut musica: Query<&mut AudioSink, With<Musica>>,
) {
    if teclas.just_pressed(KeyCode::KeyM) {
        s.0 = !s.0;
    }
    // La música del juego calla cuando el jugador pone la suya.
    let callar = s.0 || escucha.oyendo;
    for mut m in &mut musica {
        let vol = volumen_musica(opciones.musica);
        if m.volume() != vol && !m.is_muted() {
            m.set_volume(vol);
        }
        if m.is_muted() != callar {
            if callar { m.mute() } else { m.unmute() }
        }
    }
}

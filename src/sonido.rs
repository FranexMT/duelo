//! Efectos y música sintetizados al arrancar.

use bevy::audio::Volume;
use bevy::prelude::*;
use std::f32::consts::TAU;

use crate::actor::Suceso;
use crate::azar::Azar;
use crate::compas::Juicio;
use crate::partida::*;
use crate::registro::Opciones;

const HZ: f32 = 22050.0;

#[derive(Resource)]
struct Banco {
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
}

#[derive(Component)]
pub struct Musica;

/// Tempo de la música del juego.
pub const PPM_PROPIA: f32 = 104.0;

/// Se alterna con la tecla M.
#[derive(Resource, Default)]
pub struct Silencio(pub bool);

pub struct SonidoPlugin;

impl Plugin for SonidoPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Silencio>()
            .add_systems(Startup, preparar)
            .add_systems(Update, (sonar.after(Simulacion).run_if(in_state(Pantalla::Juego)), silenciar));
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

/// Ocho compases lentos en re menor: tambores graves, bajo y un coro sintético.
fn musica() -> Vec<f32> {
    let paso = 60.0 / PPM_PROPIA / 4.0;
    let total = (paso * 128.0 * HZ) as usize;
    let mut m = vec![0.0f32; total];
    let mut pegar = |s: &[f32], en: usize, vol: f32| {
        let d = (en as f32 * paso * HZ) as usize;
        for (i, v) in s.iter().enumerate() {
            // Las colas que pasan del final vuelven al inicio: el bucle no corta.
            m[(d + i) % total] += v * vol;
        }
    };
    let nota = |semi: i32, base: f32| base * 2f32.powf(semi as f32 / 12.0);
    let tambor = sintetizar(0.5, 95.0, 36.0, 1.1, 0.35, 0.12, 4.0, false);
    let toque = sintetizar(0.2, 190.0, 110.0, 0.5, 0.5, 0.3, 5.0, false);
    let raices = [0, 0, -4, -4, -2, -2, -5, 0];
    for compas in 0..8 {
        for p in 0..16 {
            let en = compas * 16 + p;
            if matches!(p, 0 | 3 | 8 | 11) {
                pegar(&tambor, en, if p == 0 { 0.7 } else { 0.42 });
            }
            if matches!(p, 6 | 12 | 14) {
                pegar(&toque, en, 0.2);
            }
            if p % 2 == 0 {
                let f = nota(raices[compas] + if p % 8 == 6 { 7 } else { 0 }, 73.4);
                pegar(&sintetizar(paso * 1.8, f, f, 0.8, 0.0, 0.1, 2.5, true), en, 0.2);
            }
        }
        // Acorde sostenido con entrada suave.
        for (semi, vol) in [(0, 0.09), (7, 0.07), (if raices[compas] == 0 { 3 } else { 4 }, 0.06), (12, 0.045)] {
            for desafina in [0.997, 1.004] {
                let f = nota(raices[compas] + semi, 146.8) * desafina;
                let n = (paso * 17.0 * HZ) as usize;
                let voz: Vec<f32> = (0..n)
                    .map(|i| {
                        let (t, k) = (i as f32 / HZ, i as f32 / n as f32);
                        let s = (t * f * TAU).sin() + 0.4 * (t * f * 2.0 * TAU).sin() + 0.2 * (t * f * 3.0 * TAU).sin();
                        s * (k * std::f32::consts::PI).sin().powf(0.6)
                    })
                    .collect();
                pegar(&voz, compas * 16, vol);
            }
        }
    }
    m
}

fn preparar(mut commands: Commands, mut fuentes: ResMut<Assets<AudioSource>>) {
    let s = sintetizar;
    let mut f = |m: Vec<f32>| fuentes.add(AudioSource { bytes: wav(&m).into() });
    commands.insert_resource(Banco {
        tajo: f(s(0.18, 700.0, 250.0, 0.0, 1.0, 0.35, 2.0, false)),
        tajo_grave: f(s(0.3, 300.0, 90.0, 0.12, 1.2, 0.16, 1.8, false)),
        golpe: f(s(0.17, 260.0, 80.0, 0.8, 0.9, 0.5, 4.0, false)),
        golpazo: f(s(0.4, 170.0, 36.0, 1.2, 1.0, 0.3, 4.0, false)),
        metal: f(sumar(s(0.25, 1250.0, 1180.0, 0.35, 0.5, 0.8, 5.0, true), s(0.25, 1890.0, 1870.0, 0.25, 0.0, 0.1, 5.0, false), 0.0)),
        parada: f(sumar(s(0.7, 1660.0, 1650.0, 0.5, 0.35, 0.9, 5.0, false), s(0.7, 2490.0, 2480.0, 0.35, 0.0, 0.1, 5.0, false), 0.015)),
        explosion: f(sumar(s(0.9, 120.0, 26.0, 1.2, 1.4, 0.16, 3.4, false), s(0.4, 500.0, 60.0, 0.3, 0.8, 0.6, 4.0, false), 0.0)),
        magia: f(s(0.35, 480.0, 1100.0, 0.3, 0.3, 0.2, 3.0, false)),
        especial: f(sumar(s(0.7, 110.0, 880.0, 0.4, 0.35, 0.15, 0.8, false), s(0.7, 111.5, 1320.0, 0.15, 0.0, 0.1, 0.8, true), 0.0)),
        muerte: f(sumar(s(0.5, 240.0, 40.0, 0.7, 1.0, 0.4, 3.0, false), s(0.4, 900.0, 200.0, 0.1, 0.7, 0.9, 3.0, true), 0.08)),
        dolor: f(s(0.28, 210.0, 90.0, 0.7, 0.7, 0.25, 3.0, true)),
        palma: f(sumar(s(0.12, 1900.0, 1200.0, 0.1, 1.0, 0.75, 6.0, false), s(0.1, 220.0, 120.0, 0.5, 0.3, 0.4, 6.0, false), 0.0)),
        cura: f(sumar(s(0.5, 523.0, 523.0, 0.4, 0.0, 0.1, 3.0, false), s(0.7, 784.0, 784.0, 0.4, 0.0, 0.1, 3.0, false), 0.13)),
    });
    commands.spawn((
        AudioPlayer(f(musica())),
        PlaybackSettings { volume: Volume::Linear(0.34), ..PlaybackSettings::LOOP },
        Musica,
    ));
}

fn sonar(
    mut commands: Commands,
    banco: Res<Banco>,
    silencio: Res<Silencio>,
    opciones: Res<Opciones>,
    mut azar: ResMut<Azar>,
    mut sucesos: MessageReader<Suceso>,
) {
    for s in sucesos.read() {
        let (h, vol) = match *s {
            Suceso::Impacto { a_heroe: true, .. } => (&banco.dolor, 0.7),
            Suceso::Impacto { dano, .. } if dano > 34.0 => (&banco.golpazo, 0.75),
            Suceso::Impacto { .. } => (&banco.golpe, 0.6),
            Suceso::Bloqueo { .. } | Suceso::GuardiaRota { .. } => (&banco.metal, 0.5),
            Suceso::Parada { .. } => (&banco.parada, 0.8),
            Suceso::EsquivaPerfecta { .. } => (&banco.magia, 0.6),
            Suceso::Silbido { grave: true } => (&banco.tajo_grave, 0.55),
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
            Suceso::Aviso { .. } | Suceso::Aparicion { .. } | Suceso::Arenga { .. } | Suceso::Nota { .. } => continue,
        };
        let vol = vol * opciones.efectos as f32 / 8.0;
        if silencio.0 || vol <= 0.0 {
            continue;
        }
        // Tono algo distinto cada vez, para que no suene a repetición.
        let ajuste = PlaybackSettings { volume: Volume::Linear(vol), speed: azar.rango(0.9, 1.12), ..PlaybackSettings::DESPAWN };
        commands.spawn((AudioPlayer(h.clone()), ajuste));
    }
}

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
        let vol = Volume::Linear(0.34 * opciones.musica as f32 / 8.0);
        if m.volume() != vol && !m.is_muted() {
            m.set_volume(vol);
        }
        if m.is_muted() != callar {
            if callar { m.mute() } else { m.unmute() }
        }
    }
}

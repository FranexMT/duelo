//! Teclado, ratón y mando.

use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

use crate::actor::*;
use crate::camara::{Camara, Fijado};
use crate::partida::*;
use crate::registro::Opciones;

pub struct JugadorPlugin;

impl Plugin for JugadorPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (mirar, fijar, controlar).chain().before(Simulacion).run_if(in_state(Pantalla::Juego)))
            .add_systems(OnEnter(Pantalla::Juego), |c: Single<&mut CursorOptions, With<PrimaryWindow>>| atrapar(c, true))
            .add_systems(OnExit(Pantalla::Juego), |c: Single<&mut CursorOptions, With<PrimaryWindow>>| atrapar(c, false));
    }
}

fn atrapar(mut c: Single<&mut CursorOptions, With<PrimaryWindow>>, si: bool) {
    c.visible = !si;
    c.grab_mode = if si { CursorGrabMode::Locked } else { CursorGrabMode::None };
}

#[allow(clippy::too_many_arguments)]
fn mirar(
    raton: Res<AccumulatedMouseMotion>,
    teclas: Res<ButtonInput<KeyCode>>,
    mandos: Query<&Gamepad>,
    real: Res<Time<Real>>,
    fijado: Res<Fijado>,
    partida: Res<Partida>,
    opciones: Res<Opciones>,
    mut c: Single<&mut Camara>,
) {
    if partida.automatico {
        return;
    }
    let dt = real.delta_secs();
    let eje = |a, b| teclas.pressed(b) as i32 as f32 - teclas.pressed(a) as i32 as f32;
    let sensible = opciones.sensibilidad as f32 / 5.0;
    let mut d = raton.delta * 0.0032 * sensible;
    d += Vec2::new(eje(KeyCode::ArrowLeft, KeyCode::ArrowRight), eje(KeyCode::ArrowUp, KeyCode::ArrowDown)) * dt * 2.4;
    for m in &mandos {
        d += m.right_stick() * Vec2::new(1.0, -1.0) * dt * 3.2 * sensible;
    }
    if opciones.invertir {
        d.y = -d.y;
    }
    if fijado.0.is_none() {
        c.giro -= d.x;
        c.inclina = (c.inclina + d.y).clamp(-0.12, 1.15);
    }
}

fn fijar(
    teclas: Res<ButtonInput<KeyCode>>,
    raton: Res<ButtonInput<MouseButton>>,
    mandos: Query<&Gamepad>,
    cam: Single<&Camara>,
    heroe: Query<&Transform, With<Jugador>>,
    otros: Query<(Entity, &Actor, &Transform), Without<Jugador>>,
    mut fijado: ResMut<Fijado>,
) {
    let Ok(h) = heroe.single() else { return };
    let vivo = |e: Entity| otros.get(e).is_ok_and(|(_, a, _)| a.vivo());
    let elegir = |menos: Option<Entity>| {
        otros
            .iter()
            .filter(|(e, a, _)| a.vivo() && Some(*e) != menos)
            .map(|(e, _, tf)| {
                let d = tf.translation - h.translation;
                (e, d.length() * (1.6 - cam.frente().dot(d.normalize_or_zero())))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(e, _)| e)
    };
    let pulsa = teclas.just_pressed(KeyCode::Tab)
        || raton.just_pressed(MouseButton::Middle)
        || mandos.iter().any(|m| m.just_pressed(GamepadButton::RightThumb));
    if pulsa {
        fijado.0 = if fijado.0.is_some() { None } else { elegir(None) };
    } else if fijado.0.is_some_and(|e| !vivo(e)) {
        // Al caer el objetivo pasa al siguiente.
        fijado.0 = elegir(fijado.0);
    }
}

#[allow(clippy::too_many_arguments)]
fn controlar(
    teclas: Res<ButtonInput<KeyCode>>,
    raton: Res<ButtonInput<MouseButton>>,
    mandos: Query<&Gamepad>,
    cam: Single<&Camara>,
    fijado: Res<Fijado>,
    partida: Res<Partida>,
    mut heroe: Query<(&mut Actor, &Transform), With<Jugador>>,
    otros: Query<(&Actor, &Transform), Without<Jugador>>,
) {
    if partida.automatico {
        return;
    }
    let Ok((mut a, tf)) = heroe.single_mut() else { return };
    use KeyCode::*;
    let eje = |x, y| teclas.pressed(y) as i32 as f32 - teclas.pressed(x) as i32 as f32;
    let mut m = Vec2::new(eje(KeyA, KeyD), eje(KeyS, KeyW));
    let mut accion = None;
    let mut bloquear = teclas.pressed(ShiftLeft) || teclas.pressed(KeyU);
    if raton.just_pressed(MouseButton::Left) || teclas.just_pressed(KeyJ) {
        accion = Some(Accion::Ligero);
    }
    if raton.just_pressed(MouseButton::Right) || teclas.just_pressed(KeyK) {
        accion = Some(Accion::Fuerte);
    }
    if teclas.just_pressed(KeyQ) || teclas.just_pressed(KeyL) {
        accion = Some(Accion::Especial);
    }
    if teclas.just_pressed(Space) {
        accion = Some(Accion::Esquivar);
    }
    for g in &mandos {
        m += g.left_stick();
        bloquear |= g.pressed(GamepadButton::LeftTrigger);
        for (b, x) in [
            (GamepadButton::RightTrigger, Accion::Ligero),
            (GamepadButton::RightTrigger2, Accion::Fuerte),
            (GamepadButton::West, Accion::Especial),
            (GamepadButton::East, Accion::Esquivar),
        ] {
            if g.just_pressed(b) {
                accion = Some(x);
            }
        }
    }
    let frente = cam.frente();
    let derecha = frente.cross(Vec3::Y);
    let mover = (frente * m.y + derecha * m.x).clamp_length_max(1.0);
    let pos = tf.translation;

    let mirar = fijado.0.and_then(|e| otros.get(e).ok()).map(|(_, t)| t.translation);
    // Sin objetivo fijado, los ataques buscan al enemigo más centrado y cercano.
    let alcance = if a.clase.ficha().distancia { 18.0 } else { 6.5 };
    let hacia = if mover.length_squared() > 0.05 { mover.normalize() } else { frente };
    let apuntar = mirar.or_else(|| {
        otros
            .iter()
            .filter(|(o, _)| o.vivo())
            .filter_map(|(_, t)| {
                let d = (t.translation - pos).with_y(0.0);
                let (dist, cos) = (d.length(), d.normalize_or_zero().dot(hacia));
                (dist < alcance && (cos > 0.1 || dist < 2.5)).then_some((t.translation, dist * (1.8 - cos)))
            })
            .min_by(|x, y| x.1.total_cmp(&y.1))
            .map(|(p, _)| p)
    });
    a.intencion = Intencion { mover: Vec2::new(mover.x, mover.z), accion, bloquear, mirar, apuntar };
}

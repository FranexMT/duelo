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
        app.add_systems(Update, ((mirar, fijar).run_if(not(versus)), controlar.run_if(not(partida_en_dos))).chain().before(Simulacion).run_if(in_state(Pantalla::Juego)))
            .add_systems(Update, controlar_local.after(fijar).before(Simulacion).run_if(in_state(Pantalla::Juego)).run_if(partida_en_dos))
            .add_systems(OnEnter(Pantalla::Juego), |c: Single<&mut CursorOptions, With<PrimaryWindow>>| atrapar(c, true))
            .add_systems(OnExit(Pantalla::Juego), |c: Single<&mut CursorOptions, With<PrimaryWindow>>| atrapar(c, false));
    }
}

fn atrapar(mut c: Single<&mut CursorOptions, With<PrimaryWindow>>, si: bool) {
    c.visible = !si;
    c.grab_mode = if si { CursorGrabMode::Locked } else { CursorGrabMode::None };
}

/// Qué mandos lleva cada jugador. A solas valen todos; entre dos, uno solo es para el
/// segundo, que así deja el teclado al primero, y con dos hay uno para cada uno.
pub fn mandos_de(j: usize, dos: bool, mandos: &Query<(Entity, &Gamepad)>) -> Vec<Entity> {
    let mut v: Vec<_> = mandos.iter().map(|m| m.0).collect();
    // Por orden de conexión: comparar entidades directamente no lo respeta.
    v.sort_by_key(|e| e.index_u32());
    match (dos, v.len()) {
        (false, _) => v,
        (_, 1) => if j == 1 { v } else { Vec::new() },
        _ => v.get(j).copied().into_iter().collect(),
    }
}

#[allow(clippy::too_many_arguments)]
fn mirar(
    raton: Res<AccumulatedMouseMotion>,
    teclas: Res<ButtonInput<KeyCode>>,
    mandos: Query<(Entity, &Gamepad)>,
    real: Res<Time<Real>>,
    fijado: Res<Fijado>,
    partida: Res<Partida>,
    opciones: Res<Opciones>,
    mut cams: Query<&mut Camara>,
) {
    if partida.automatico {
        return;
    }
    use KeyCode::*;
    let dt = real.delta_secs();
    let eje = |a, b| teclas.pressed(b) as i32 as f32 - teclas.pressed(a) as i32 as f32;
    let sensible = opciones.sensibilidad as f32 / 5.0;
    for mut c in cams.iter_mut().filter(|c| partida.vistas().contains(&c.de)) {
        let mut d = if c.de == 0 || !partida.mitades() { raton.delta * 0.0032 * sensible } else { Vec2::ZERO };
        d += match (partida.mitades(), c.de) {
            (false, _) => Vec2::new(eje(ArrowLeft, ArrowRight), eje(ArrowUp, ArrowDown)),
            (_, 1) => Vec2::new(eje(Comma, Period), 0.0),
            _ => Vec2::ZERO,
        } * dt * 2.4;
        for (_, m) in mandos_de(c.de, partida.mitades(), &mandos).into_iter().filter_map(|e| mandos.get(e).ok()) {
            d += m.right_stick() * Vec2::new(1.0, -1.0) * dt * 3.2 * sensible;
        }
        if opciones.invertir {
            d.y = -d.y;
        }
        if fijado.0[c.de].is_none() {
            c.giro -= d.x;
            c.inclina = (c.inclina + d.y).clamp(-0.12, 1.15);
        }
    }
}

fn fijar(
    web: Option<Res<crate::navegador::Mando>>,
    teclas: Res<ButtonInput<KeyCode>>,
    raton: Res<ButtonInput<MouseButton>>,
    mandos: Query<(Entity, &Gamepad)>,
    partida: Res<Partida>,
    cams: Query<&Camara>,
    heroes: Query<(&Transform, &De), Heroico>,
    otros: Query<(Entity, &Actor, &Transform), Ajeno>,
    mut fijado: ResMut<Fijado>,
) {
    for (h, de) in heroes.iter().filter(|h| partida.vistas().contains(&h.1.0)) {
        let Some(cam) = cams.iter().find(|c| c.de == de.0) else { continue };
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
        let tecla = if de.0 == 0 || !partida.mitades() { teclas.just_pressed(KeyCode::Tab) || raton.just_pressed(MouseButton::Middle) } else { teclas.just_pressed(KeyCode::KeyH) || web.as_ref().is_some_and(|ref w| w.0.just_pressed(KeyCode::KeyH)) };
        let pulsa = tecla || mandos_de(de.0, partida.mitades(), &mandos).into_iter().filter_map(|e| mandos.get(e).ok()).any(|m| m.1.just_pressed(GamepadButton::RightThumb));
        let suyo = &mut fijado.0[de.0];
        if pulsa {
            *suyo = if suyo.is_some() { None } else { elegir(None) };
        } else if suyo.is_some_and(|e| !vivo(e)) {
            // Al caer el objetivo pasa al siguiente.
            *suyo = elegir(*suyo);
        }
    }
}

/// Botones del mando y lo que hacen.
const BOTONES: [(GamepadButton, Accion); 7] = [
    (GamepadButton::RightTrigger, Accion::Ligero),
    (GamepadButton::RightTrigger2, Accion::Fuerte),
    (GamepadButton::West, Accion::Especial),
    (GamepadButton::East, Accion::Esquivar),
    (GamepadButton::South, Accion::Saltar),
    (GamepadButton::LeftTrigger2, Accion::Deslizar),
    (GamepadButton::North, Accion::Lanzar),
];

/// Lo que pide un jugador en este cuadro, venga del teclado o del mando.
#[derive(Default)]
struct Pedido {
    /// Hacia los lados y hacia delante, según su cámara.
    m: Vec2,
    accion: Option<Accion>,
    bloquear: bool,
    para: bool,
    salta: bool,
}

impl Pedido {
    fn sumar(&mut self, g: &Gamepad) {
        self.m += g.left_stick();
        self.salta |= g.pressed(GamepadButton::South);
        self.bloquear |= g.pressed(GamepadButton::LeftTrigger);
        self.para |= g.just_pressed(GamepadButton::LeftTrigger);
        for (b, x) in BOTONES {
            if g.just_pressed(b) {
                self.accion = Some(x);
            }
        }
    }

    /// Lo convierte en órdenes para el héroe. Sin objetivo fijado, los ataques buscan
    /// al enemigo más centrado y cercano.
    fn intencion<'a>(self, a: &Actor, pos: Vec3, frente: Vec3, mirar: Option<Vec3>, otros: impl Iterator<Item = (&'a Actor, Vec3)> + Clone) -> Intencion {
        let derecha = frente.cross(Vec3::Y);
        let mover = (frente * self.m.y + derecha * self.m.x).clamp_length_max(1.0);
        let alcance = if a.estilo().distancia { 18.0 } else { 6.5 };
        let hacia = if mover.length_squared() > 0.05 { mover.normalize() } else { frente };
        let apuntar = mirar.or_else(|| {
            otros
                .clone()
                .filter(|(o, _)| o.vivo())
                .filter_map(|(_, p)| {
                    let d = (p - pos).with_y(0.0);
                    let (dist, cos) = (d.length(), d.normalize_or_zero().dot(hacia));
                    (dist < alcance && (cos > 0.1 || dist < 2.5)).then_some((p, dist * (1.8 - cos)))
                })
                .min_by(|x, y| x.1.total_cmp(&y.1))
                .map(|(p, _)| p)
        });
        // Al bloquear se encara a quien está a punto de golpear, no al más centrado.
        let golpea = otros
            .filter_map(|(o, p)| {
                let Estado::Ataque { atq, .. } = o.estado else { return None };
                (o.t < atq.hasta && p.distance(pos) < atq.alcance + 3.0).then_some((p, (atq.desde - o.t) / atq.vel / o.tempo))
            })
            .min_by(|x, y| x.1.total_cmp(&y.1))
            .map(|x| x.0);
        let apuntar = if self.para { golpea.or(apuntar) } else { apuntar };
        Intencion { mover: Vec2::new(mover.x, mover.z), accion: self.accion, bloquear: self.bloquear, para: self.para, corta_salto: !self.salta, mirar, apuntar }
    }
}

#[allow(clippy::too_many_arguments)]
fn controlar(
    teclas: Res<ButtonInput<KeyCode>>,
    raton: Res<ButtonInput<MouseButton>>,
    mandos: Query<&Gamepad>,
    cams: Query<&Camara>,
    fijado: Res<Fijado>,
    partida: Res<Partida>,
    mut actores: Query<(Entity, &mut Actor, &Transform, Option<&De>)>,
) {
    if partida.automatico {
        return;
    }
    // A solas, el único; en red, el de este equipo.
    let j = partida.vista.unwrap_or(0);
    let Some((e, a, tf, _)) = actores.iter().find(|x| x.3.is_some_and(|d| d.0 == j)) else { return };
    let Some(cam) = cams.iter().find(|c| c.de == j) else { return };
    use KeyCode::*;
    let eje = |x, y| teclas.pressed(y) as i32 as f32 - teclas.pressed(x) as i32 as f32;
    let mut p = Pedido {
        m: Vec2::new(eje(KeyA, KeyD), eje(KeyS, KeyW)),
        accion: None,
        bloquear: teclas.any_pressed([KeyF, KeyU]),
        para: teclas.any_just_pressed([KeyF, KeyU]),
        salta: teclas.pressed(Space),
    };
    for (si, accion) in [
        (teclas.just_pressed(KeyG), Accion::Lanzar),
        (raton.just_pressed(MouseButton::Left) || teclas.just_pressed(KeyJ), Accion::Ligero),
        (raton.just_pressed(MouseButton::Right) || teclas.just_pressed(KeyK), Accion::Fuerte),
        (teclas.any_just_pressed([KeyQ, KeyL]), Accion::Especial),
        (teclas.just_pressed(ShiftLeft), Accion::Esquivar),
        (teclas.just_pressed(Space), Accion::Saltar),
        (teclas.any_just_pressed([KeyC, ControlLeft]), Accion::Deslizar),
    ] {
        if si {
            p.accion = Some(accion);
        }
    }
    for g in &mandos {
        p.sumar(g);
    }
    let otros = actores.iter().filter(|x| x.1.bando != a.bando).map(|(_, o, t, _)| (o, t.translation));
    let mirar = if partida.versus() { otros.clone().next().map(|o| o.1) } else { fijado.0[j].and_then(|e| actores.get(e).ok()).map(|x| x.2.translation) };
    let intencion = p.intencion(a, tf.translation, cam.frente(), mirar, otros);
    if let Ok((_, mut a, ..)) = actores.get_mut(e) {
        a.intencion = intencion;
    }
}

/// Dos jugadores: cada uno con sus teclas o su mando y moviéndose según su cámara.
#[allow(clippy::too_many_arguments)]
pub fn controlar_local(
    web: Option<Res<crate::navegador::Mando>>,
    teclas: Res<ButtonInput<KeyCode>>,
    raton: Res<ButtonInput<MouseButton>>,
    mandos: Query<(Entity, &Gamepad)>,
    cams: Query<&Camara>,
    fijado: Option<Res<Fijado>>,
    partida: Res<Partida>,
    mut actores: Query<(Entity, &mut Actor, &Transform, Option<&De>)>,
) {
    if partida.automatico {
        return;
    }
    use KeyCode::*;
    let mut listas: Vec<(Entity, Intencion)> = Vec::new();
    for (e, a, tf, de) in &actores {
        let Some(De(j)) = de.copied() else { continue };
        let [izq, der, arriba, abajo, ligero, fuerte, especial, bloqueo, salto, esquiva, deslizar, lanzar] = if j == 0 {
            [KeyA, KeyD, KeyW, KeyS, KeyE, KeyR, KeyQ, KeyF, Space, ShiftLeft, KeyC, KeyG]
        } else {
            [ArrowLeft, ArrowRight, ArrowUp, ArrowDown, KeyJ, KeyK, KeyL, KeyU, KeyI, KeyO, ShiftRight, KeyP]
        };
        let teclas = if j == 1 { web.as_ref().filter(|w| w.1).map(|w| &w.0).unwrap_or(&*teclas) } else { &*teclas };
        let eje = |a, b| teclas.pressed(b) as i32 as f32 - teclas.pressed(a) as i32 as f32;
        let clic = |b| j == 0 && raton.just_pressed(b);
        let accion = [
            (salto, Accion::Saltar), (esquiva, Accion::Esquivar), (deslizar, Accion::Deslizar), (lanzar, Accion::Lanzar),
            (especial, Accion::Especial), (fuerte, Accion::Fuerte), (ligero, Accion::Ligero),
        ].into_iter().find_map(|(k, a)| teclas.just_pressed(k).then_some(a))
            .or_else(|| clic(MouseButton::Left).then_some(Accion::Ligero))
            .or_else(|| clic(MouseButton::Right).then_some(Accion::Fuerte));
        let mut p = Pedido {
            m: Vec2::new(eje(izq, der), eje(abajo, arriba)), accion,
            bloquear: teclas.pressed(bloqueo), para: teclas.just_pressed(bloqueo), salta: teclas.pressed(salto),
        };
        for g in mandos_de(j, true, &mandos).into_iter().filter_map(|e| mandos.get(e).ok()) {
            p.sumar(g.1);
        }
        let pos = tf.translation;
        let otros = actores.iter().filter(|(_, o, ..)| o.bando != a.bando).map(|(_, o, t, _)| (o, t.translation));
        // Uno contra otro, ambos se encaran siempre; en las oleadas, a quien hayan fijado.
        let mirar = if partida.juntos {
            fijado.as_ref().and_then(|f| f.0[j]).and_then(|e| actores.get(e).ok()).map(|(_, _, t, _)| t.translation)
        } else {
            otros.clone().next().map(|o| o.1)
        };
        let frente = cams.iter().find(|c| c.de == j).map(Camara::frente)
            .or_else(|| mirar.map(|m| (m - pos).with_y(0.0).normalize_or(Vec3::Z)))
            .unwrap_or(direccion(a.giro));
        listas.push((e, p.intencion(a, pos, frente, mirar, otros)));
    }
    for (e, i) in listas {
        if let Ok((_, mut a, ..)) = actores.get_mut(e) {
            a.intencion = i;
        }
    }
}

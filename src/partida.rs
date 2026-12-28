//! Estados del juego, oleadas y condiciones de victoria.

use bevy::prelude::*;

use crate::actor::*;
use crate::azar::Azar;
use crate::compas::{Compas, juzgar};
use crate::datos::*;
use crate::ia::{Ia, pensar};

#[derive(States, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Pantalla {
    #[default]
    Carga,
    Menu,
    Juego,
    Pausa,
    Fin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modo {
    /// Cinco oleadas y un jefe.
    Cripta,
    /// Uno contra uno con otro héroe.
    Duelo,
}

/// El actor que maneja el jugador.
#[derive(Component)]
pub struct Jugador;

/// Todo lo que se borra al empezar o abandonar una partida.
#[derive(Component)]
pub struct DePartida;

#[derive(Resource)]
pub struct Partida {
    pub modo: Modo,
    pub heroe: Clase,
    pub rival: Clase,
    pub oleada: usize,
    /// Cuenta atrás hasta la siguiente oleada.
    pub espera: f32,
    /// Enemigos de la oleada que faltan por salir: (segundos, quién, dónde).
    pub cola: Vec<(f32, Clase, Vec3)>,
    /// Hay pelea: al terminar se recupera vida y empieza la cuenta atrás.
    pub en_pelea: bool,
    pub tiempo: f32,
    pub bajas: u32,
    pub combo: u32,
    pub t_combo: f32,
    pub combo_max: u32,
    pub victoria: bool,
    /// Segundos desde que se decidió el resultado.
    pub t_final: Option<f32>,
    /// La IA juega por ti (demostración y pruebas).
    pub automatico: bool,
}

impl Default for Partida {
    fn default() -> Self {
        Partida {
            modo: Modo::Cripta,
            heroe: Clase::Caballero,
            rival: Clase::Barbaro,
            oleada: 0,
            espera: 2.0,
            cola: Vec::new(),
            en_pelea: false,
            tiempo: 0.0,
            bajas: 0,
            combo: 0,
            t_combo: 0.0,
            combo_max: 0,
            victoria: false,
            t_final: None,
            automatico: false,
        }
    }
}

impl Partida {
    pub fn reiniciar(&mut self) {
        let (modo, heroe, rival, automatico) = (self.modo, self.heroe, self.rival, self.automatico);
        *self = Partida { modo, heroe, rival, automatico, ..default() };
    }

    pub fn total_oleadas(&self) -> usize {
        if self.modo == Modo::Duelo { 1 } else { OLEADAS.len() }
    }
}

/// Ajuste global de dificultad.
const DANO_ENEMIGO: f32 = 0.7;

use Clase::*;
pub const OLEADAS: [&[Clase]; 6] = [
    &[Esbirro, Esbirro, Esbirro],
    &[Esbirro, Esbirro, Hechicero, Acechador],
    &[Guerrero, Esbirro, Esbirro, Hechicero],
    &[Acechador, Acechador, Guerrero, Hechicero, Hechicero],
    &[Guerrero, Guerrero, Acechador, Acechador, Hechicero],
    &[Rey],
];

pub fn empezar(mut commands: Commands, viejos: Query<Entity, With<DePartida>>, mut p: ResMut<Partida>, mut c: ResMut<Compas>) {
    c.reiniciar();
    for e in &viejos {
        commands.entity(e).despawn();
    }
    p.reiniciar();
    let mut a = Actor::new(p.heroe, Bando::Heroe);
    a.giro = std::f32::consts::PI;
    let mut e = commands.spawn((a, Jugador, DePartida, Transform::from_xyz(0.0, 0.0, 7.0), Visibility::default()));
    if p.automatico {
        e.insert(Ia::default());
    }
}

fn crear_enemigo(commands: &mut Commands, clase: Clase, pos: Vec3, hacia: Vec3, compas: &Compas, ev: &mut MessageWriter<Suceso>) -> Entity {
    let mut a = Actor::new(clase, Bando::Enemigo);
    a.dano_x = DANO_ENEMIGO;
    // Termina de salir del suelo justo en un tiempo.
    a.tempo = APARECER / compas.encajar(APARECER);
    a.giro = angulo(hacia - pos);
    ev.write(Suceso::Aparicion { pos });
    commands.spawn((a, Ia::default(), DePartida, Transform::from_translation(pos), Visibility::default())).id()
}

#[allow(clippy::too_many_arguments)]
pub fn dirigir(
    time: Res<Time>,
    compas: Res<Compas>,
    mut commands: Commands,
    mut p: ResMut<Partida>,
    mut azar: ResMut<Azar>,
    mut leer: ParamSet<(MessageReader<Suceso>, MessageWriter<Suceso>)>,
    mut heroe: Query<(&mut Actor, &Transform), With<Jugador>>,
    enemigos: Query<&Actor, Without<Jugador>>,
) {
    let dt = time.delta_secs();
    let Ok((mut h, tf)) = heroe.single_mut() else { return };
    p.tiempo += dt;
    p.t_combo -= dt;
    if p.t_combo <= 0.0 {
        p.combo = 0;
    }
    let mut invocar = None;
    for s in leer.p0().read() {
        match s {
            Suceso::Impacto { a_heroe: false, .. } => {
                p.combo += 1;
                p.t_combo = 2.2;
                p.combo_max = p.combo_max.max(p.combo);
            }
            Suceso::Impacto { a_heroe: true, .. } => p.combo = 0,
            Suceso::Muerte { clase, .. } if clase.es_esqueleto() => p.bajas += 1,
            Suceso::Invocar { pos } => invocar = Some(*pos),
            _ => {}
        }
    }
    let mut ev = leer.p1();
    if let Some(pos) = invocar {
        for lado in [-1.0, 1.0] {
            let donde = (pos + Vec3::new(3.5 * lado, 0.0, 1.5)).clamp(Vec3::splat(-13.0), Vec3::splat(13.0)).with_y(0.0);
            crear_enemigo(&mut commands, Esbirro, donde, tf.translation, &compas, &mut ev);
        }
    }

    if let Some(t) = &mut p.t_final {
        *t += dt;
        return;
    }
    if !h.vivo() {
        p.t_final = Some(0.0);
        return;
    }
    if !p.cola.is_empty() {
        p.cola.retain_mut(|(falta, clase, pos)| {
            *falta -= dt;
            if *falta <= 0.0 {
                crear_enemigo(&mut commands, *clase, *pos, tf.translation, &compas, &mut ev);
            }
            *falta > 0.0
        });
        p.en_pelea = true;
        return;
    }
    if enemigos.iter().any(|a| a.vivo()) {
        p.en_pelea = true;
        return;
    }
    if p.oleada >= p.total_oleadas() {
        p.victoria = true;
        p.t_final = Some(0.0);
        h.cambiar(Estado::Victoria);
        return;
    }
    // Entre oleadas se recupera parte de la vida.
    if p.en_pelea && p.oleada > 0 {
        h.vida = (h.vida + h.vida_max * 0.4).min(h.vida_max);
        ev.write(Suceso::Cura { pos: tf.translation });
    }
    if std::mem::take(&mut p.en_pelea) {
        p.espera = 3.0;
    }
    p.espera -= dt;
    if p.espera > 0.0 {
        return;
    }
    if p.modo == Modo::Duelo {
        let pos = Vec3::new(0.0, 0.0, -7.0);
        let e = crear_enemigo(&mut commands, p.rival, pos, tf.translation, &compas, &mut ev);
        // El rival aguanta más y pega menos: la pelea dura y se puede leer.
        let mut a = Actor::new(p.rival, Bando::Enemigo);
        a.vida_max *= 3.0;
        a.vida = a.vida_max;
        a.dano_x = 0.5;
        commands.entity(e).insert(a);
    } else {
        let lista = OLEADAS[p.oleada];
        // Con música salen de uno en uno, cada uno en su tiempo.
        let (primero, cada) = match compas.activo() {
            true => (compas.encajar(0.0), compas.periodo * if compas.periodo > 0.7 { 0.5 } else { 1.0 }),
            false => (0.0, 0.0),
        };
        let base = azar.rango(0.0, std::f32::consts::TAU);
        for (i, &clase) in lista.iter().enumerate() {
            let ang = base + i as f32 / lista.len() as f32 * std::f32::consts::TAU;
            let r = if clase == Rey { 0.0 } else { azar.rango(9.0, 11.5) };
            let mut pos = Vec3::new(ang.sin() * r, 0.0, ang.cos() * r);
            if clase == Rey && tf.translation.length() < 4.0 {
                pos.z = -8.0;
            }
            p.cola.push((primero + i as f32 * cada, clase, pos));
        }
    }
    p.oleada += 1;
}

/// Reglas del juego, sin nada gráfico.
pub struct Reglas;

impl Plugin for Reglas {
    fn build(&self, app: &mut App) {
        app.init_state::<Pantalla>()
            .init_resource::<Partida>()
            .init_resource::<Compas>()
            .insert_resource(Azar::new(20261228))
            .add_message::<Dano>()
            .add_message::<Suceso>()
            .add_systems(
                Update,
                (pensar, juzgar, avanzar_actores, golpear, volar, aplicar_dano, separar, dirigir)
                    .chain()
                    .in_set(Simulacion)
                    .run_if(in_state(Pantalla::Juego)),
            );
    }
}

#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Simulacion;

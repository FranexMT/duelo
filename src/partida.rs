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
    Opciones,
    Fin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modo {
    /// Diez oleadas, dos salas y dos jefes.
    Cripta,
    /// Oleadas cada vez mayores hasta caer.
    SinFin,
    /// Uno contra uno con otro héroe.
    Duelo,
    /// Lecciones paso a paso.
    Practica,
}

impl Modo {
    pub fn oleadas(self) -> bool {
        matches!(self, Modo::Cripta | Modo::SinFin)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dificultad {
    Facil,
    #[default]
    Normal,
    Dificil,
}

impl Dificultad {
    pub const TODAS: [Dificultad; 3] = [Dificultad::Facil, Dificultad::Normal, Dificultad::Dificil];

    pub fn nombre(self) -> &'static str {
        ["Fácil", "Normal", "Difícil"][self as usize]
    }
    fn dano(self) -> f32 {
        [0.45, 0.7, 1.0][self as usize]
    }
    fn vida(self) -> f32 {
        [0.8, 1.0, 1.25][self as usize]
    }
    fn margen(self) -> f32 {
        [1.3, 1.0, 0.8][self as usize]
    }
    /// Lo que multiplica la puntuación final.
    pub fn puntos(self) -> f32 {
        [0.6, 1.0, 1.6][self as usize]
    }
}

/// Se elige una entre tres al limpiar cada oleada; son acumulables.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mejora {
    Filo,
    Corazon,
    Vampiro,
    Oido,
    Viento,
    Eco,
    Fuente,
    Acero,
}

impl Mejora {
    pub const TODAS: [Mejora; 8] =
        [Mejora::Filo, Mejora::Corazon, Mejora::Vampiro, Mejora::Oido, Mejora::Viento, Mejora::Eco, Mejora::Fuente, Mejora::Acero];

    pub fn texto(self) -> (&'static str, &'static str) {
        match self {
            Mejora::Filo => ("Filo", "12 % más de daño"),
            Mejora::Corazon => ("Corazón", "25 más de vida máxima"),
            Mejora::Vampiro => ("Sed", "Cada perfecto que acierta cura 1"),
            Mejora::Oido => ("Oído fino", "Más margen para ir a tiempo"),
            Mejora::Viento => ("Viento", "Te mueves un 8 % más rápido"),
            Mejora::Eco => ("Eco", "Estallidos un 40 % más fuertes"),
            Mejora::Fuente => ("Fuente", "Ganas un 30 % más de energía"),
            Mejora::Acero => ("Acero", "Esquivar y bloquear cansan menos"),
        }
    }

    pub fn aplicar(self, a: &mut Actor, c: &mut Compas) {
        match self {
            Mejora::Filo => a.dano_x *= 1.12,
            Mejora::Corazon => {
                a.vida_max += 25.0;
                a.vida += 25.0;
            }
            Mejora::Vampiro => c.vampiro += 1.0,
            Mejora::Oido => c.margen = (c.margen * 1.12).min(1.6),
            Mejora::Viento => a.vel_x += 0.08,
            Mejora::Eco => c.eco *= 1.4,
            Mejora::Fuente => a.energia_x += 0.3,
            Mejora::Acero => a.gasto_x *= 0.75,
        }
    }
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
    pub dificultad: Dificultad,
    pub heroe: Clase,
    pub rival: Clase,
    pub oleada: usize,
    /// Distribución de columnas y luces en uso.
    pub sala: usize,
    /// Cuenta atrás hasta la siguiente oleada.
    pub espera: f32,
    /// Enemigos de la oleada que faltan por salir: (segundos, quién, dónde).
    pub cola: Vec<(f32, Clase, Vec3)>,
    /// Hay pelea: al terminar se recupera vida y empieza la cuenta atrás.
    pub en_pelea: bool,
    /// Mejoras entre las que elegir; la oleada siguiente espera.
    pub oferta: Option<[Mejora; 3]>,
    pub elige: Option<usize>,
    pub mejoras: Vec<Mejora>,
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
            dificultad: Dificultad::Normal,
            heroe: Clase::Caballero,
            rival: Clase::Barbaro,
            oleada: 0,
            sala: 0,
            espera: 2.0,
            cola: Vec::new(),
            en_pelea: false,
            oferta: None,
            elige: None,
            mejoras: Vec::new(),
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
        let Partida { modo, dificultad, heroe, rival, automatico, .. } = *self;
        *self = Partida { modo, dificultad, heroe, rival, automatico, ..default() };
    }

    pub fn total_oleadas(&self) -> usize {
        match self.modo {
            Modo::Cripta => OLEADAS.len(),
            Modo::Duelo => 1,
            Modo::SinFin | Modo::Practica => usize::MAX,
        }
    }
}

use Clase::*;
pub const OLEADAS: [&[Clase]; 10] = [
    &[Esbirro, Esbirro, Esbirro],
    &[Esbirro, Esbirro, Hechicero, Acechador],
    &[Bomba, Bomba, Esbirro, Guerrero],
    &[Tambor, Esbirro, Esbirro, Acechador, Hechicero],
    &[Nigromante],
    &[Guerrero, Bomba, Bomba, Acechador],
    &[Tambor, Guerrero, Acechador, Hechicero, Hechicero],
    &[Acechador, Acechador, Acechador, Bomba, Bomba, Hechicero],
    &[Tambor, Guerrero, Guerrero, Hechicero, Hechicero, Bomba],
    &[Rey],
];

/// Oleada `n` (desde 0) del modo sin fin: gasta un presupuesto que crece.
fn oleada_sin_fin(n: usize, azar: &mut Azar) -> Vec<Clase> {
    let mut lista = Vec::new();
    let mut quedan = 3 + n as i32;
    if n % 5 == 4 {
        lista.push(if n % 10 == 4 { Nigromante } else { Rey });
        quedan -= 7;
    }
    while quedan > 0 && lista.len() < 8 {
        let (c, coste) = [(Esbirro, 1), (Bomba, 1), (Acechador, 2), (Hechicero, 2), (Guerrero, 3), (Tambor, 2)][(azar.unidad() * 6.0) as usize % 6];
        let sobra = c == Tambor && lista.contains(&Tambor);
        if coste <= quedan && !sobra && (n > 1 || coste < 3) {
            lista.push(c);
            quedan -= coste;
        }
    }
    lista
}

pub fn empezar(mut commands: Commands, viejos: Query<Entity, With<DePartida>>, mut p: ResMut<Partida>, mut c: ResMut<Compas>) {
    c.reiniciar();
    for e in &viejos {
        commands.entity(e).despawn();
    }
    p.reiniciar();
    c.margen = p.dificultad.margen();
    let mut a = Actor::new(p.heroe, Bando::Heroe);
    a.giro = std::f32::consts::PI;
    let mut e = commands.spawn((a, Jugador, DePartida, Transform::from_xyz(0.0, 0.0, 7.0), Visibility::default()));
    if p.automatico {
        e.insert(Ia::default());
    }
}

/// Lo que comparten todos los enemigos que se crean en un cuadro.
struct Criadero<'a, 'w, 's, 'e> {
    commands: &'a mut Commands<'w, 's>,
    compas: &'a Compas,
    ev: &'a mut MessageWriter<'e, Suceso>,
    dificultad: Dificultad,
    /// Vida (y algo de daño) extra por lo avanzado de la partida.
    dureza: f32,
    hacia: Vec3,
}

impl Criadero<'_, '_, '_, '_> {
    fn crear(&mut self, clase: Clase, pos: Vec3) -> Entity {
        let mut a = Actor::new(clase, Bando::Enemigo);
        a.dano_x = self.dificultad.dano() * self.dureza.sqrt();
        a.vida_max *= self.dificultad.vida() * self.dureza;
        if !clase.es_esqueleto() {
            // El rival de duelo aguanta más y pega menos: la pelea dura y se puede leer.
            a.vida_max *= 3.0;
            a.dano_x *= 0.7;
        }
        a.vida = a.vida_max;
        // Termina de salir del suelo justo en un tiempo.
        a.tempo = APARECER / self.compas.encajar(APARECER);
        a.giro = angulo(self.hacia - pos);
        self.ev.write(Suceso::Aparicion { pos });
        self.commands.spawn((a, Ia::default(), DePartida, Transform::from_translation(pos), Visibility::default())).id()
    }
}

#[allow(clippy::too_many_arguments)]
pub fn dirigir(
    time: Res<Time>,
    mut compas: ResMut<Compas>,
    mut commands: Commands,
    mut p: ResMut<Partida>,
    mut azar: ResMut<Azar>,
    mut leer: ParamSet<(MessageReader<Suceso>, MessageWriter<Suceso>)>,
    mut heroe: Query<(&mut Actor, &Transform), With<Jugador>>,
    mut enemigos: Query<(&mut Actor, &Transform), Without<Jugador>>,
) {
    let dt = time.delta_secs();
    let Ok((mut h, tf)) = heroe.single_mut() else { return };
    p.tiempo += dt;
    p.t_combo -= dt;
    if p.t_combo <= 0.0 {
        p.combo = 0;
    }
    let (mut invocar, mut arengas) = (None, Vec::new());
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
            Suceso::Arenga { pos } => arengas.push(*pos),
            _ => {}
        }
    }
    for pos in arengas {
        for (mut a, t) in &mut enemigos {
            if a.vivo() && !a.clase.es_jefe() && t.translation.distance(pos) < 9.0 {
                a.vida = (a.vida + 18.0).min(a.vida_max);
            }
        }
    }
    let mut ev = leer.p1();
    let mut cria = Criadero {
        commands: &mut commands,
        compas: &compas,
        ev: &mut ev,
        dificultad: p.dificultad,
        dureza: match p.modo {
            Modo::Cripta => 1.0 + 0.05 * p.oleada.saturating_sub(1) as f32,
            // Crece más deprisa que las mejoras: tarde o temprano se cae.
            Modo::SinFin => 1.1f32.powi(p.oleada.saturating_sub(1) as i32),
            _ => 1.0,
        },
        hacia: tf.translation,
    };
    if let Some(pos) = invocar {
        for lado in [-1.0, 1.0] {
            let donde = (pos + Vec3::new(3.5 * lado, 0.0, 1.5)).clamp(Vec3::splat(-13.0), Vec3::splat(13.0)).with_y(0.0);
            cria.crear(Esbirro, donde);
        }
    }

    if let Some(t) = &mut p.t_final {
        *t += dt;
        return;
    }
    if p.modo == Modo::Practica {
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
                cria.crear(*clase, *pos);
            }
            *falta > 0.0
        });
        p.en_pelea = true;
        return;
    }
    if enemigos.iter().any(|(a, _)| a.vivo()) {
        p.en_pelea = true;
        return;
    }
    if p.oleada >= p.total_oleadas() {
        p.victoria = true;
        p.t_final = Some(0.0);
        h.cambiar(Estado::Victoria);
        return;
    }
    if std::mem::take(&mut p.en_pelea) {
        p.espera = 3.0;
        if p.oleada > 0 {
            // Entre oleadas se recupera parte de la vida y se elige una mejora.
            h.vida = (h.vida + h.vida_max * 0.4).min(h.vida_max);
            cria.ev.write(Suceso::Cura { pos: tf.translation });
            let mut todas = Mejora::TODAS;
            for i in 0..3 {
                let k = i + (azar.unidad() * (8 - i) as f32) as usize;
                todas.swap(i, k.min(7));
            }
            p.oferta = Some([todas[0], todas[1], todas[2]]);
            // Tras cada jefe se pasa a la otra sala.
            p.sala = p.oleada / 5 % 2;
        }
    }
    if let Some(oferta) = p.oferta {
        if p.automatico {
            p.elige = Some(0);
        }
        let Some(n) = p.elige.take() else { return };
        let m = oferta[n.min(2)];
        p.mejoras.push(m);
        p.oferta = None;
        p.espera = 1.5;
        m.aplicar(&mut h, &mut compas);
        return;
    }
    p.elige = None;
    p.espera -= dt;
    if p.espera > 0.0 {
        return;
    }
    if p.modo == Modo::Duelo {
        cria.crear(p.rival, Vec3::new(0.0, 0.0, -7.0));
    } else {
        let lista = match p.modo {
            Modo::SinFin => oleada_sin_fin(p.oleada, &mut azar),
            _ => OLEADAS[p.oleada].to_vec(),
        };
        // Con música salen de uno en uno, cada uno en su tiempo.
        let (primero, cada) = match compas.activo() {
            true => (compas.encajar(0.0), compas.periodo * if compas.periodo > 0.7 { 0.5 } else { 1.0 }),
            false => (0.0, 0.0),
        };
        let base = azar.rango(0.0, std::f32::consts::TAU);
        for (i, &clase) in lista.iter().enumerate() {
            let ang = base + i as f32 / lista.len() as f32 * std::f32::consts::TAU;
            let r = if clase.es_jefe() { 0.0 } else { azar.rango(9.0, 11.5) };
            let mut pos = Vec3::new(ang.sin() * r, 0.0, ang.cos() * r);
            if clase.es_jefe() && tf.translation.length() < 4.0 {
                pos.z = -6.0;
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

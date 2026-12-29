//! Estados del juego, oleadas y condiciones de victoria.

use bevy::prelude::*;

use crate::actor::*;
use crate::azar::Azar;
use crate::compas::{Compas, Oido, RANGOS, afinar, juzgar, juzgar_duelo};
use crate::datos::*;
use crate::ia::{Ia, pensar};
use crate::objetos::*;

#[derive(States, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Pantalla {
    #[default]
    Carga,
    Menu,
    Juego,
    Pausa,
    Opciones,
    Fin,
    /// Crear una partida en red o unirse a una.
    Red,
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
    Mundo,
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

/// Las ocho primeras se eligen entre oleadas y el resto, las reliquias, salen de
/// los cofres. Todas son acumulables.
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
    Alas,
    Fuego,
    Trueno,
    Hielo,
    Cometa,
    Tornado,
    Escudo,
    Fenix,
}

impl Mejora {
    pub const TODAS: [Mejora; 8] =
        [Mejora::Filo, Mejora::Corazon, Mejora::Vampiro, Mejora::Oido, Mejora::Viento, Mejora::Eco, Mejora::Fuente, Mejora::Acero];

    pub const RELIQUIAS: [Mejora; 8] =
        [Mejora::Alas, Mejora::Fuego, Mejora::Trueno, Mejora::Hielo, Mejora::Cometa, Mejora::Tornado, Mejora::Escudo, Mejora::Fenix];

    pub fn reliquia(self) -> bool {
        self as u8 >= Mejora::Alas as u8
    }

    /// Solo sirve con la racha de la música.
    pub fn musical(self) -> bool {
        matches!(self, Mejora::Vampiro | Mejora::Oido | Mejora::Eco)
    }

    /// Imagen en `assets/iconos`.
    pub fn icono(self) -> &'static str {
        match self {
            Mejora::Filo => "filo",
            Mejora::Corazon => "corazon",
            Mejora::Vampiro => "vampiro",
            Mejora::Oido => "oido",
            Mejora::Viento => "viento",
            Mejora::Eco => "eco",
            Mejora::Fuente => "fuente",
            Mejora::Acero => "acero",
            Mejora::Alas => "alas",
            Mejora::Fuego => "fuego",
            Mejora::Trueno => "trueno",
            Mejora::Hielo => "hielo",
            Mejora::Cometa => "cometa",
            Mejora::Tornado => "tornado",
            Mejora::Escudo => "escudo",
            Mejora::Fenix => "fenix",
        }
    }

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
            Mejora::Alas => ("Botas aladas", "Un salto más en el aire"),
            Mejora::Fuego => ("Guantes de fuego", "Tus golpes queman"),
            Mejora::Trueno => ("Anillo del trueno", "Cada cuarto golpe lanza rayos"),
            Mejora::Hielo => ("Cristal helado", "Tus golpes frenan al enemigo"),
            Mejora::Cometa => ("Capa cometa", "Deslizarte arrolla a quien atraviesas"),
            Mejora::Tornado => ("Pluma cortante", "Cada voltereta corta a tu alrededor"),
            Mejora::Escudo => ("Escudo lunar", "Para un golpe y se recarga solo"),
            Mejora::Fenix => ("Pluma de fénix", "Te levanta una vez al caer"),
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
            Mejora::Alas => a.dones.alas += 1,
            Mejora::Fuego => a.dones.fuego += 1,
            Mejora::Trueno => a.dones.trueno += 1,
            Mejora::Hielo => a.dones.hielo += 1,
            Mejora::Cometa => a.dones.cometa += 1,
            Mejora::Tornado => a.dones.tornado += 1,
            Mejora::Escudo => a.dones.escudo += 1,
            Mejora::Fenix => a.dones.fenix += 1,
        }
    }
}

/// El actor que maneja el jugador; con dos, el primero.
#[derive(Component)]
#[require(De)]
pub struct Jugador;

/// El actor del segundo jugador, sea rival o compañero.
#[derive(Component)]
#[require(De(1))]
pub struct Segundo;

/// A qué jugador pertenece un héroe, una cámara o una parte del marcador: 0 o 1.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct De(pub usize);

/// Héroes manejados por personas y todos los demás.
pub type Heroico = Or<(With<Jugador>, With<Segundo>)>;
pub type Ajeno = (Without<Jugador>, Without<Segundo>);

/// Segundos que hay que pasar junto al compañero caído para levantarlo, y desde dónde.
pub const LEVANTAR: f32 = 2.5;
pub const CERCA_LEVANTAR: f32 = 2.2;

/// Rondas que hay que ganar en un duelo entre jugadores, y segundos entre una y otra.
pub const RONDAS_GANAR: u8 = 2;
pub const ENTRE_RONDAS: f32 = 2.6;

/// Todo lo que se borra al empezar o abandonar una partida.
#[derive(Component)]
pub struct DePartida;

#[derive(Resource)]
pub struct Partida {
    pub viaje: crate::mundo::Viaje,
    /// Dos jugadores: cada uno con su mitad de la pantalla o, con `vista`, en su equipo.
    pub local: bool,
    /// Con `local`: juntos contra las oleadas en vez de uno contra otro.
    pub juntos: bool,
    /// En red, qué jugador es este equipo. El 0 creó la partida y lleva las reglas.
    pub vista: Option<usize>,
    pub empate: bool,
    pub modo: Modo,
    pub dificultad: Dificultad,
    pub heroe: Clase,
    pub rival: Clase,
    /// En un duelo entre jugadores, el número de la ronda.
    pub oleada: usize,
    /// Rondas ganadas por cada jugador.
    pub rondas: [u8; 2],
    /// Segundos desde que acabó la ronda, hasta que empieza la siguiente.
    pub entre: Option<f32>,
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
    /// Lo mismo para el segundo jugador.
    pub elige2: Option<usize>,
    pub mejoras2: Vec<Mejora>,
    /// Segundos que lleva el compañero levantando al caído.
    pub auxilio: f32,
    /// Última oleada que trajo cofre.
    pub cofre_de: usize,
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
            viaje: default(),
            modo: Modo::Cripta,
            dificultad: Dificultad::Normal,
            heroe: Clase::Caballero,
            local: false, juntos: false, vista: None, empate: false,
            rival: Clase::Barbaro,
            oleada: 0,
            rondas: [0; 2],
            entre: None,
            sala: 0,
            espera: 2.0,
            cola: Vec::new(),
            en_pelea: false,
            oferta: None,
            elige: None,
            mejoras: Vec::new(),
            elige2: None,
            mejoras2: Vec::new(),
            auxilio: 0.0,
            cofre_de: 0,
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
    pub fn limite(&self) -> f32 {
        if self.modo == Modo::Mundo { crate::mundo::LIMITE } else { ARENA }
    }

    pub fn obstaculos(&self) -> &[(f32, f32, f32)] {
        if self.modo == Modo::Mundo { &self.viaje.obstaculos } else { &SALAS[self.sala] }
    }

    pub fn reiniciar(&mut self) {
        let Partida { modo, dificultad, heroe, rival, automatico, local, juntos, vista, .. } = *self;
        *self = Partida { modo, dificultad, heroe, rival, automatico, local, juntos, vista, ..default() };
    }

    /// Uno contra otro.
    pub fn versus(&self) -> bool {
        self.local && !self.juntos
    }

    pub fn jugadores(&self) -> usize {
        1 + self.local as usize
    }

    /// La pantalla está partida en dos.
    pub fn mitades(&self) -> bool {
        self.local && self.vista.is_none()
    }

    /// Jugadores que miran esta pantalla.
    pub fn vistas(&self) -> std::ops::Range<usize> {
        self.vista.map_or(0..self.jugadores(), |v| v..v + 1)
    }

    /// Las reglas las lleva el otro equipo; aquí solo se ve.
    pub fn invitado(&self) -> bool {
        self.vista == Some(1)
    }

    pub fn mejoras_de(&self, j: usize) -> &Vec<Mejora> {
        if j == 0 { &self.mejoras } else { &self.mejoras2 }
    }

    pub fn total_oleadas(&self) -> usize {
        match self.modo {
            Modo::Cripta => OLEADAS.len(),
            Modo::Duelo => 1,
            Modo::SinFin | Modo::Practica | Modo::Mundo => usize::MAX,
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
    if p.local {
        if !p.juntos {
            p.oleada = 1;
            p.en_pelea = true;
        }
        let bando = if p.juntos { Bando::Heroe } else { Bando::Enemigo };
        for (mut actor, lado) in [(a, -1.0), (Actor::new(p.rival, bando), 1.0)] {
            let donde = if p.juntos {
                actor.local = true;
                actor.giro = std::f32::consts::PI;
                // Sin racha musical, pegan como con una racha media.
                actor.ritmo_x = RANGOS[2].2;
                Vec3::new(1.5 * lado, 0.0, 7.0)
            } else {
                encarar(&mut actor, lado)
            };
            let mut e = commands.spawn((actor, DePartida, Transform::from_translation(donde), Visibility::default()));
            if lado < 0.0 { e.insert(Jugador); } else { e.insert(Segundo); }
            if p.versus() {
                e.insert(Oido::nuevo((lado > 0.0) as usize));
            }
            if p.automatico {
                e.insert(Ia::default());
            }
        }
        return;
    }
    a.giro = std::f32::consts::PI;
    let mut e = commands.spawn((a, Jugador, DePartida, Transform::from_xyz(0.0, 0.0, 7.0), Visibility::default()));
    if p.automatico {
        e.insert(Ia::default());
    }
}

/// Prepara a un luchador de un duelo entre jugadores y dice dónde empieza.
fn encarar(a: &mut Actor, lado: f32) -> Vec3 {
    (a.local, a.duelo) = (true, true);
    a.giro = -lado * std::f32::consts::FRAC_PI_2;
    Vec3::new(3.0 * lado, 0.0, 0.0)
}

/// Rondas de un duelo entre jugadores: apunta quién gana cada una y prepara la siguiente.
fn arbitrar(
    time: Res<Time>,
    mut commands: Commands,
    mut p: ResMut<Partida>,
    mut heroes: Query<(&mut Actor, &mut Transform, &De), Heroico>,
    mut oidos: Query<&mut Oido>,
    vuelan: Query<Entity, Or<(With<Proyectil>, With<Meteoro>)>>,
) {
    if p.t_final.is_some() {
        return;
    }
    if let Some(t) = &mut p.entre {
        *t += time.delta_secs();
        if *t < ENTRE_RONDAS {
            return;
        }
        p.entre = None;
        p.oleada += 1;
        for e in &vuelan {
            commands.entity(e).despawn();
        }
        for mut o in &mut oidos {
            o.c.reiniciar();
        }
        for (mut a, mut tf, de) in &mut heroes {
            let mut nuevo = Actor::new(a.clase, a.bando);
            // La animación se reinicia al ver un número distinto.
            nuevo.serie = a.serie.wrapping_add(1);
            tf.translation = encarar(&mut nuevo, [-1.0, 1.0][de.0]);
            tf.rotation = Quat::from_rotation_y(nuevo.giro);
            *a = nuevo;
        }
        return;
    }
    if heroes.iter().len() < 2 || heroes.iter().all(|h| h.0.vivo()) {
        return;
    }
    // Si caen a la vez, la ronda cuenta para los dos: así el duelo siempre termina.
    let doble = heroes.iter().all(|h| !h.0.vivo());
    for (mut a, _, de) in &mut heroes {
        if doble || a.vivo() {
            p.rondas[de.0] += 1;
        }
        if a.vivo() {
            a.quema = (0.0, 0.0);
            a.cambiar(Estado::Victoria);
        }
    }
    let gana = p.rondas.map(|r| r >= RONDAS_GANAR);
    if gana.contains(&true) {
        (p.victoria, p.empate) = (gana == [true, false], gana == [true, true]);
        p.t_final = Some(0.0);
    } else {
        p.entre = Some(0.0);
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
    /// Vida extra cuando pelean dos juntos: los jefes no vienen repetidos.
    juntos: bool,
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
        if self.juntos {
            a.vida_max *= if clase.es_jefe() { 1.8 } else { 1.15 };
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
    mut heroe: Query<(&mut Actor, &Transform, &De), Heroico>,
    mut enemigos: Query<(&mut Actor, &Transform), Ajeno>,
) {
    let dt = time.delta_secs();
    let mut heroes: Vec<_> = heroe.iter_mut().collect();
    heroes.sort_by_key(|h| h.2.0);
    let Some(tf) = heroes.iter().find(|h| h.0.vivo()).or(heroes.first()).map(|h| *h.1) else { return };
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
            Modo::Cripta => 1.0 + 0.08 * p.oleada.saturating_sub(1) as f32,
            // Crece más deprisa que las mejoras: tarde o temprano se cae.
            Modo::SinFin => 1.18f32.powi(p.oleada.saturating_sub(1) as i32),
            _ => 1.0,
        },
        juntos: p.juntos && p.local,
        hacia: tf.translation,
    };
    if let Some(pos) = invocar {
        for lado in [-1.0, 1.0] {
            let donde = (pos + Vec3::new(3.5 * lado, 0.0, 1.5)).clamp(Vec3::splat(2.6 - p.limite()), Vec3::splat(p.limite() - 2.6)).with_y(0.0);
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
    if p.versus() {
        return;
    }
    if heroes.iter().all(|h| !h.0.vivo()) {
        p.t_final = Some(0.0);
        return;
    }
    if p.modo == Modo::Mundo {
        let pos = tf.translation.with_y(0.0);
        let vivos = enemigos.iter().filter(|(a, _)| a.vivo()).count();
        let h = &mut heroes[0].0;
        match p.viaje.actualizar(pos, vivos, dt) {
            crate::mundo::Evento::Guardia(i) => {
                for (n, &clase) in crate::mundo::GUARDIAS[i].iter().enumerate() {
                    let sitio = crate::mundo::SITIOS[i].1 + direccion(n as f32 * 2.1) * 3.0;
                    cria.crear(clase, sitio);
                }
            }
            crate::mundo::Evento::Sello(i) => {
                let centro = crate::mundo::SITIOS[i].1;
                h.vida = (h.vida + h.vida_max * 0.35).min(h.vida_max);
                cria.ev.write(Suceso::Cura { pos });
                cria.commands.spawn((Cofre::default(), DePartida, Transform::from_translation(centro), Visibility::default()));
                cria.ev.write(Suceso::Cofre { pos: centro });
            }
            crate::mundo::Evento::Premio => {
                h.vida_max += 35.0;
                h.vida = h.vida_max;
                cria.ev.write(Suceso::Cura { pos });
            }
            crate::mundo::Evento::Victoria => {
                p.victoria = true;
                p.t_final = Some(0.0);
                h.cambiar(Estado::Victoria);
            }
            _ => {}
        }
        p.en_pelea = p.viaje.activo.is_some();
        return;
    }
    // El compañero en pie levanta al caído si aguanta a su lado.
    if let Some(i) = heroes.iter().position(|h| !h.0.vivo()) {
        let ayuda = heroes.iter().any(|h| h.0.vivo() && h.1.translation.distance(heroes[i].1.translation) < CERCA_LEVANTAR);
        p.auxilio = if ayuda { p.auxilio + dt } else { (p.auxilio - dt).max(0.0) };
        if p.auxilio >= LEVANTAR {
            heroes[i].0.levantar(0.4);
            cria.ev.write(Suceso::Fenix { pos: heroes[i].1.translation });
        }
    }
    if heroes.iter().all(|h| h.0.vivo()) {
        p.auxilio = 0.0;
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
        for h in heroes.iter_mut().filter(|h| h.0.vivo()) {
            h.0.cambiar(Estado::Victoria);
        }
        return;
    }
    if std::mem::take(&mut p.en_pelea) {
        p.espera = 3.0;
        if p.oleada > 0 {
            // Entre oleadas se recupera parte de la vida y se elige una mejora.
            for (h, tf, _) in &mut heroes {
                if h.vivo() {
                    h.vida = (h.vida + h.vida_max * 0.4).min(h.vida_max);
                } else {
                    h.levantar(0.5);
                }
                cria.ev.write(Suceso::Cura { pos: tf.translation });
            }
            // Las que mejoran la racha no sirven a dos: juegan sin ella.
            let mut todas: Vec<_> = Mejora::TODAS.into_iter().filter(|m| !p.local || !m.musical()).collect();
            let n = todas.len();
            for i in 0..3 {
                let k = i + (azar.unidad() * (n - i) as f32) as usize;
                todas.swap(i, k.min(n - 1));
            }
            p.oferta = Some([todas[0], todas[1], todas[2]]);
            // Tras cada jefe se pasa a la otra sala.
            p.sala = p.oleada / 5 % 2;
        }
    }
    if let Some(oferta) = p.oferta {
        if p.automatico {
            (p.elige, p.elige2) = (Some(0), Some(0));
        }
        // Con dos, se espera a que ambos hayan elegido.
        if p.elige.is_none() || p.local && p.elige2.is_none() {
            return;
        }
        let elegidas = [p.elige.take(), p.elige2.take()];
        for (h, _, de) in &mut heroes {
            let m = oferta[elegidas[de.0].unwrap_or(0).min(2)];
            if de.0 == 0 { p.mejoras.push(m) } else { p.mejoras2.push(m) }
            m.aplicar(h, &mut compas);
        }
        p.oferta = None;
        p.espera = 1.5;
        return;
    }
    (p.elige, p.elige2) = (None, None);
    p.espera -= dt;
    if p.espera > 0.0 {
        return;
    }
    if p.modo == Modo::Duelo {
        cria.crear(p.rival, Vec3::new(0.0, 0.0, -7.0));
    } else {
        let mut lista = match p.modo {
            Modo::SinFin => oleada_sin_fin(p.oleada, &mut azar),
            _ => OLEADAS[p.oleada].to_vec(),
        };
        if p.local {
            // Para dos, la mitad más de enemigos.
            let extra: Vec<_> = lista.iter().copied().filter(|c| !c.es_jefe() && *c != Tambor).take(lista.len().div_ceil(2)).collect();
            lista.extend(extra);
        }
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
            .add_message::<NotaAcertada>()
            .add_message::<Suceso>()
            .add_systems(
                Update,
                (pensar, juzgar.run_if(solitario), juzgar_duelo.run_if(versus), avanzar_actores, golpear, pisar.run_if(not(versus)), activar_dones, volar, aplicar_dano, separar, dirigir, arbitrar.run_if(versus), poner_cofre.run_if(not(versus)), soltar, recoger)
                    .chain()
                    .in_set(Simulacion)
                    .run_if(in_state(Pantalla::Juego))
                    .run_if(not(crate::red::invitado)),
            )
            .add_systems(Update, afinar.before(Simulacion).run_if(in_state(Pantalla::Juego)).run_if(versus));
    }
}

#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Simulacion;

pub fn solitario(p: Res<Partida>) -> bool { !p.local }

pub fn versus(p: Res<Partida>) -> bool { p.versus() }
pub fn partida_en_dos(p: Res<Partida>) -> bool { p.mitades() }

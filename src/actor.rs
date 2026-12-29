//! Reglas de combate comunes al jugador y a los enemigos.

use bevy::prelude::*;

use crate::compas::{Compas, Juicio, Remate};
use crate::datos::*;
use crate::objetos::{Dones, Que};

/// Medio lado de la arena transitable.
pub const ARENA: f32 = 15.6;
/// Columnas que bloquean el paso: (x, z, radio).
pub type Obstaculos = [(f32, f32, f32); 8];
/// Una distribución por sala; las esquinas son las mismas.
pub const SALAS: [Obstaculos; 2] = [
    [
        (8.0, 8.0, 1.15),
        (-8.0, 8.0, 1.15),
        (8.0, -8.0, 1.15),
        (-8.0, -8.0, 1.15),
        (14.2, 14.2, 1.7),
        (-14.2, 14.2, 1.7),
        (14.2, -14.2, 1.7),
        (-14.2, -14.2, 1.7),
    ],
    [
        (0.0, 9.5, 1.15),
        (0.0, -9.5, 1.15),
        (9.5, 0.0, 1.15),
        (-9.5, 0.0, 1.15),
        (14.2, 14.2, 1.7),
        (-14.2, 14.2, 1.7),
        (14.2, -14.2, 1.7),
        (-14.2, -14.2, 1.7),
    ],
];
pub const AGUANTE_MAX: f32 = 100.0;
pub const ENERGIA_MAX: f32 = 100.0;
pub const COSTO_ESPECIAL: f32 = 50.0;
const COSTO_ESQUIVA: f32 = 24.0;
const COSTO_DESLIZAR: f32 = 10.0;
pub const DURA_ESQUIVA: f32 = 0.38;
/// Segundos tras pulsar en los que el bloqueo es un parry.
pub const VENTANA_PARADA: f32 = 0.26;
/// Segundos para contraatacar tras un parry, y lo que multiplica.
const DURA_CONTRA: f32 = 1.6;
const FUERZA_CONTRA: f32 = 2.0;
/// Lo que corre el jugador respecto a la velocidad de su ficha.
const CARRERA: f32 = 1.45;
const GRAVEDAD: f32 = 27.0;
const SALTO: f32 = 10.0;
/// El segundo salto, ya en el aire.
const SALTO_DOBLE: f32 = 9.4;
pub const DURA_DESLIZAR: f32 = 0.7;
/// Impulsos en pared por cada vuelo: no se trepa sin fin.
const MUROS_MAX: u8 = 3;
/// Rebotes sobre enemigos por cada vuelo.
const PISOTONES_MAX: u8 = 3;
/// Tumbado, los proyectiles pasan por encima.
const ALTO_TUMBADO: f32 = 0.8;
/// Por encima de esta altura los golpes a ras de suelo no alcanzan.
pub const SALVA_SUELO: f32 = 0.45;
/// Segundos para retomar un combo después de moverse.
const HILO: f32 = 0.7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bando {
    Heroe,
    Enemigo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accion {
    Ligero,
    Fuerte,
    Especial,
    Esquivar,
    Saltar,
    Deslizar,
    /// Tira el arma recogida.
    Lanzar,
}

impl Accion {
    /// Libre de la música: moverse no se juzga.
    pub fn es_movimiento(self) -> bool {
        matches!(self, Accion::Saltar | Accion::Deslizar | Accion::Lanzar)
    }
}

/// Lo que el jugador o la IA quieren hacer en este cuadro.
#[derive(Clone, Copy, Debug, Default)]
pub struct Intencion {
    /// Dirección en el plano XZ del mundo, de longitud 0 a 1.
    pub mover: Vec2,
    pub accion: Option<Accion>,
    pub bloquear: bool,
    /// Acaba de pulsar bloquear: corta un ataque para hacer un parry.
    pub para: bool,
    /// Soltó el botón de salto: sube menos.
    pub corta_salto: bool,
    /// Punto al que mirar (objetivo fijado o apuntado).
    pub mirar: Option<Vec3>,
    /// Punto al que dirigir los ataques, aunque no se esté mirando.
    pub apuntar: Option<Vec3>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Estado {
    Aparecer,
    Libre,
    Ataque { atq: &'static Ataque, paso: usize },
    Esquivar { dir: Vec3 },
    Deslizar { dir: Vec3 },
    Bloqueo,
    Golpeado { dura: f32 },
    Muerto,
    Victoria,
}

#[derive(Component, Debug)]
pub struct Actor {
    pub clase: Clase,
    pub bando: Bando,
    /// Ambos bandos usan las mismas reglas de movimiento y ataque en duelo local.
    pub local: bool,
    /// Solo para los dos luchadores de un duelo entre jugadores.
    pub duelo: bool,
    recarga_parada: f32,
    parada_habilitada: bool,
    pub vida: f32,
    pub vida_max: f32,
    pub energia: f32,
    pub aguante: f32,
    pub estado: Estado,
    /// Segundos en el estado (en tiempo de clip durante un ataque).
    pub t: f32,
    /// Cambia con cada estado nuevo: indica a la animación que reinicie.
    pub serie: u32,
    pub vel: Vec3,
    /// Ángulo en Y; 0 mira hacia +Z.
    pub giro: f32,
    pub intencion: Intencion,
    pub dano_x: f32,
    /// Premio de daño por ir a ritmo, según la última acción.
    pub ritmo_x: f32,
    /// La última acción fue a tiempo: su golpe se acopla a la música.
    pub a_ritmo: bool,
    /// Aceleración tras el impacto, para llegar libre al siguiente tiempo.
    pub tempo_sale: f32,
    /// Aceleración del ataque en curso para que caiga a tiempo con la música.
    pub tempo: f32,
    /// Mejoras: velocidad, energía ganada y aguante gastado.
    pub vel_x: f32,
    pub energia_x: f32,
    pub gasto_x: f32,
    /// Altura de los pies y velocidad vertical.
    pub alto: f32,
    pub vy: f32,
    /// Saltos dados desde que dejó el suelo.
    pub saltos: u8,
    /// Fuerza del último aterrizaje, de 0 a 1; se apaga sola.
    pub planta: f32,
    /// Velocidad extra que conserva al salir de un deslizamiento.
    impulso: f32,
    /// Voltereta en curso: clip y segundos que le quedan.
    pub pirueta: (&'static str, f32),
    /// Hacia dónde empuja la pared o columna que toca; cero si no toca ninguna.
    pub muro: Vec3,
    muros: u8,
    pisotones: u8,
    /// Segundos sin control tras impulsarse en una pared.
    suelto: f32,
    /// Segundos sin poder recibir daño.
    pub salvo: f32,
    pub dones: Dones,
    /// Arma recogida y golpes que le quedan.
    pub arma: Option<(Arma, u8)>,
    /// Segundos que quedan para contraatacar tras un parry.
    pub contra: f32,
    /// Ardiendo: segundos y daño por segundo. Helado: segundos.
    pub quema: (f32, f32),
    pub frio: f32,
    /// El golpe en curso manda al enemigo por los aires.
    pub lanza: bool,
    /// Último golpe del combo y segundos para seguirlo.
    hilo: (usize, f32),
    aplomo: f32,
    memoria: Option<(Accion, f32)>,
    /// Una entrada en espera no debe cambiar la nota del golpe que sigue en curso.
    pub(crate) en_espera: Option<RitmoAccion>,
    nota: Option<u64>,
    golpeados: Vec<(Entity, u8)>,
    disparado: bool,
    esquiva_premiada: bool,
    sin_aguante: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Forma {
    Bola,
    /// Onda de choque de un puñetazo.
    Aire,
    /// Media luna de la espada.
    Filo,
    Arma(Arma),
}

#[derive(Component)]
pub struct Proyectil {
    pub nota: Option<u64>,
    /// Todo menos la bola atraviesa a los enemigos.
    pub forma: Forma,
    pub elemento: Option<Elemento>,
    pub golpeados: Vec<Entity>,
    pub bando: Bando,
    pub dueno: Entity,
    pub vel: Vec3,
    pub dano: f32,
    pub empuje: f32,
    pub radio: f32,
    pub vida: f32,
    pub color: [f32; 3],
}

#[derive(Component)]
pub struct Meteoro {
    pub nota: Option<u64>,
    pub bando: Bando,
    pub dueno: Entity,
    pub t: f32,
    pub dura: f32,
    pub radio: f32,
    pub dano: f32,
    pub empuje: f32,
    pub color: [f32; 3],
}

#[derive(Message, Clone, Copy, Debug)]
pub struct Dano {
    pub nota: Option<u64>,
    pub victima: Entity,
    pub atacante: Entity,
    pub cantidad: f32,
    pub origen: Vec3,
    pub empuje: f32,
    pub cuerpo_a_cuerpo: bool,
    /// Levanta del suelo a quien lo recibe.
    pub lanza: bool,
    /// Golpe del propio atacante: activa sus reliquias. Los rayos y estallidos, no.
    pub directo: bool,
    /// Si falta y el golpe es directo, vale el de quien ataca.
    pub elemento: Option<Elemento>,
}

/// Cosas que pasan y que interesan a efectos, sonido e interfaz.
#[derive(Message, Clone, Copy, Debug)]
pub enum Suceso {
    Impacto { pos: Vec3, dir: Vec3, dano: f32, color: [f32; 3], victima: Entity, atacante: Entity, a_heroe: bool, elemento: Option<Elemento>, filo: bool },
    Bloqueo { pos: Vec3 },
    /// Parry. `heroe`: quien se defiende es el jugador.
    Parada { pos: Vec3, heroe: bool },
    GuardiaRota { pos: Vec3 },
    EsquivaPerfecta { pos: Vec3, heroe: bool },
    Silbido { grave: bool },
    Esquiva { pos: Vec3 },
    /// `doble`: segundo salto, en el aire.
    Salto { pos: Vec3, doble: bool },
    /// Se repite mientras dura; `inicio`, solo la primera vez.
    Desliza { pos: Vec3, inicio: bool },
    Aterriza { pos: Vec3 },
    Onda { pos: Vec3, radio: f32, color: [f32; 3] },
    Explosion { pos: Vec3, radio: f32, color: [f32; 3] },
    Disparo { pos: Vec3, color: [f32; 3] },
    /// Un enemigo empieza un ataque; `radio` > 0 dibuja su área.
    Aviso { quien: Entity, pos: Vec3, radio: f32, dura: f32 },
    Especial { pos: Vec3, color: [f32; 3] },
    /// `a_ritmo`: el jugador lo remató con un golpe a tiempo.
    Muerte { pos: Vec3, clase: Clase, a_ritmo: bool },
    /// Un enemigo rematado a ritmo revienta en el tiempo siguiente.
    Estallido { pos: Vec3 },
    Aparicion { pos: Vec3 },
    Invocar { pos: Vec3 },
    Cura { pos: Vec3 },
    /// El jugador actuó y se valoró contra la música.
    Nota { pos: Vec3, juicio: Juicio, dorada: bool },
    /// Un heraldo cura a los suyos.
    Arenga { pos: Vec3 },
    Remate { pos: Vec3, remate: Remate },
    /// Rebote sobre la cabeza de un enemigo.
    Pisoton { pos: Vec3 },
    /// Voltereta con la pluma cortante.
    Corte { pos: Vec3, radio: f32 },
    Rayo { desde: Vec3, hasta: Vec3 },
    Quemadura { pos: Vec3, dano: f32 },
    /// Último golpe de un combo ligero; sin elemento, es la onda de los puños.
    Final { pos: Vec3, elemento: Option<Elemento>, radio: f32 },
    /// Golpe tras un parry.
    Contra { pos: Vec3 },
    /// Se acabó el arma recogida.
    Rompe { pos: Vec3, arma: Arma },
    /// El escudo lunar paró un golpe.
    Escudo { pos: Vec3 },
    Fenix { pos: Vec3 },
    Cofre { pos: Vec3 },
    CofreAbre { pos: Vec3 },
    /// `quien`: número del jugador que se lo lleva.
    Recoge { pos: Vec3, que: Que, quien: usize },
}

impl Suceso {
    /// Dónde pasa.
    pub fn pos(&self) -> Option<Vec3> {
        use Suceso::*;
        match *self {
            Silbido { .. } => None,
            Rayo { hasta, .. } => Some(hasta),
            Impacto { pos, .. } | Bloqueo { pos } | Parada { pos, .. } | GuardiaRota { pos } | EsquivaPerfecta { pos, .. } | Esquiva { pos }
            | Salto { pos, .. } | Desliza { pos, .. } | Aterriza { pos } | Onda { pos, .. } | Explosion { pos, .. } | Disparo { pos, .. }
            | Aviso { pos, .. } | Especial { pos, .. } | Muerte { pos, .. } | Estallido { pos } | Aparicion { pos } | Invocar { pos } | Cura { pos }
            | Nota { pos, .. } | Arenga { pos } | Remate { pos, .. } | Pisoton { pos } | Corte { pos, .. } | Quemadura { pos, .. } | Final { pos, .. }
            | Contra { pos } | Rompe { pos, .. } | Escudo { pos } | Fenix { pos } | Cofre { pos } | CofreAbre { pos } | Recoge { pos, .. } => Some(pos),
        }
    }
}

/// Segundos que tarda un esqueleto en salir del suelo.
pub const APARECER: f32 = 1.5;

pub fn direccion(giro: f32) -> Vec3 {
    Vec3::new(giro.sin(), 0.0, giro.cos())
}

pub fn angulo(v: Vec3) -> f32 {
    v.x.atan2(v.z)
}

fn diferencia(a: f32, b: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (b - a + PI).rem_euclid(TAU) - PI
}

impl Actor {
    pub fn new(clase: Clase, bando: Bando) -> Self {
        let f = clase.ficha();
        Actor {
            clase,
            bando,
            local: false,
            duelo: false,
            recarga_parada: 0.0,
            parada_habilitada: true,
            vida: f.vida,
            vida_max: f.vida,
            energia: 0.0,
            aguante: AGUANTE_MAX,
            estado: if clase.es_esqueleto() { Estado::Aparecer } else { Estado::Libre },
            t: 0.0,
            serie: 0,
            vel: Vec3::ZERO,
            giro: 0.0,
            intencion: Intencion::default(),
            dano_x: 1.0,
            ritmo_x: 1.0,
            tempo: 1.0,
            tempo_sale: 1.0,
            a_ritmo: false,
            vel_x: 1.0,
            energia_x: 1.0,
            gasto_x: 1.0,
            alto: 0.0,
            vy: 0.0,
            saltos: 0,
            planta: 0.0,
            impulso: 0.0,
            pirueta: ("", 0.0),
            muro: Vec3::ZERO,
            muros: 0,
            pisotones: 0,
            suelto: 0.0,
            salvo: 0.0,
            dones: Dones::default(),
            arma: None,
            contra: 0.0,
            quema: (0.0, 0.0),
            frio: 0.0,
            lanza: false,
            hilo: (0, 0.0),
            aplomo: f.aplomo,
            memoria: None,
            en_espera: None,
            nota: None,
            golpeados: Vec::new(),
            disparado: false,
            esquiva_premiada: false,
            sin_aguante: 0.0,
        }
    }

    pub fn en_aire(&self) -> bool {
        self.alto > 0.0 || self.vy > 0.0
    }

    fn tomar_ritmo(&mut self) {
        self.nota = None;
        if let Some(r) = self.en_espera.take() {
            self.ritmo_x = r.factor;
            // Entre personas el golpe a tiempo pega más, pero no persigue al rival.
            self.a_ritmo = r.nota.is_some() && !self.duelo;
            self.lanza = r.lanza;
            self.nota = r.nota;
        }
    }

    /// Lo que multiplica el daño de sus golpes ahora mismo.
    pub fn fuerza(&self) -> f32 {
        let arma = if self.arma.is_some() { Arma::FUERZA } else { 1.0 };
        let contra = if self.contra > 0.0 { FUERZA_CONTRA } else { 1.0 };
        self.dano_x * self.ritmo_x * arma * contra * if self.dones.furia > 0.0 { 1.6 } else { 1.0 }
    }

    /// Ficha de la que salen sus ataques: la suya o la del arma recogida.
    pub fn estilo(&self) -> &'static Ficha {
        self.arma.map_or(self.clase.ficha(), |a| a.0.estilo())
    }

    /// Pelea sin nada en las manos.
    pub fn a_puno(&self) -> bool {
        self.clase.a_puno() && self.arma.is_none()
    }

    fn caida(&self) -> &'static Ataque {
        if self.arma.is_some() { &CAIDA } else { self.clase.caida() }
    }

    /// Elementos de sus golpes: el del arma o los de sus reliquias.
    pub fn elementos(&self) -> Vec<Elemento> {
        if let Some((a, _)) = self.arma {
            return vec![a.elemento()];
        }
        let d = &self.dones;
        [(d.fuego, Elemento::Fuego), (d.trueno, Elemento::Rayo), (d.hielo, Elemento::Hielo)].into_iter().filter(|x| x.0 > 0).map(|x| x.1).collect()
    }

    /// El del golpe en curso: con varios, se turnan a lo largo del combo.
    pub fn elemento(&self) -> Option<Elemento> {
        let v = self.elementos();
        let n = match self.estado {
            // El especial los pasa todos.
            Estado::Ataque { paso: 91, .. } => (self.t * 6.0) as usize,
            Estado::Ataque { paso, .. } => paso,
            _ => 0,
        };
        (!v.is_empty()).then(|| v[n % v.len()])
    }

    pub fn color(&self) -> [f32; 3] {
        self.elemento().map_or(self.clase.ficha().color, Elemento::color)
    }

    /// Está bloqueando justo a tiempo un golpe que llega desde `hacia`.
    fn hace_parry(&self, hacia: Vec3) -> bool {
        let ventana = if self.duelo { 0.16 } else { VENTANA_PARADA };
        self.estado == Estado::Bloqueo && self.parada_habilitada && self.t < ventana && direccion(self.giro).dot(hacia) > 0.1
    }

    pub fn es_jugable(&self) -> bool {
        self.local || self.bando == Bando::Heroe
    }

    fn premiar_parry(&mut self) {
        self.dar_energia(20.0);
        if self.es_jugable() {
            self.contra = DURA_CONTRA;
        }
    }

    /// Da una voltereta; con la pluma cortante, además hiere alrededor.
    fn voltear(&mut self, clip: &'static str, dura: f32) {
        self.pirueta = (clip, dura);
        self.dones.corta = self.dones.tornado > 0;
    }

    /// Voltereta que toca según hacia dónde va respecto a donde mira.
    fn voltereta(&mut self, dir: Vec3) -> &'static str {
        let frente = direccion(self.giro);
        let (adelante, lado) = (dir.dot(frente), dir.dot(Vec3::Y.cross(frente)));
        if adelante < -0.5 {
            "MortalAtras"
        } else if lado.abs() > 0.6 {
            if lado > 0.0 { "RuedaIzq" } else { "RuedaDer" }
        } else if self.saltos.is_multiple_of(2) {
            "Mortal"
        } else {
            "Tirabuzon"
        }
    }

    /// Vuelve a la pelea tras caer, con parte de la vida y un respiro.
    pub fn levantar(&mut self, parte: f32) {
        (self.vida, self.salvo) = (self.vida_max * parte, 2.0);
        self.quema = (0.0, 0.0);
        self.cambiar(Estado::Libre);
    }

    pub fn vivo(&self) -> bool {
        self.estado != Estado::Muerto
    }

    pub fn cambiar(&mut self, estado: Estado) {
        if self.duelo && estado == Estado::Bloqueo {
            self.parada_habilitada = self.recarga_parada <= 0.0;
            self.recarga_parada = 0.42;
        }
        self.estado = estado;
        self.t = 0.0;
        self.serie = self.serie.wrapping_add(1);
        self.golpeados.clear();
        self.disparado = false;
        self.esquiva_premiada = false;
    }

    /// Apunta que ya golpeó a alguien en este estado; falso si ya constaba.
    pub fn anota_golpe(&mut self, e: Entity) -> bool {
        let nuevo = !self.golpeados.contains(&(e, 0));
        if nuevo {
            self.golpeados.push((e, 0));
        }
        nuevo
    }

    fn girar_hacia(&mut self, meta: f32, rapidez: f32, dt: f32) {
        self.giro += diferencia(self.giro, meta) * (1.0 - (-rapidez * dt).exp());
    }

    pub fn dar_energia(&mut self, n: f32) {
        self.energia = (self.energia + n * self.energia_x).min(ENERGIA_MAX);
    }

    fn gastar(&mut self, n: f32) {
        self.aguante = (self.aguante - n * self.gasto_x).max(0.0);
        self.sin_aguante = 0.6;
    }

    /// Intenta empezar la acción pendiente. `paso` es el del combo en curso.
    fn actuar(&mut self, yo: Entity, pos: Vec3, paso: Option<usize>, compas: &Compas, ev: &mut MessageWriter<Suceso>) -> bool {
        let Some((accion, _)) = self.memoria else { return false };
        let (f, e) = (self.clase.ficha(), self.estilo());
        let (atq, paso) = match accion {
            Accion::Esquivar => {
                if self.aguante < COSTO_ESQUIVA {
                    self.memoria = None;
                    return false;
                }
                self.memoria = None;
                self.tomar_ritmo();
                self.gastar(COSTO_ESQUIVA);
                let m = self.intencion.mover;
                let dir = if m.length_squared() > 0.05 {
                    Vec3::new(m.x, 0.0, m.y).normalize()
                } else {
                    -direccion(self.giro)
                };
                self.cambiar(Estado::Esquivar { dir });
                if !self.clase.es_esqueleto() {
                    let frente = direccion(self.giro);
                    let (adelante, lado) = (dir.dot(frente), dir.dot(Vec3::Y.cross(frente)));
                    let clip = if adelante > 0.6 {
                        "Rodar"
                    } else if adelante < -0.6 {
                        "Flic"
                    } else if lado > 0.0 {
                        "RuedaIzq"
                    } else {
                        "RuedaDer"
                    };
                    self.voltear(clip, DURA_ESQUIVA);
                }
                ev.write(Suceso::Esquiva { pos });
                return true;
            }
            Accion::Saltar => {
                let doble = self.en_aire();
                if doble && self.muro != Vec3::ZERO && self.muros < MUROS_MAX && self.es_jugable() {
                    // Se impulsa en la pared y recupera el segundo salto.
                    self.memoria = None;
                    self.muros += 1;
                    (self.saltos, self.vy, self.suelto) = (1, SALTO, 0.22);
                    let roce = self.vel.with_y(0.0).reject_from_normalized(self.muro);
                    self.vel = self.muro * 9.5 + roce * 0.6;
                    self.cambiar(Estado::Libre);
                    // Sale de espaldas a la pared, mirando hacia donde salta.
                    if self.intencion.mirar.is_none() {
                        self.giro = angulo(self.vel);
                    }
                    let clip = self.voltereta(self.vel.normalize_or_zero());
                    self.voltear(clip, 0.46);
                    ev.write(Suceso::Salto { pos, doble: true });
                    return true;
                }
                if doble && (self.saltos == 0 || self.saltos >= 2 + self.dones.alas) {
                    // Sigue en memoria: si toca suelo enseguida, salta.
                    return false;
                }
                self.memoria = None;
                let deslizaba = matches!(self.estado, Estado::Deslizar { .. });
                if deslizaba {
                    self.impulso = 0.45;
                }
                self.saltos += 1;
                self.vy = if doble { SALTO_DOBLE } else { SALTO };
                let m = Vec3::new(self.intencion.mover.x, 0.0, self.intencion.mover.y);
                if doble && m.length_squared() > 0.05 {
                    // El segundo salto cambia de dirección en seco.
                    self.vel = m.normalize() * self.vel.length().max(f.velocidad * CARRERA);
                    if self.intencion.mirar.is_none() {
                        self.giro = angulo(m);
                    }
                }
                self.cambiar(Estado::Libre);
                if deslizaba {
                    self.voltear("Tirabuzon", 0.5);
                } else if doble {
                    let clip = self.voltereta(m.normalize_or(direccion(self.giro)));
                    self.voltear(clip, 0.46);
                }
                ev.write(Suceso::Salto { pos, doble });
                return true;
            }
            Accion::Deslizar => {
                if self.en_aire() {
                    // Pedido en el aire, sale al caer.
                    return false;
                }
                self.memoria = None;
                if self.aguante < COSTO_DESLIZAR {
                    return false;
                }
                self.gastar(COSTO_DESLIZAR);
                let m = Vec3::new(self.intencion.mover.x, 0.0, self.intencion.mover.y);
                let dir = m.normalize_or(direccion(self.giro));
                self.giro = angulo(dir);
                self.cambiar(Estado::Deslizar { dir });
                ev.write(Suceso::Desliza { pos, inicio: true });
                return true;
            }
            Accion::Ligero if matches!(self.estado, Estado::Deslizar { .. }) => (&BARRIDA, 0),
            Accion::Ligero => {
                let paso = paso.or((self.hilo.1 > 0.0).then_some(self.hilo.0));
                let golpes = if self.en_aire() && self.es_jugable() && self.arma.is_none() { self.clase.aereos() } else { e.ligeros };
                let n = paso.map_or(0, |p| p + 1) % golpes.len();
                (&golpes[n], n)
            }
            Accion::Fuerte if self.en_aire() && self.es_jugable() => (self.caida(), 90),
            Accion::Fuerte => (&e.fuerte, 90),
            Accion::Lanzar => {
                self.memoria = None;
                if self.arma.is_none() {
                    return false;
                }
                (&LANZAR_ARMA, 90)
            }
            Accion::Especial => {
                if self.energia < COSTO_ESPECIAL {
                    self.memoria = None;
                    return false;
                }
                self.energia -= COSTO_ESPECIAL;
                ev.write(Suceso::Especial { pos, color: self.color() });
                (&e.especial, 91)
            }
        };
        self.memoria = None;
        self.tomar_ritmo();
        self.atacar(yo, pos, atq, paso, compas, ev);
        true
    }

    pub fn atacar(&mut self, yo: Entity, pos: Vec3, atq: &'static Ataque, paso: usize, compas: &Compas, ev: &mut MessageWriter<Suceso>) {
        self.cambiar(Estado::Ataque { atq, paso });
        if paso < 90 {
            self.hilo = (paso, HILO);
        }
        self.tempo = match self.bando {
            _ if self.local => 1.0,
            Bando::Heroe if self.a_ritmo && compas.activo() => {
                let especial = paso == 91;
                // Tan rápido no da tiempo a girarse por el camino: sale ya encarado.
                if let Some(p) = self.intencion.apuntar.filter(|p| (*p - pos).with_y(0.0).length() > 0.1) {
                    self.giro = angulo(p - pos);
                }
                let lejos = self.intencion.apuntar.is_some_and(|p| (p - pos).with_y(0.0).length() > atq.alcance);
                let queda = compas.hasta_impacto(paso >= 90, lejos);
                // Si no hay tiempo para toda la preparación, el golpe entra ya empezado.
                self.t = (atq.desde - queda * atq.vel * 1.5).max(0.0);
                let salida = (atq.hasta + 0.06 - atq.desde) / atq.vel;
                self.tempo_sale = if especial { 1.0 } else { (salida / (compas.hueco() * 0.4)).clamp(1.0, 2.2) };
                (atq.desde - self.t) / atq.vel / queda
            }
            Bando::Heroe => {
                self.tempo_sale = 1.0;
                1.0
            }
            // Los golpes enemigos caen en un tiempo: se pueden parar de oído.
            Bando::Enemigo => {
                let natural = atq.desde / atq.vel;
                let fuerte = paso >= 90 && matches!(atq.efecto, Efecto::Tajo | Efecto::Onda | Efecto::Sombra | Efecto::Reventar);
                natural / compas.ataque_enemigo(natural, fuerte)
            }
        };
        if !self.es_jugable() {
            let radio = if matches!(atq.efecto, Efecto::Onda | Efecto::Reventar) { atq.alcance } else { 0.0 };
            // El avance mueve el centro antes del impacto: el aviso va donde caerá.
            let previo = atq.avance * 0.14 / atq.vel;
            let pos = pos + direccion(self.giro) * if radio > 0.0 { previo } else { 0.0 };
            ev.write(Suceso::Aviso { quien: yo, pos, radio, dura: atq.desde / atq.vel / self.tempo });
        }
    }
}

pub fn avanzar_actores(
    time: Res<Time>,
    mut commands: Commands,
    mut actores: Query<(Entity, &mut Actor, &mut Transform)>,
    compas: Res<Compas>,
    mut ev: MessageWriter<Suceso>,
) {
    let dt = time.delta_secs();
    for (yo, mut a, mut tf) in &mut actores {
        let a = &mut *a;
        let f = a.clase.ficha();
        let ritmo = match a.estado {
            Estado::Ataque { atq, .. } => atq.vel * a.tempo,
            Estado::Aparecer => a.tempo,
            _ => 1.0,
        };
        a.t += dt * ritmo;
        a.sin_aguante -= dt;
        a.hilo.1 -= dt;
        a.planta = (a.planta - dt * 5.0).max(0.0);
        a.pirueta.1 -= dt;
        a.suelto -= dt;
        a.salvo -= dt;
        a.frio -= dt;
        a.contra -= dt;
        a.recarga_parada -= dt;
        a.impulso *= (-dt * if a.en_aire() { 0.8 } else { 7.0 }).exp();
        let heroe = a.es_jugable();
        if a.sin_aguante <= 0.0 {
            a.aguante = (a.aguante + 38.0 * dt).min(AGUANTE_MAX);
        }
        let esquiva_nueva = a.intencion.accion == Some(Accion::Esquivar);
        if let Some(accion) = a.intencion.accion.take() {
            a.memoria = Some((accion, if accion == Accion::Saltar { 0.18 } else { 0.35 }));
        } else if let Some((_, t)) = &mut a.memoria {
            *t -= dt;
            if *t <= 0.0 {
                a.memoria = None;
            }
        }
        let pos = tf.translation;
        let mover = Vec3::new(a.intencion.mover.x, 0.0, a.intencion.mover.y).clamp_length_max(1.0);
        let mut meta = Vec3::ZERO;
        let mut agarre = 12.0;
        // La finta cuesta aguante y no regala un parry. Tras soltar el golpe hay que recuperarse.
        if heroe
            && a.intencion.para
            && a.aguante > 0.0
            && let Estado::Ataque { atq, paso } = a.estado
            && paso != 91
            && !(atq.desde..atq.hasta).contains(&a.t)
            && (!a.duelo || (a.t < atq.desde && a.aguante >= 12.0))
        {
            if a.duelo {
                a.gastar(12.0);
                a.memoria = None;
                a.recarga_parada = 0.42;
                a.hilo.1 = 0.0;
            }
            a.cambiar(Estado::Bloqueo);
            if let Some(p) = a.intencion.apuntar {
                a.giro = angulo(p - pos);
            }
        }

        match a.estado {
            Estado::Aparecer => {
                if a.t > APARECER {
                    a.cambiar(Estado::Libre);
                }
            }
            Estado::Libre | Estado::Bloqueo => {
                let bloqueando = a.estado == Estado::Bloqueo;
                meta = mover * f.velocidad * if bloqueando { 0.35 } else { 1.0 };
                // Los enemigos avanzan a golpes de compás; el héroe corre más con la racha.
                meta *= match a.bando {
                    _ if a.local => CARRERA * a.vel_x * (1.0 + a.impulso),
                    Bando::Enemigo => compas.zancada(),
                    Bando::Heroe => CARRERA * (a.vel_x + 0.035 * compas.rango() as f32) * (1.0 + a.impulso),
                };
                // Arranca y frena casi al instante; en el aire se corrige menos.
                if heroe {
                    agarre = if a.suelto > 0.0 { 1.0 } else if a.en_aire() { 9.0 } else { 22.0 };
                }
                if let Some(p) = a.intencion.mirar {
                    a.girar_hacia(angulo(p - pos), 14.0, dt);
                } else if mover.length_squared() > 0.02 && !bloqueando {
                    a.girar_hacia(angulo(mover), 14.0, dt);
                }
                if !a.actuar(yo, pos, None, &compas, &mut ev) {
                    let quiere = a.intencion.bloquear && a.aguante > 0.0;
                    if quiere && !bloqueando {
                        if let Some(p) = a.intencion.apuntar {
                            a.giro = angulo(p - pos);
                        }
                        a.cambiar(Estado::Bloqueo);
                    } else if !quiere && bloqueando {
                        a.cambiar(Estado::Libre);
                    }
                }
            }
            Estado::Ataque { atq, paso } => {
                let gira = atq.pasadas > 2;
                // Atacar no clava al jugador en el sitio.
                if heroe && !gira {
                    meta = mover * f.velocidad * 0.6;
                    agarre = 16.0;
                }
                // Un paso lateral al final de la preparación puede dejar el golpe en el aire.
                let fija = if a.duelo { (atq.desde * 0.5).min(0.12 * atq.vel) } else { 0.0 };
                if a.t < atq.desde - fija {
                    if let Some(p) = a.intencion.apuntar.or(a.intencion.mirar) {
                        a.girar_hacia(angulo(p - pos), 13.0, dt);
                    } else if mover.length_squared() > 0.02 {
                        a.girar_hacia(angulo(mover), 9.0, dt);
                    }
                }
                if a.t > atq.desde - 0.14 && a.t < atq.hasta {
                    meta = if gira && mover.length_squared() > 0.02 { mover } else { direccion(a.giro) } * atq.avance;
                    // No atraviesa al objetivo salvo que el ataque sea para eso.
                    if atq.efecto != Efecto::Sombra
                        && let Some(p) = a.intencion.apuntar
                        && (p - pos).with_y(0.0).length() < atq.alcance * 0.55
                    {
                        meta = Vec3::ZERO;
                    }
                    agarre = 30.0;
                }
                // A ritmo, el golpe busca al enemigo: el jugador piensa en el compás, no en los metros.
                if a.a_ritmo
                    && a.t < atq.desde
                    && matches!(atq.efecto, Efecto::Tajo | Efecto::Onda)
                    && let Some(p) = a.intencion.apuntar
                {
                    let sobra = (p - pos).with_y(0.0).length() - atq.alcance * 0.75;
                    let queda = ((atq.desde - a.t) / atq.vel / a.tempo).max(0.03);
                    if (0.0..3.2).contains(&sobra) {
                        meta = (p - pos).with_y(0.0).normalize_or_zero() * (sobra / queda).min(30.0);
                        agarre = 45.0;
                    }
                }
                // El golpe en picado espera en alto a tocar el suelo.
                if es_caida(atq) && a.alto > 0.0 {
                    a.t = a.t.min(atq.desde - 0.01);
                }
                if a.t >= atq.desde && !a.disparado {
                    a.disparado = true;
                    if heroe {
                        a.tempo = a.tempo_sale;
                    } else if compas.activo() {
                        // Esperar el acento no debe alargar la ventana de daño.
                        a.tempo = 1.0;
                    }
                    // El último ligero del combo suelta su elemento, o aire si es un puño.
                    // Con música hay que darlo a tiempo: aporrear no lo consigue.
                    if heroe && !a.local && (a.a_ritmo || !compas.activo()) && a.estilo().ligeros.last().is_some_and(|u| std::ptr::eq(u, atq)) && (a.a_puno() || a.elemento().is_some()) {
                        a.dones.remate = Some(a.elemento());
                    }
                    lanzar(yo, a, pos, atq, &compas, &mut commands, &mut ev);
                    if atq.efecto == Efecto::Reventar {
                        a.vida = 0.0;
                        a.cambiar(Estado::Muerto);
                        ev.write(Suceso::Muerte { pos, clase: a.clase, a_ritmo: false });
                        continue;
                    }
                }
                let sigue = (paso < 90).then_some(paso);
                let fallo = a.duelo && paso == 90 && a.golpeados.is_empty()
                    && matches!(atq.efecto, Efecto::Tajo | Efecto::Onda);
                let castigo = fallo && a.t < atq.hasta + 0.26 * atq.vel;
                let suelta = !castigo && a.t > atq.hasta + 0.06;
                // Esquivar o saltar corta la preparación, y moverse, la recuperación.
                let escapa = heroe && a.t < atq.desde && matches!(a.memoria, Some((Accion::Esquivar | Accion::Saltar | Accion::Deslizar, _)));
                let anda = !castigo && heroe && a.memoria.is_none() && paso != 91 && a.t > atq.hasta + 0.12 && mover.length_squared() > 0.2;
                if anda {
                    a.cambiar(Estado::Libre);
                } else if ((suelta || escapa) && a.actuar(yo, pos, sigue, &compas, &mut ev)) || castigo || a.t < atq.corte {
                    // Sigue en este ataque o ya encadenó otro.
                } else {
                    a.cambiar(Estado::Libre);
                }
            }
            Estado::Esquivar { dir } => {
                let k = (1.0 - a.t / DURA_ESQUIVA).max(0.0);
                // Esquivar a tiempo llega más lejos.
                meta = dir * if heroe { 7.0 + 18.0 * k } else { 5.0 + 12.0 * k } * if a.a_ritmo { 1.25 } else { 1.0 };
                agarre = 40.0;
                if a.duelo && a.esquiva_premiada && a.t >= 0.10
                    && matches!(a.memoria, Some((Accion::Ligero | Accion::Fuerte, _)))
                {
                    a.vel *= 0.2;
                    meta = Vec3::ZERO;
                    if let Some(p) = a.intencion.apuntar.or(a.intencion.mirar) {
                        a.giro = angulo(p - pos);
                    }
                    a.actuar(yo, pos, None, &compas, &mut ev);
                } else if a.t > DURA_ESQUIVA {
                    a.cambiar(Estado::Libre);
                }
            }
            Estado::Deslizar { dir } => {
                // Sale disparado y se va frenando; la palanca lo curva un poco.
                let k = (1.0 - a.t / DURA_DESLIZAR).max(0.0);
                let dir = (dir + mover * dt * 2.2).normalize_or(dir);
                a.estado = Estado::Deslizar { dir };
                a.giro = angulo(dir);
                meta = dir * f.velocidad * CARRERA * a.vel_x * (0.85 + 0.9 * k);
                agarre = 30.0;
                if (a.t / 0.05) as u32 != ((a.t - dt) / 0.05) as u32 {
                    ev.write(Suceso::Desliza { pos, inicio: false });
                }
                if !(a.t > 0.08 && a.actuar(yo, pos, None, &compas, &mut ev)) && a.t > DURA_DESLIZAR {
                    a.impulso = 0.1;
                    a.cambiar(Estado::Libre);
                }
            }
            Estado::Golpeado { dura } => {
                agarre = 7.0;
                // Escapar exige pulsar después del impacto. No rompe parry ni guardia rota.
                if a.duelo && dura < 0.8 && a.t >= 0.16 && a.t < dura && !a.en_aire()
                    && esquiva_nueva && a.aguante >= 44.0
                {
                    a.gastar(44.0 - COSTO_ESQUIVA);
                    a.actuar(yo, pos, None, &compas, &mut ev);
                } else if a.t > dura && !a.en_aire() {
                    a.cambiar(Estado::Libre);
                }
            }
            Estado::Muerto => {
                agarre = 6.0;
                if a.bando == Bando::Enemigo && a.t > 3.2 {
                    commands.entity(yo).despawn();
                }
            }
            Estado::Victoria => {}
        }
        if a.frio > 0.0 {
            meta *= 0.5;
        }
        a.vel += (meta - a.vel) * (1.0 - (-agarre * dt).exp());
        tf.translation += a.vel * dt;
        if a.en_aire() {
            if a.intencion.corta_salto && a.saltos == 1 && a.estado == Estado::Libre && a.vy > 0.0 {
                a.vy *= (-dt * 14.0).exp();
            }
            match a.estado {
                // Impulsarse en el aire no pierde altura.
                Estado::Esquivar { .. } => a.vy = 0.0,
                Estado::Ataque { atq, .. } if es_caida(atq) => a.vy = if a.t < 0.12 { 1.0 } else { -26.0 },
                // Pegar en el aire sostiene un poco: da tiempo a encadenar.
                Estado::Ataque { .. } if heroe && a.vy < 0.0 => a.vy = a.vy.max(-1.6),
                _ => {}
            }
            // Pegado a la pared y empujando contra ella, resbala despacio.
            if heroe && a.estado == Estado::Libre && a.muro != Vec3::ZERO && a.vy < -3.0 && mover.dot(a.muro) < -0.3 {
                a.vy = -3.0;
                if (a.t / 0.08) as u32 != ((a.t - dt) / 0.08) as u32 {
                    ev.write(Suceso::Desliza { pos: tf.translation + Vec3::Y * 0.4 - a.muro * 0.5, inicio: false });
                }
            }
            a.vy -= GRAVEDAD * dt;
            a.alto += a.vy * dt;
            if a.alto <= 0.0 {
                a.planta = (-a.vy / 14.0).clamp(0.3, 1.0);
                if heroe && a.estado == Estado::Libre && a.vy < -13.0 && mover.length_squared() > 0.2 {
                    // De una caída alta se sale rodando.
                    a.cambiar(Estado::Libre);
                    a.pirueta = ("Rodar", 0.38);
                }
                (a.alto, a.vy, a.saltos, a.muros, a.pisotones) = (0.0, 0.0, 0, 0, 0);
                ev.write(Suceso::Aterriza { pos: tf.translation.with_y(0.0) });
            }
        }
        tf.translation.y = a.alto;
        tf.rotation = Quat::from_rotation_y(a.giro);
    }
}

/// Efectos que ocurren una sola vez, justo al empezar la ventana de daño.
fn lanzar(
    yo: Entity,
    a: &mut Actor,
    pos: Vec3,
    atq: &'static Ataque,
    compas: &Compas,
    commands: &mut Commands,
    ev: &mut MessageWriter<Suceso>,
) {
    let f = a.clase.ficha();
    let frente = direccion(a.giro);
    let (dano, color) = (atq.dano * a.fuerza(), a.color());
    match atq.efecto {
        Efecto::Tajo | Efecto::Sombra => {
            ev.write(Suceso::Silbido { grave: atq.dano > 25.0 });
        }
        Efecto::Onda => {
            ev.write(Suceso::Onda { pos: pos.with_y(0.0), radio: atq.alcance, color });
        }
        Efecto::Proyectil { vel, radio } => {
            let desde = pos + frente * 0.9 * f.escala + Vec3::Y * 1.15 * f.escala;
            let forma = a.arma.filter(|_| std::ptr::eq(atq, &LANZAR_ARMA)).map_or(Forma::Bola, |x| Forma::Arma(x.0));
            // El tiro también llega a tiempo: ajusta su rapidez a la distancia.
            let mut vel = vel;
            if let Some(p) = a.intencion.apuntar
                && !a.local && compas.activo()
                && (a.a_ritmo || a.bando == Bando::Enemigo)
            {
                let d = (p - desde).with_y(0.0).length() - 0.5 - radio;
                if d > 1.0 {
                    let natural = d / vel;
                    let t = if a.bando == Bando::Enemigo { compas.encajar(natural) } else { compas.encajar_medio(natural) };
                    vel = (d / t).clamp(vel * 0.45, vel * 1.8);
                }
            }
            commands.spawn((
                Proyectil { nota: a.nota, forma, elemento: a.elemento(), golpeados: Vec::new(), bando: a.bando, dueno: yo, vel: frente * vel, dano, empuje: atq.empuje, radio, vida: 2.2, color },
                Transform::from_translation(desde).with_rotation(Quat::from_rotation_y(a.giro)),
                Visibility::default(),
            ));
            ev.write(Suceso::Disparo { pos: desde, color });
            if forma != Forma::Bola {
                a.arma = None;
            }
        }
        Efecto::Meteoro => {
            let meta = a.intencion.apuntar.unwrap_or(pos + frente * 6.0).with_y(0.0);
            commands.spawn((
                Meteoro { nota: a.nota, bando: a.bando, dueno: yo, t: 0.0, dura: compas.encajar(0.95), radio: atq.alcance, dano, empuje: atq.empuje, color },
                Transform::from_translation(meta),
                Visibility::default(),
            ));
        }
        Efecto::Invocar => {
            ev.write(Suceso::Invocar { pos });
        }
        Efecto::Lluvia(n) => {
            let meta = a.intencion.apuntar.unwrap_or(pos + frente * 6.0).with_y(0.0);
            for i in 0..n as usize {
                // El primero cae donde estás; los demás, alrededor.
                let lejos = if i == 0 { 0.0 } else { 2.0 + i as f32 * 0.8 };
                let donde = meta + direccion(i as f32 * 2.4 + a.giro) * lejos;
                let dura = compas.encajar(0.95) + i as f32 * if compas.activo() { compas.periodo } else { 0.45 };
                commands.spawn((
                    Meteoro { nota: a.nota, bando: a.bando, dueno: yo, t: 0.0, dura, radio: atq.alcance, dano, empuje: atq.empuje, color },
                    Transform::from_translation(donde),
                    Visibility::default(),
                ));
            }
        }
        Efecto::Reventar => {
            commands.spawn((
                Meteoro { nota: a.nota, bando: a.bando, dueno: yo, t: 0.0, dura: 0.0, radio: atq.alcance, dano, empuje: atq.empuje, color },
                Transform::from_translation(pos),
                Visibility::default(),
            ));
        }
        Efecto::Arenga => {
            ev.write(Suceso::Arenga { pos });
        }
    }
}

/// Es uno de los golpes en picado.
fn es_caida(atq: &'static Ataque) -> bool {
    std::ptr::eq(atq, &CAIDA) || std::ptr::eq(atq, Clase::Luchador.caida())
}

struct Blanco {
    e: Entity,
    pos: Vec3,
    radio: f32,
    alto: f32,
    bando: Bando,
}

fn blancos<'a>(it: impl Iterator<Item = (Entity, &'a Actor, &'a Transform)>) -> Vec<Blanco> {
    it.filter(|(_, a, _)| a.vivo())
        .map(|(e, a, tf)| Blanco { e, pos: tf.translation, radio: a.clase.ficha().radio, alto: if matches!(a.estado, Estado::Deslizar { .. }) { ALTO_TUMBADO } else { 2.4 }, bando: a.bando })
        .collect()
}

/// Daño de los ataques cuerpo a cuerpo durante su ventana activa.
pub fn golpear(mut actores: Query<(Entity, &mut Actor, &Transform)>, mut danos: MessageWriter<Dano>, mut ev: MessageWriter<Suceso>) {
    let lista = blancos(actores.iter());
    for (yo, mut a, tf) in &mut actores {
        let Estado::Ataque { atq, .. } = a.estado else { continue };
        if a.t < atq.desde || a.t > atq.hasta || !matches!(atq.efecto, Efecto::Tajo | Efecto::Sombra | Efecto::Onda) {
            continue;
        }
        // Los ataques giratorios vuelven a golpear en cada pasada.
        let k = (a.t - atq.desde) / (atq.hasta - atq.desde).max(0.001);
        let pasada = (k * atq.pasadas as f32).min(atq.pasadas as f32 - 1.0) as u8;
        let frente = direccion(a.giro);
        let pos = tf.translation;
        let bando = a.bando;
        for b in lista.iter().filter(|b| b.bando != bando) {
            let d = (b.pos - pos).with_y(0.0);
            let dist = d.length();
            let dentro = dist < atq.alcance + b.radio
                && (atq.arco >= 180.0 || dist < b.radio + 0.4 || frente.dot(d / dist) > atq.arco.to_radians().cos());
            if !dentro || a.golpeados.contains(&(b.e, pasada)) {
                continue;
            }
            a.golpeados.push((b.e, pasada));
            let sube = b.pos.y - pos.y;
            if atq.efecto == Efecto::Onda && !a.local && bando == Bando::Enemigo && b.pos.y > SALVA_SUELO {
                // Saltar por encima de una onda vale como esquivarla.
                ev.write(Suceso::EsquivaPerfecta { pos: b.pos + Vec3::Y, heroe: true });
                continue;
            }
            if sube.abs() > 2.6 {
                continue;
            }
            danos.write(Dano {
                victima: b.e,
                atacante: yo,
                nota: a.nota,
                cantidad: atq.dano * a.fuerza(),
                origen: pos,
                empuje: atq.empuje,
                cuerpo_a_cuerpo: atq.efecto != Efecto::Onda,
                lanza: a.lanza || atq.lanza,
                directo: true, elemento: None,
            });
        }
    }
}

/// Al caer sobre un enemigo se le pisa y se rebota: vale por un salto nuevo.
pub fn pisar(
    mut heroes: Query<(Entity, &mut Actor, &Transform), crate::partida::Heroico>,
    otros: Query<(Entity, &Actor, &Transform), crate::partida::Ajeno>,
    mut danos: MessageWriter<Dano>,
    mut ev: MessageWriter<Suceso>,
) {
    for (yo, mut a, tf) in &mut heroes {
        if a.estado != Estado::Libre || !a.en_aire() || a.vy > -1.0 || a.pisotones >= PISOTONES_MAX {
            continue;
        }
        let radio = a.clase.ficha().radio;
        let pisado = otros.iter().find(|(_, o, t)| {
            let f = o.clase.ficha();
            let d = tf.translation - t.translation;
            let cabeza = 2.0 * f.escala;
            o.vivo() && o.estado != Estado::Aparecer && d.with_y(0.0).length() <= radio + f.radio && (cabeza * 0.5..cabeza * 1.05).contains(&d.y)
        });
        let Some((e, ..)) = pisado else { continue };
        danos.write(Dano { nota: None, victima: e, atacante: yo, cantidad: 14.0 * a.fuerza(), origen: tf.translation, empuje: 2.0, cuerpo_a_cuerpo: false, lanza: false, directo: false, elemento: None });
        ev.write(Suceso::Pisoton { pos: tf.translation });
        (a.vy, a.saltos) = (SALTO, 1);
        a.pisotones += 1;
        a.cambiar(Estado::Libre);
        a.voltear("Mortal", 0.46);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn volar(
    time: Res<Time>,
    partida: Res<crate::partida::Partida>,
    mut commands: Commands,
    mut actores: Query<(Entity, &mut Actor, &Transform), Without<Proyectil>>,
    mut proyectiles: Query<(Entity, &mut Proyectil, &mut Transform), Without<Actor>>,
    mut meteoros: Query<(Entity, &mut Meteoro, &Transform), (Without<Actor>, Without<Proyectil>)>,
    mut danos: MessageWriter<Dano>,
    mut ev: MessageWriter<Suceso>,
) {
    let dt = time.delta_secs();
    let lista = blancos(actores.iter());
    for (e, mut p, mut tf) in &mut proyectiles {
        tf.translation += p.vel * dt;
        p.vida -= dt;
        let pos = tf.translation;
        let choca = lista
            .iter()
            .find(|b| b.bando != p.bando && !p.golpeados.contains(&b.e) && (b.pos - pos).with_y(0.0).length() < b.radio + p.radio && (b.pos.y - 0.2..b.pos.y + b.alto).contains(&(pos.y + p.radio * 0.5)));
        let columna = partida.obstaculos().iter().any(|&(x, z, r)| Vec2::new(pos.x - x, pos.z - z).length() < r);
        if let Some(b) = choca
            && let Ok((_, mut v, t)) = actores.get_mut(b.e)
            && v.hace_parry(-p.vel.with_y(0.0).normalize_or_zero())
        {
            // Un parry devuelve el disparo a quien lo lanzó.
            v.premiar_parry();
            ev.write(Suceso::Parada { pos, heroe: v.bando == Bando::Heroe });
            let vuelve = lista.iter().find(|b| b.e == p.dueno).map_or(-p.vel, |b| b.pos - t.translation).with_y(0.0).normalize_or(Vec3::Z);
            p.vel = vuelve * p.vel.length() * 1.5;
            (p.bando, p.dueno, p.vida) = (v.bando, b.e, 2.0);
            p.nota = None;
            p.dano *= 2.5;
            p.golpeados.clear();
            continue;
        }
        if let Some(b) = choca {
            p.golpeados.push(b.e);
            danos.write(Dano {
                victima: b.e,
                atacante: p.dueno,
                nota: p.nota,
                cantidad: p.dano,
                origen: pos - p.vel.normalize(),
                empuje: p.empuje,
                cuerpo_a_cuerpo: false,
                lanza: false,
                directo: p.forma == Forma::Bola, elemento: p.elemento,
            });
        }
        if (choca.is_some() && p.forma == Forma::Bola) || columna || p.vida <= 0.0 || pos.x.abs().max(pos.z.abs()) > partida.limite() + 0.4 {
            ev.write(Suceso::Explosion { pos, radio: p.radio, color: p.color });
            commands.entity(e).despawn();
        }
    }
    for (e, mut m, tf) in &mut meteoros {
        m.t += dt;
        if m.t < m.dura {
            continue;
        }
        for b in lista.iter().filter(|b| b.bando != m.bando) {
            if b.pos.distance(tf.translation) < m.radio + b.radio {
                danos.write(Dano {
                    victima: b.e,
                    atacante: m.dueno,
                    nota: m.nota,
                    cantidad: m.dano,
                    origen: tf.translation,
                    empuje: m.empuje,
                    cuerpo_a_cuerpo: false,
                    lanza: false,
                    directo: false, elemento: None,
                });
            }
        }
        ev.write(Suceso::Explosion { pos: tf.translation, radio: m.radio, color: m.color });
        commands.entity(e).despawn();
    }
}

pub fn aplicar_dano(
    mut notas: MessageWriter<NotaAcertada>,
    mut danos: MessageReader<Dano>,
    mut actores: Query<(&mut Actor, &Transform)>,
    mut ev: MessageWriter<Suceso>,
) {
    for d in danos.read() {
        let (mut color, suyo, filo) = actores
            .get(d.atacante)
            .map_or(([1.0; 3], None, false), |(a, _)| (a.clase.ficha().color, a.elemento(), d.cuerpo_a_cuerpo && !a.a_puno()));
        let elemento = d.elemento.or(suyo.filter(|_| d.directo));
        if let Some(e) = elemento {
            color = e.color();
        }
        let Ok((mut v, tf)) = actores.get_mut(d.victima) else { continue };
        let f = v.clase.ficha();
        let hacia = (d.origen - tf.translation).with_y(0.0).normalize_or(direccion(v.giro));
        let pecho = tf.translation + Vec3::Y * 1.1 * f.escala;
        let pos = pecho + hacia * f.radio;

        match v.estado {
            Estado::Muerto | Estado::Aparecer | Estado::Victoria => continue,
            _ if v.salvo > 0.0 => continue,
            Estado::Ataque { atq, .. } if atq.efecto == Efecto::Sombra && v.t < atq.hasta => continue,
            Estado::Esquivar { .. } if v.t < 0.34 => {
                let precisa = if v.duelo { 0.16 } else { 0.24 };
                if v.t < precisa && !v.esquiva_premiada {
                    if v.duelo { v.aguante = (v.aguante + 12.0).min(AGUANTE_MAX); }
                    v.esquiva_premiada = true;
                    v.dar_energia(15.0);
                    ev.write(Suceso::EsquivaPerfecta { pos: pecho, heroe: v.bando == Bando::Heroe });
                }
                continue;
            }
            Estado::Bloqueo if direccion(v.giro).dot(hacia) > 0.1 => {
                if v.hace_parry(hacia) {
                    v.premiar_parry();
                    ev.write(Suceso::Parada { pos, heroe: v.bando == Bando::Heroe });
                    if d.cuerpo_a_cuerpo
                        && let Ok((mut a, _)) = actores.get_mut(d.atacante)
                        && a.vivo()
                    {
                        let jefe = a.clase.es_jefe();
                        let duelo = a.duelo;
                        a.vel = hacia * 6.0;
                        a.cambiar(Estado::Golpeado { dura: if duelo { 0.85 } else if jefe { 1.0 } else { 1.7 } });
                    }
                    continue;
                }
                v.gastar(d.cantidad * 1.3);
                v.vel = -hacia * d.empuje * 0.5;
                if v.aguante <= 0.0 {
                    v.cambiar(Estado::Golpeado { dura: 1.1 });
                    ev.write(Suceso::GuardiaRota { pos });
                } else {
                    // Reinicia el clip de bloqueo sin regalar otra parada.
                    v.cambiar(Estado::Bloqueo);
                    v.t = VENTANA_PARADA + 0.01;
                    ev.write(Suceso::Bloqueo { pos });
                }
                continue;
            }
            _ => {}
        }

        if v.dones.escudo > 0 && v.dones.t_escudo <= 0.0 {
            v.dones.t_escudo = v.dones.recarga_escudo();
            v.salvo = 0.4;
            ev.write(Suceso::Escudo { pos: pecho });
            continue;
        }
        v.vida = (v.vida - d.cantidad).max(0.0);
        if v.vida <= 0.0 && v.dones.fenix > 0 {
            v.dones.fenix -= 1;
            (v.vida, v.salvo) = (v.vida_max * 0.5, 2.0);
            v.cambiar(Estado::Libre);
            ev.write(Suceso::Fenix { pos: tf.translation });
            continue;
        }
        let firme = matches!(v.estado, Estado::Ataque { atq, .. } if atq.firme);
        if let Some(id) = d.nota && id != NOTA_EN_CADENA {
            notas.write(NotaAcertada(id));
        }
        ev.write(Suceso::Impacto {
            pos,
            dir: -hacia,
            dano: d.cantidad,
            color,
            victima: d.victima,
            atacante: d.atacante,
            a_heroe: v.bando == Bando::Heroe,
            elemento,
            filo,
        });
        if v.vida <= 0.0 {
            v.vel = -hacia * d.empuje.max(5.0);
            v.giro = angulo(hacia);
            let clase = v.clase;
            v.cambiar(Estado::Muerto);
            ev.write(Suceso::Muerte { pos: tf.translation, clase, a_ritmo: d.nota.is_some() });
        } else {
            v.aplomo -= d.cantidad;
            let ligero = !v.es_jugable() && f.aplomo <= 100.0;
            if ligero && elemento == Some(Elemento::Hielo) && !d.directo {
                // La nova de hielo los deja clavados.
                v.vel = Vec3::ZERO;
                v.cambiar(Estado::Golpeado { dura: 1.3 });
            } else if ligero && (d.lanza || v.en_aire()) {
                // Por los aires: cada golpe lo mantiene arriba y a mano.
                v.vy = if v.en_aire() { 5.0 } else { 11.0 };
                v.vel = -hacia * 1.2;
                v.cambiar(Estado::Golpeado { dura: 0.6 });
            } else if !firme && v.aplomo <= 0.0 {
                v.aplomo = f.aplomo;
                v.vel = -hacia * d.empuje;
                let dura = if f.aplomo > 100.0 { 0.9 } else { 0.28 + d.empuje * 0.022 };
                v.cambiar(Estado::Golpeado { dura });
            }
        }
        let mut prende = (0.0, 0.0, 0.0);
        if let Ok((mut a, _)) = actores.get_mut(d.atacante) {
            if d.directo || elemento.is_some() {
                prende = a.dones.al_golpear(d.victima, elemento, d.directo);
            }
            if d.directo && a.contra > 0.0 {
                a.contra = 0.0;
                ev.write(Suceso::Contra { pos });
            }
            // El especial no se paga a sí mismo.
            let especial = matches!(a.estado, Estado::Ataque { paso: 91, .. });
            if !especial {
                a.dar_energia(3.0 + d.cantidad * 0.22);
                if let Some((arma, n)) = &mut a.arma
                    && d.directo
                {
                    *n -= 1;
                    if *n == 0 {
                        ev.write(Suceso::Rompe { pos, arma: *arma });
                        a.arma = None;
                    }
                }
            }
        }
        if let Ok((mut v, _)) = actores.get_mut(d.victima)
            && v.vivo()
        {
            let (quema, dps, frio) = prende;
            v.quema = (v.quema.0.max(quema), v.quema.1.max(dps));
            v.frio = v.frio.max(frio);
        }
    }
}

/// Mantiene a todos separados, dentro de la arena y fuera de las columnas.
pub fn separar(partida: Res<crate::partida::Partida>, mut actores: Query<(&mut Actor, &mut Transform)>) {
    let mut pares = actores.iter_combinations_mut();
    while let Some([(a, mut ta), (b, mut tb)]) = pares.fetch_next() {
        // Al deslizarse se cuela entre los enemigos.
        let paso = |x: &Actor| matches!(x.estado, Estado::Ataque { atq, .. } if atq.efecto == Efecto::Sombra) || matches!(x.estado, Estado::Deslizar { .. });
        // Quien salta puede pasar por encima.
        let encima = (ta.translation.y - tb.translation.y).abs() > 0.9;
        if !a.vivo() || !b.vivo() || paso(&a) || paso(&b) || encima {
            continue;
        }
        let (fa, fb) = (a.clase.ficha(), b.clase.ficha());
        let d = (tb.translation - ta.translation).with_y(0.0);
        let falta = fa.radio + fb.radio - d.length();
        if falta > 0.0 {
            let dir = d.normalize_or(Vec3::X);
            // El más grande cede menos.
            let parte = fb.radio / (fa.radio + fb.radio);
            ta.translation -= dir * falta * parte;
            tb.translation += dir * falta * (1.0 - parte);
        }
    }
    for (mut a, mut tf) in &mut actores {
        let r = a.clase.ficha().radio;
        let p = &mut tf.translation;
        // Un poco antes de tocarla ya cuenta como pared.
        let cerca = 0.3;
        let mut muro = Vec3::ZERO;
        for (x, z, ro) in partida.obstaculos().iter().copied() {
            let d = Vec3::new(p.x - x, 0.0, p.z - z);
            let falta = r + ro - d.length();
            if falta > -cerca {
                muro += d.normalize_or(Vec3::X);
            }
            if falta > 0.0 {
                *p += d.normalize_or(Vec3::X) * falta;
            }
        }
        let lado = |v: f32| if v.abs() > partida.limite() - r - cerca { -v.signum() } else { 0.0 };
        a.muro = (muro + Vec3::new(lado(p.x), 0.0, lado(p.z))).normalize_or_zero();
        p.x = p.x.clamp(-partida.limite() + r, partida.limite() - r);
        p.z = p.z.clamp(-partida.limite() + r, partida.limite() - r);
    }
}


/// Los estallidos encadenan muertes sin cobrar otra recompensa. Las notas empiezan en 1.
pub const NOTA_EN_CADENA: u64 = 0;

/// Confirmación local de daño efectivo. Solo la simulación concede puntos.
#[derive(Message)]
pub struct NotaAcertada(pub u64);

/// Se aplica al comenzar la acción, aunque se haya pulsado durante el golpe anterior.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RitmoAccion {
    pub nota: Option<u64>,
    pub factor: f32,
    pub lanza: bool,
}

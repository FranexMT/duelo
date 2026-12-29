//! Partidas entre dos equipos. Quien la crea lleva las reglas y envía fotos de lo que
//! hay en la arena, con los sucesos desde la anterior; quien se une envía sus órdenes y
//! dibuja lo que recibe. Va por TCP y sin nada gráfico: el vestíbulo está en `sala`.
//!
//! Lo que llega de fuera no es de fiar: todo se comprueba al leerlo y, si algo no
//! cuadra, se corta la conexión.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, TrySendError, sync_channel};
use std::time::{Duration, Instant};

use crate::actor::*;
use crate::compas::{Juicio, Oido, Pulso, Remate};
use crate::datos::*;
use crate::objetos::*;
use crate::partida::*;

pub const PUERTO: u16 = 47800;
/// Por aquí se anuncia la partida a los equipos de la misma red.
const PUERTO_ANUNCIO: u16 = 47801;
const ANUNCIO: &[u8] = b"duelo3d";
/// Cambiar al tocar el formato de los mensajes.
const PROTOCOLO: u64 = 3;
const MENSAJE_MAX: usize = 64 * 1024;
/// Sin noticias durante este tiempo, se da por perdido al otro.
const SILENCIO: Duration = Duration::from_secs(10);
/// Segundos entre fotos, y cuánto se retrasa lo que se ve para poder suavizarlo.
const CADA: f64 = 0.015;
const RETRASO: f64 = 0.035;

// ---------- Escribir y leer ----------

trait Envia: Sized {
    fn pon(&self, b: &mut Vec<u8>);
    fn saca(b: &mut &[u8]) -> Option<Self>;
}

fn trozo<const N: usize>(b: &mut &[u8]) -> Option<[u8; N]> {
    let (a, resto) = b.split_first_chunk::<N>()?;
    *b = resto;
    Some(*a)
}

macro_rules! numeros {
    ($($t:ty),*) => { $(impl Envia for $t {
        fn pon(&self, b: &mut Vec<u8>) { b.extend(self.to_le_bytes()) }
        fn saca(b: &mut &[u8]) -> Option<Self> { trozo(b).map(<$t>::from_le_bytes) }
    })* };
}
numeros!(u8, u32, u64, i64);

impl Envia for f32 {
    fn pon(&self, b: &mut Vec<u8>) {
        b.extend(self.to_le_bytes())
    }
    fn saca(b: &mut &[u8]) -> Option<Self> {
        trozo(b).map(f32::from_le_bytes).filter(|x| x.is_finite())
    }
}

impl Envia for f64 {
    fn pon(&self, b: &mut Vec<u8>) {
        b.extend(self.to_le_bytes())
    }
    fn saca(b: &mut &[u8]) -> Option<Self> {
        trozo(b).map(f64::from_le_bytes).filter(|x| x.is_finite())
    }
}

impl Envia for bool {
    fn pon(&self, b: &mut Vec<u8>) {
        b.push(*self as u8)
    }
    fn saca(b: &mut &[u8]) -> Option<Self> {
        u8::saca(b).map(|x| x != 0)
    }
}

impl Envia for usize {
    fn pon(&self, b: &mut Vec<u8>) {
        (*self as u32).pon(b)
    }
    fn saca(b: &mut &[u8]) -> Option<Self> {
        u32::saca(b).map(|x| x as usize)
    }
}

impl Envia for Vec2 {
    fn pon(&self, b: &mut Vec<u8>) {
        self.to_array().pon(b)
    }
    fn saca(b: &mut &[u8]) -> Option<Self> {
        Envia::saca(b).map(Vec2::from_array)
    }
}

impl Envia for Vec3 {
    fn pon(&self, b: &mut Vec<u8>) {
        self.to_array().pon(b)
    }
    fn saca(b: &mut &[u8]) -> Option<Self> {
        Envia::saca(b).map(Vec3::from_array)
    }
}

impl Envia for Quat {
    fn pon(&self, b: &mut Vec<u8>) {
        self.to_array().pon(b)
    }
    fn saca(b: &mut &[u8]) -> Option<Self> {
        Some(Quat::from_vec4(Vec4::from_array(Envia::saca(b)?).try_normalize()?))
    }
}

/// Viaja el identificador del anfitrión; el invitado lo cambia por el suyo.
impl Envia for Entity {
    fn pon(&self, b: &mut Vec<u8>) {
        self.to_bits().pon(b)
    }
    fn saca(b: &mut &[u8]) -> Option<Self> {
        Entity::try_from_bits(u64::saca(b)?)
    }
}

impl<T: Envia> Envia for Option<T> {
    fn pon(&self, b: &mut Vec<u8>) {
        self.is_some().pon(b);
        if let Some(x) = self {
            x.pon(b);
        }
    }
    fn saca(b: &mut &[u8]) -> Option<Self> {
        Some(if bool::saca(b)? { Some(T::saca(b)?) } else { None })
    }
}

impl<T: Envia> Envia for Vec<T> {
    fn pon(&self, b: &mut Vec<u8>) {
        self.len().pon(b);
        self.iter().for_each(|x| x.pon(b));
    }
    fn saca(b: &mut &[u8]) -> Option<Self> {
        let n = usize::saca(b)?;
        // Cada elemento ocupa al menos un octeto: un largo imposible no reserva memoria.
        if n > b.len() {
            return None;
        }
        (0..n).map(|_| T::saca(b)).collect()
    }
}

impl<T: Envia, const N: usize> Envia for [T; N] {
    fn pon(&self, b: &mut Vec<u8>) {
        self.iter().for_each(|x| x.pon(b));
    }
    fn saca(b: &mut &[u8]) -> Option<Self> {
        (0..N).map(|_| T::saca(b)).collect::<Option<Vec<T>>>()?.try_into().ok()
    }
}

/// Enumeraciones sin datos.
macro_rules! simples {
    ($($t:ident { $($v:ident),* })*) => { $(impl Envia for $t {
        fn pon(&self, b: &mut Vec<u8>) {
            // Si falta una variante, no compila.
            match self { $($t::$v)|* => b.push(*self as u8) }
        }
        fn saca(b: &mut &[u8]) -> Option<Self> {
            let n = u8::saca(b)?;
            [$($t::$v),*].into_iter().find(|x| *x as u8 == n)
        }
    })* };
}

simples! {
    Bando { Heroe, Enemigo }
    Accion { Ligero, Fuerte, Especial, Esquivar, Saltar, Deslizar, Lanzar }
    Clase { Luchador, Caballero, Barbaro, Picaro, Maga, Esbirro, Acechador, Guerrero, Hechicero, Rey, Bomba, Tambor, Nigromante }
    Elemento { Fuego, Rayo, Hielo, Luna }
    Arma { Espada, Hacha, Dagas, Baculo }
    Mejora { Filo, Corazon, Vampiro, Oido, Viento, Eco, Fuente, Acero, Alas, Fuego, Trueno, Hielo, Cometa, Tornado, Escudo, Fenix }
    Juicio { Perfecto, Bien, Fuera }
    Remate { Crescendo, Armonia, Sincopa }
    Dificultad { Facil, Normal, Dificil }
}

macro_rules! campos {
    ($($t:ident { $($c:ident),* $(,)? })*) => { $(impl Envia for $t {
        fn pon(&self, b: &mut Vec<u8>) { $(self.$c.pon(b);)* }
        fn saca(b: &mut &[u8]) -> Option<Self> { Some($t { $($c: Envia::saca(b)?),* }) }
    })* };
}

/// Enumeraciones con datos: cada variante lleva su número.
macro_rules! variantes {
    ($($t:ident { $($n:literal $v:ident { $($c:ident),* })* })*) => { $(impl Envia for $t {
        fn pon(&self, b: &mut Vec<u8>) {
            match self { $($t::$v { $($c),* } => { b.push($n); $($c.pon(b);)* })* }
        }
        fn saca(b: &mut &[u8]) -> Option<Self> {
            Some(match u8::saca(b)? { $($n => $t::$v { $($c: Envia::saca(b)?),* },)* _ => return None })
        }
    })* };
}

variantes! {
    Suceso {
        0 Impacto { pos, dir, dano, color, victima, atacante, a_heroe, elemento, filo }
        1 Bloqueo { pos }
        2 Parada { pos, heroe }
        3 GuardiaRota { pos }
        4 EsquivaPerfecta { pos, heroe }
        5 Silbido { grave }
        6 Esquiva { pos }
        7 Salto { pos, doble }
        8 Desliza { pos, inicio }
        9 Aterriza { pos }
        10 Onda { pos, radio, color }
        11 Explosion { pos, radio, color }
        12 Disparo { pos, color }
        13 Aviso { quien, pos, radio, dura }
        14 Especial { pos, color }
        15 Muerte { pos, clase, a_ritmo }
        16 Estallido { pos }
        17 Aparicion { pos }
        18 Invocar { pos }
        19 Cura { pos }
        20 Nota { pos, juicio, dorada }
        21 Arenga { pos }
        22 Remate { pos, remate }
        23 Pisoton { pos }
        24 Corte { pos, radio }
        25 Rayo { desde, hasta }
        26 Quemadura { pos, dano }
        27 Final { pos, elemento, radio }
        28 Contra { pos }
        29 Rompe { pos, arma }
        30 Escudo { pos }
        31 Fenix { pos }
        32 Cofre { pos }
        33 CofreAbre { pos }
        34 Recoge { pos, que, quien }
    }
    Cosa {
        0 Disparo { forma, elemento, bando, vel, radio, vida, color }
        1 Cae { bando, t, dura, radio, color }
        2 Objeto { que, t }
        3 Arcon { t, abierto }
    }
    Mensaje {
        0 Hola { version, heroe }
        1 Heroe { heroe }
        2 Orden { intencion, elige, pulso }
        3 Sala { trato }
        4 Rechazo {}
        5 Empieza { trato, rival }
        6 Foto { foto }
    }
}

campos! {
    Intencion { mover, accion, bloquear, para, corta_salto, mirar, apuntar }
    Pulso { suena, pos, periodo, energia, acento, frases, compas }
    FotoRitmo { racha, cargas, usado, notas, juicio, hace, motivo }
    Trato { juntos, dificultad, anfitrion }
    Foto { t, pausado, partida, actores, cosas, sucesos }
    FotoPartida { oleada, rondas, entre, sala, quedan, oferta, elige, elige2, mejoras, mejoras2, auxilio, tiempo, bajas, victoria, empate, t_final }
    FotoActor {
        id, de, clase, bando, pos, giro, vida, vida_max, energia, aguante, estado, t, serie, vel, tempo, alto, vy, saltos, planta,
        pirueta, salvo, dones, t_escudo, furia, arma, contra, quema, frio, ritmo,
    }
    FotoCosa { id, pos, giro, cosa }
}

impl Envia for Que {
    fn pon(&self, b: &mut Vec<u8>) {
        match self {
            Que::Reliquia(m) => (0u8.pon(b), m.pon(b)).0,
            Que::Arma(a) => (1u8.pon(b), a.pon(b)).0,
            Que::Pocion => b.push(2),
            Que::Estrella => b.push(3),
            Que::Furia => b.push(4),
        }
    }
    fn saca(b: &mut &[u8]) -> Option<Self> {
        Some(match u8::saca(b)? {
            0 => Que::Reliquia(Envia::saca(b)?),
            1 => Que::Arma(Envia::saca(b)?),
            2 => Que::Pocion,
            3 => Que::Estrella,
            4 => Que::Furia,
            _ => return None,
        })
    }
}

impl Envia for Forma {
    fn pon(&self, b: &mut Vec<u8>) {
        match self {
            Forma::Bola => b.push(0),
            Forma::Aire => b.push(1),
            Forma::Filo => b.push(2),
            Forma::Arma(a) => (b.push(3), a.pon(b)).0,
        }
    }
    fn saca(b: &mut &[u8]) -> Option<Self> {
        Some(match u8::saca(b)? {
            0 => Forma::Bola,
            1 => Forma::Aire,
            2 => Forma::Filo,
            3 => Forma::Arma(Envia::saca(b)?),
            _ => return None,
        })
    }
}

/// Todos los ataques, en un orden que es el mismo en los dos equipos.
fn ataques() -> impl Iterator<Item = &'static Ataque> {
    TODAS
        .into_iter()
        .flat_map(|c| {
            let f = c.ficha();
            f.ligeros.iter().chain([&f.fuerte, &f.especial, c.caida()]).chain(c.aereos())
        })
        .chain([&LANZAR_ARMA, &CAIDA, &BARRIDA, &INVOCACION, &CATACLISMO])
}

impl Envia for Estado {
    fn pon(&self, b: &mut Vec<u8>) {
        match self {
            Estado::Aparecer => b.push(0),
            Estado::Libre => b.push(1),
            Estado::Ataque { atq, paso } => {
                b.push(2);
                ataques().position(|a| std::ptr::eq(a, *atq) || a == *atq).unwrap_or(0).pon(b);
                paso.pon(b);
            }
            Estado::Esquivar { dir } => (b.push(3), dir.pon(b)).0,
            Estado::Deslizar { dir } => (b.push(4), dir.pon(b)).0,
            Estado::Bloqueo => b.push(5),
            Estado::Golpeado { dura } => (b.push(6), dura.pon(b)).0,
            Estado::Muerto => b.push(7),
            Estado::Victoria => b.push(8),
        }
    }
    fn saca(b: &mut &[u8]) -> Option<Self> {
        Some(match u8::saca(b)? {
            0 => Estado::Aparecer,
            1 => Estado::Libre,
            2 => Estado::Ataque { atq: ataques().nth(usize::saca(b)?)?, paso: Envia::saca(b)? },
            3 => Estado::Esquivar { dir: Envia::saca(b)? },
            4 => Estado::Deslizar { dir: Envia::saca(b)? },
            5 => Estado::Bloqueo,
            6 => Estado::Golpeado { dura: Envia::saca(b)? },
            7 => Estado::Muerto,
            8 => Estado::Victoria,
            _ => return None,
        })
    }
}

/// Dos versiones con distinto formato o distintos ataques no se entienden.
fn version() -> u64 {
    ataques().flat_map(|a| format!("{a:?}").into_bytes()).fold(0xcbf2_9ce4_8422_2325 ^ PROTOCOLO, |h, x| (h ^ x as u64).wrapping_mul(0x100_0000_01b3))
}

// ---------- Mensajes ----------

/// Lo que acuerda quien crea la partida.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trato {
    pub juntos: bool,
    pub dificultad: Dificultad,
    pub anfitrion: Clase,
}

enum Mensaje {
    Hola { version: u64, heroe: Clase },
    Heroe { heroe: Clase },
    /// `pulso`: la música que oye, para juzgarle por ella.
    Orden { intencion: Intencion, elige: Option<usize>, pulso: Option<Pulso> },
    Sala { trato: Trato },
    Rechazo {},
    Empieza { trato: Trato, rival: Clase },
    Foto { foto: Foto },
}

struct Foto {
    t: f64,
    pausado: bool,
    partida: FotoPartida,
    actores: Vec<FotoActor>,
    cosas: Vec<FotoCosa>,
    sucesos: Vec<Suceso>,
}

struct FotoPartida {
    oleada: usize,
    rondas: [u8; 2],
    entre: Option<f32>,
    sala: usize,
    quedan: usize,
    oferta: Option<[Mejora; 3]>,
    elige: Option<usize>,
    elige2: Option<usize>,
    mejoras: Vec<Mejora>,
    mejoras2: Vec<Mejora>,
    auxilio: f32,
    tiempo: f32,
    bajas: u32,
    victoria: bool,
    empate: bool,
    t_final: Option<f32>,
}

const PIRUETAS: [&str; 7] = ["", "MortalAtras", "RuedaIzq", "RuedaDer", "Mortal", "Tirabuzon", "Rodar"];

struct FotoActor {
    id: Entity,
    /// Número del jugador, si lo es.
    de: Option<usize>,
    clase: Clase,
    bando: Bando,
    pos: Vec3,
    giro: f32,
    vida: f32,
    vida_max: f32,
    energia: f32,
    aguante: f32,
    estado: Estado,
    t: f32,
    serie: u32,
    vel: Vec3,
    tempo: f32,
    alto: f32,
    vy: f32,
    saltos: u8,
    planta: f32,
    /// El número 7 es «Flic».
    pirueta: [f32; 2],
    salvo: f32,
    dones: [u8; 8],
    t_escudo: f32,
    furia: f32,
    arma: Option<ArmaUsos>,
    contra: f32,
    quema: [f32; 2],
    frio: f32,
    /// Solo en un duelo.
    ritmo: Option<FotoRitmo>,
}

struct FotoRitmo {
    racha: u32,
    cargas: u32,
    usado: i64,
    notas: Vec<Accion>,
    juicio: Option<Juicio>,
    /// Tiempos desde ese juicio.
    hace: f64,
    motivo: u8,
}

impl FotoRitmo {
    fn de(o: &Oido) -> Self {
        let c = &o.c;
        FotoRitmo {
            racha: c.racha,
            cargas: c.cargas,
            usado: c.usado,
            notas: c.notas.iter().map(|n| n.1).collect(),
            juicio: c.juicio.map(|j| j.0),
            hace: c.juicio.map_or(0.0, |j| c.pos - j.1),
            motivo: o.motivo,
        }
    }

    fn aplicar(&self, o: &mut Oido) {
        o.motivo = self.motivo;
        let c = &mut o.c;
        (c.racha, c.cargas, c.usado) = (self.racha, self.cargas, self.usado);
        c.notas = self.notas.iter().take(4).map(|a| (0, *a)).collect();
        c.juicio = self.juicio.map(|j| (j, c.pos - self.hace));
    }
}

struct ArmaUsos {
    arma: Arma,
    usos: u8,
}

campos! { ArmaUsos { arma, usos } }

struct FotoCosa {
    id: Entity,
    pos: Vec3,
    giro: Quat,
    cosa: Cosa,
}

/// Lo que hay en la arena además de los actores.
enum Cosa {
    Disparo { forma: Forma, elemento: Option<Elemento>, bando: Bando, vel: Vec3, radio: f32, vida: f32, color: [f32; 3] },
    Cae { bando: Bando, t: f32, dura: f32, radio: f32, color: [f32; 3] },
    Objeto { que: Que, t: f32 },
    Arcon { t: f32, abierto: Option<f32> },
}

impl FotoActor {
    fn de(id: Entity, a: &Actor, pos: Vec3, de: Option<usize>, oido: Option<&Oido>) -> Self {
        let d = &a.dones;
        FotoActor {
            id,
            de,
            clase: a.clase,
            bando: a.bando,
            pos,
            giro: a.giro,
            vida: a.vida,
            vida_max: a.vida_max,
            energia: a.energia,
            aguante: a.aguante,
            estado: a.estado,
            t: a.t,
            serie: a.serie,
            vel: a.vel,
            tempo: a.tempo,
            alto: a.alto,
            vy: a.vy,
            saltos: a.saltos,
            planta: a.planta,
            pirueta: [PIRUETAS.iter().position(|p| *p == a.pirueta.0).unwrap_or(7) as f32, a.pirueta.1],
            salvo: a.salvo,
            dones: [d.alas, d.fuego, d.trueno, d.hielo, d.cometa, d.tornado, d.escudo, d.fenix],
            t_escudo: d.t_escudo,
            furia: d.furia,
            arma: a.arma.map(|(arma, usos)| ArmaUsos { arma, usos }),
            contra: a.contra,
            quema: [a.quema.0, a.quema.1],
            frio: a.frio,
            ritmo: oido.map(FotoRitmo::de),
        }
    }

    fn aplicar(&self, a: &mut Actor) {
        (a.vida, a.vida_max, a.energia, a.aguante) = (self.vida, self.vida_max, self.energia, self.aguante);
        (a.estado, a.t, a.serie, a.tempo) = (self.estado, self.t, self.serie, self.tempo);
        (a.vel, a.giro, a.alto, a.vy, a.saltos, a.planta) = (self.vel, self.giro, self.alto, self.vy, self.saltos, self.planta);
        a.pirueta = (PIRUETAS.get(self.pirueta[0] as usize).copied().unwrap_or("Flic"), self.pirueta[1]);
        (a.salvo, a.contra, a.frio, a.quema) = (self.salvo, self.contra, self.frio, (self.quema[0], self.quema[1]));
        a.arma = self.arma.as_ref().map(|x| (x.arma, x.usos));
        let d = &mut a.dones;
        [d.alas, d.fuego, d.trueno, d.hielo, d.cometa, d.tornado, d.escudo, d.fenix] = self.dones;
        (d.t_escudo, d.furia) = (self.t_escudo, self.furia);
    }
}

// ---------- Conexión ----------

/// Una conexión abierta: un hilo lee y otro escribe, y el juego nunca espera.
struct Cable {
    toma: TcpStream,
    entra: Mutex<Receiver<Mensaje>>,
    sale: SyncSender<Vec<u8>>,
    cola: VecDeque<Vec<u8>>,
    visto: Instant,
}

impl Cable {
    fn nuevo(toma: TcpStream) -> std::io::Result<Self> {
        toma.set_nonblocking(false)?;
        toma.set_nodelay(true)?;
        toma.set_write_timeout(Some(SILENCIO))?;
        let (mut lee, mut escribe) = (toma.try_clone()?, toma.try_clone()?);
        let (tx, entra) = sync_channel(512);
        std::thread::spawn(move || {
            // Al salir se suelta `tx`, y así el juego se entera del corte.
            let mut largo = [0; 4];
            while lee.read_exact(&mut largo).is_ok() {
                let n = u32::from_le_bytes(largo) as usize;
                if n > MENSAJE_MAX {
                    break;
                }
                let mut v = vec![0; n];
                if lee.read_exact(&mut v).is_err() {
                    break;
                }
                let mut resto = &v[..];
                let Some(m) = Mensaje::saca(&mut resto).filter(|_| resto.is_empty()) else { break };
                if tx.send(m).is_err() {
                    break;
                }
            }
            let _ = lee.shutdown(Shutdown::Both);
        });
        let (sale, rx) = sync_channel::<Vec<u8>>(4);
        std::thread::spawn(move || {
            for v in rx {
                if escribe.write_all(&v).is_err() {
                    let _ = escribe.shutdown(Shutdown::Both);
                    break;
                }
            }
        });
        Ok(Cable { toma, entra: Mutex::new(entra), sale, cola: VecDeque::new(), visto: Instant::now() })
    }

    fn enviar(&mut self, m: &Mensaje) {
        let mut v = vec![0; 4];
        m.pon(&mut v);
        let n = (v.len() - 4) as u32;
        v[..4].copy_from_slice(&n.to_le_bytes());
        self.cola.push_back(v);
        self.empujar();
    }

    fn empujar(&mut self) {
        while let Some(v) = self.cola.pop_front() {
            if let Err(TrySendError::Full(v)) = self.sale.try_send(v) {
                self.cola.push_front(v);
                break;
            }
        }
    }

    /// Lo recibido desde la última vez; error si se cortó.
    fn recibir(&mut self) -> Result<Vec<Mensaje>, ()> {
        let mut v = Vec::new();
        let entra = self.entra.get_mut().map_err(|_| ())?;
        loop {
            match entra.try_recv() {
                Ok(m) => v.push(m),
                Err(TryRecvError::Empty) => break,
                // Lo último que llegó antes del corte aún vale.
                Err(TryRecvError::Disconnected) if v.is_empty() => return Err(()),
                Err(TryRecvError::Disconnected) => break,
            }
        }
        if !v.is_empty() {
            self.visto = Instant::now();
        }
        if self.visto.elapsed() > SILENCIO { Err(()) } else { Ok(v) }
    }
}

impl Drop for Cable {
    fn drop(&mut self) {
        let _ = self.toma.shutdown(Shutdown::Both);
    }
}

type Llamada = Mutex<Receiver<std::io::Result<TcpStream>>>;

#[derive(Resource, Default)]
pub struct Red {
    oyente: Option<TcpListener>,
    /// Para anunciarse en la red local o para oír anuncios.
    altavoz: Option<UdpSocket>,
    anunciado: Option<Instant>,
    /// Partida oída en la red local.
    pub cerca: Option<String>,
    llamada: Option<Llamada>,
    cable: Option<Cable>,
    /// Quien se unió ya dijo quién es (anfitrión) o ya nos aceptaron (invitado).
    saludado: bool,
    /// Héroe del otro.
    pub amigo: Option<Clase>,
    pub trato: Option<Trato>,
    latido: Option<Instant>,
    /// Qué pasó la última vez, para contarlo en el vestíbulo.
    pub aviso: String,
    /// El anfitrión tiene la partida en pausa.
    pub pausado: bool,
    sucesos: Vec<Suceso>,
    enviada: f64,
    /// Entidad del anfitrión → la de aquí.
    mapa: HashMap<Entity, Entity>,
    /// Reloj del anfitrión menos el de aquí.
    desfase: Option<f64>,
}

impl Red {
    pub fn crear(&mut self) -> std::io::Result<()> {
        self.crear_en(PUERTO)
    }

    pub fn crear_en(&mut self, puerto: u16) -> std::io::Result<()> {
        self.colgar();
        let oyente = TcpListener::bind(("0.0.0.0", puerto))?;
        oyente.set_nonblocking(true)?;
        self.oyente = Some(oyente);
        self.altavoz = UdpSocket::bind("0.0.0.0:0").ok().filter(|s| s.set_broadcast(true).is_ok() && s.set_nonblocking(true).is_ok());
        Ok(())
    }

    /// Puerto en el que se espera al otro.
    pub fn puerto(&self) -> Option<u16> {
        Some(self.oyente.as_ref()?.local_addr().ok()?.port())
    }

    /// Escucha los anuncios de la red local.
    pub fn buscar(&mut self) {
        self.colgar();
        self.altavoz = UdpSocket::bind(("0.0.0.0", PUERTO_ANUNCIO)).ok().filter(|s| s.set_nonblocking(true).is_ok());
    }

    /// Llama a una dirección, con puerto o sin él, sin detener el juego.
    pub fn unirse(&mut self, direccion: &str) {
        self.soltar();
        let d = direccion.trim();
        let d = if d.contains(':') { d.to_string() } else { format!("{d}:{PUERTO}") };
        let (tx, rx) = sync_channel(1);
        std::thread::spawn(move || {
            let llama = || {
                let a: SocketAddr = d.to_socket_addrs()?.next().ok_or_else(|| std::io::Error::other("dirección vacía"))?;
                TcpStream::connect_timeout(&a, Duration::from_secs(6))
            };
            let _ = tx.send(llama());
        });
        self.llamada = Some(Mutex::new(rx));
        self.aviso = "Conectando...".into();
    }

    fn soltar(&mut self) {
        (self.cable, self.llamada, self.saludado, self.amigo, self.trato) = (None, None, false, None, None);
        (self.pausado, self.desfase) = (false, None);
        self.sucesos.clear();
        self.mapa.clear();
    }

    /// Lo cierra todo.
    pub fn colgar(&mut self) {
        *self = Red { aviso: std::mem::take(&mut self.aviso), ..default() };
    }

    pub fn creada(&self) -> bool {
        self.oyente.is_some()
    }

    pub fn llamando(&self) -> bool {
        self.llamada.is_some() || self.cable.is_some() && !self.saludado
    }

    pub fn unidos(&self) -> bool {
        self.cable.is_some() && self.saludado
    }

    fn enviar(&mut self, m: &Mensaje) {
        if let Some(c) = &mut self.cable {
            c.enviar(m);
        }
    }

    /// Repite cada medio segundo lo que se ha elegido: sirve también de latido.
    fn toca_latir(&mut self) -> bool {
        let toca = self.latido.is_none_or(|t| t.elapsed() > Duration::from_millis(400));
        if toca {
            self.latido = Some(Instant::now());
        }
        toca
    }

    /// Vestíbulo de quien crea la partida.
    pub fn atender(&mut self, trato: Trato) {
        if let (Some(s), None) = (&self.altavoz, &self.cable)
            && self.anunciado.is_none_or(|t| t.elapsed() > Duration::from_secs(1))
        {
            self.anunciado = Some(Instant::now());
            // Si la red no lo permite, siempre queda escribir la dirección.
            let _ = s.send_to(ANUNCIO, ("255.255.255.255", PUERTO_ANUNCIO));
        }
        if self.cable.is_none()
            && let Some(Ok((toma, _))) = self.oyente.as_ref().map(TcpListener::accept)
        {
            self.soltar();
            self.cable = Cable::nuevo(toma).ok();
        }
        let Some(c) = &mut self.cable else { return };
        // Quien no se presenta pronto deja el sitio a otro.
        let tarda = !self.saludado && c.visto.elapsed() > Duration::from_secs(4);
        let Ok(mensajes) = c.recibir().and_then(|m| if tarda { Err(()) } else { Ok(m) }) else {
            if self.saludado {
                self.aviso = "Tu amigo se ha ido".into();
            }
            self.soltar();
            return;
        };
        for m in mensajes {
            match m {
                Mensaje::Hola { version: v, .. } if v != version() => {
                    self.enviar(&Mensaje::Rechazo {});
                    self.aviso = "Alguien intentó unirse con otra versión del juego".into();
                }
                Mensaje::Hola { heroe, .. } if HEROES.contains(&heroe) => {
                    (self.saludado, self.amigo, self.latido) = (true, Some(heroe), None);
                    self.aviso.clear();
                }
                Mensaje::Heroe { heroe } if self.saludado && HEROES.contains(&heroe) => self.amigo = Some(heroe),
                _ => {}
            }
        }
        self.trato = Some(trato);
        if self.saludado && self.toca_latir() {
            self.enviar(&Mensaje::Sala { trato });
        }
    }

    /// Vestíbulo de quien se une: avanza la llamada y dice qué héroe lleva.
    fn insistir(&mut self) {
        if let (Some(s), None) = (&self.altavoz, &self.cable) {
            let mut b = [0; 16];
            while let Ok((n, de)) = s.recv_from(&mut b) {
                if &b[..n] == ANUNCIO {
                    self.cerca = Some(de.ip().to_string());
                }
            }
        }
        let Some(l) = &mut self.llamada else { return };
        let Ok(r) = l.get_mut().map(|r| r.try_recv()) else { return };
        match r {
            Err(TryRecvError::Empty) => {}
            Ok(Ok(toma)) => {
                self.llamada = None;
                self.cable = Cable::nuevo(toma).ok();
                self.latido = None;
            }
            _ => {
                self.llamada = None;
                self.aviso = "No responde nadie en esa dirección".into();
            }
        }
    }

    pub fn presentarse(&mut self, heroe: Clase) {
        self.insistir();
        if self.cable.is_some() && self.toca_latir() {
            let m = if self.saludado { Mensaje::Heroe { heroe } } else { Mensaje::Hola { version: version(), heroe } };
            self.enviar(&m);
        }
    }
}

/// Direcciones de este equipo que pueden servir al otro, con su nombre.
pub fn direcciones() -> Vec<(&'static str, String)> {
    // Abrir un UDP hacia fuera no envía nada, pero dice por qué dirección saldría.
    let hacia = |a: &str| {
        let s = UdpSocket::bind("0.0.0.0:0").ok()?;
        s.connect((a, 9)).ok()?;
        s.local_addr().ok().map(|a| a.ip()).filter(|i| !i.is_loopback() && !i.is_unspecified())
    };
    let red_de = |i: std::net::IpAddr| match i {
        std::net::IpAddr::V4(v) => match v.octets() {
            [100, b, ..] if (64..128).contains(&b) => "Tailscale",
            [25 | 26, ..] => "Hamachi",
            _ => "Misma red",
        },
        _ => "Misma red",
    };
    let mut v: Vec<(&str, String)> = Vec::new();
    for a in ["8.8.8.8", "100.100.100.100", "25.0.0.1", "26.0.0.1"] {
        if let Some(i) = hacia(a)
            && !v.iter().any(|x| x.1 == i.to_string())
        {
            v.push((red_de(i), i.to_string()));
        }
    }
    v
}

// ---------- Durante la partida ----------

/// Últimas posiciones recibidas de algo, para moverlo sin tirones.
#[derive(Component, Default)]
struct Rastro(VecDeque<(f64, Vec3, Quat)>);

impl Rastro {
    fn en(&self, t: f64) -> Option<(Vec3, Quat)> {
        let v = &self.0;
        let ultimo = v.back()?;
        let Some(i) = v.iter().position(|x| x.0 > t) else {
            // Aún no llegó la siguiente: sigue un instante como iba.
            let Some(antes) = v.len().checked_sub(2).map(|i| &v[i]) else { return Some((ultimo.1, ultimo.2)) };
            let dt = (ultimo.0 - antes.0).max(1e-3);
            let k = ((t - ultimo.0).min(0.06) / dt) as f32;
            let paso = ultimo.1 - antes.1;
            return Some((ultimo.1 + if paso.length() < 1.5 { paso * k } else { Vec3::ZERO }, ultimo.2));
        };
        if i == 0 {
            return Some((v[0].1, v[0].2));
        }
        let (a, b) = (&v[i - 1], &v[i]);
        let k = ((t - a.0) / (b.0 - a.0).max(1e-6)) as f32;
        // Un salto grande es un cambio de sitio, no un movimiento.
        Some(if a.1.distance(b.1) > 3.0 { (b.1, b.2) } else { (a.1.lerp(b.1, k), a.2.slerp(b.2, k)) })
    }
}

pub struct RedPlugin;

impl Plugin for RedPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Red>()
            .add_systems(PreUpdate, (obedecer.run_if(anfitrion), (recibir, suavizar).chain().run_if(invitado)).after(bevy::input::InputSystems))
            .add_systems(OnEnter(Pantalla::Juego), anunciar_partida.run_if(anfitrion))
            .add_systems(Update, (emitir.after(Simulacion).run_if(anfitrion), ordenar.in_set(Simulacion).run_if(invitado)));
    }
}

pub fn anfitrion(p: Res<Partida>) -> bool {
    p.vista == Some(0)
}

pub fn invitado(p: Res<Partida>) -> bool {
    p.invitado()
}

fn cortar(red: &mut Red, sig: &mut NextState<Pantalla>) {
    red.colgar();
    red.aviso = "Se ha cortado la conexión".into();
    sig.set(Pantalla::Red);
}

/// El anfitrión pasa las órdenes del invitado a su héroe.
fn obedecer(
    mut red: ResMut<Red>,
    mut p: ResMut<Partida>,
    pantalla: Res<State<Pantalla>>,
    mut sig: ResMut<NextState<Pantalla>>,
    mut suyo: Query<(&mut Actor, Option<&mut Oido>), With<Segundo>>,
) {
    if *pantalla.get() == Pantalla::Red || *pantalla.get() == Pantalla::Menu {
        return;
    }
    let Some(Ok(mensajes)) = red.cable.as_mut().map(Cable::recibir) else {
        cortar(&mut red, &mut sig);
        return;
    };
    let Ok((mut a, mut oido)) = suyo.single_mut() else { return };
    (a.intencion.accion, a.intencion.para) = (None, false);
    let fuera = Vec3::splat(ARENA * 2.0);
    let mut pulsada = false;
    for m in mensajes {
        let Mensaje::Orden { intencion: i, elige, pulso } = m else { continue };
        // Si llegan varias juntas, cuenta el reloj de la que trae la pulsación.
        pulsada |= i.accion.is_some();
        if let (Some(o), Some(x)) = (&mut oido, pulso.filter(Pulso::sensato))
            && (i.accion.is_some() || !pulsada)
        {
            o.c.en_hora(&x);
        }
        // Varias en un cuadro: lo que se pulsa una vez no puede perderse.
        let (accion, para) = (i.accion.or(a.intencion.accion), i.para || a.intencion.para);
        let sitio = |p: Option<Vec3>| p.map(|p| p.clamp(-fuera, fuera));
        a.intencion = Intencion { accion, para, mover: i.mover.clamp_length_max(1.0), mirar: sitio(i.mirar), apuntar: sitio(i.apuntar), ..i };
        if elige.is_some() && p.oferta.is_some() {
            p.elige2 = elige;
        }
    }
    if *pantalla.get() != Pantalla::Juego {
        a.intencion = Intencion::default();
    }
}

fn anunciar_partida(mut red: ResMut<Red>, p: Res<Partida>) {
    // Al volver de la pausa sigue siendo la misma.
    if p.tiempo == 0.0 {
        red.sucesos.clear();
        let trato = Trato { juntos: p.juntos, dificultad: p.dificultad, anfitrion: p.heroe };
        red.enviar(&Mensaje::Empieza { trato, rival: p.rival });
    }
}

fn emitir(
    real: Res<Time<Real>>,
    mut red: ResMut<Red>,
    p: Res<Partida>,
    pantalla: Res<State<Pantalla>>,
    mut sucesos: MessageReader<Suceso>,
    actores: Query<(Entity, &Actor, &Transform, Option<&De>, Option<&Oido>)>,
    disparos: Query<(Entity, &Proyectil, &Transform)>,
    caen: Query<(Entity, &Meteoro, &Transform)>,
    objetos: Query<(Entity, &Caido, &Transform)>,
    cofres: Query<(Entity, &Cofre, &Transform)>,
) {
    if matches!(pantalla.get(), Pantalla::Red | Pantalla::Menu) {
        sucesos.clear();
        return;
    }
    red.sucesos.extend(sucesos.read());
    let t = real.elapsed_secs_f64();
    let Some(c) = &mut red.cable else { return };
    c.empujar();
    // Si la red va llena, se salta fotos; los sucesos esperan a la siguiente.
    if t - red.enviada < CADA || red.cable.as_ref().is_some_and(|c| !c.cola.is_empty()) {
        return;
    }
    red.enviada = t;
    let cosa = |id, tf: &Transform, cosa| FotoCosa { id, pos: tf.translation, giro: tf.rotation, cosa };
    let foto = Foto {
        t,
        pausado: matches!(pantalla.get(), Pantalla::Pausa | Pantalla::Opciones),
        partida: FotoPartida {
            oleada: p.oleada,
            rondas: p.rondas,
            entre: p.entre,
            sala: p.sala,
            quedan: p.cola.len(),
            oferta: p.oferta,
            elige: p.elige,
            elige2: p.elige2,
            mejoras: p.mejoras.clone(),
            mejoras2: p.mejoras2.clone(),
            auxilio: p.auxilio,
            tiempo: p.tiempo,
            bajas: p.bajas,
            victoria: p.victoria,
            empate: p.empate,
            t_final: p.t_final,
        },
        actores: actores.iter().map(|(e, a, tf, de, o)| FotoActor::de(e, a, tf.translation, de.map(|d| d.0), o)).collect(),
        cosas: disparos
            .iter()
            .map(|(e, x, tf)| cosa(e, tf, Cosa::Disparo { forma: x.forma, elemento: x.elemento, bando: x.bando, vel: x.vel, radio: x.radio, vida: x.vida, color: x.color }))
            .chain(caen.iter().map(|(e, x, tf)| cosa(e, tf, Cosa::Cae { bando: x.bando, t: x.t, dura: x.dura, radio: x.radio, color: x.color })))
            .chain(objetos.iter().map(|(e, x, tf)| cosa(e, tf, Cosa::Objeto { que: x.que, t: x.t })))
            .chain(cofres.iter().map(|(e, x, tf)| cosa(e, tf, Cosa::Arcon { t: x.t, abierto: x.abierto })))
            .collect(),
        sucesos: std::mem::take(&mut red.sucesos),
    };
    red.enviar(&Mensaje::Foto { foto });
}

/// El invitado envía lo que quiere hacer su héroe; en los menús, nada.
fn ordenar(mut red: ResMut<Red>, p: Res<Partida>, pantalla: Res<State<Pantalla>>, suyo: Query<(&Actor, Option<&Oido>), With<Segundo>>) {
    let suyo = suyo.single().ok();
    let intencion = suyo.filter(|_| *pantalla.get() == Pantalla::Juego).map_or(Intencion::default(), |a| a.0.intencion);
    let pulso = suyo.and_then(|a| a.1).map(|o| o.c.pulso());
    if let Some(c) = &mut red.cable {
        // Con atasco espera, salvo que haya algo que no puede perderse.
        c.empujar();
        if c.cola.is_empty() || intencion.accion.is_some() || intencion.para {
            c.enviar(&Mensaje::Orden { intencion, elige: p.elige2.filter(|_| p.oferta.is_some()), pulso });
        }
    }
}

/// El vestíbulo del invitado llama aquí hasta que empieza la partida; después, `recibir`.
pub fn escuchar_sala(red: &mut Red, commands: &mut Commands, p: &mut Partida, viejos: &Query<Entity, With<DePartida>>, sig: &mut NextState<Pantalla>) {
    let Some(c) = &mut red.cable else { return };
    let Ok(mensajes) = c.recibir() else {
        red.soltar();
        if red.aviso == "Conectando..." || red.aviso.is_empty() {
            red.aviso = "Se ha cortado la conexión".into();
        }
        return;
    };
    for m in mensajes {
        match m {
            Mensaje::Sala { trato } => {
                (red.saludado, red.trato, red.amigo) = (true, Some(trato), Some(trato.anfitrion));
                red.aviso.clear();
            }
            Mensaje::Rechazo {} => {
                red.soltar();
                red.aviso = "Tienen versiones distintas del juego: usen la misma los dos".into();
                return;
            }
            Mensaje::Empieza { trato, rival } => {
                preparar(red, commands, p, viejos, sig, trato, rival);
                return;
            }
            _ => {}
        }
    }
}

fn preparar(red: &mut Red, commands: &mut Commands, p: &mut Partida, viejos: &Query<Entity, With<DePartida>>, sig: &mut NextState<Pantalla>, trato: Trato, rival: Clase) {
    for e in viejos {
        commands.entity(e).try_despawn();
    }
    red.mapa.clear();
    red.aviso.clear();
    *p = Partida {
        local: true,
        juntos: trato.juntos,
        vista: Some(1),
        modo: if trato.juntos { Modo::Cripta } else { Modo::Duelo },
        dificultad: trato.dificultad,
        heroe: trato.anfitrion,
        rival,
        ..default()
    };
    sig.set(Pantalla::Juego);
}

/// El invitado pone la arena como en la última foto.
fn recibir(
    mut commands: Commands,
    real: Res<Time<Real>>,
    mut red: ResMut<Red>,
    mut p: ResMut<Partida>,
    pantalla: Res<State<Pantalla>>,
    mut sig: ResMut<NextState<Pantalla>>,
    viejos: Query<Entity, With<DePartida>>,
    mut ev: MessageWriter<Suceso>,
    mut actores: Query<(&mut Actor, &mut Rastro, Option<&mut Oido>)>,
    mut cosas: Query<(Option<&mut Proyectil>, Option<&mut Meteoro>, Option<&mut Caido>, Option<&mut Cofre>, &mut Rastro), Without<Actor>>,
) {
    if matches!(pantalla.get(), Pantalla::Red | Pantalla::Menu) {
        return;
    }
    let Some(Ok(mensajes)) = red.cable.as_mut().map(Cable::recibir) else {
        cortar(&mut red, &mut sig);
        return;
    };
    // Lo creado en este mismo cuadro aún no se puede consultar: se actualiza con la siguiente.
    let red = &mut *red;
    let mut ultima = None;
    let mut sucesos = Vec::new();
    for m in mensajes {
        match m {
            Mensaje::Empieza { trato, rival } => {
                // Las fotos que vengan detrás se saltan: primero hay que montar la partida.
                preparar(red, &mut commands, &mut p, &viejos, &mut sig, trato, rival);
                return;
            }
            Mensaje::Foto { foto } => {
                let d = foto.t - real.elapsed_secs_f64();
                // La que menos tardó en llegar es la que mejor dice la hora.
                red.desfase = Some(red.desfase.map_or(d, |x| x + (d - x) * if d > x { 0.5 } else { 0.02 }));
                for (id, pos, giro) in foto.actores.iter().map(|a| (a.id, a.pos, Quat::from_rotation_y(a.giro))).chain(foto.cosas.iter().map(|c| (c.id, c.pos, c.giro))) {
                    let Some(&e) = red.mapa.get(&id) else { continue };
                    let punto = (foto.t, pos, giro);
                    let r = if let Ok((_, r, _)) = actores.get_mut(e) { r } else if let Ok((.., r)) = cosas.get_mut(e) { r } else { continue };
                    let r = &mut r.into_inner().0;
                    r.push_back(punto);
                    if r.len() > 12 {
                        r.pop_front();
                    }
                }
                let mut foto = foto;
                sucesos.append(&mut foto.sucesos);
                ultima = Some(foto);
            }
            _ => {}
        }
    }
    let Some(f) = ultima else { return };
    // Una sala o un jugador imposibles no son de este juego.
    if f.partida.sala >= SALAS.len() || f.actores.iter().any(|a| a.de.is_some_and(|d| d > 1)) {
        cortar(red, &mut sig);
        return;
    }
    red.pausado = f.pausado;
    let x = f.partida;
    // Mientras el anfitrión no la confirma, vale la elección de aquí.
    let mia = p.elige2.filter(|_| x.oferta.is_some());
    (p.oleada, p.sala, p.oferta, p.elige, p.elige2) = (x.oleada, x.sala, x.oferta, x.elige, x.elige2.or(mia));
    (p.mejoras, p.mejoras2, p.auxilio, p.tiempo, p.bajas) = (x.mejoras, x.mejoras2, x.auxilio, x.tiempo, x.bajas);
    (p.rondas, p.entre) = (x.rondas, x.entre);
    (p.victoria, p.empate, p.t_final) = (x.victoria, x.empate, x.t_final);
    p.cola = vec![(0.0, Clase::Esbirro, Vec3::ZERO); x.quedan.min(64)];

    for a in &f.actores {
        if let Some(&e) = red.mapa.get(&a.id) {
            if let Ok((mut b, _, oido)) = actores.get_mut(e) {
                a.aplicar(&mut b);
                if let (Some(mut o), Some(r)) = (oido, &a.ritmo) {
                    r.aplicar(&mut o);
                }
            }
            continue;
        }
        let mut b = Actor::new(a.clase, a.bando);
        b.local = a.de.is_some();
        a.aplicar(&mut b);
        let giro = Quat::from_rotation_y(a.giro);
        let mut e = commands.spawn((b, DePartida, Rastro([(f.t, a.pos, giro)].into()), Transform::from_translation(a.pos).with_rotation(giro), Visibility::default()));
        match a.de {
            Some(0) => _ = e.insert(Jugador),
            Some(_) => _ = e.insert(Segundo),
            None => {}
        }
        if a.ritmo.is_some() {
            e.insert(Oido::default());
        }
        red.mapa.insert(a.id, e.id());
    }
    for c in &f.cosas {
        if let Some(&e) = red.mapa.get(&c.id) {
            let Ok((disparo, cae, objeto, arcon, _)) = cosas.get_mut(e) else { continue };
            match c.cosa {
                Cosa::Disparo { bando, vel, vida, .. } => if let Some(mut x) = disparo { (x.bando, x.vel, x.vida) = (bando, vel, vida) },
                Cosa::Cae { t, .. } => if let Some(mut x) = cae { x.t = t },
                Cosa::Objeto { t, .. } => if let Some(mut x) = objeto { x.t = t },
                Cosa::Arcon { t, abierto } => if let Some(mut x) = arcon { (x.t, x.abierto) = (t, abierto) },
            }
            continue;
        }
        let nadie = Entity::PLACEHOLDER;
        let mut e = commands.spawn((DePartida, Rastro([(f.t, c.pos, c.giro)].into()), Transform::from_translation(c.pos).with_rotation(c.giro), Visibility::default()));
        match c.cosa {
            Cosa::Disparo { forma, elemento, bando, vel, radio, vida, color } => {
                e.insert(Proyectil { nota: None, forma, elemento, golpeados: Vec::new(), bando, dueno: nadie, vel, dano: 0.0, empuje: 0.0, radio, vida, color })
            }
            Cosa::Cae { bando, t, dura, radio, color } => e.insert(Meteoro { nota: None, bando, dueno: nadie, t, dura, radio, dano: 0.0, empuje: 0.0, color }),
            Cosa::Objeto { que, t } => e.insert(Caido::visto(que, t)),
            Cosa::Arcon { t, abierto } => e.insert(Cofre { t, abierto }),
        };
        red.mapa.insert(c.id, e.id());
    }
    red.mapa.retain(|id, e| {
        let sigue = f.actores.iter().any(|a| a.id == *id) || f.cosas.iter().any(|c| c.id == *id);
        if !sigue {
            commands.entity(*e).try_despawn();
        }
        sigue
    });
    let aqui = |e: &mut Entity| *e = red.mapa.get(e).copied().unwrap_or(Entity::PLACEHOLDER);
    for mut s in sucesos {
        match &mut s {
            Suceso::Impacto { victima, atacante, .. } => (aqui(victima), aqui(atacante)).0,
            Suceso::Aviso { quien, .. } => aqui(quien),
            _ => {}
        }
        ev.write(s);
    }
}

/// Coloca cada cosa donde estaba hace un instante, entre dos fotos.
fn suavizar(real: Res<Time<Real>>, red: Res<Red>, mut q: Query<(&Rastro, &mut Transform)>) {
    let Some(d) = red.desfase else { return };
    let t = real.elapsed_secs_f64() + d - RETRASO;
    for (r, mut tf) in &mut q {
        if let Some((pos, giro)) = r.en(t) {
            (tf.translation, tf.rotation) = (pos, giro);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn todos_los_ataques_van_y_vuelven() {
        for atq in ataques() {
            let mut b = Vec::new();
            Estado::Ataque { atq, paso: 91 }.pon(&mut b);
            assert_eq!(Estado::saca(&mut &b[..]), Some(Estado::Ataque { atq, paso: 91 }));
        }
    }

    #[test]
    fn la_basura_se_rechaza_sin_romper_nada() {
        let mut azar = crate::azar::Azar::new(7);
        for _ in 0..20_000 {
            let n = azar.rango(0.0, 80.0) as usize;
            let v: Vec<u8> = (0..n).map(|_| azar.rango(0.0, 256.0) as u8).collect();
            let _ = Mensaje::saca(&mut &v[..]);
        }
        // Un largo imposible, un número que no lo es y un valor fuera de la lista.
        assert!(Vec::<u8>::saca(&mut &[255, 255, 255, 255, 1][..]).is_none());
        assert!(f32::saca(&mut &f32::NAN.to_le_bytes()[..]).is_none());
        assert!(Clase::saca(&mut &[99][..]).is_none());
    }

    #[test]
    fn el_movimiento_se_reparte_entre_fotos() {
        let r = Rastro([(0.0, Vec3::ZERO, Quat::IDENTITY), (0.1, Vec3::X, Quat::IDENTITY)].into());
        assert!((r.en(0.05).unwrap().0.x - 0.5).abs() < 1e-4);
        assert!((r.en(9.0).unwrap().0.x - 1.6).abs() < 1e-3, "sin fotos no se va lejos");
    }
}

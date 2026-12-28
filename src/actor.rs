//! Reglas de combate comunes al jugador y a los enemigos.

use bevy::prelude::*;

use crate::compas::{Compas, Juicio, Remate};
use crate::datos::*;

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
pub const DURA_ESQUIVA: f32 = 0.42;
const VENTANA_PARADA: f32 = 0.22;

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
}

/// Lo que el jugador o la IA quieren hacer en este cuadro.
#[derive(Clone, Copy, Debug, Default)]
pub struct Intencion {
    /// Dirección en el plano XZ del mundo, de longitud 0 a 1.
    pub mover: Vec2,
    pub accion: Option<Accion>,
    pub bloquear: bool,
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
    Bloqueo,
    Golpeado { dura: f32 },
    Muerto,
    Victoria,
}

#[derive(Component, Debug)]
pub struct Actor {
    pub clase: Clase,
    pub bando: Bando,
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
    aplomo: f32,
    memoria: Option<(Accion, f32)>,
    golpeados: Vec<(Entity, u8)>,
    disparado: bool,
    esquiva_premiada: bool,
    sin_aguante: f32,
}

#[derive(Component)]
pub struct Proyectil {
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
    pub victima: Entity,
    pub atacante: Entity,
    pub cantidad: f32,
    pub origen: Vec3,
    pub empuje: f32,
    pub cuerpo_a_cuerpo: bool,
}

/// Cosas que pasan y que interesan a efectos, sonido e interfaz.
#[derive(Message, Clone, Copy, Debug)]
pub enum Suceso {
    Impacto { pos: Vec3, dir: Vec3, dano: f32, color: [f32; 3], victima: Entity, a_heroe: bool },
    Bloqueo { pos: Vec3 },
    /// `heroe`: quien se defiende es el jugador.
    Parada { pos: Vec3, heroe: bool },
    GuardiaRota { pos: Vec3 },
    EsquivaPerfecta { pos: Vec3, heroe: bool },
    Silbido { grave: bool },
    Esquiva { pos: Vec3 },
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
            aplomo: f.aplomo,
            memoria: None,
            golpeados: Vec::new(),
            disparado: false,
            esquiva_premiada: false,
            sin_aguante: 0.0,
        }
    }

    pub fn vivo(&self) -> bool {
        self.estado != Estado::Muerto
    }

    pub fn cambiar(&mut self, estado: Estado) {
        self.estado = estado;
        self.t = 0.0;
        self.serie = self.serie.wrapping_add(1);
        self.golpeados.clear();
        self.disparado = false;
        self.esquiva_premiada = false;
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
        let f = self.clase.ficha();
        let (atq, paso) = match accion {
            Accion::Esquivar => {
                if self.aguante < COSTO_ESQUIVA {
                    self.memoria = None;
                    return false;
                }
                self.memoria = None;
                self.gastar(COSTO_ESQUIVA);
                let m = self.intencion.mover;
                let dir = if m.length_squared() > 0.05 {
                    Vec3::new(m.x, 0.0, m.y).normalize()
                } else {
                    -direccion(self.giro)
                };
                self.cambiar(Estado::Esquivar { dir });
                ev.write(Suceso::Esquiva { pos });
                return true;
            }
            Accion::Ligero => {
                let n = paso.map_or(0, |p| p + 1) % f.ligeros.len();
                (&f.ligeros[n], n)
            }
            Accion::Fuerte => (&f.fuerte, 90),
            Accion::Especial => {
                if self.energia < COSTO_ESPECIAL {
                    self.memoria = None;
                    return false;
                }
                self.energia -= COSTO_ESPECIAL;
                ev.write(Suceso::Especial { pos, color: f.color });
                (&f.especial, 91)
            }
        };
        self.memoria = None;
        self.atacar(yo, pos, atq, paso, compas, ev);
        true
    }

    pub fn atacar(&mut self, yo: Entity, pos: Vec3, atq: &'static Ataque, paso: usize, compas: &Compas, ev: &mut MessageWriter<Suceso>) {
        self.cambiar(Estado::Ataque { atq, paso });
        self.tempo = match self.bando {
            Bando::Heroe if self.a_ritmo && compas.activo() => {
                let especial = paso == 91;
                let queda = compas.hasta_impacto(paso >= 90);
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
            Bando::Enemigo => atq.desde / atq.vel / compas.encajar(atq.desde / atq.vel),
        };
        if self.bando == Bando::Enemigo {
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
        if a.sin_aguante <= 0.0 {
            a.aguante = (a.aguante + 38.0 * dt).min(AGUANTE_MAX);
        }
        if let Some(accion) = a.intencion.accion.take() {
            a.memoria = Some((accion, 0.35));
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
                    Bando::Enemigo => compas.zancada(),
                    Bando::Heroe => a.vel_x + 0.035 * compas.rango() as f32,
                };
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
                if a.t < atq.desde {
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
                        && p.distance(pos) < atq.alcance * 0.55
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
                if a.t >= atq.desde && !a.disparado {
                    a.disparado = true;
                    if a.bando == Bando::Heroe {
                        a.tempo = a.tempo_sale;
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
                let suelta = a.t > atq.hasta + 0.06;
                if (suelta && a.actuar(yo, pos, sigue, &compas, &mut ev)) || a.t < atq.corte {
                    // Sigue en este ataque o ya encadenó otro.
                } else {
                    a.cambiar(Estado::Libre);
                }
            }
            Estado::Esquivar { dir } => {
                let k = (1.0 - a.t / DURA_ESQUIVA).max(0.0);
                // Esquivar a tiempo llega más lejos.
                meta = dir * (5.0 + 12.0 * k) * if a.a_ritmo { 1.25 } else { 1.0 };
                agarre = 40.0;
                if a.t > DURA_ESQUIVA {
                    a.cambiar(Estado::Libre);
                }
            }
            Estado::Golpeado { dura } => {
                agarre = 7.0;
                if a.t > dura {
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
        a.vel += (meta - a.vel) * (1.0 - (-agarre * dt).exp());
        tf.translation += a.vel * dt;
        tf.rotation = Quat::from_rotation_y(a.giro);
    }
}

/// Efectos que ocurren una sola vez, justo al empezar la ventana de daño.
fn lanzar(
    yo: Entity,
    a: &Actor,
    pos: Vec3,
    atq: &'static Ataque,
    compas: &Compas,
    commands: &mut Commands,
    ev: &mut MessageWriter<Suceso>,
) {
    let f = a.clase.ficha();
    let frente = direccion(a.giro);
    let dano = atq.dano * a.dano_x * a.ritmo_x;
    match atq.efecto {
        Efecto::Tajo | Efecto::Sombra => {
            ev.write(Suceso::Silbido { grave: atq.dano > 25.0 });
        }
        Efecto::Onda => {
            ev.write(Suceso::Onda { pos, radio: atq.alcance, color: f.color });
        }
        Efecto::Proyectil { vel, radio } => {
            let desde = pos + frente * 0.9 * f.escala + Vec3::Y * 1.15 * f.escala;
            // El tiro también llega a tiempo: ajusta su rapidez a la distancia.
            let mut vel = vel;
            if let Some(p) = a.intencion.apuntar
                && compas.activo()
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
                Proyectil { bando: a.bando, dueno: yo, vel: frente * vel, dano, empuje: atq.empuje, radio, vida: 2.2, color: f.color },
                Transform::from_translation(desde).with_rotation(Quat::from_rotation_y(a.giro)),
                Visibility::default(),
            ));
            ev.write(Suceso::Disparo { pos: desde, color: f.color });
        }
        Efecto::Meteoro => {
            let meta = a.intencion.apuntar.unwrap_or(pos + frente * 6.0).with_y(0.0);
            commands.spawn((
                Meteoro { bando: a.bando, dueno: yo, t: 0.0, dura: compas.encajar(0.95), radio: atq.alcance, dano, empuje: atq.empuje, color: f.color },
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
                    Meteoro { bando: a.bando, dueno: yo, t: 0.0, dura, radio: atq.alcance, dano, empuje: atq.empuje, color: f.color },
                    Transform::from_translation(donde),
                    Visibility::default(),
                ));
            }
        }
        Efecto::Reventar => {
            commands.spawn((
                Meteoro { bando: a.bando, dueno: yo, t: 0.0, dura: 0.0, radio: atq.alcance, dano, empuje: atq.empuje, color: f.color },
                Transform::from_translation(pos),
                Visibility::default(),
            ));
        }
        Efecto::Arenga => {
            ev.write(Suceso::Arenga { pos });
        }
    }
}

struct Blanco {
    e: Entity,
    pos: Vec3,
    radio: f32,
    bando: Bando,
}

fn blancos<'a>(it: impl Iterator<Item = (Entity, &'a Actor, &'a Transform)>) -> Vec<Blanco> {
    it.filter(|(_, a, _)| a.vivo())
        .map(|(e, a, tf)| Blanco { e, pos: tf.translation, radio: a.clase.ficha().radio, bando: a.bando })
        .collect()
}

/// Daño de los ataques cuerpo a cuerpo durante su ventana activa.
pub fn golpear(mut actores: Query<(Entity, &mut Actor, &Transform)>, mut danos: MessageWriter<Dano>) {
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
            danos.write(Dano {
                victima: b.e,
                atacante: yo,
                cantidad: atq.dano * a.dano_x * a.ritmo_x,
                origen: pos,
                empuje: atq.empuje,
                cuerpo_a_cuerpo: atq.efecto != Efecto::Onda,
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn volar(
    time: Res<Time>,
    partida: Res<crate::partida::Partida>,
    mut commands: Commands,
    actores: Query<(Entity, &Actor, &Transform), Without<Proyectil>>,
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
            .find(|b| b.bando != p.bando && (b.pos - pos).with_y(0.0).length() < b.radio + p.radio);
        let columna = SALAS[partida.sala].iter().any(|&(x, z, r)| Vec2::new(pos.x - x, pos.z - z).length() < r);
        if let Some(b) = choca {
            danos.write(Dano {
                victima: b.e,
                atacante: p.dueno,
                cantidad: p.dano,
                origen: pos - p.vel.normalize(),
                empuje: p.empuje,
                cuerpo_a_cuerpo: false,
            });
        }
        if choca.is_some() || columna || p.vida <= 0.0 || pos.x.abs().max(pos.z.abs()) > ARENA + 0.4 {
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
                    cantidad: m.dano,
                    origen: tf.translation,
                    empuje: m.empuje,
                    cuerpo_a_cuerpo: false,
                });
            }
        }
        ev.write(Suceso::Explosion { pos: tf.translation, radio: m.radio, color: m.color });
        commands.entity(e).despawn();
    }
}

pub fn aplicar_dano(
    mut danos: MessageReader<Dano>,
    mut actores: Query<(&mut Actor, &Transform)>,
    mut ev: MessageWriter<Suceso>,
) {
    for d in danos.read() {
        let (color, a_ritmo) = actores.get(d.atacante).map_or(([1.0; 3], false), |(a, _)| (a.clase.ficha().color, a.a_ritmo));
        let Ok((mut v, tf)) = actores.get_mut(d.victima) else { continue };
        let f = v.clase.ficha();
        let hacia = (d.origen - tf.translation).with_y(0.0).normalize_or(direccion(v.giro));
        let pecho = tf.translation + Vec3::Y * 1.1 * f.escala;
        let pos = pecho + hacia * f.radio;

        match v.estado {
            Estado::Muerto | Estado::Aparecer | Estado::Victoria => continue,
            Estado::Ataque { atq, .. } if atq.efecto == Efecto::Sombra && v.t < atq.hasta => continue,
            Estado::Esquivar { .. } if v.t < 0.34 => {
                if v.t < 0.24 && !v.esquiva_premiada {
                    v.esquiva_premiada = true;
                    v.dar_energia(15.0);
                    ev.write(Suceso::EsquivaPerfecta { pos: pecho, heroe: v.bando == Bando::Heroe });
                }
                continue;
            }
            Estado::Bloqueo if direccion(v.giro).dot(hacia) > 0.1 => {
                if v.t < VENTANA_PARADA {
                    v.dar_energia(20.0);
                    ev.write(Suceso::Parada { pos, heroe: v.bando == Bando::Heroe });
                    if d.cuerpo_a_cuerpo
                        && let Ok((mut a, _)) = actores.get_mut(d.atacante)
                        && a.vivo()
                    {
                        let jefe = a.clase.es_jefe();
                        a.vel = hacia * 6.0;
                        a.cambiar(Estado::Golpeado { dura: if jefe { 1.0 } else { 1.7 } });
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

        v.vida = (v.vida - d.cantidad).max(0.0);
        let firme = matches!(v.estado, Estado::Ataque { atq, .. } if atq.firme);
        ev.write(Suceso::Impacto {
            pos,
            dir: -hacia,
            dano: d.cantidad,
            color,
            victima: d.victima,
            a_heroe: v.bando == Bando::Heroe,
        });
        if v.vida <= 0.0 {
            v.vel = -hacia * d.empuje.max(5.0);
            v.giro = angulo(hacia);
            let clase = v.clase;
            v.cambiar(Estado::Muerto);
            ev.write(Suceso::Muerte { pos: tf.translation, clase, a_ritmo });
        } else {
            v.aplomo -= d.cantidad;
            if !firme && v.aplomo <= 0.0 {
                v.aplomo = f.aplomo;
                v.vel = -hacia * d.empuje;
                let dura = if f.aplomo > 100.0 { 0.9 } else { 0.28 + d.empuje * 0.022 };
                v.cambiar(Estado::Golpeado { dura });
            }
        }
        if let Ok((mut a, _)) = actores.get_mut(d.atacante) {
            // El especial no se paga a sí mismo.
            let especial = matches!(a.estado, Estado::Ataque { paso: 91, .. });
            if !especial {
                a.dar_energia(3.0 + d.cantidad * 0.22);
            }
        }
    }
}

/// Mantiene a todos separados, dentro de la arena y fuera de las columnas.
pub fn separar(partida: Res<crate::partida::Partida>, mut actores: Query<(&Actor, &mut Transform)>) {
    let mut pares = actores.iter_combinations_mut();
    while let Some([(a, mut ta), (b, mut tb)]) = pares.fetch_next() {
        let paso = |x: &Actor| matches!(x.estado, Estado::Ataque { atq, .. } if atq.efecto == Efecto::Sombra);
        if !a.vivo() || !b.vivo() || paso(a) || paso(b) {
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
    for (a, mut tf) in &mut actores {
        let r = a.clase.ficha().radio;
        let p = &mut tf.translation;
        for (x, z, ro) in SALAS[partida.sala] {
            let d = Vec3::new(p.x - x, 0.0, p.z - z);
            let falta = r + ro - d.length();
            if falta > 0.0 {
                *p += d.normalize_or(Vec3::X) * falta;
            }
        }
        p.x = p.x.clamp(-ARENA + r, ARENA - r);
        p.z = p.z.clamp(-ARENA + r, ARENA - r);
    }
}

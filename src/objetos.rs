//! Cofres, reliquias, armas y consumibles: reglas, sin nada gráfico.

use bevy::prelude::*;

use crate::actor::*;
use crate::azar::Azar;
use crate::compas::Compas;
use crate::datos::*;
use crate::partida::*;

/// Reliquias que lleva un héroe (cuántas de cada una) y su estado.
#[derive(Clone, Copy, Debug, Default)]
pub struct Dones {
    pub alas: u8,
    pub fuego: u8,
    pub trueno: u8,
    pub hielo: u8,
    pub cometa: u8,
    pub tornado: u8,
    pub escudo: u8,
    pub fenix: u8,
    /// Golpes acertados desde el último rayo.
    golpes: u8,
    /// A quien cae el próximo rayo.
    rayo: Option<Entity>,
    /// Acaba de dar una voltereta con la pluma cortante.
    pub corta: bool,
    /// Acaba de dar el último golpe del combo, con este elemento.
    pub remate: Option<Option<Elemento>>,
    /// Segundos hasta que vuelva el escudo.
    pub t_escudo: f32,
    /// Segundos de furia que quedan.
    pub furia: f32,
}

pub const RADIO_CORTE: f32 = 2.8;
/// Cada cuántos segundos muerde el fuego.
const MORDISCO: f32 = 0.5;

impl Dones {
    pub fn recarga_escudo(&self) -> f32 {
        14.0 / self.escudo.max(1) as f32
    }

    /// Lo que un golpe deja en la víctima: segundos y daño del fuego, y segundos de frío.
    pub fn al_golpear(&mut self, victima: Entity, elemento: Option<Elemento>, directo: bool) -> (f32, f32, f32) {
        let es = |e| elemento == Some(e);
        if directo && (self.trueno > 0 || es(Elemento::Rayo)) {
            self.golpes += 1;
            if self.golpes >= 4 {
                self.golpes = 0;
                self.rayo = Some(victima);
            }
        }
        // Las reliquias actúan en cada golpe propio; el arma o el estallido, con el suyo.
        let fuego = self.fuego * directo as u8 + es(Elemento::Fuego) as u8 * (self.fuego == 0 || !directo) as u8;
        let hielo = self.hielo * directo as u8 + es(Elemento::Hielo) as u8 * (self.hielo == 0 || !directo) as u8;
        (if fuego > 0 { 3.0 } else { 0.0 }, 5.0 * fuego as f32, if hielo > 0 { 1.5 + hielo as f32 } else { 0.0 })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Que {
    Reliquia(Mejora),
    Arma(Arma),
    Pocion,
    Estrella,
    Furia,
}

impl Que {
    pub fn icono(self) -> &'static str {
        match self {
            Que::Reliquia(m) => m.icono(),
            Que::Arma(a) => a.icono(),
            Que::Pocion => "pocion",
            Que::Estrella => "estrella",
            Que::Furia => "furia",
        }
    }

    pub fn texto(self) -> (&'static str, &'static str) {
        match self {
            Que::Reliquia(m) => m.texto(),
            Que::Arma(a) => a.texto(),
            Que::Pocion => ("Poción", "Recuperas vida"),
            Que::Estrella => ("Estrella", "Energía para un especial"),
            Que::Furia => ("Furia", "10 segundos pegando mucho más"),
        }
    }

    pub fn color(self) -> [f32; 3] {
        match self {
            Que::Reliquia(m) => match m {
                Mejora::Fuego | Mejora::Fenix => [1.0, 0.32, 0.06],
                Mejora::Trueno => [1.0, 0.85, 0.2],
                Mejora::Hielo | Mejora::Alas => [0.35, 0.8, 1.0],
                Mejora::Cometa => [0.95, 0.25, 0.9],
                Mejora::Tornado => [0.25, 1.0, 0.6],
                _ => [0.35, 0.45, 1.0],
            },
            Que::Arma(a) => a.elemento().color(),
            Que::Pocion => [1.0, 0.15, 0.3],
            Que::Estrella => [1.0, 0.8, 0.2],
            Que::Furia => [1.0, 0.25, 0.05],
        }
    }
}

/// Objeto en el suelo, esperando a que alguien lo recoja.
#[derive(Component)]
pub struct Caido {
    pub que: Que,
    pub t: f32,
    vel: Vec3,
}

#[derive(Component, Default)]
pub struct Cofre {
    pub t: f32,
    /// Segundos desde que se abrió.
    pub abierto: Option<f32>,
}

impl Caido {
    /// Copia de uno que está en el otro equipo.
    pub fn visto(que: Que, t: f32) -> Self {
        Caido { que, t, vel: Vec3::ZERO }
    }
}

/// Lo que tarda en poder recogerse: así se ve qué ha salido.
const SALE: f32 = 0.55;
const CADUCA: f32 = 25.0;

pub fn tirar(commands: &mut Commands, que: Que, pos: Vec3, azar: &mut Azar) {
    let lado = direccion(azar.rango(0.0, std::f32::consts::TAU)) * 1.8;
    commands.spawn((Caido { que, t: 0.0, vel: lado + Vec3::Y * 7.0 }, DePartida, Transform::from_translation(pos.with_y(0.8)), Visibility::default()));
}

/// Dos de cada tres oleadas traen un cofre, si ya se abrió el anterior; la tercera, un arma.
pub fn poner_cofre(
    mut commands: Commands,
    mut p: ResMut<Partida>,
    mut azar: ResMut<Azar>,
    heroes: Query<&Transform, Heroico>,
    cofres: Query<&Cofre>,
    mut ev: MessageWriter<Suceso>,
) {
    if p.modo == Modo::Mundo || p.oleada <= p.cofre_de || p.modo == Modo::Practica || p.t_final.is_some() {
        return;
    }
    p.cofre_de = p.oleada;
    if heroes.is_empty() {
        return;
    }
    let toca_arma = p.oleada.is_multiple_of(3);
    if !toca_arma && cofres.iter().any(|c| c.abierto.is_none()) {
        return;
    }
    // Lejos del héroe y de las columnas: hay que ir a por él en plena pelea.
    let sitio = (0..40).map(|_| Vec3::new(azar.rango(-11.0, 11.0), 0.0, azar.rango(-11.0, 11.0))).find(|s| {
        heroes.iter().all(|h| s.distance(h.translation.with_y(0.0)) > 5.0) && SALAS[p.sala].iter().all(|&(x, z, r)| Vec2::new(s.x - x, s.z - z).length() > r + 1.6)
    });
    if let Some(pos) = sitio {
        if toca_arma {
            let arma = Arma::TODAS[(azar.unidad() * 4.0) as usize % 4];
            tirar(&mut commands, Que::Arma(arma), pos, &mut azar);
            return;
        }
        commands.spawn((Cofre::default(), DePartida, Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(angulo(-pos))), Visibility::default()));
        ev.write(Suceso::Cofre { pos });
    }
}

/// Los enemigos que caen a veces dejan su arma o un consumible.
pub fn soltar(
    mut commands: Commands,
    p: Res<Partida>,
    mut azar: ResMut<Azar>,
    mut sucesos: MessageReader<Suceso>,
    heroes: Query<&Actor, Heroico>,
) {
    for s in sucesos.read() {
        let Suceso::Muerte { pos, clase, .. } = *s else { continue };
        if !clase.es_esqueleto() || p.modo == Modo::Practica {
            continue;
        }
        let suya = match clase {
            Clase::Esbirro => Some((Arma::Espada, 0.08)),
            Clase::Guerrero => Some((Arma::Hacha, 0.35)),
            Clase::Acechador => Some((Arma::Dagas, 0.25)),
            Clase::Hechicero => Some((Arma::Baculo, 0.2)),
            _ => None,
        };
        if let Some((arma, prob)) = suya
            && heroes.iter().any(|h| h.arma.is_none())
            && azar.prob(prob)
        {
            tirar(&mut commands, Que::Arma(arma), pos, &mut azar);
            continue;
        }
        if !azar.prob(if clase.es_jefe() { 1.0 } else { 0.22 }) {
            continue;
        }
        let dado = azar.unidad();
        // Con poca vida es más fácil que salga una poción.
        let que = if dado < if heroes.iter().any(|h| h.vida < h.vida_max * 0.5) { 0.6 } else { 0.25 } {
            Que::Pocion
        } else if dado < 0.8 {
            Que::Estrella
        } else {
            Que::Furia
        };
        tirar(&mut commands, que, pos, &mut azar);
    }
}

pub fn recoger(
    time: Res<Time>,
    mut commands: Commands,
    mut p: ResMut<Partida>,
    mut azar: ResMut<Azar>,
    mut compas: ResMut<Compas>,
    mut heroe: Query<(&mut Actor, &Transform, &De), Heroico>,
    mut cofres: Query<(Entity, &mut Cofre, &Transform), Ajeno>,
    mut caidos: Query<(Entity, &mut Caido, &mut Transform), (Ajeno, Without<Cofre>)>,
    mut ev: MessageWriter<Suceso>,
) {
    let dt = time.delta_secs();
    let mut heroes: Vec<_> = heroe.iter_mut().map(|(a, t, de)| (a, t.translation, de.0)).collect();
    heroes.sort_by_key(|h| h.2);
    if heroes.is_empty() {
        return;
    }
    for (e, mut c, t) in &mut cofres {
        c.t += dt;
        if let Some(x) = &mut c.abierto {
            *x += dt;
            if *x > 2.5 {
                commands.entity(e).despawn();
            }
            continue;
        }
        // En la demostración se abre solo.
        let toca = heroes.iter().any(|h| h.0.vivo() && (t.translation.distance(h.1) < 1.7 || p.automatico && c.t > 5.0));
        if !toca || c.t < 0.6 {
            continue;
        }
        c.abierto = Some(0.0);
        // Una por jugador; primero las que aún no se tienen.
        let mut salen = Vec::new();
        for _ in &heroes {
            let faltan: Vec<_> = Mejora::RELIQUIAS.into_iter().filter(|m| !p.mejoras.contains(m) && !p.mejoras2.contains(m) && !salen.contains(m)).collect();
            let lista = if faltan.is_empty() { Mejora::RELIQUIAS.to_vec() } else { faltan };
            let m = lista[(azar.unidad() * lista.len() as f32) as usize % lista.len()];
            tirar(&mut commands, Que::Reliquia(m), t.translation, &mut azar);
            salen.push(m);
        }
        ev.write(Suceso::CofreAbre { pos: t.translation });
    }
    for (e, mut c, mut t) in &mut caidos {
        c.t += dt;
        // Las armas no se acercan solas, y con otra en la mano se quedan donde están.
        let puede = |h: &Actor| match c.que {
            Que::Arma(x) => h.arma.is_none_or(|a| a.0 == x),
            _ => true,
        };
        // Va hacia el más cercano que pueda llevárselo.
        let lejos = |h: &(Mut<Actor>, Vec3, usize)| (!(h.0.vivo() && puede(&h.0)), h.1.distance(t.translation));
        let Some((h, yo, quien)) = heroes.iter_mut().min_by(|a, b| lejos(a).partial_cmp(&lejos(b)).unwrap_or(std::cmp::Ordering::Equal)) else { return };
        let (puede, yo, quien) = (puede(h), *yo, *quien);
        let hacia = yo + Vec3::Y * 0.8 - t.translation;
        let iman = match c.que {
            _ if !puede => 0.0,
            _ if p.automatico => 99.0,
            Que::Arma(_) => 1.7,
            _ => 3.2,
        };
        if c.t > SALE && h.vivo() && hacia.length() < iman {
            // Vuela hacia el héroe cada vez más deprisa.
            let v = 7.0 + 14.0 * (c.t - SALE).min(1.0);
            c.vel = hacia.normalize_or_zero() * v;
        } else {
            c.vel.y -= 20.0 * dt;
            c.vel *= (-1.5 * dt).exp();
        }
        t.translation += c.vel * dt;
        if t.translation.y < 0.8 && c.vel.y < 0.0 {
            t.translation.y = 0.8;
            c.vel = Vec3::ZERO;
        }
        let borde = p.limite() - 0.6;
        t.translation = t.translation.clamp(Vec3::new(-borde, 0.0, -borde), Vec3::new(borde, 20.0, borde));
        if c.t > CADUCA && !matches!(c.que, Que::Reliquia(_)) {
            commands.entity(e).despawn();
            continue;
        }
        if c.t < SALE || !puede || !h.vivo() || hacia.length() > 0.9 {
            continue;
        }
        match c.que {
            Que::Reliquia(m) => {
                m.aplicar(h, &mut compas);
                if quien == 0 { p.mejoras.push(m) } else { p.mejoras2.push(m) }
            }
            Que::Arma(a) => h.arma = Some((a, a.usos())),
            Que::Pocion => h.vida = (h.vida + h.vida_max * 0.3).min(h.vida_max),
            Que::Estrella => h.energia = (h.energia + COSTO_ESPECIAL).min(ENERGIA_MAX),
            Que::Furia => h.dones.furia = 10.0,
        }
        ev.write(Suceso::Recoge { pos: yo, que: c.que, quien });
        commands.entity(e).despawn();
    }
}

/// Efectos de las reliquias que no dependen de recibir un golpe.
pub fn activar_dones(
    time: Res<Time>,
    mut commands: Commands,
    mut q: Query<(Entity, &mut Actor, &Transform)>,
    mut danos: MessageWriter<Dano>,
    mut ev: MessageWriter<Suceso>,
) {
    let dt = time.delta_secs();
    let blancos: Vec<_> = q
        .iter()
        .filter(|(_, a, _)| a.bando == Bando::Enemigo && a.vivo() && a.estado != Estado::Aparecer)
        .map(|(e, a, t)| (e, t.translation, a.clase.ficha().radio))
        .collect();
    for (yo, mut a, tf) in &mut q {
        // El fuego muerde a intervalos y puede rematar.
        if a.quema.0 > 0.0 && a.vivo() {
            let antes = a.quema.0;
            a.quema.0 -= dt;
            if (antes / MORDISCO).ceil() != (a.quema.0.max(0.0) / MORDISCO).ceil() {
                a.vida -= a.quema.1 * MORDISCO;
                ev.write(Suceso::Quemadura { pos: tf.translation + Vec3::Y * 1.4, dano: a.quema.1 * MORDISCO });
                if a.vida <= 0.0 {
                    a.vida = 0.0;
                    a.cambiar(Estado::Muerto);
                    ev.write(Suceso::Muerte { pos: tf.translation, clase: a.clase, a_ritmo: false });
                }
            }
            if a.quema.0 <= 0.0 {
                a.quema = (0.0, 0.0);
            }
        }
        if a.bando != Bando::Heroe {
            continue;
        }
        a.dones.t_escudo -= dt;
        a.dones.furia -= dt;
        let pos = tf.translation;
        let golpe = |victima, cantidad: f32, empuje, elemento| Dano { nota: None, victima, atacante: yo, cantidad, origen: pos, empuje, cuerpo_a_cuerpo: false, lanza: false, directo: false, elemento };
        if std::mem::take(&mut a.dones.corta) {
            ev.write(Suceso::Corte { pos: pos + Vec3::Y * 0.8, radio: RADIO_CORTE });
            for (e, p, r) in &blancos {
                if (*p - pos).with_y(0.0).length() < RADIO_CORTE + r && (p.y - pos.y).abs() < 3.0 {
                    danos.write(golpe(*e, 12.0 * a.dones.tornado as f32 * a.dano_x, 3.0, None));
                }
            }
        }
        if let Some(elemento) = a.dones.remate.take() {
            let frente = direccion(a.giro);
            // A distancia estalla sobre el objetivo.
            let lejos = a.estilo().distancia;
            let centro = if lejos { a.intencion.apuntar.unwrap_or(pos + frente * 5.0) } else { pos + frente * 1.6 };
            let x = a.dano_x * a.ritmo_x;
            let radio = 3.0;
            match elemento {
                Some(Elemento::Fuego | Elemento::Hielo) => {
                    let (cantidad, empuje) = if elemento == Some(Elemento::Fuego) { (14.0, 7.0) } else { (9.0, 0.0) };
                    for (e, p, r) in &blancos {
                        if (*p - centro).with_y(0.0).length() < radio + r && (p.y - pos.y).abs() < 3.0 {
                            danos.write(Dano { origen: centro - frente, ..golpe(*e, cantidad * x, empuje, elemento) });
                        }
                    }
                }
                Some(Elemento::Rayo) => a.dones.rayo = blancos.iter().min_by(|m, n| m.1.distance_squared(centro).total_cmp(&n.1.distance_squared(centro))).map(|b| b.0),
                Some(Elemento::Luna) | None => {
                    let luna = elemento.is_some();
                    let (forma, dano, vel, radio, vida) = if luna { (Forma::Filo, 18.0, 17.0, 1.3, 0.8) } else { (Forma::Aire, 9.0, 15.0, 0.8, 0.32) };
                    commands.spawn((
                        Proyectil { nota: None, forma, elemento, golpeados: Vec::new(), bando: a.bando, dueno: yo, vel: frente * vel, dano: dano * x, empuje: 7.0, radio, vida, color: a.color() },
                        Transform::from_translation(pos + frente * 0.8 + Vec3::Y * 1.05).with_rotation(Quat::from_rotation_y(a.giro)),
                        Visibility::default(),
                    ));
                }
            }
            ev.write(Suceso::Final { pos: centro.with_y(pos.y), elemento, radio });
        }
        if let Some(primero) = a.dones.rayo.take() {
            // Salta de enemigo en enemigo, siempre al más cercano.
            let mut desde = pos + Vec3::Y * 1.2;
            let mut quedan = blancos.clone();
            quedan.sort_by_key(|b| b.0 != primero);
            for i in 0..2 + a.dones.trueno as usize {
                if i > 0 {
                    quedan.sort_by(|x, y| x.1.distance_squared(desde).total_cmp(&y.1.distance_squared(desde)));
                }
                if quedan.first().is_none_or(|b| b.1.distance(desde) > 8.0) {
                    break;
                }
                let (e, p, _) = quedan.remove(0);
                let hasta = p + Vec3::Y * 1.2;
                ev.write(Suceso::Rayo { desde, hasta });
                danos.write(golpe(e, 16.0 * a.dano_x, 2.0, Some(Elemento::Rayo)));
                desde = hasta;
            }
        }
        if a.dones.cometa > 0
            && matches!(a.estado, Estado::Deslizar { .. })
        {
            for (e, p, r) in &blancos {
                if p.distance(pos) < r + 0.9 && a.anota_golpe(*e) {
                    danos.write(golpe(*e, 18.0 * a.dones.cometa as f32 * a.dano_x, 6.0, None));
                }
            }
        }
    }
}

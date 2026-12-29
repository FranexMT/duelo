//! Indicadores de ritmo sobre los enemigos: el objetivo lleva un aro que se
//! cierra cuando toca pegar, y quien ataca, una señal que se cierra al golpear.

use bevy::prelude::*;

use crate::actor::*;
use crate::camara::{Fijado, Ojos};
use crate::compas::*;
use crate::datos::Efecto;
use crate::lienzo::Capas;
use crate::partida::*;

pub const COLOR_JUGADOR: [Color; 2] = [Color::srgb(0.35, 0.92, 1.0), Color::srgb(1.0, 0.76, 0.25)];

/// Enemigo al que irá el próximo golpe del jugador.
#[derive(Resource, Default)]
pub struct Objetivo(pub Option<Entity>);

/// Radio del aro fijo y cuánto crece el móvil en un tiempo, en puntos de interfaz.
const RADIO: f32 = 25.0;
const VIAJE: f32 = 58.0;

#[derive(Component, Clone, Copy)]
enum Pieza {
    /// Aro fijo: cuando el móvil lo toca, es el momento.
    Diana,
    /// Nombre del otro jugador, sobre su cabeza.
    Etiqueta(usize),
    Sombra,
    Eco,
    /// Aro móvil de una de las próximas notas.
    Nota(usize),
    Carga(u32),
    /// Aro y centro de la señal de un enemigo que ataca.
    Peligro(usize),
    Centro(usize),
}

const MAX_AVISOS: usize = 5;

#[derive(Clone, Copy)]
struct Aviso {
    en: Vec2,
    tam: f32,
    falta: f32,
    segundos: f32,
    color: Color,
    parada: bool,
}

fn priorizar(mut avisos: Vec<Aviso>) -> Vec<Aviso> {
    avisos.sort_by(|a, b| a.segundos.total_cmp(&b.segundos));
    avisos.truncate(MAX_AVISOS);
    avisos
}

pub struct MarcasPlugin;

impl Plugin for MarcasPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Objetivo>()
            .add_systems(OnEnter(Pantalla::Juego), crear)
            .add_systems(Update, elegir.after(Simulacion).run_if(in_state(Pantalla::Juego)))
            // Después de la cámara: si no, las marcas irían un cuadro por detrás.
            .add_systems(PostUpdate, dibujar.before(bevy::ui::UiSystems::Layout).run_if(in_state(Pantalla::Juego)));
    }
}

fn crear(mut commands: Commands, capas: Res<Capas>, partida: Res<Partida>, f: Res<crate::interfaz::Fuentes>, viejas: Query<Entity, With<Pieza>>) {
    if !viejas.is_empty() {
        return;
    }
    if partida.local {
        for (vista, otro) in [(0, 1), (1, 0)].into_iter().filter(|v| partida.vistas().contains(&v.0)) {
            commands.spawn((
                crate::interfaz::letra(&f.titulo, ["J1", "J2"][otro], 21.0, COLOR_JUGADOR[otro]),
                Node { position_type: PositionType::Absolute, ..default() },
                TextShadow::default(), BackgroundColor(Color::NONE), BorderColor::all(Color::NONE),
                Pieza::Etiqueta(otro), De(vista), ChildOf(capas.0[vista]), DePartida,
            ));
        }
    }
    let mut piezas = Vec::new();
    if !partida.local || partida.versus() {
        piezas.extend([Pieza::Sombra, Pieza::Eco, Pieza::Diana]);
        piezas.extend((0..3).map(Pieza::Nota));
        piezas.extend((0..CARGAS_MAX).map(Pieza::Carga));
    }
    if !partida.versus() {
        piezas.extend((0..MAX_AVISOS).flat_map(|i| [Pieza::Peligro(i), Pieza::Centro(i)]));
    }
    for (p, vista) in piezas.into_iter().flat_map(|p| partida.vistas().map(move |v| (p, v))) {
        let relleno = matches!(p, Pieza::Carga(_) | Pieza::Centro(_));
        commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                border: UiRect::all(px(if relleno { 0 } else { 3 })),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BorderColor::all(Color::NONE),
            BackgroundColor(Color::NONE),
            Visibility::Hidden,
            p,
            De(vista),
            ChildOf(capas.0[vista]),
            DePartida,
        ));
    }
}

fn elegir(
    fijado: Res<Fijado>,
    mut objetivo: ResMut<Objetivo>,
    heroe: Query<(&Actor, &Transform), With<Jugador>>,
    otros: Query<(Entity, &Actor, &Transform), Without<Jugador>>,
) {
    let Ok((h, tf)) = heroe.single() else { return };
    let cerca = |p: Vec3| {
        otros
            .iter()
            .filter(|(_, a, _)| a.vivo() && a.estado != Estado::Aparecer)
            .map(|(e, _, t)| (e, (t.translation - p).with_y(0.0).length()))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    };
    objetivo.0 = fijado.0[0]
        .filter(|e| otros.get(*e).is_ok_and(|(_, a, _)| a.vivo()))
        .or_else(|| h.intencion.apuntar.and_then(cerca).map(|x| x.0))
        .or_else(|| cerca(tf.translation).filter(|x| x.1 < 15.0).map(|x| x.0));
}

/// Si el golpe se esquiva saltando, su señal es de otro color.
fn color_peligro(e: Efecto) -> Color {
    if matches!(e, Efecto::Onda | Efecto::Reventar) { Color::srgb(0.72, 0.42, 1.0) } else { Color::srgb(1.0, 0.22, 0.16) }
}

const HUESO: Color = Color::srgb(0.96, 0.95, 0.9);
const ORO: Color = Color::srgb(1.0, 0.76, 0.18);
const TURQUESA: Color = Color::srgb(0.23, 1.0, 0.86);

/// Todo lo que enseña la diana de un jugador.
struct Guia {
    en: Vec2,
    tam: f32,
    alfa: f32,
    /// Notas que se acercan: tiempos que faltan y si son doradas.
    proximas: Vec<(f32, bool)>,
    /// Pulsar ahora cuenta, y si sería perfecto.
    lista: bool,
    perfecto: bool,
    tinta: Color,
    /// Tras tocar, dice un instante cómo fue.
    juicio: Option<Color>,
    fase: f32,
    cargas: u32,
}

impl Guia {
    fn nueva(c: &Compas, en: Vec2, tam: f32, alfa: f32) -> Self {
        let x = c.pos * 2.0;
        let b = x.ceil() as i64;
        let proximas = (b..b + 4)
            .filter(|h| c.disponible(*h))
            .map(|h| ((h as f64 - x) as f32 * 0.5, c.dorada(h)))
            .filter(|n| n.0 < 1.3)
            .take(3)
            .collect();
        let (nota, _, precision) = c.ventana();
        let fase = c.juicio.map_or(1.0, |j| (c.pos - j.1) as f32 * c.periodo / 0.16);
        let juicio = c.juicio.filter(|_| (0.0..1.0).contains(&fase)).map(|j| match j.0 {
            Juicio::Perfecto => TURQUESA,
            Juicio::Bien => Color::srgb(0.45, 0.85, 1.0),
            Juicio::Fuera => Color::srgb(0.6, 0.2, 0.2),
        });
        Guia {
            en,
            tam,
            alfa,
            proximas,
            lista: c.disponible(nota) && precision != Juicio::Fuera,
            perfecto: precision == Juicio::Perfecto,
            tinta: if c.dorada(nota) { ORO } else { TURQUESA },
            juicio,
            fase,
            cargas: c.cargas,
        }
    }
}

#[allow(clippy::type_complexity)]
fn dibujar(
    c: Res<Compas>,
    objetivo: Res<Objetivo>,
    partida: Res<Partida>,
    ojos: Ojos,
    heroe: Query<(&Actor, &Transform), With<Jugador>>,
    otros: Query<(&Actor, &Transform), Without<Jugador>>,
    heroes: Query<(&Actor, &Transform, &De)>,
    oidos: Query<(&Oido, &De)>,
    mut q: Query<(&Pieza, &De, &mut Node, &mut BorderColor, &mut BackgroundColor, &mut Visibility)>,
) {
    let Ok((h, yo)) = heroe.single() else { return };
    // Posición en pantalla y tamaño según la distancia.
    let ver = |vista: usize, p: Vec3| Some((ojos.ver(vista, p)?, (9.0 / ojos.distancia(vista, p)).clamp(0.65, 1.3)));
    // La diana de cada vista: contra quién, con qué reloj y quién toca.
    let guias: [Option<Guia>; 2] = [0, 1].map(|vista| {
        if !partida.vistas().contains(&vista) {
            return None;
        }
        let (c, h, yo, a, t) = if partida.versus() {
            let c = &oidos.iter().find(|o| o.1.0 == vista)?.0.c;
            let de = |j: usize| heroes.iter().find(|x| x.2.0 == j);
            let ((h, yo, _), (a, t, _)) = (de(vista)?, de(1 - vista)?);
            (c, h, yo, a, t)
        } else {
            let (a, t) = objetivo.0.and_then(|e| otros.get(e).ok())?;
            (&*c, h, yo, a, t)
        };
        if !a.vivo() || !h.vivo() || !c.activo() {
            return None;
        }
        let f = a.clase.ficha();
        let (en, tam) = ver(vista, t.translation + Vec3::Y * 1.15 * f.escala)?;
        let dist = (t.translation - yo.translation).with_y(0.0).length();
        // Lejos del alcance se atenúa: aún no toca pegar.
        let alcance = if h.estilo().distancia { 18.0 } else { 6.5 };
        Some(Guia::nueva(c, en, tam, if dist < alcance { 1.0 } else { 0.4 }))
    });
    let peligros: [Vec<_>; 2] = [0, 1].map(|vista| priorizar(otros
        .iter()
        .filter(|(a, _)| a.bando == Bando::Enemigo && partida.vistas().contains(&vista))
        .filter_map(|(a, t)| {
            let Estado::Ataque { atq, .. } = a.estado else { return None };
            if a.t >= atq.desde || matches!(atq.efecto, Efecto::Invocar | Efecto::Arenga) {
                return None;
            }
            let (en, tam) = ver(vista, t.translation + Vec3::Y * 2.95 * a.clase.ficha().escala)?;
            if !en.cmpge(Vec2::ZERO).all() || !en.cmple(ojos.tamano(vista)).all() {
                return None;
            }
            // Dorada: es el momento del parry. Sale algo antes, por lo que se tarda en reaccionar.
            let queda = (atq.desde - a.t) / atq.vel / a.tempo;
            let parry = queda < VENTANA_PARADA + 0.1 && !matches!(atq.efecto, Efecto::Proyectil { .. } | Efecto::Meteoro | Efecto::Lluvia(_));
            let (color, crece) = if parry { (Color::srgb(1.0, 0.82, 0.25), 1.5) } else { (color_peligro(atq.efecto), 1.0) };
            Some(Aviso { en, tam: tam * crece, falta: 1.0 - a.t / atq.desde, segundos: queda, color, parada: parry })
        })
        .collect()));
    for (p, De(vista), mut n, mut borde, mut fondo, mut vis) in &mut q {
        let guia = guias[*vista].as_ref();
        // (centro, radio, color, grosor)
        let pinta = match *p {
            Pieza::Etiqueta(j) => {
                heroes.iter().find(|x| x.2.0 == j).and_then(|(a, t, _)| ver(*vista, t.translation + Vec3::Y * a.clase.ficha().escala * 3.05))
                    .map(|(en, _)| (en, 15.0, Color::NONE, 0.0))
            }
            Pieza::Sombra => guia.map(|g| (g.en, RADIO * g.tam + 2.0, Color::BLACK.with_alpha(0.65 * g.alfa), 8.0)),
            Pieza::Eco => guia.and_then(|g| {
                g.juicio.map(|color| (g.en, (RADIO + 22.0 * g.fase) * g.tam, color.with_alpha(g.alfa * (1.0 - g.fase)), 3.0))
            }),
            Pieza::Diana => guia.map(|g| {
                let (color, ancho) = if g.lista {
                    (g.tinta, if g.perfecto { 6.0 } else { 3.0 })
                } else {
                    (g.juicio.unwrap_or(HUESO), 2.0)
                };
                (g.en, RADIO * g.tam, color.with_alpha(g.alfa), ancho)
            }),
            Pieza::Nota(i) => guia.and_then(|g| {
                let &(falta, dorada) = g.proximas.get(i)?;
                let color = if dorada { ORO } else if g.lista && falta <= 0.25 { TURQUESA } else { HUESO };
                Some((g.en, (RADIO + VIAJE * falta) * g.tam, color.with_alpha(g.alfa * (1.3 - falta).clamp(0.0, 1.0)), if dorada { 5.0 } else { 3.5 }))
            }),
            Pieza::Carga(i) => guia.map(|g| {
                let color = if i >= g.cargas { Color::BLACK.with_alpha(0.45 * g.alfa) } else if g.cargas == CARGAS_MAX { ORO } else { HUESO };
                (g.en + Vec2::new((i as f32 - 1.0) * 15.0, RADIO + 14.0) * g.tam, 5.0 * g.tam, color, 0.0)
            }),
            Pieza::Peligro(i) => peligros[*vista].get(i).map(|a| (a.en, (12.0 + 36.0 * a.falta) * a.tam, a.color, 4.0)),
            Pieza::Centro(i) => peligros[*vista].get(i).map(|a| {
                // La silueta de escudo distingue una parada de la nota dorada.
                n.border_radius = if a.parada {
                    BorderRadius::new(px(2), px(2), percent(50), percent(50))
                } else { BorderRadius::MAX };
                (a.en, 9.0 * a.tam, a.color.with_alpha(1.0 - 0.6 * a.falta), 0.0)
            }),
        };
        vis.set_if_neq(if pinta.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        let Some((en, r, color, grosor)) = pinta else { continue };
        (n.left, n.top, n.width, n.height) = (px(en.x - r), px(en.y - r), px(r * 2.0), px(r * 2.0));
        if grosor > 0.0 {
            n.border = UiRect::all(px(grosor));
            borde.set_all(color);
        } else {
            fondo.0 = color;
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_ve_el_sexto_ataque_si_es_el_mas_urgente() {
        let avisos = priorizar([0.6, 0.4, 0.2, 0.3, 0.5, 0.1].map(|segundos| Aviso {
            segundos, en: Vec2::ZERO, tam: 1.0, falta: 0.5, color: Color::WHITE, parada: false,
        }).to_vec());
        assert_eq!(avisos.len(), 5);
        assert_eq!(avisos[0].segundos, 0.1);
        assert_eq!(avisos[4].segundos, 0.5);
    }
}

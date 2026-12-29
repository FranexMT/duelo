//! Animaciones propias: golpes a puño limpio, patadas, deslizamiento y mortal.
//! Cada una es una lista de poses clave (dónde van caderas, torso, puños y pies);
//! los codos y las rodillas se calculan. Todos los modelos comparten esqueleto.

use bevy::animation::{AnimationTargetId, animated_field};
use bevy::math::curve::{Interval, SampleAutoCurve};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};

const CADERA: Vec3 = Vec3::new(0.0, 0.406, 0.0);
const ESPINA: f32 = 0.192;
const PECHO: f32 = 0.375;
const CUELLO: f32 = 0.269;
const HOMBRO: Vec3 = Vec3::new(0.212, 0.134, 0.0);
const BRAZO: (f32, f32) = (0.242, 0.26);
const INGLE: Vec3 = Vec3::new(0.171, 0.114, 0.0);
const PIERNA: (f32, f32) = (0.227, 0.149);
/// Altura del tobillo con el pie plano.
const TOBILLO: f32 = 0.144;
const PASO: f32 = 1.0 / 60.0;

/// Una pose en metros y radianes, mirando a +Z. En las parejas, el 0 es el lado
/// izquierdo (+X). Los giros son (guiñada, cabeceo adelante, alabeo).
#[derive(Clone, Copy)]
struct Pose {
    /// Vuelta de todo el cuerpo alrededor de su centro, y su desplazamiento.
    vuelta: Vec3,
    sube: Vec3,
    cadera: Vec3,
    giro_cadera: Vec3,
    torso: Vec3,
    /// Cuánto mantiene la cabeza la vista al frente, de 0 a 1.
    mira: f32,
    puno: [Vec3; 2],
    /// Hacia dónde apuntan los codos.
    codo: [Vec3; 2],
    pie: [Vec3; 2],
    /// Guiñada y cabeceo del pie; positivo, punta abajo.
    planta: [Vec2; 2],
    grande: [f32; 2],
}

/// Guardia de boxeo: pie y puño izquierdos por delante.
const GUARDIA: Pose = Pose {
    vuelta: Vec3::ZERO,
    sube: Vec3::ZERO,
    cadera: Vec3::new(0.0, -0.05, 0.0),
    giro_cadera: Vec3::new(-0.45, 0.05, 0.0),
    torso: Vec3::new(-0.1, 0.16, 0.0),
    mira: 0.9,
    puno: [Vec3::new(0.17, 1.02, 0.46), Vec3::new(-0.2, 0.98, 0.34)],
    codo: [Vec3::new(0.7, -1.0, -0.2), Vec3::new(-0.7, -1.0, -0.2)],
    pie: [Vec3::new(0.17, TOBILLO, 0.15), Vec3::new(-0.2, TOBILLO, -0.17)],
    planta: [Vec2::new(0.1, 0.0), Vec2::new(-0.7, 0.0)],
    grande: [1.2, 1.2],
};

impl Pose {
    fn mezcla(&self, o: &Pose, k: f32) -> Pose {
        let par = |a: [Vec3; 2], b: [Vec3; 2]| [a[0].lerp(b[0], k), a[1].lerp(b[1], k)];
        Pose {
            vuelta: self.vuelta.lerp(o.vuelta, k),
            sube: self.sube.lerp(o.sube, k),
            cadera: self.cadera.lerp(o.cadera, k),
            giro_cadera: self.giro_cadera.lerp(o.giro_cadera, k),
            torso: self.torso.lerp(o.torso, k),
            mira: self.mira.lerp(o.mira, k),
            puno: par(self.puno, o.puno),
            codo: par(self.codo, o.codo),
            pie: par(self.pie, o.pie),
            planta: [self.planta[0].lerp(o.planta[0], k), self.planta[1].lerp(o.planta[1], k)],
            grande: [self.grande[0].lerp(o.grande[0], k), self.grande[1].lerp(o.grande[1], k)],
        }
    }
}

/// Cómo se llega a una pose.
#[derive(Clone, Copy)]
enum Llega {
    Suave,
    /// Acelera hasta el final: latigazo.
    Golpe,
    /// Sale rápido y se asienta.
    Frena,
    Igual,
}

impl Llega {
    fn curva(self, u: f32) -> f32 {
        match self {
            Llega::Suave => u * u * (3.0 - 2.0 * u),
            Llega::Golpe => u * u,
            Llega::Frena => 1.0 - (1.0 - u).powi(3),
            Llega::Igual => u,
        }
    }
}

type Claves = Vec<(f32, Llega, Pose)>;

const HUESOS: [&str; 19] = [
    "root", "hips", "spine", "chest", "head", "upperarm.l", "lowerarm.l", "wrist.l", "hand.l", "upperarm.r", "lowerarm.r", "wrist.r", "hand.r",
    "upperleg.l", "lowerleg.l", "foot.l", "upperleg.r", "lowerleg.r", "foot.r",
];

fn ruta(hueso: &str) -> Vec<&str> {
    let mut v = vec!["Rig", "root"];
    if hueso == "root" {
        return v;
    }
    v.push("hips");
    let lado = &hueso[hueso.len() - 2..];
    let cadena: &[&str] = if hueso.contains("leg") || hueso.contains("foot") {
        &["upperleg", "lowerleg", "foot"]
    } else if hueso != "hips" {
        v.extend(["spine", "chest"]);
        &["upperarm", "lowerarm", "wrist", "hand"]
    } else {
        &[]
    };
    match hueso {
        "hips" => {}
        "spine" => v.truncate(4),
        "chest" => {}
        "head" => v.push("head"),
        _ => {
            for c in cadena {
                v.push(HUESOS.iter().find(|h| h.starts_with(c) && h.ends_with(lado)).unwrap());
                if hueso.starts_with(c) {
                    break;
                }
            }
        }
    }
    v
}

fn giro(v: Vec3) -> Quat {
    Quat::from_euler(EulerRot::YXZ, v.x, v.y, v.z)
}

/// Codo o rodilla: direcciones de los dos huesos y cuánto se estiran.
fn doblar(de: Vec3, a: Vec3, (l1, l2): (f32, f32), polo: Vec3, max: f32) -> (Vec3, Vec3, Vec3, f32) {
    let d = a - de;
    let dir = d.normalize_or(Vec3::NEG_Y);
    let largo = d.length();
    let estira = (largo / ((l1 + l2) * 0.995)).clamp(1.0, max);
    let (l1, l2) = (l1 * estira, l2 * estira);
    let largo = largo.clamp((l1 - l2).abs() + 0.02, (l1 + l2) * 0.995);
    let polo = polo.reject_from_normalized(dir).normalize_or(dir.any_orthonormal_vector());
    let x = (l1 * l1 - l2 * l2 + largo * largo) / (2.0 * largo);
    let h = (l1 * l1 - x * x).max(0.0).sqrt();
    let medio = dir * x + polo * h;
    (medio.normalize(), (dir * largo - medio).normalize(), polo, estira)
}

/// Transformaciones locales de `HUESOS` para una pose.
fn resolver(p: &Pose) -> [Transform; 19] {
    let mut t = [Transform::IDENTITY; 19];
    let vuelta = giro(p.vuelta);
    let centro = Vec3::Y * 0.8;
    t[0] = Transform { translation: centro - vuelta * centro + p.sube, rotation: vuelta, ..default() };
    let cadera = CADERA + p.cadera;
    let qc = giro(p.giro_cadera);
    t[1] = Transform { translation: cadera, rotation: qc, ..default() };
    let medio = giro(p.torso * 0.5);
    t[2] = Transform { translation: Vec3::Y * ESPINA, rotation: medio, ..default() };
    t[3] = Transform { translation: Vec3::Y * PECHO, rotation: medio, ..default() };
    let espina = cadera + qc * Vec3::Y * ESPINA;
    let qe = qc * medio;
    let pecho = espina + qe * Vec3::Y * PECHO;
    let qp = qe * medio;
    t[4] = Transform { translation: Vec3::Y * CUELLO, rotation: Quat::IDENTITY.slerp(qp.inverse(), p.mira), ..default() };

    for lado in 0..2 {
        let s = 1.0 - 2.0 * lado as f32;
        let espejo = Vec3::new(s, 1.0, 1.0);
        let hombro = HOMBRO * espejo;
        let (arriba, abajo, polo, estira) = doblar(pecho + qp * hombro, p.puno[lado], BRAZO, p.codo[lado], 1.35);
        // El codo dobla hacia +X local en el izquierdo y hacia -X en el derecho.
        let x = (-polo).reject_from_normalized(arriba).normalize() * s;
        let z = x.cross(arriba);
        let q1 = Quat::from_mat3(&Mat3::from_cols(x, arriba, z));
        let q2 = Quat::from_mat3(&Mat3::from_cols(abajo.cross(z), abajo, z));
        let b = 5 + lado * 4;
        t[b] = Transform { translation: hombro, rotation: qp.inverse() * q1, ..default() };
        t[b + 1] = Transform { translation: Vec3::Y * BRAZO.0 * estira, rotation: q1.inverse() * q2, ..default() };
        t[b + 2] = Transform::from_xyz(0.0, BRAZO.1 * estira, 0.0);
        t[b + 3] = Transform { translation: Vec3::Y * 0.074, scale: Vec3::splat(p.grande[lado]), ..default() };

        let ingle = INGLE * espejo;
        let rodilla = qc * Vec3::new(0.25 * s, 0.1, 1.0);
        let (muslo, tibia, polo, estira) = doblar(cadera + qc * ingle, p.pie[lado], PIERNA, rodilla, 1.65);
        let z = (-polo).reject_from_normalized(muslo).normalize();
        let x = muslo.cross(z);
        let q1 = Quat::from_mat3(&Mat3::from_cols(x, muslo, z));
        let q2 = Quat::from_mat3(&Mat3::from_cols(x, tibia, x.cross(tibia)));
        // Orientación del pie en reposo, con la suela en el suelo.
        let plano = Quat::from_xyzw(1.0, 0.0, 0.0, 0.017).normalize() * Quat::from_rotation_x(0.2124) * Quat::from_rotation_x(-0.9447);
        let pie = giro(Vec3::new(p.planta[lado].x, p.planta[lado].y, 0.0)) * plano;
        let b = 13 + lado * 3;
        t[b] = Transform { translation: ingle, rotation: qc.inverse() * q1, ..default() };
        t[b + 1] = Transform { translation: Vec3::Y * PIERNA.0 * estira, rotation: q1.inverse() * q2, ..default() };
        t[b + 2] = Transform { translation: Vec3::Y * PIERNA.1 * estira, rotation: q2.inverse() * pie, ..default() };
    }
    t
}

fn en(claves: &Claves, t: f32) -> Pose {
    let i = claves.partition_point(|c| c.0 <= t);
    if i == 0 {
        return claves[0].2;
    }
    let Some(b) = claves.get(i) else { return claves[i - 1].2 };
    let a = &claves[i - 1];
    a.2.mezcla(&b.2, b.1.curva((t - a.0) / (b.0 - a.0)))
}

fn clip(claves: &Claves) -> AnimationClip {
    let dura = claves.last().unwrap().0;
    let n = (dura / PASO).ceil() as usize;
    let poses: Vec<_> = (0..=n).map(|i| resolver(&en(claves, dura * i as f32 / n as f32))).collect();
    let mut c = AnimationClip::default();
    let tramo = Interval::new(0.0, dura).unwrap();
    for (h, hueso) in HUESOS.iter().enumerate() {
        let nombres: Vec<Name> = ruta(hueso).into_iter().map(|n| Name::new(n.to_string())).collect();
        let id = AnimationTargetId::from_names(nombres.iter());
        let mut previo = Quat::IDENTITY;
        let giros: Vec<Quat> = poses
            .iter()
            .map(|p| {
                let q = p[h].rotation.normalize();
                // Siempre por el camino corto entre muestras.
                previo = if previo.dot(q) < 0.0 { -q } else { q };
                previo
            })
            .collect();
        c.add_curve_to_target(id, AnimatableCurve::new(animated_field!(Transform::rotation), SampleAutoCurve::new(tramo, giros).unwrap()));
        c.add_curve_to_target(id, AnimatableCurve::new(animated_field!(Transform::translation), SampleAutoCurve::new(tramo, poses.iter().map(|p| p[h].translation)).unwrap()));
        c.add_curve_to_target(id, AnimatableCurve::new(animated_field!(Transform::scale), SampleAutoCurve::new(tramo, poses.iter().map(|p| p[h].scale)).unwrap()));
    }
    c
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Nombre y poses de cada gesto. Los tiempos casan con `datos.rs`.
fn gestos() -> Vec<(&'static str, Claves)> {
    use Llega::*;
    let g = GUARDIA;
    let fuera = |s: f32| v(s, 0.15, -0.15);

    let jab_carga = Pose { giro_cadera: v(-0.3, 0.05, 0.0), torso: v(0.05, 0.12, 0.0), puno: [v(0.24, 0.98, 0.26), g.puno[1]], ..g };
    let jab = Pose {
        cadera: v(0.02, -0.07, 0.14),
        giro_cadera: v(-0.7, 0.1, 0.0),
        torso: v(-0.55, 0.2, 0.0),
        puno: [v(0.02, 1.06, 0.98), v(-0.16, 1.0, 0.4)],
        codo: [v(0.9, -0.5, 0.0), g.codo[1]],
        pie: [v(0.15, TOBILLO, 0.32), g.pie[1]],
        planta: [Vec2::new(0.0, 0.0), Vec2::new(-0.6, 0.35)],
        grande: [1.65, 1.2],
        ..g
    };
    let cruz_carga = Pose { cadera: v(0.0, -0.08, -0.03), giro_cadera: v(-0.65, 0.05, 0.0), torso: v(-0.45, 0.1, 0.0), puno: [g.puno[0], v(-0.34, 0.98, 0.02)], ..g };
    let cruz = Pose {
        cadera: v(0.0, -0.08, 0.18),
        giro_cadera: v(0.45, 0.12, 0.0),
        torso: v(0.75, 0.25, 0.0),
        puno: [v(0.2, 1.02, 0.38), v(0.0, 1.06, 1.02)],
        codo: [g.codo[0], v(-0.9, -0.4, 0.0)],
        pie: [v(0.17, TOBILLO, 0.28), v(-0.18, 0.2, -0.14)],
        planta: [Vec2::new(0.1, 0.0), Vec2::new(0.1, 0.8)],
        grande: [1.2, 1.75],
        ..g
    };
    let gancho_carga = Pose { cadera: v(0.05, -0.12, 0.0), giro_cadera: v(0.2, 0.05, 0.0), torso: v(0.55, 0.12, 0.1), puno: [v(0.62, 0.92, 0.08), v(-0.16, 1.0, 0.42)], codo: [fuera(1.0), g.codo[1]], ..g };
    let gancho_paso = Pose { giro_cadera: v(-0.3, 0.05, 0.0), torso: v(-0.15, 0.15, 0.0), puno: [v(0.62, 1.06, 0.58), v(-0.18, 1.0, 0.38)], codo: [fuera(1.0), g.codo[1]], grande: [1.6, 1.2], ..g };
    let gancho = Pose {
        cadera: v(0.0, -0.06, 0.1),
        giro_cadera: v(-0.8, 0.05, 0.0),
        torso: v(-0.75, 0.12, -0.12),
        puno: [v(-0.16, 1.08, 0.78), v(-0.22, 0.98, 0.26)],
        codo: [fuera(1.0), g.codo[1]],
        pie: [v(0.17, 0.2, 0.18), g.pie[1]],
        planta: [Vec2::new(-0.8, 0.7), Vec2::new(-0.7, 0.0)],
        grande: [1.75, 1.2],
        ..g
    };
    let gancho_pasa = Pose { torso: v(-1.05, 0.15, -0.1), puno: [v(-0.42, 1.0, 0.52), gancho.puno[1]], grande: [1.3, 1.2], ..gancho };

    // Patada giratoria: el cuerpo da la vuelta y la pierna derecha barre a la altura del pecho.
    let brazos = [v(0.5, 0.95, 0.12), v(-0.42, 0.9, 0.2)];
    let vuela_carga = Pose { vuelta: v(-0.45, 0.0, 0.0), cadera: v(0.0, -0.16, 0.0), torso: v(-0.4, 0.25, 0.0), mira: 0.7, ..g };
    let vuela_recoge = Pose {
        vuelta: v(0.75, 0.0, -0.1),
        sube: v(0.0, 0.16, 0.05),
        cadera: Vec3::ZERO,
        giro_cadera: v(0.0, 0.0, -0.25),
        torso: v(0.1, 0.1, -0.15),
        mira: 0.3,
        puno: brazos,
        pie: [v(0.12, 0.13, 0.0), v(-0.42, 0.55, 0.1)],
        planta: [Vec2::new(0.0, 0.5), Vec2::new(-1.2, 0.4)],
        ..g
    };
    let vuela = Pose { vuelta: v(FRAC_PI_2, 0.0, -0.15), sube: v(0.0, 0.22, 0.12), giro_cadera: v(0.0, 0.0, -0.4), torso: v(0.25, 0.0, -0.15), pie: [v(0.14, 0.12, 0.0), v(-0.8, 0.8, 0.02)], planta: [Vec2::new(0.0, 0.6), Vec2::new(-FRAC_PI_2, 0.2)], ..vuela_recoge };
    let vuela_pasa = Pose { vuelta: v(3.4, 0.0, -0.1), sube: v(0.0, 0.12, 0.1), pie: [v(0.14, 0.13, 0.0), v(-0.62, 0.5, 0.05)], ..vuela };
    let entera = |p: Pose| Pose { vuelta: v(TAU, 0.0, 0.0), ..p };

    // Gancho ascendente: se agacha y sube con las piernas.
    let sube_carga = Pose {
        cadera: v(-0.04, -0.2, 0.0),
        giro_cadera: v(-0.75, 0.2, 0.0),
        torso: v(-0.5, 0.35, 0.15),
        puno: [v(0.16, 0.92, 0.42), v(-0.42, 0.42, 0.0)],
        codo: [g.codo[0], v(-0.6, -0.2, -1.0)],
        ..g
    };
    let sube = Pose {
        sube: v(0.0, 0.2, 0.1),
        cadera: v(0.0, 0.04, 0.1),
        giro_cadera: v(0.55, -0.1, 0.0),
        torso: v(0.6, -0.15, -0.1),
        mira: 0.7,
        puno: [v(0.28, 0.85, 0.24), v(0.0, 1.5, 0.72)],
        codo: [g.codo[0], v(-0.5, -1.0, 0.3)],
        pie: [v(0.16, 0.16, 0.18), v(-0.17, 0.3, -0.12)],
        planta: [Vec2::new(0.1, 0.4), Vec2::new(0.1, 0.9)],
        grande: [1.2, 2.0],
        ..g
    };
    let sube_alto = Pose { sube: v(0.0, 0.34, 0.12), puno: [v(0.3, 0.78, 0.18), v(-0.02, 1.72, 0.56)], grande: [1.2, 1.4], ..sube };

    // Ráfaga: jabs y cruzados alternos, cada vez más adelantados.
    let mut rafaga = vec![(0.0, Suave, g), (0.3, Suave, Pose { cadera: v(0.0, -0.14, -0.06), giro_cadera: v(-0.6, 0.15, 0.0), torso: v(-0.5, 0.25, 0.0), puno: [v(0.36, 0.95, 0.1), v(-0.38, 0.95, 0.0)], grande: [1.5, 1.5], ..g })];
    for i in 0..8 {
        let mut p = if i % 2 == 0 { jab } else { cruz };
        let lado = i % 2;
        // Cada puñetazo a un sitio distinto.
        p.puno[lado] += v([-0.1, 0.12, 0.08, -0.1][i / 2], [0.1, -0.12, 0.14, -0.04][(i + lado) % 4], 0.0);
        p.puno[1 - lado] = v(if lado == 0 { -0.28 } else { 0.28 }, 0.98, 0.2);
        p.pie = [v(0.17, TOBILLO, 0.26), v(-0.2, TOBILLO, -0.16)];
        p.planta = g.planta;
        rafaga.push((0.38 + i as f32 * 0.11, Golpe, p));
    }
    rafaga.extend([(1.24, Igual, cruz), (1.5, Suave, g)]);

    let voladora_carga = Pose { mira: 0.8, cadera: v(0.0, 0.0, 0.0), giro_cadera: v(0.3, 0.3, 0.0), pie: [v(0.16, 0.35, 0.05), v(-0.15, 0.5, 0.25)], planta: [Vec2::new(0.0, 0.9), Vec2::new(0.0, 0.2)], puno: [v(0.42, 0.9, 0.2), v(-0.42, 0.9, 0.0)], ..g };
    let voladora = Pose {
        giro_cadera: v(0.5, -0.55, 0.0),
        torso: v(0.1, -0.1, 0.0),
        pie: [v(0.16, 0.42, -0.02), v(-0.08, 0.56, 0.7)],
        planta: [Vec2::new(0.0, 1.0), Vec2::new(0.0, -1.0)],
        puno: [v(0.46, 0.85, 0.05), v(-0.4, 0.8, -0.2)],
        ..voladora_carga
    };

    let caida_carga = Pose {
        cadera: v(0.0, 0.0, 0.0),
        giro_cadera: v(-0.5, -0.1, 0.0),
        torso: v(-0.6, -0.25, 0.0),
        mira: 0.7,
        puno: [v(0.2, 0.75, 0.5), v(-0.52, 1.42, -0.12)],
        codo: [g.codo[0], v(-1.0, 0.0, -0.6)],
        pie: [v(0.17, 0.42, 0.1), v(-0.17, 0.32, -0.2)],
        planta: [Vec2::new(0.0, 0.3), Vec2::new(0.0, 1.0)],
        grande: [1.2, 1.7],
        ..g
    };
    let caida = Pose {
        cadera: v(0.0, -0.22, 0.0),
        giro_cadera: v(0.35, 0.6, 0.0),
        torso: v(0.5, 0.75, 0.0),
        mira: 0.5,
        puno: [v(0.52, 0.72, -0.2), v(-0.05, 0.14, 0.6)],
        codo: [v(1.0, 0.3, -0.5), v(-1.0, 0.2, 0.0)],
        pie: [v(0.2, TOBILLO, 0.28), v(-0.22, 0.2, -0.24)],
        planta: [Vec2::new(0.2, 0.0), Vec2::new(-0.2, 0.9)],
        grande: [1.2, 1.8],
        ..g
    };

    // Deslizamiento con los pies por delante y una mano en el suelo.
    let desliza = Pose {
        cadera: v(0.0, -0.24, -0.1),
        giro_cadera: v(-0.35, -0.7, 0.0),
        torso: v(-0.15, 0.1, -0.15),
        mira: 0.85,
        puno: [v(0.5, 0.82, 0.05), v(-0.42, 0.14, -0.42)],
        codo: [v(1.0, -0.3, -0.3), v(-0.5, 0.2, -1.0)],
        pie: [v(0.14, 0.13, 0.5), v(-0.16, 0.2, 0.22)],
        planta: [Vec2::new(0.0, -0.6), Vec2::new(-0.3, 0.0)],
        ..g
    };
    let desliza2 = Pose { puno: [v(0.52, 0.9, 0.0), v(-0.44, 0.14, -0.45)], cadera: v(0.0, -0.225, -0.1), ..desliza };
    let barre = Pose {
        vuelta: v(0.6, 0.0, 0.0),
        cadera: v(0.05, -0.2, 0.0),
        giro_cadera: v(0.0, 0.3, -0.1),
        torso: v(0.1, 0.45, -0.2),
        mira: 0.3,
        puno: [v(0.35, 0.16, 0.42), v(-0.45, 0.8, 0.0)],
        codo: [v(1.0, 0.2, 0.0), v(-1.0, 0.0, -0.3)],
        pie: [v(0.16, TOBILLO, 0.05), v(-0.78, 0.15, 0.05)],
        planta: [Vec2::new(0.0, 0.2), Vec2::new(-FRAC_PI_2, 0.0)],
        ..g
    };

    let bola = Pose {
        sube: v(0.0, 0.45, 0.0),
        cadera: v(0.0, 0.05, 0.0),
        giro_cadera: v(0.0, 0.5, 0.0),
        torso: v(0.0, 0.7, 0.0),
        mira: 0.0,
        puno: [v(0.24, 0.52, 0.42), v(-0.24, 0.52, 0.42)],
        pie: [v(0.16, 0.42, 0.26), v(-0.16, 0.42, 0.26)],
        planta: [Vec2::new(0.0, 0.5), Vec2::new(0.0, 0.5)],
        grande: [1.0, 1.0],
        ..g
    };
    let abre = Pose {
        vuelta: v(0.0, TAU, 0.0),
        cadera: v(0.0, 0.0, 0.0),
        giro_cadera: v(0.0, 0.1, 0.0),
        torso: v(0.0, 0.1, 0.0),
        mira: 0.8,
        puno: [v(0.62, 1.12, 0.1), v(-0.62, 1.12, 0.1)],
        pie: [v(0.17, 0.26, 0.12), v(-0.17, 0.2, -0.1)],
        planta: [Vec2::new(0.0, 0.5), Vec2::new(0.0, 0.7)],
        grande: [1.0, 1.0],
        ..g
    };
    // Volteretas: misma idea, distinto eje. Las del suelo suben para no hundir la cabeza.
    let estirada = Pose {
        sube: v(0.0, 0.6, 0.0),
        giro_cadera: v(0.0, -0.25, 0.0),
        torso: v(0.0, -0.45, 0.0),
        mira: 0.0,
        puno: [v(0.4, 1.5, -0.1), v(-0.4, 1.5, -0.1)],
        pie: [v(0.2, 0.18, -0.12), v(-0.2, 0.2, -0.05)],
        ..abre
    };
    let estrella = Pose {
        sube: v(0.0, 0.6, 0.0),
        mira: 0.0,
        giro_cadera: Vec3::ZERO,
        torso: Vec3::ZERO,
        puno: [v(0.58, 1.4, 0.05), v(-0.58, 1.4, 0.05)],
        pie: [v(0.4, 0.2, 0.0), v(-0.4, 0.2, 0.0)],
        ..abre
    };
    let voltea = |forma: Pose, eje: Vec3, dura: f32| {
        let inicio = Pose { sube: Vec3::ZERO, vuelta: Vec3::ZERO, ..abre };
        vec![
            (0.0, Suave, inicio),
            (dura * 0.2, Suave, Pose { vuelta: eje * 1.0, ..forma }),
            (dura * 0.7, Igual, Pose { vuelta: eje * 5.0, ..forma }),
            (dura, Frena, Pose { vuelta: eje * TAU, ..inicio }),
        ]
    };
    let cubre = Pose {
        cadera: v(0.0, -0.1, -0.03),
        torso: v(0.2, 0.3, 0.0),
        puno: [v(0.15, 1.24, 0.46), v(-0.13, 1.22, 0.45)],
        codo: [v(0.4, -1.0, 0.4), v(-0.4, -1.0, 0.4)],
        grande: [1.35, 1.35],
        ..g
    };
    let bota = |y: f32, lado: f32| Pose {
        cadera: v(lado * 0.02, y, 0.0),
        torso: g.torso + v(lado * 0.05, 0.0, 0.0),
        puno: [g.puno[0] + v(0.0, y * 0.5 + lado * 0.03, lado * 0.03), g.puno[1] + v(0.0, y * 0.5 - lado * 0.03, 0.0)],
        ..g
    };

    vec![
        ("Guardia", vec![(0.0, Suave, bota(-0.09, 1.0)), (0.25, Suave, bota(-0.03, 0.3)), (0.5, Suave, bota(-0.09, -1.0)), (0.75, Suave, bota(-0.03, -0.3)), (1.0, Suave, bota(-0.09, 1.0))]),
        ("Cubrirse", vec![(0.0, Suave, cubre), (0.5, Suave, Pose { cadera: v(0.0, -0.12, -0.03), ..cubre }), (1.0, Suave, cubre)]),
        ("Jab", vec![(0.0, Suave, g), (0.1, Suave, jab_carga), (0.17, Golpe, jab), (0.23, Igual, jab), (0.42, Suave, g)]),
        ("Cruzado", vec![(0.0, Suave, g), (0.12, Suave, cruz_carga), (0.2, Golpe, cruz), (0.27, Igual, cruz), (0.5, Suave, g)]),
        ("Gancho", vec![(0.0, Suave, g), (0.14, Suave, gancho_carga), (0.19, Golpe, gancho_paso), (0.23, Igual, gancho), (0.3, Frena, gancho_pasa), (0.54, Suave, g)]),
        ("Giratoria", vec![(0.0, Suave, g), (0.14, Suave, vuela_carga), (0.24, Golpe, vuela_recoge), (0.32, Igual, vuela), (0.46, Igual, vuela_pasa), (0.6, Frena, entera(Pose { cadera: v(0.0, -0.14, 0.0), ..g })), (0.78, Suave, entera(g))]),
        ("Ascendente", vec![(0.0, Suave, g), (0.24, Suave, sube_carga), (0.3, Igual, sube_carga), (0.38, Golpe, sube), (0.5, Frena, sube_alto), (0.68, Golpe, Pose { cadera: v(0.0, -0.14, 0.0), ..g }), (0.85, Suave, g)]),
        ("Rafaga", rafaga),
        ("Voladora", vec![(0.0, Suave, voladora_carga), (0.1, Suave, voladora_carga), (0.17, Golpe, voladora), (0.34, Igual, voladora), (0.5, Suave, voladora_carga)]),
        ("Martillazo", vec![(0.0, Suave, voladora_carga), (0.3, Suave, caida_carga), (0.4, Igual, caida_carga), (0.45, Golpe, caida), (0.62, Igual, caida), (0.9, Suave, g)]),
        ("Deslizar", vec![(0.0, Suave, Pose { cadera: v(0.0, -0.12, 0.0), ..g }), (0.1, Frena, desliza), (0.4, Suave, desliza2), (0.72, Suave, desliza)]),
        ("Barrida", vec![(0.0, Suave, desliza), (0.1, Suave, Pose { vuelta: v(-0.2, 0.0, 0.0), ..barre }), (0.2, Golpe, Pose { vuelta: v(FRAC_PI_2, 0.0, 0.0), ..barre }), (0.36, Igual, Pose { vuelta: v(4.4, 0.0, 0.0), ..barre }), (0.5, Frena, entera(Pose { cadera: v(0.0, -0.16, 0.0), ..g })), (0.66, Suave, entera(g))]),
        ("MortalAtras", voltea(bola, v(0.0, -1.0, 0.0), 0.48)),
        ("Flic", voltea(estirada, v(0.0, -1.0, 0.0), 0.4)),
        ("Rodar", voltea(bola, v(0.0, 1.0, 0.0), 0.4)),
        ("RuedaIzq", voltea(estrella, v(0.0, 0.0, -1.0), 0.42)),
        ("RuedaDer", voltea(estrella, v(0.0, 0.0, 1.0), 0.42)),
        ("Tirabuzon", voltea(estirada, v(1.0, 1.0, 0.0), 0.5)),
        ("Mortal", vec![(0.0, Suave, Pose { vuelta: Vec3::ZERO, ..abre }), (0.1, Suave, Pose { vuelta: v(0.0, 1.0, 0.0), ..bola }), (0.34, Igual, Pose { vuelta: v(0.0, 5.0, 0.0), ..bola }), (0.48, Frena, abre)]),
    ]
}

pub fn clips() -> Vec<(&'static str, AnimationClip)> {
    gestos().iter().map(|(n, c)| (*n, clip(c))).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Posición de la muñeca o el tobillo encadenando los huesos.
    fn extremo(t: &[Transform; 19], cadena: &[usize]) -> Vec3 {
        cadena.iter().fold(GlobalTransform::IDENTITY, |g, i| g * t[*i]).translation()
    }

    #[test]
    fn punos_y_pies_llegan_a_donde_se_pide() {
        for (nombre, claves) in gestos() {
            assert!(claves.windows(2).all(|c| c[0].0 < c[1].0), "{nombre}: claves desordenadas");
            for (i, (_, _, p)) in claves.iter().enumerate() {
                let t = resolver(p);
                assert!(t.iter().all(|t| t.is_finite()), "{nombre} {i}");
                let raiz = t[0];
                for lado in 0..2 {
                    let (b, l) = (5 + lado * 4, 13 + lado * 3);
                    let mano = extremo(&t, &[0, 1, 2, 3, b, b + 1, b + 2]).distance(raiz.transform_point(p.puno[lado]));
                    let pie = extremo(&t, &[0, 1, l, l + 1, l + 2]).distance(raiz.transform_point(p.pie[lado]));
                    // Lo que no alcance ni estirado, que sea poco.
                    assert!(mano < 0.16 && pie < 0.16, "{nombre} {i} lado {lado}: mano a {mano:.2}, pie a {pie:.2}");
                }
            }
        }
    }

    #[test]
    fn las_rutas_siguen_el_esqueleto() {
        assert_eq!(ruta("chest"), ["Rig", "root", "hips", "spine", "chest"]);
        assert_eq!(ruta("spine"), ["Rig", "root", "hips", "spine"]);
        assert_eq!(ruta("hand.r"), ["Rig", "root", "hips", "spine", "chest", "upperarm.r", "lowerarm.r", "wrist.r", "hand.r"]);
        assert_eq!(ruta("foot.l"), ["Rig", "root", "hips", "upperleg.l", "lowerleg.l", "foot.l"]);
    }
}

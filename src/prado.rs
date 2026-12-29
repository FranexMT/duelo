//! Hierba densa con viento, detalle del suelo y luz de cada zona del valle. Solo dibuja.
//! Las briznas van en mallas por parcelas: de cerca, todas; de lejos, pocas y anchas.
use crate::{
    azar::Azar,
    bosque::{al_camino, reparto, ruido, tono},
    camara::Camara,
    escenario::Luna,
    mundo::*,
    partida::{Jugador, Modo, Partida},
};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::VisibilityRange,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat},
    shader::ShaderRef,
    tasks::ComputeTaskPool,
};

#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
pub struct Viento {
    /// Dónde está el héroe y, en `w`, los segundos transcurridos.
    #[uniform(100)]
    heroe: Vec4,
}

impl MaterialExtension for Viento {
    fn vertex_shader() -> ShaderRef {
        "sombreadores/hierba.wgsl".into()
    }
    /// Se dibuja una sola vez: repetirla para la profundidad cuesta más de lo que ahorra.
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct Detalle {
    #[texture(100)]
    #[sampler(101)]
    textura: Handle<Image>,
}

impl MaterialExtension for Detalle {
    fn fragment_shader() -> ShaderRef {
        "sombreadores/terreno.wgsl".into()
    }
}

/// Sombra con huecos para las copas de los árboles.
#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct Huecos {}

impl MaterialExtension for Huecos {
    fn prepass_fragment_shader() -> ShaderRef {
        "sombreadores/copa.wgsl".into()
    }
}

pub type Copa = ExtendedMaterial<StandardMaterial, Huecos>;
pub type Hierba = ExtendedMaterial<StandardMaterial, Viento>;
pub type Terreno = ExtendedMaterial<StandardMaterial, Detalle>;

#[derive(Resource)]
pub struct Prado {
    hierba: Handle<Hierba>,
    pub suelo: Handle<Terreno>,
}

pub struct PradoPlugin;

impl Plugin for PradoPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((MaterialPlugin::<Hierba>::default(), MaterialPlugin::<Terreno>::default(), MaterialPlugin::<Copa>::default()))
            .add_systems(Startup, preparar)
            .add_systems(Update, (soplar, alumbrar).after(crate::partida::Simulacion).run_if(en_el_valle));
    }
}

fn en_el_valle(p: Res<Partida>) -> bool {
    p.modo == Modo::Mundo
}

fn preparar(mut commands: Commands, mut hierbas: ResMut<Assets<Hierba>>, mut suelos: ResMut<Assets<Terreno>>, mut imagenes: ResMut<Assets<Image>>) {
    commands.insert_resource(Prado {
        hierba: hierbas.add(Hierba {
            base: StandardMaterial { perceptual_roughness: 0.85, reflectance: 0.15, cull_mode: None, ..default() },
            extension: Viento::default(),
        }),
        suelo: suelos.add(Terreno {
            base: StandardMaterial { perceptual_roughness: 0.96, reflectance: 0.12, ..default() },
            extension: Detalle { textura: imagenes.add(pinceladas()) },
        }),
    });
}

fn soplar(time: Res<Time>, prado: Res<Prado>, mut hierbas: ResMut<Assets<Hierba>>, heroe: Query<&Transform, With<Jugador>>) {
    let Ok(tf) = heroe.single() else { return };
    if let Some(m) = hierbas.get_mut(&prado.hierba) {
        // El tiempo da la vuelta para no perder precisión en partidas largas.
        m.extension.heroe = tf.translation.extend(time.elapsed_secs_wrapped());
    }
}

fn escalon(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// Lo que distingue a cada zona, en el orden de `Zona`.
struct Clima {
    /// Parte del prado con hierba, de 0 a 1.
    hierba: f32,
    alto: f32,
    /// Color de las puntas y cuánto pesa sobre el del suelo.
    punta: ([f32; 3], f32),
    /// Tierra en vez de verde bajo la hierba.
    arido: f32,
    ambiente: ([f32; 3], f32),
    sol: ([f32; 3], f32),
    /// Color de la bruma y entre qué distancias crece.
    bruma: ([f32; 3], f32, f32),
}

const CLIMAS: [Clima; 5] = [
    // Pradera
    Clima { hierba: 1.0, alto: 1.0, punta: ([0.72, 0.80, 0.34], 0.2), arido: 0., ambiente: ([0.62, 0.75, 1.0], 900.), sol: ([1.0, 0.90, 0.72], 27000.), bruma: ([0.62, 0.70, 0.77], 28., 260.) },
    // Pinar
    Clima { hierba: 1.0, alto: 1.0, punta: ([0.62, 0.74, 0.30], 0.12), arido: 0., ambiente: ([0.56, 0.72, 1.0], 780.), sol: ([1.0, 0.86, 0.66], 28000.), bruma: ([0.55, 0.66, 0.74], 32., 270.) },
    // Cantera: matas secas entre la arena
    Clima { hierba: 0.3, alto: 1.05, punta: ([0.84, 0.70, 0.40], 0.6), arido: 1., ambiente: ([0.66, 0.74, 1.0], 860.), sol: ([1.0, 0.87, 0.68], 25000.), bruma: ([0.78, 0.70, 0.62], 28., 240.) },
    // Ermita: hierba dorada
    Clima { hierba: 1.0, alto: 1.15, punta: ([0.96, 0.70, 0.26], 0.6), arido: 0., ambiente: ([0.66, 0.70, 1.0], 820.), sol: ([1.0, 0.82, 0.58], 27000.), bruma: ([0.74, 0.67, 0.63], 28., 250.) },
    // Trono: hierba mustia y ceniza
    Clima { hierba: 0.45, alto: 0.85, punta: ([0.60, 0.53, 0.64], 0.6), arido: 0.8, ambiente: ([0.56, 0.56, 0.95], 680.), sol: ([1.0, 0.74, 0.62], 19000.), bruma: ([0.46, 0.42, 0.56], 18., 190.) },
];

/// Mezcla un dato de los climas según lo que haya de cada zona.
fn segun(zonas: &[f32; 5], dato: impl Fn(&Clima) -> f32) -> f32 {
    CLIMAS.iter().zip(zonas).map(|(c, k)| dato(c) * k).sum()
}

fn tinte(zonas: &[f32; 5], dato: impl Fn(&Clima) -> [f32; 3]) -> Vec3 {
    CLIMAS.iter().zip(zonas).map(|(c, &k)| Vec3::from(dato(c)) * k).sum()
}

/// Cuánta tierra se ve en vez de hierba.
pub fn aridez(p: Vec3) -> f32 {
    segun(&reparto(p), |c| c.arido)
}

/// La luz sigue a la zona donde está el héroe, sin saltos al cruzar la frontera.
fn alumbrar(
    time: Res<Time>,
    heroe: Query<&Transform, With<Jugador>>,
    // Zonas que alumbran ahora y dónde estaba el héroe.
    mut va: Local<([f32; 5], Vec3)>,
    mut ambiente: ResMut<GlobalAmbientLight>,
    mut sol: Single<&mut DirectionalLight, With<Luna>>,
    mut nieblas: Query<&mut DistanceFog, With<Camara>>,
) {
    let Ok(tf) = heroe.single() else { return };
    let (zonas, antes) = &mut *va;
    // Al entrar en el valle, o si aparece en otro sitio, cambia de golpe.
    let de_golpe = zonas.iter().sum::<f32>() < 0.5 || antes.distance(tf.translation) > 6.;
    *antes = tf.translation;
    let k = if de_golpe { 1. } else { 1. - (-1.1 * time.delta_secs()).exp() };
    for (z, meta) in zonas.iter_mut().zip(reparto(tf.translation)) {
        *z += (meta - *z) * k;
    }
    let color = |c: Vec3| Color::srgb(c.x, c.y, c.z);
    ambiente.color = color(tinte(zonas, |c| c.ambiente.0));
    ambiente.brightness = segun(zonas, |c| c.ambiente.1);
    sol.color = color(tinte(zonas, |c| c.sol.0));
    sol.illuminance = segun(zonas, |c| c.sol.1);
    for mut n in &mut nieblas {
        n.color = color(tinte(zonas, |c| c.bruma.0));
        n.falloff = FogFalloff::Linear { start: segun(zonas, |c| c.bruma.1), end: segun(zonas, |c| c.bruma.2) };
    }
}

/// Lado de cada parcela, en metros.
const PARCELA: f32 = 8.;
/// Briznas por metro cuadrado, de cerca y de lejos.
const ESPESURA: [f32; 2] = [30., 9.];
/// Hasta dónde llega cada malla, con el tramo en que se funde con la siguiente.
const CERCA: std::ops::Range<f32> = 19.0..24.0;
const LEJOS: std::ops::Range<f32> = 48.0..58.0;

/// Cuánta hierba cabe en un sitio: nada en caminos, altares, ecos y el cruce.
fn espesor(p: Vec3, zonas: &[f32; 5]) -> f32 {
    let altar = SITIOS.iter().map(|s| p.distance(s.1)).fold(f32::MAX, f32::min);
    let eco = ECOS.iter().map(|e| p.distance(*e)).fold(f32::MAX, f32::min);
    let libre = ((al_camino(p) - 1.7) / 1.5).min((altar - 10.) / 2.5).min(eco - 2.2).min((p.length() - 5.5) / 2.);
    if libre <= 0. {
        return 0.;
    }
    // Donde hay poca, crece a corros con claros entre medias.
    let r = ruido(p.x + 31., p.z, 4.5);
    let corro = ((r - (1. - segun(zonas, |c| c.hierba)) * 0.85) / 0.2).clamp(0., 1.);
    escalon(libre) * corro * (0.45 + 0.9 * r).min(1.)
}

/// Planta el valle. `obs` son los troncos y rocas: ahí no crece.
pub fn sembrar(r: &mut ChildSpawnerCommands, prado: &Prado, meshes: &mut Assets<Mesh>, obs: &[(f32, f32, f32)], ligera: bool) {
    let lado = (LIMITE / PARCELA).ceil() as i32;
    // En calidad baja solo la malla ligera, también de cerca.
    let niveles = if ligera { 1..2 } else { 0..2 };
    let pedidas = (-lado..lado).flat_map(|i| (-lado..lado).map(move |j| (i, j))).flat_map(|c| niveles.clone().map(move |n| (c, n)));
    // Son cientos de miles de briznas: se reparten entre los núcleos.
    let mallas = ComputeTaskPool::get_or_init(Default::default).scope(|s| {
        for ((i, j), nivel) in pedidas {
            s.spawn(async move {
                let centro = Vec3::new((i as f32 + 0.5) * PARCELA, -0.02, (j as f32 + 0.5) * PARCELA);
                let cerca: Vec<_> = obs.iter().copied().filter(|o| Vec2::new(o.0 - centro.x, o.1 - centro.z).length() < PARCELA + o.2).collect();
                let hueco = |p: Vec3| p.x.abs().max(p.z.abs()) < LIMITE && !cerca.iter().any(|o| Vec2::new(p.x - o.0, p.z - o.1).length() < o.2 * 0.8);
                let mut azar = Azar::new((4711 + (i + 64) * 1000 + (j + 64) * 2 + nivel as i32) as u32);
                parcela(&mut azar, centro, nivel, hueco).map(|m| (centro, nivel, m))
            });
        }
    });
    for (centro, nivel, m) in mallas.into_iter().flatten() {
        let desde = if ligera || nivel == 0 { 0.0..0.0 } else { CERCA };
        let hasta = if nivel == 0 { CERCA } else { LEJOS };
        r.spawn((
            Mesh3d(meshes.add(m)),
            MeshMaterial3d(prado.hierba.clone()),
            Transform::from_translation(centro),
            VisibilityRange { start_margin: desde, end_margin: hasta, use_aabb: false },
            NotShadowCaster,
        ));
    }
}

fn parcela(azar: &mut Azar, centro: Vec3, nivel: usize, hueco: impl Fn(Vec3) -> bool) -> Option<Mesh> {
    let (mut pos, mut normales, mut uvs, mut colores, mut indices) = (vec![], vec![], vec![], vec![], vec![]);
    for _ in 0..(ESPESURA[nivel] * PARCELA * PARCELA) as usize {
        let local = Vec3::new(azar.rango(-0.5, 0.5), 0., azar.rango(-0.5, 0.5)) * PARCELA;
        let p = (centro + local).with_y(0.);
        let zonas = reparto(p);
        let e = espesor(p, &zonas);
        if azar.unidad() > e || !hueco(p) {
            continue;
        }
        // Junto a los claros es más baja: el borde no parece cortado.
        let alto = azar.rango(0.20, 0.42) * (0.45 + 0.55 * e) * (0.75 + 0.5 * ruido(p.x, p.z + 40., 7.)) * segun(&zonas, |c| c.alto);
        let ancho = azar.rango(0.028, 0.045) * [1., 1.9][nivel];
        let a = azar.rango(0., std::f32::consts::TAU);
        let (lado, frente) = (Vec3::new(a.cos(), 0., a.sin()), Vec3::new(-a.sin(), 0., a.cos()));
        let cae = frente * alto * azar.rango(0.1, 0.5);
        let normal = (Vec3::Y + frente * 0.25 + lado * azar.rango(-0.15, 0.15)).normalize().to_array();
        // La raíz toma el color del suelo en sombra y la punta, el del sol.
        let base = tono(p);
        let seca = ruido(p.x, p.z, 9.) * 0.35 + azar.rango(0., 0.15);
        let punta = (base * 1.35).lerp(tinte(&zonas, |c| c.punta.0), (seca + segun(&zonas, |c| c.punta.1)).min(1.));
        let color = |k: f32| {
            let c = (base * 0.62).lerp(punta, k);
            Color::srgb(c.x, c.y, c.z).to_linear().to_f32_array()
        };
        let fase = azar.unidad();
        let n = pos.len() as u32;
        let mut pon = |q: Vec3, k: f32| {
            pos.push(q);
            normales.push(normal);
            uvs.push([fase, k]);
            colores.push(color(k));
        };
        pon(local - lado * ancho, 0.);
        pon(local + lado * ancho, 0.);
        if nivel == 0 {
            let medio = local + Vec3::Y * alto * 0.55 + cae * 0.35;
            pon(medio - lado * ancho * 0.75, 0.55);
            pon(medio + lado * ancho * 0.75, 0.55);
            indices.extend([n, n + 1, n + 2, n + 1, n + 3, n + 2, n + 2, n + 3, n + 4]);
        } else {
            indices.extend([n, n + 1, n + 2]);
        }
        pon(local + Vec3::Y * alto + cae, 1.);
    }
    (!pos.is_empty()).then(|| {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normales)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colores)
            .with_inserted_indices(Indices::U32(indices))
    })
}

/// Detalle del suelo que se repite sin costuras: en rojo, hierba a pinceladas; en
/// verde, tierra con guijarros. El valor medio es la mitad: no aclara ni oscurece.
fn pinceladas() -> Image {
    const N: usize = 512;
    let mut capas = [vec![0.5f32; N * N], vec![0.5f32; N * N]];
    let mut azar = Azar::new(99);
    // Manchas alargadas de borde blando, dando la vuelta por los lados.
    let mut mancha = |capa: &mut Vec<f32>, largo: f32, ancho: f32, a: f32, valor: f32, dura: f32, sombra: bool| {
        let (cx, cy) = (azar.rango(0., N as f32), azar.rango(0., N as f32));
        let (s, c) = a.sin_cos();
        let r = largo.max(ancho).ceil() as i32 + 2;
        for (dx, dy) in (-r..=r).flat_map(|y| (-r..=r).map(move |x| (x, y))) {
            let (x, y) = (dx as f32, dy as f32);
            let (u, v) = ((x * c + y * s) / largo, (y * c - x * s) / ancho);
            let d = (u * u + v * v).sqrt();
            if d >= 1. {
                continue;
            }
            let i = (cy as i32 + dy).rem_euclid(N as i32) as usize * N + (cx as i32 + dx).rem_euclid(N as i32) as usize;
            // Los guijarros tienen un lado al sol y otro en sombra.
            let luz = if sombra { valor - (x + y) / r as f32 * 0.22 } else { valor };
            let k = ((1. - d) * dura).min(1.);
            capa[i] = capa[i] * (1. - k) + luz * k;
        }
    };
    let mut dado = Azar::new(7);
    for i in 0..5200 {
        let a = 1.57 + dado.rango(-0.5, 0.5);
        let grande = if i < 900 { 2.2 } else { 1. };
        mancha(&mut capas[0], dado.rango(7., 15.) * grande, dado.rango(1.6, 3.4) * grande, a, dado.rango(0.22, 0.78), 1.6, false);
    }
    for _ in 0..1400 {
        let t = dado.rango(8., 26.);
        mancha(&mut capas[1], t, t * dado.rango(0.6, 1.), dado.rango(0., 3.), dado.rango(0.40, 0.58), 1.2, false);
    }
    for _ in 0..230 {
        let t = dado.rango(2.5, 7.);
        mancha(&mut capas[1], t, t * dado.rango(0.6, 0.95), dado.rango(0., 3.), dado.rango(0.50, 0.85), 5., true);
    }
    for c in &mut capas {
        let media = c.iter().sum::<f32>() / c.len() as f32;
        c.iter_mut().for_each(|x| *x += 0.5 - media);
    }
    // Versiones reducidas: sin ellas el suelo hierve a lo lejos.
    let (mut datos, mut lado, mut niveles) = (Vec::new(), N, 0);
    loop {
        for (hierba, tierra) in capas[0].iter().zip(&capas[1]) {
            datos.extend([*hierba, *tierra, 0., 1.].map(|x| (x.clamp(0., 1.) * 255.) as u8));
        }
        niveles += 1;
        if lado == 1 {
            break;
        }
        let mitad = lado / 2;
        for c in &mut capas {
            *c = (0..mitad * mitad)
                .map(|i| {
                    let (x, y) = (i % mitad * 2, i / mitad * 2);
                    (c[y * lado + x] + c[y * lado + x + 1] + c[(y + 1) * lado + x] + c[(y + 1) * lado + x + 1]) / 4.
                })
                .collect();
        }
        lado = mitad;
    }
    let tam = Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 };
    let mut img = Image::new_uninit(tam, TextureDimension::D2, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
    img.texture_descriptor.mip_level_count = niveles;
    img.data = Some(datos);
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 4,
        ..default()
    });
    img
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::bosque::Zona;

    fn hay(p: Vec3) -> f32 {
        espesor(p, &reparto(p))
    }

    #[test]
    fn la_hierba_no_tapa_donde_se_pelea() {
        for (_, s) in SITIOS {
            for i in 0..32 {
                let p = s + crate::actor::direccion(i as f32 * 0.196) * 9.5;
                assert_eq!(hay(p), 0., "en el altar {p}");
            }
            for k in 0..60 {
                assert_eq!(hay(s * (k as f32 / 60.)), 0., "en el camino");
            }
        }
    }

    #[test]
    fn cada_zona_tiene_su_espesura() {
        let (mut suma, mut n) = ([0f32; 5], [0f32; 5]);
        for (i, j) in (-70..70).flat_map(|i| (-70..70).map(move |j| (i, j))) {
            let p = Vec3::new(i as f32, 0., j as f32);
            let z = Zona::de(p) as usize;
            suma[z] += hay(p);
            n[z] += 1.;
        }
        let media = |z: Zona| suma[z as usize] / n[z as usize];
        assert!([Zona::Pradera, Zona::Pinar, Zona::Ermita].into_iter().all(|z| media(z) > 0.35), "{suma:?} {n:?}");
        assert!((0.02..0.25).contains(&media(Zona::Cantera)), "{}", media(Zona::Cantera));
        assert!((0.02..0.35).contains(&media(Zona::Trono)), "{}", media(Zona::Trono));
    }

    #[test]
    fn el_detalle_no_cambia_el_brillo_medio_del_suelo() {
        let img = pinceladas();
        let d = img.data.unwrap();
        // El último nivel es un solo punto: la media de todo.
        let fin = &d[d.len() - 4..];
        assert!(fin[..2].iter().all(|x| (120..=136).contains(x)), "{fin:?}");
        assert_eq!(img.texture_descriptor.mip_level_count, 10);
    }
}

use crate::datos::HEROES;
use crate::partida::{Pantalla, Partida};
use bevy::{
    prelude::*,
    render::view::window::screenshot::{Screenshot, ScreenshotCaptured},
};
use std::{
    net::{Ipv4Addr, UdpSocket},
    sync::{Arc, Condvar, Mutex},
    time::{Duration, Instant},
};
use tiny_http::{Header, Method, Response, Server};

pub struct NavegadorPlugin;
#[derive(Resource, Default)]
pub struct Mando(pub ButtonInput<KeyCode>, pub bool);
#[derive(Default)]
struct Datos {
    cliente: String,
    eligiendo: bool,
    ronda: u64,
    j1: usize,
    j2: usize,
    listo: bool,
    resultado: &'static str,
    puntos: [u32; 2],
    ultimo: Option<Instant>,
    pulsado: u16,
    pendiente: u16,
    imagen: Arc<Vec<u8>>,
    numero: u64,
    jugando: bool,
    en_vuelo: u8,
    solicitado: u64,
    canal: u64,
    visto: u64,
    audio: Vec<u8>,
    /// Cuadro y posición de la música cuando se dibujó.
    relojes: std::collections::VecDeque<(u64, f64)>,
}
impl Datos {
    fn reciente(&self, ms: u64) -> bool {
        self.ultimo
            .is_some_and(|t| t.elapsed() < Duration::from_millis(ms))
    }
}
#[derive(Resource, Clone, Default)]
pub(crate) struct Sala(Arc<Mutex<Datos>>, Arc<Condvar>);
#[derive(Resource)]
struct Enlace(String);

impl Sala {
    pub(crate) fn seleccionar(&self, j1: usize, j2: usize) -> Option<(usize, bool)> {
        let mut d = self.0.lock().unwrap();
        d.j1 = j1;
        if !d.reciente(3000) {
            d.j2 = j2;
            d.listo = false;
            return None;
        }
        Some((d.j2, d.listo && d.reciente(900)))
    }
    pub(crate) fn puntos(&self) -> [u32; 2] {
        self.0.lock().unwrap().puntos
    }
}
impl Datos {
    fn elegir(&mut self, ronda: &str, heroe: &str, listo: &str) {
        if self.eligiendo
            && ronda.parse().ok() == Some(self.ronda)
            && let Ok(j) = heroe.parse::<usize>()
            && j < HEROES.len()
        {
            self.j2 = j;
            self.listo = listo == "1";
        }
    }
    fn ficha_sala(&self) -> Vec<u8> {
        let lista=HEROES.map(|h|{let f=h.ficha();serde_json::json!({"nombre":f.nombre,"arma":f.arma,"vida":f.vida,"vel":f.velocidad,"fuerte":f.nombre_fuerte,"especial":f.nombre_especial,"lema":f.lema})});
        serde_json::to_vec(&serde_json::json!({"heroes":lista,"j1":self.j1,"j2":self.j2,"listo":self.listo,"ronda":self.ronda,"resultado":self.resultado,"puntos":self.puntos})).unwrap()
    }
}
fn direccion() -> Option<Ipv4Addr> {
    let ip = if let Ok(s) = std::env::var("DUELO_IP") {
        s.parse().ok()?
    } else {
        let s = UdpSocket::bind("0.0.0.0:0").ok()?;
        s.connect("192.0.2.1:80").ok()?;
        s.local_addr().ok()?.ip().to_string().parse().ok()?
    };
    let ip: Ipv4Addr = ip;
    (ip.is_private() || ip.is_loopback()).then_some(ip)
}
impl Plugin for NavegadorPlugin {
    fn build(&self, app: &mut App) {
        if !std::env::args_os().any(|a| a == "--web") {
            return;
        }
        let Some(ip) = direccion() else {
            eprintln!("Indica tu IP local con DUELO_IP");
            return;
        };
        let puerto = std::env::var("DUELO_PUERTO")
            .ok()
            .and_then(|s| s.parse::<u16>().ok())
            .filter(|p| *p >= 1024)
            .unwrap_or(8787);
        let host = format!("{ip}:{puerto}");
        let Ok(server) = Server::http(&host) else {
            eprintln!("No se pudo abrir {host}");
            return;
        };
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).unwrap();
        let clave = format!("{:032x}", u128::from_le_bytes(bytes));
        let url = format!("http://{host}/#{clave}");
        println!("Invitación J2 {url}");
        let sala = Sala::default();
        let server = Arc::new(server);
        for _ in 0..4 {
            let (s, d, h, k) = (server.clone(), sala.clone(), host.clone(), clave.clone());
            std::thread::spawn(move || servir(s, d, h, k));
        }
        let audio = sala.clone();
        std::thread::spawn(move || sonido(audio));
        app.insert_resource(sala)
            .add_systems(Startup, crear_vista)
            .add_systems(PostUpdate, separar.before(bevy::ui::UiSystems::Propagate))
            .insert_resource(Enlace(url))
            .init_resource::<Mando>()
            .add_systems(OnEnter(Pantalla::Menu), qr)
            .add_systems(PreUpdate, (leer, retrasar).chain())
            .add_systems(Last, capturar);
    }
}
// Un solo flujo HTTP. Cada bloque lleva longitud y número de cuadro en big endian.
// El mando confirma la recepción para limitar la cola incluso en una WiFi lenta.
fn transmitir(r: tiny_http::Request, s: &Sala, canal: u64) -> std::io::Result<()> {
    use std::io::Write;
    let mut out = r.into_writer();
    out.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nCache-Control: no-store\r\nTransfer-Encoding: chunked\r\nX-Content-Type-Options: nosniff\r\n\r\n")?;
    let mut paquete = Vec::with_capacity(65536);
    let mut enviados = std::collections::VecDeque::new();
    let mut ultimo = 0;
    let mut avance = Instant::now();
    loop {
        let d = s.0.lock().unwrap();
        if d.canal != canal
            || !d.jugando
            || !d.reciente(500)
            || avance.elapsed() > Duration::from_secs(2)
        {
            break;
        }
        while enviados.front().is_some_and(|n| *n <= d.visto) {
            enviados.pop_front();
        }
        if d.numero == ultimo || d.imagen.is_empty() || enviados.len() >= 4 {
            drop(s.1.wait_timeout(d, Duration::from_millis(50)).unwrap());
            continue;
        }
        ultimo = d.numero;
        let img = d.imagen.clone();
        drop(d);
        enviados.push_back(ultimo);
        avance = Instant::now();
        paquete.clear();
        write!(paquete, "{:x}\r\n", img.len() + 8)?;
        paquete.write_all(&(img.len() as u32).to_be_bytes())?;
        paquete.write_all(&(ultimo as u32).to_be_bytes())?;
        paquete.write_all(&img)?;
        paquete.write_all(b"\r\n")?;
        out.write_all(&paquete)?;
        out.flush()?;
    }
    out.write_all(b"0\r\n\r\n")?;
    out.flush()
}
fn servir(server: Arc<Server>, sala: Sala, host: String, clave: String) {
    let origen = format!("http://{host}");
    for r in server.incoming_requests() {
        let campo = |n: &'static str| {
            r.headers()
                .iter()
                .find(|h| h.field.equiv(n))
                .map(|h| h.value.as_str())
                .unwrap_or("")
        };
        let mut tipo = "text/plain";

        let mut data = Arc::new(Vec::new());
        let cliente = campo("X-Cliente");
        let estado = if campo("Host") != host || r.url() != "/" {
            404
        } else if r.method() == &Method::Get {
            tipo = "text/html; charset=utf-8";
            data = Arc::new(include_bytes!("mando.html").to_vec());
            200
        } else if r.method() != &Method::Post
            || campo("Origin") != origen
            || campo("X-Clave") != clave
            || cliente.is_empty()
            || cliente.len() > 64
        {
            403
        } else if let Ok(mask) = campo("X-Mando").parse::<u16>() {
            let mut d = sala.0.lock().unwrap();
            if d.cliente != cliente && d.reciente(3000) {
                409
            } else if campo("X-Canal") == "video" {
                if !d.jugando || d.cliente != cliente || !d.reciente(500) {
                    202
                } else {
                    d.canal += 1;
                    let canal = d.canal;
                    d.visto = 0;
                    drop(d);
                    let _ = transmitir(r, &sala, canal);
                    continue;
                }
            } else {
                if let Ok(n) = campo("X-Frame").parse::<u64>() {
                    d.visto = n.min(d.numero);
                    sala.1.notify_all();
                }
                if !d.reciente(400) {
                    d.pendiente = 0;
                    d.audio.clear();
                }
                if d.cliente != cliente || !d.reciente(3000) {
                    d.listo = false;
                    d.ronda += 1;
                }
                d.cliente = cliente.into();
                d.ultimo = Some(Instant::now());
                if d.jugando {
                    d.pulsado = mask;
                    d.pendiente |= mask;
                    tipo = "application/octet-stream";
                    data = Arc::new(std::mem::take(&mut d.audio));
                    200
                } else {
                    if d.eligiendo {
                        d.elegir(campo("X-Ronda"), campo("X-Heroe"), campo("X-Listo"));
                        tipo = "application/json";
                        data = Arc::new(d.ficha_sala());
                    }
                    202
                }
            }
        } else {
            400
        };
        let mut resp = Response::from_data((*data).clone()).with_status_code(estado);
        for (n, v) in [
            ("Content-Type", tipo),
            ("Cache-Control", "no-store"),
            ("X-Frame-Options", "DENY"),
        ] {
            resp.add_header(Header::from_bytes(n, v).unwrap());
        }
        let _ = r.respond(resp);
    }
}
fn leer(s: Res<Sala>, mut m: ResMut<Mando>) {
    use KeyCode::*;
    let mut d = s.0.lock().unwrap();
    m.0.clear();
    m.1 = d.reciente(400) && d.jugando;
    let mask = if m.1 { d.pulsado | d.pendiente } else { 0 };
    d.pendiente = 0;
    for (i, k) in [
        ArrowLeft, ArrowRight, ArrowUp, ArrowDown, KeyJ, KeyK, KeyL, KeyU, KeyI, KeyO, ShiftRight,
        KeyP, KeyH, Digit8, Digit9, Digit0,
    ]
    .into_iter()
    .enumerate()
    {
        if mask & (1 << i) != 0 {
            m.0.press(k)
        } else {
            m.0.release(k)
        }
    }
}
/// J2 pulsa sobre un cuadro que ya pasó: se le juzga por el que tenía delante.
fn retrasar(s: Res<Sala>, m: Res<Mando>, c: Res<crate::compas::Compas>, mut q: Query<(&mut crate::compas::Oido, &crate::partida::De)>) {
    let mut d = s.0.lock().unwrap();
    while d.relojes.len() > 1 && d.relojes[1].0 <= d.visto {
        d.relojes.pop_front();
    }
    let visto = d.relojes.front().filter(|r| m.1 && r.0 <= d.visto).map(|r| r.1);
    // Más de medio segundo es un corte, no el retraso normal del video.
    let tope = (0.5 / c.periodo) as f64;
    for (mut o, de) in &mut q {
        o.retraso = visto.filter(|_| de.0 == 1).map_or(0.0, |v| (c.pos - v).clamp(0.0, tope));
    }
}
#[derive(Component)]
pub(crate) struct Panel;
#[derive(Resource)]
pub(crate) struct Vista(Entity, bevy::camera::RenderTarget);
fn crear_vista(mut c: Commands, mut imgs: ResMut<Assets<Image>>) {
    use bevy::{
        camera::{ImageRenderTarget, RenderTarget},
        render::render_resource::TextureFormat,
    };
    let img = imgs.add(Image::new_target_texture(
        640,
        360,
        TextureFormat::Rgba8UnormSrgb,
        None,
    ));
    let target = RenderTarget::Image(ImageRenderTarget {
        handle: img,
        scale_factor: 0.5,
    });
    let e = c
        .spawn((
            Camera2d,
            Msaa::Off,
            Camera {
                order: 2,
                is_active: false,
                ..default()
            },
            target.clone(),
        ))
        .id();
    c.insert_resource(Vista(e, target));
}
fn separar(
    mut c: Commands,
    v: Res<Vista>,
    p: Res<Partida>,
    mut cameras: Query<&mut Camera>,
    mut nodes: Query<
        (
            Entity,
            &crate::partida::De,
            &mut Node,
            Option<&UiTargetCamera>,
        ),
        Or<(With<crate::lienzo::Mitad>, With<Panel>)>,
    >,
) {
    let dos = p.mitades();
    let mut cam = cameras.get_mut(v.0).unwrap();
    if cam.is_active != dos {
        cam.is_active = dos;
    }
    for (e, de, mut node, target) in &mut nodes {
        if dos && (node.width != percent(100) || node.left != px(0)) {
            node.left = px(0);
            node.width = percent(100);
        }
        if dos && de.0 == 1 && target.is_none() {
            c.entity(e).insert(UiTargetCamera(v.0));
        } else if !dos && target.is_some() {
            c.entity(e).remove::<UiTargetCamera>();
        }
    }
}
fn capturar(
    vista: Res<Vista>,
    mut c: Commands,
    s: Res<Sala>,
    p: Res<Partida>,
    pantalla: Res<State<Pantalla>>,
    compas: Res<crate::compas::Compas>,
    mut t: Local<Option<Instant>>,
) {
    let mut d = s.0.lock().unwrap();
    let fin = *pantalla.get() == Pantalla::Fin && p.mitades() && p.versus();
    let menu = *pantalla.get() == Pantalla::Menu;
    if (menu || fin) && !d.eligiendo {
        d.ronda += 1;
        d.listo = false;
        if menu {
            d.puntos = [0; 2];
        }
        d.resultado = if !fin {
            ""
        } else if p.empate {
            "Empate"
        } else if p.victoria {
            d.puntos[0] += 1;
            "Gana J1"
        } else {
            d.puntos[1] += 1;
            "Gana J2"
        };
    }
    d.eligiendo = menu || fin;
    d.jugando = *pantalla.get() == Pantalla::Juego && p.mitades();
    if !d.jugando || !d.reciente(500) {
        d.imagen = Arc::default();
        d.relojes.clear();
        d.pulsado = 0;
        d.pendiente = 0;
        return;
    }
    let ahora = Instant::now();
    let paso = Duration::from_secs_f64(1.0 / 90.0);
    if d.en_vuelo >= 4 || t.is_some_and(|i| ahora < i) {
        return;
    }
    *t = Some(t.map_or(ahora + paso, |i| (i + paso).max(ahora)));
    d.en_vuelo += 1;
    d.solicitado += 1;
    let numero = d.solicitado;
    d.relojes.push_back((numero, compas.pos));
    if d.relojes.len() > 240 {
        d.relojes.pop_front();
    }
    c.spawn(Screenshot(vista.1.clone()))
        .observe(move |f: On<ScreenshotCaptured>, s: Res<Sala>| enviar(f, s, numero));
}
fn enviar(f: On<ScreenshotCaptured>, s: Res<Sala>, numero: u64) {
    let img = f.image.clone();
    let sala = s.0.clone();
    let listo = s.1.clone();
    bevy::tasks::AsyncComputeTaskPool::get()
        .spawn(async move {
            let jpg = comprimir(img);
            let mut d = sala.lock().unwrap();
            d.en_vuelo -= 1;
            if d.jugando
                && numero > d.numero
                && let Some(j) = jpg
            {
                d.numero = numero;
                d.imagen = Arc::new(j);
                listo.notify_all();
            }
        })
        .detach();
}
fn comprimir(img: Image) -> Option<Vec<u8>> {
    let w = img.width();
    let h = img.height();
    if w < 2 || h == 0 {
        return None;
    }
    let mut buf = vec![];
    jpeg_encoder::Encoder::new(&mut buf, 63)
        .encode(
            img.data.as_deref()?,
            w as u16,
            h as u16,
            jpeg_encoder::ColorType::Rgba,
        )
        .ok()?;
    Some(buf)
}
fn qr(mut c: Commands, url: Res<Enlace>, mut imgs: ResMut<Assets<Image>>) {
    use bevy::{asset::RenderAssetUsages, render::render_resource::*};
    let q = qrcodegen::QrCode::encode_text(&url.0, qrcodegen::QrCodeEcc::Medium).unwrap();
    let n = q.size() + 8;
    let mut pixels = vec![];
    for y in 0..n {
        for x in 0..n {
            let b = if q.get_module(x - 4, y - 4) { 0 } else { 255 };
            pixels.extend([b, b, b, 255]);
        }
    }
    let mut img = Image::new(
        Extent3d {
            width: n as u32,
            height: n as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    img.sampler = bevy::image::ImageSampler::nearest();
    let size = px((n * 4) as f32);
    c.spawn((
        DespawnOnExit(Pantalla::Menu),
        GlobalZIndex(100),
        Node {
            position_type: PositionType::Absolute,
            right: px(12),
            top: px(12),
            width: size,
            height: size,
            ..default()
        },
        ImageNode::new(imgs.add(img)),
    ));
}

// Usar el serial del flujo de este proceso. Nunca usar el monitor global ni un micrófono.
fn flujo() -> Option<u64> {
    let out = std::process::Command::new("pw-dump").output().ok()?;
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    let objetos = json.as_array()?;
    let pid = std::process::id() as u64;
    for nodo in objetos {
        let props = &nodo["info"]["props"];
        if props["media.class"] != "Stream/Output/Audio" {
            continue;
        }
        if objetos.iter().any(|c| {
            c["type"] == "PipeWire:Interface:Client"
                && c["id"] == props["client.id"]
                && c["info"]["props"]["application.process.id"] == pid
        }) {
            return props["object.serial"].as_u64();
        }
    }
    None
}
fn sonido(s: Sala) {
    use std::{
        io::Read,
        process::{Command, Stdio},
    };
    loop {
        std::thread::sleep(Duration::from_millis(300));
        if !s.0.lock().unwrap().reciente(500) {
            continue;
        }
        let Some(id) = flujo() else { continue };
        let Ok(mut hijo) = Command::new("pw-record")
            .args([
                "-a",
                "--target",
                &id.to_string(),
                "-P",
                "{ node.dont-reconnect = true node.dont-fallback = true }",
                "--rate",
                "24000",
                "--channels",
                "1",
                "--format",
                "s16",
                "--latency",
                "10ms",
                "-",
            ])
            .stdout(Stdio::piped())
            .spawn()
        else {
            return;
        };
        let mut bloque = [0; 480];
        let mut stream = hijo.stdout.take().unwrap();
        while stream.read_exact(&mut bloque).is_ok() {
            let mut d = s.0.lock().unwrap();
            if !d.reciente(1000) {
                break;
            }
            if d.jugando && d.reciente(400) {
                if d.audio.len() >= 4800 {
                    d.audio.clear()
                }
                d.audio.extend_from_slice(&bloque);
            } else {
                d.audio.clear()
            }
        }
        let _ = hijo.kill();
        let _ = hijo.wait();
    }
}

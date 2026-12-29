//! Mide si el bombo que se oye coincide con el reloj del juego, grabando lo que
//! sale por una salida de audio. No forma parte de la suite normal:
//! `DUELO_SALIDA=<sink> cargo test --test latencia -- --ignored --nocapture`
use bevy::audio::{AddAudioSource, AudioPlugin};
use bevy::prelude::*;
use duelo3d::musica::*;
use std::io::Read;
use std::process::{Command, Stdio};
use std::time::Instant;

#[test]
#[ignore = "necesita una salida de audio virtual"]
fn el_bombo_se_oye_cuando_toca() {
    let salida = std::env::var("DUELO_SALIDA").unwrap();
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default(), AudioPlugin::default())).add_audio_source::<MusicaPropia>();
    let m = componer();
    let mando = m.mando.clone();
    let h = app.world_mut().resource_mut::<Assets<MusicaPropia>>().add(m);
    app.world_mut().spawn((AudioPlayer(h), PlaybackSettings::ONCE));
    let mut g = Command::new("parec")
        .args([&format!("--device={salida}.monitor"), "--format=float32le", "--rate=44100", "--channels=1", "--latency-msec=5"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut s = g.stdout.take().unwrap();
    let hilo = std::thread::spawn(move || {
        let (mut trozo, mut v) = ([0u8; 4 * 220], Vec::new());
        let inicio = Instant::now();
        while inicio.elapsed().as_secs_f32() < 14.0 && s.read_exact(&mut trozo).is_ok() {
            let e: f32 = trozo.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap()).powi(2)).sum();
            v.push((Instant::now(), e));
        }
        v
    });
    let mut marcas = Vec::new();
    while !hilo.is_finished() {
        app.update();
        // Solo el latido, a tempo fijo.
        mando.dirigir(0.0, PPM_BASE, true, duelo3d::temas::Tema::Cripta);
        if let Some((tiempos, _)) = mando.posicion() {
            marcas.push((Instant::now(), tiempos));
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let v = hilo.join().unwrap();
    g.kill().unwrap();
    g.wait().unwrap();
    // Con el latido solo, cada subida brusca de energía es un tiempo.
    let tope = v.iter().fold(0.0f32, |m, x| m.max(x.1));
    let (mut fases, mut antes): (Vec<f64>, Option<Instant>) = (Vec::new(), None);
    for (t, e) in &v {
        if *e < tope * 0.15 || antes.is_some_and(|a| t.duration_since(a).as_millis() < 300) {
            continue;
        }
        antes = Some(*t);
        let i = marcas.partition_point(|m| m.0 < *t);
        if i > 0 && i < marcas.len() && t.duration_since(v[0].0).as_secs_f32() > 5.0 {
            fases.push((marcas[i].1 - marcas[i].1.round()) * 60_000.0 / PPM_BASE as f64);
        }
    }
    fases.sort_by(f64::total_cmp);
    let n = fases.len();
    println!("se oye a {:.0} ms de la marca (de {:.0} a {:.0}, {n} tiempos); bloques {:?}", fases[n / 2], fases[n / 10], fases[n - 1 - n / 10], mando.bloques());
}

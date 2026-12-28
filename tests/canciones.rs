//! Mide el detector con canciones de tempo conocido.
//! `DUELO_AUDIOS=<carpeta> cargo test --test canciones -- --ignored --nocapture`
//! Cada archivo es audio f32 mono a 22050 Hz y se llama `<nombre>_<ppm>.f32`.
use duelo3d::pulso::*;

#[test]
#[ignore = "necesita canciones"]
fn analiza_canciones_reales() {
    let mut rutas: Vec<_> = std::fs::read_dir(std::env::var("DUELO_AUDIOS").unwrap()).unwrap().map(|f| f.unwrap().path()).collect();
    rutas.sort();
    let filas: Vec<_> = std::thread::scope(|s| {
        let hilos: Vec<_> = rutas.iter().map(|r| s.spawn(move || medir(r))).collect();
        hilos.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let n = filas.len() as f32;
    for f in &filas {
        println!("{}", f.0);
    }
    let media = |k: usize| filas.iter().map(|f| f.1[k]).sum::<f32>() / n;
    println!("MEDIA: fiable {:.0} %, tempo correcto {:.0} %, primer enganche {:.1} s, saltos {:.2}", media(0) * 100.0, media(1) * 100.0, media(2), media(3));
}

fn medir(r: &std::path::Path) -> (String, [f32; 4]) {
    let nombre = r.file_stem().unwrap().to_string_lossy().into_owned();
    let real: f64 = nombre.rsplit('_').next().unwrap().parse().unwrap();
    let b = std::fs::read(r).unwrap();
    let v: Vec<f32> = b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
    let mut a = Analizador::default();
    let (mut fiables, mut buenos, mut total, mut primero, mut saltos) = (0.0, 0.0, 0.0, 60.0, 0.0);
    let mut previo: Option<f64> = None;
    let mut t = 0.0;
    let mut vistos: Vec<(i32, u32)> = Vec::new();
    let (mut niveles, mut primeros, mut cambios) = ([0u32; 3], None, 0);
    for trozo in v.chunks(HZ as usize / 4) {
        a.alimentar(trozo);
        t += 0.25;
        total += 1.0;
        let Some(p) = a.pulso().filter(|p| p.fiable()) else {
            previo = None;
            continue;
        };
        fiables += 1.0;
        niveles[(a.energia > 0.38) as usize + (a.energia > 0.66) as usize] += 1;
        if t > 15.0 && primeros.replace(p.primero).is_some_and(|x| x != p.primero) {
            cambios += 1;
        }
        if primero > 59.0 {
            primero = t;
        }
        let ppm = 60.0 / p.periodo;
        // Medio tempo o doble también se pueden bailar.
        buenos += [0.5, 1.0, 2.0].iter().any(|k| (ppm / (real * k) - 1.0).abs() < 0.02) as u8 as f32;
        let fase = p.numero as f64 + (t as f64 - p.momento) / p.periodo;
        if previo.is_some_and(|q| (fase - q - 0.25 / p.periodo).abs() > 0.15) {
            saltos += 1.0;
        }
        previo = Some(fase);
        match vistos.last_mut() {
            Some(u) if (u.0 - ppm.round() as i32).abs() <= 1 => u.1 += 1,
            _ => vistos.push((ppm.round() as i32, 1)),
        }
    }
    let c = a.pulso().map_or(0.0, |p| p.claridad);
    let m = [fiables / total, if fiables > 0.0 { buenos / fiables } else { 0.0 }, primero, saltos];
    (format!("{nombre:>7}: fiable {:>3.0} %, bien {:>3.0} %, desde {primero:>4.1} s, saltos {saltos}, claridad {c:.1}, niveles {niveles:?}, cambios de acento {cambios}, {vistos:?}", m[0] * 100.0, m[1] * 100.0), m)
}

use duelo3d::azar::Azar;
use duelo3d::pulso::*;

/// Canción de prueba: bombo, caja, platos a contratiempo, bajo y ruido.
fn cancion(ppm: f32, segundos: f32, inicio: f32, volumen: f32) -> Vec<f32> {
    let mut az = Azar::new(9);
    let t = 60.0 / ppm;
    (0..(segundos * HZ) as usize)
        .map(|i| {
            let s = i as f32 / HZ - inicio;
            let mut v = az.rango(-0.02, 0.02);
            if s >= 0.0 {
                let (n, d) = ((s / t) as u32, s % t);
                v += 0.8 * (-d * 18.0).exp() * (d * 60.0 * 6.28 + 3.0 * (1.0 - (-d * 40.0).exp())).sin();
                if n % 2 == 1 {
                    v += 0.4 * (-d * 25.0).exp() * az.rango(-1.0, 1.0);
                }
                let c = (s + t / 2.0) % t;
                v += 0.18 * (-c * 60.0).exp() * az.rango(-1.0, 1.0);
                let nota = [110.0, 130.8, 98.0, 146.8][(n / 4 % 4) as usize];
                v += 0.2 * (s * nota * 6.28).sin() + 0.1 * (s * nota * 4.0 * 6.28).sin();
            }
            v * volumen
        })
        .collect()
}

#[test]
fn sigue_el_pulso_a_distintos_tempos_y_volumenes() {
    for (ppm, vol) in [(84.0, 0.5), (100.0, 0.02), (120.0, 0.5), (128.0, 1.0), (150.0, 0.3)] {
        let mut a = Analizador::default();
        a.alimentar(&cancion(ppm, 16.0, 0.37, vol));
        let p = a.pulso().unwrap();
        let hallado = 60.0 / p.periodo;
        let t = 60.0 / ppm as f64;
        let e = (p.momento - 0.37) / t;
        let error = (e - e.round()) * t * 1000.0;
        println!("{ppm}: {hallado:.2} ppm, desfase {error:.1} ms, claridad {:.2}", p.claridad);
        assert!((hallado - ppm as f64).abs() < 1.0, "{ppm} -> {hallado}");
        assert!(error.abs() < 25.0, "{ppm}: desfase {error} ms");
        assert!(p.fiable());
    }
}

#[test]
fn se_adapta_al_cambiar_de_cancion() {
    let mut a = Analizador::default();
    a.alimentar(&cancion(96.0, 12.0, 0.0, 0.5));
    a.alimentar(&cancion(132.0, 14.0, 0.0, 0.5));
    let hallado = 60.0 / a.pulso().unwrap().periodo;
    assert!((hallado - 132.0).abs() < 1.0, "{hallado}");
}

#[test]
fn el_ruido_no_parece_musica() {
    let mut az = Azar::new(3);
    let mut a = Analizador::default();
    a.alimentar(&(0..(HZ * 12.0) as usize).map(|_| az.rango(-0.3, 0.3)).collect::<Vec<_>>());
    println!("ruido: {:?}", a.pulso());
    assert!(!a.pulso().is_some_and(|p| p.fiable()));
    a.alimentar(&vec![0.0; (HZ * 3.0) as usize]);
    assert!(a.silencio > 2.0);
}

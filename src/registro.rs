//! Opciones y récords, guardados en `~/.config/duelo3d/registro.json`.

use bevy::prelude::*;
use serde_json::{Value, json};
use std::path::PathBuf;

use crate::partida::*;

/// Efectos y música van de 0 a 10; el temblor, de 0 a 2.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Opciones {
    pub efectos: u8,
    pub musica: u8,
    pub sensibilidad: u8,
    pub invertir: bool,
    pub temblor: u8,
    pub destellos: bool,
    pub vibracion: bool,
    /// 0 automática; 1 alta, 2 media, 3 baja.
    pub calidad: u8,
    /// Seguir la música del reproductor en vez de la del juego.
    pub ajena: bool,
}

impl Default for Opciones {
    fn default() -> Self {
        Opciones { efectos: 8, musica: 8, sensibilidad: 5, invertir: false, temblor: 2, destellos: true, vibracion: true, calidad: 0, ajena: false }
    }
}

/// Donde se guardan récords y ajustes.
pub fn carpeta() -> Option<PathBuf> {
    let base = if cfg!(windows) { PathBuf::from(std::env::var_os("APPDATA")?) } else { PathBuf::from(std::env::var_os("HOME")?).join(".config") };
    Some(base.join("duelo3d"))
}

#[derive(Resource, Default)]
pub struct Registro {
    datos: Value,
    /// Las pruebas y las capturas no tocan el archivo del jugador.
    ruta: Option<PathBuf>,
    /// Lo que se batió en la última partida.
    pub nuevo: Vec<String>,
}

pub struct RegistroPlugin;

impl Plugin for RegistroPlugin {
    fn build(&self, app: &mut App) {
        let prueba = ["DUELO_CAPTURA", "DUELO_MEDIR"].iter().any(|v| std::env::var(v).is_ok());
        let ruta = carpeta().filter(|_| !prueba).map(|c| c.join("registro.json"));
        let r = Registro::abrir(ruta);
        app.insert_resource(r.opciones()).insert_resource(r).add_systems(Update, guardar_opciones.run_if(resource_changed::<Opciones>));
    }
}

fn guardar_opciones(o: Res<Opciones>, mut r: ResMut<Registro>) {
    if r.opciones() != *o {
        r.guardar_opciones(&o);
    }
}

impl Registro {
    pub fn abrir(ruta: Option<PathBuf>) -> Self {
        let datos = ruta.as_ref().and_then(|r| std::fs::read(r).ok()).and_then(|b| serde_json::from_slice(&b).ok());
        Registro { datos: datos.filter(Value::is_object).unwrap_or_else(|| json!({})), ruta, nuevo: Vec::new() }
    }

    fn escribir(&self) {
        let Some(r) = &self.ruta else { return };
        let _ = r.parent().map(std::fs::create_dir_all);
        // Se escribe aparte y se renombra: un corte a medias no estropea el archivo.
        let tmp = r.with_extension("tmp");
        if std::fs::write(&tmp, serde_json::to_vec_pretty(&self.datos).unwrap_or_default()).is_ok() {
            let _ = std::fs::rename(tmp, r);
        }
    }

    pub fn opciones(&self) -> Opciones {
        let (o, d) = (&self.datos["opciones"], Opciones::default());
        let n = |k: &str, max: u64, si_no: u8| o[k].as_u64().map_or(si_no, |v| v.min(max) as u8);
        let b = |k: &str, si_no: bool| o[k].as_bool().unwrap_or(si_no);
        Opciones {
            efectos: n("efectos", 10, d.efectos),
            musica: n("musica", 10, d.musica),
            sensibilidad: n("sensibilidad", 10, d.sensibilidad).max(1),
            invertir: b("invertir", d.invertir),
            temblor: n("temblor", 2, d.temblor),
            destellos: b("destellos", d.destellos),
            vibracion: b("vibracion", d.vibracion),
            calidad: n("calidad", 3, d.calidad),
            ajena: b("ajena", d.ajena),
        }
    }

    fn guardar_opciones(&mut self, o: &Opciones) {
        self.datos["opciones"] = json!({
            "efectos": o.efectos, "musica": o.musica, "sensibilidad": o.sensibilidad, "invertir": o.invertir,
            "temblor": o.temblor, "destellos": o.destellos, "vibracion": o.vibracion, "calidad": o.calidad, "ajena": o.ajena,
        });
        self.escribir();
    }

    pub fn aprendido(&self) -> bool {
        self.datos["aprendido"].as_bool().unwrap_or(false)
    }

    pub fn aprender(&mut self) {
        self.datos["aprendido"] = json!(true);
        self.escribir();
    }

    fn clave(p: &Partida) -> String {
        format!("{:?}/{:?}/{:?}", p.modo, p.dificultad, p.heroe)
    }

    /// Mejor puntuación con este modo, dificultad y héroe.
    pub fn mejor(&self, p: &Partida) -> u32 {
        self.datos["records"][Self::clave(p)].as_u64().unwrap_or(0) as u32
    }

    pub fn anotar(&mut self, p: &Partida, puntos: u32, cancion: &str) {
        self.nuevo.clear();
        if p.automatico || p.modo == Modo::Practica || puntos == 0 {
            return;
        }
        let mut batir = |tabla: &str, clave: &str, texto: String| {
            if !self.datos[tabla].is_object() {
                self.datos[tabla] = json!({});
            }
            let antes = self.datos[tabla][clave].as_u64().unwrap_or(0);
            if puntos as u64 > antes {
                self.datos[tabla][clave] = json!(puntos);
                self.nuevo.push(if antes > 0 { format!("{texto} (antes {antes})") } else { texto });
            }
        };
        batir("records", &Self::clave(p), "Nuevo récord".into());
        if !cancion.is_empty() {
            batir("canciones", cancion, format!("Tu mejor marca con {cancion}"));
        }
        if !self.nuevo.is_empty() {
            self.escribir();
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn guarda_y_recupera_opciones_y_records() {
        let dir = std::env::temp_dir().join(format!("duelo3d-prueba-{}", std::process::id()));
        let ruta = Some(dir.join("registro.json"));
        let mut r = Registro::abrir(ruta.clone());
        assert_eq!(r.opciones(), Opciones::default());
        let o = Opciones { musica: 3, invertir: true, ..default() };
        r.guardar_opciones(&o);
        let p = Partida::default();
        r.anotar(&p, 500, "Canción");
        assert_eq!(r.nuevo.len(), 2);
        r.anotar(&p, 300, "Otra");
        assert_eq!(r.nuevo.len(), 1, "solo es marca en la canción nueva");
        let r = Registro::abrir(ruta);
        assert_eq!((r.opciones(), r.mejor(&p)), (o, 500));
        assert_eq!(r.mejor(&Partida { dificultad: Dificultad::Dificil, ..default() }), 0);
        std::fs::write(dir.join("registro.json"), "roto").unwrap();
        assert_eq!(Registro::abrir(Some(dir.join("registro.json"))).opciones(), Opciones::default());
        std::fs::remove_dir_all(dir).unwrap();
    }
}

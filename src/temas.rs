//! Las partituras: tres temas de 48 compases, escritos con nombres de nota.
//! `musica` decide qué instrumentos suenan en cada momento.

/// Dónde suena cada uno: valle, cripta y duelos o jefes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tema {
    #[default]
    Cripta,
    Coliseo,
    Valle,
}

/// Secciones de ocho compases: estrofa, estribillo y puente.
pub const FORMA: [usize; 6] = [0, 0, 1, 0, 2, 1];

/// Un compás son 16 semicorcheas. En los ritmos, mayúscula es acento y punto es silencio.
struct Escrito {
    acordes: [&'static str; 3],
    /// Ocho corcheas por compás: nota, `-` si sigue la anterior, `.` si calla.
    melodia: [[&'static str; 8]; 3],
    /// `r` fundamental, `q` quinta, `o` octava.
    bajo: [&'static str; 3],
    /// `x` apagada, `O` abierta.
    guitarra: [&'static str; 3],
    bombo: [&'static str; 3],
    caja: [&'static str; 3],
    taiko: [&'static str; 3],
}

const ESCRITOS: [Escrito; 3] = [
    // Re menor: oscura y a la carrera.
    Escrito {
        acordes: ["Dm Bb Gm A Dm Bb C A", "F C Dm Bb Gm Dm Bb A", "Bb C Dm Dm Bb C A A"],
        melodia: [
            [
                "D5 - - A4 D5 - E5 F5", "F5 - E5 D5 - - Bb4 -", "G5 - - F5 D5 - Bb4 -", "C#5 - - - E5 - A4 -",
                "D5 - - A4 D5 - F5 A5", "Bb5 - A5 F5 - - D5 -", "G5 - - E5 G5 - C6 -", "A5 - - - - . C#5 E5",
            ],
            [
                "A5 - - C6 - - A5 -", "G5 - - E5 - - G5 -", "F5 - E5 D5 - - A5 -", "Bb5 - A5 F5 D5 - F5 -",
                "G5 - - Bb5 - - D6 -", "A5 - - F5 - - A5 -", "Bb5 - A5 Bb5 - - D6 -", "C#6 - - - A5 - E5 -",
            ],
            [
                "D5 - - - F5 - - -", "E5 - - - G5 - - -", "A5 - - - - - F5 -", "D5 - - - - . . .",
                "D5 - - - F5 - Bb5 -", "G5 - - - C6 - - -", "C#6 - - - A5 - - -", "E5 - - - A5 - C#6 -",
            ],
        ],
        bajo: ["r.rr..rr.rr.o.qo", "r..rr..rr..ro.qo", "r.......r.....q."],
        guitarra: ["x.xxx.xxx.xxx.O.", "O.....x.O.....xx", "O..............."],
        bombo: ["X...X...X.x.X...", "X...X..xX...X.x.", "X...x...X...x..."],
        caja: ["....X.......X...", "....X..x....X..x", "........X......."],
        taiko: ["X.....x.....x...", "X..x..X...x...x.", "X.....x.X.....xx"],
    },
    // Mi menor: marcha heroica, con tambores al galope.
    Escrito {
        acordes: ["Em Em C D Em G Am B", "C D Em G C D B B", "Am Em C B Am Em C B"],
        melodia: [
            [
                "E5 - B4 E5 G5 - F#5 E5", "B5 - - A5 G5 - E5 -", "G5 - E5 - C5 - E5 G5", "F#5 - - D5 A5 - F#5 -",
                "E5 - B4 E5 G5 - A5 B5", "D6 - - B5 - - G5 -", "C6 - B5 A5 - - E5 -", "B5 - - - D#5 - F#5 -",
            ],
            [
                "G5 - - E5 - - G5 C6", "A5 - - F#5 - - A5 D6", "B5 - - - G5 - E5 -", "D6 - - B5 - - G5 -",
                "E6 - - C6 - - G5 -", "F#6 - - D6 - - A5 -", "D#6 - - - B5 - - -", "F#5 - A5 - B5 - D#6 -",
            ],
            [
                "C5 - - - E5 - A5 -", "G5 - - - - - E5 -", "E5 - - - G5 - C6 -", "B5 - - - - . . .",
                "A5 - - - C6 - E6 -", "B5 - - - G5 - - -", "G5 - - - E5 - - -", "F#5 - - - B5 - D#6 -",
            ],
        ],
        bajo: ["r.rrr.rrr.rrr.qo", "r.rrr.rrr.rrq.o.", "r.....r.r.....q."],
        guitarra: ["O.xxx.xxx.xxx.xx", "O.xxO.xxO.xxO.xx", "O.......O......."],
        bombo: ["X...X...X...X.xx", "X..xX...X..xX...", "X...x...X...x..."],
        caja: ["....X..x....X...", "....X..x.x..X..x", "........X.....xx"],
        taiko: ["X.xxX.xxX.xxX.xx", "X..xX.xxX..xX.xx", "X..x..X...X.X.X."],
    },
    // La dórico: abierta y viajera, con el arpa delante.
    Escrito {
        acordes: ["Am G D Am C G D D", "F G Am Am F G E E", "F C G Am F C E E"],
        melodia: [
            [
                "A4 - C5 D5 E5 - - D5", "B4 - - D5 G5 - D5 -", "F#5 - - E5 D5 - A4 -", "C5 - B4 A4 - - - -",
                "E5 - G5 - C6 - - B5", "B5 - - G5 D5 - G5 -", "A5 - - F#5 D5 - F#5 -", "A5 - - - - - . .",
            ],
            [
                "C6 - - A5 F5 - A5 -", "B5 - - G5 D5 - G5 -", "C6 - - B5 A5 - E5 -", "A5 - - - C6 - D6 -",
                "C6 - - A5 C6 - A5 -", "D6 - - B5 G5 - B5 -", "E6 - - - B5 - G#5 -", "E5 - G#5 - B5 - - -",
            ],
            [
                "A5 - - - F5 - C5 -", "E5 - - - G5 - - -", "D5 - - - B4 - D5 -", "C5 - - - E5 - A5 -",
                "C6 - - - A5 - F5 -", "G5 - - - E5 - - -", "G#5 - - - - - B5 -", "E5 - - - - . . .",
            ],
        ],
        bajo: ["r..r..q.r..r..o.", "r..rr.q.r..rr.o.", "r.......q......."],
        guitarra: ["O.......O.......", "O.....O.O.....O.", "O..............."],
        bombo: ["X...x...X...x...", "X...x..xX...x.x.", "X...x...X...x..."],
        caja: ["....x.......x..x", "....X.......X..x", "............x..."],
        taiko: ["X.....x...x.....", "X..x..X...x...x.", "X.......x......."],
    },
];

/// Fundamental (0 = do), tercera y quinta en semitonos.
#[derive(Clone, Copy, Debug)]
pub struct Acorde {
    pub raiz: i32,
    pub tercera: i32,
}

impl Acorde {
    /// Clases de altura del acorde.
    pub fn clases(self) -> [i32; 3] {
        [self.raiz, (self.raiz + self.tercera) % 12, (self.raiz + 7) % 12]
    }

    /// La nota del acorde más cercana a `midi` por debajo, a tres semitonos o más.
    pub fn debajo(self, midi: i32) -> i32 {
        (3..12).map(|d| midi - d).find(|m| self.clases().contains(&m.rem_euclid(12))).unwrap_or(midi - 12)
    }

    /// Las tres notas del acorde a partir de `desde`, de grave a aguda.
    pub fn abrir(self, desde: i32) -> [i32; 3] {
        let mut v = self.clases().map(|c| desde + (c - desde).rem_euclid(12));
        v.sort_unstable();
        v
    }
}

/// Nota de la melodía: semicorchea en la que entra, altura y semicorcheas que dura.
#[derive(Clone, Copy, Debug)]
pub struct Nota {
    pub paso: usize,
    pub midi: i32,
    pub dura: usize,
}

pub struct Seccion {
    pub acordes: [Acorde; 8],
    pub melodia: [Vec<Nota>; 8],
    pub bajo: &'static [u8],
    pub guitarra: &'static [u8],
    pub bombo: &'static [u8],
    pub caja: &'static [u8],
    pub taiko: &'static [u8],
}

/// «F#5» o «Bb» como (clase de altura, lo que queda sin leer).
fn clase(s: &str) -> (i32, &str) {
    let base = match s.as_bytes()[0] {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        otra => panic!("nota desconocida: {}", otra as char),
    };
    match s.as_bytes().get(1) {
        Some(b'#') => ((base + 1) % 12, &s[2..]),
        Some(b'b') => ((base + 11) % 12, &s[2..]),
        _ => (base, &s[1..]),
    }
}

fn leer_compas(s: &str) -> Vec<Nota> {
    let mut notas: Vec<Nota> = Vec::new();
    let mut suena = false;
    for (i, x) in s.split_whitespace().enumerate() {
        match x {
            "-" if suena => notas.last_mut().unwrap().dura += 2,
            "-" | "." => suena = false,
            _ => {
                let (c, octava) = clase(x);
                notas.push(Nota { paso: i * 2, midi: c + 12 * (octava.parse::<i32>().unwrap() + 1), dura: 2 });
                suena = true;
            }
        }
    }
    notas
}

/// Pasa las partituras a números. Un error al escribirlas salta en las pruebas.
pub fn leer() -> [[Seccion; 3]; 3] {
    ESCRITOS.each_ref().map(|e| {
        [0, 1, 2].map(|s| {
            let mut acordes = e.acordes[s].split(' ').map(|a| {
                let (raiz, resto) = clase(a);
                Acorde { raiz, tercera: if resto == "m" { 3 } else { 4 } }
            });
            Seccion {
                acordes: std::array::from_fn(|_| acordes.next().unwrap()),
                melodia: e.melodia[s].map(leer_compas),
                bajo: e.bajo[s].as_bytes(),
                guitarra: e.guitarra[s].as_bytes(),
                bombo: e.bombo[s].as_bytes(),
                caja: e.caja[s].as_bytes(),
                taiko: e.taiko[s].as_bytes(),
            }
        })
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_partituras_estan_bien_escritas() {
        for (t, tema) in leer().iter().enumerate() {
            for (s, x) in tema.iter().enumerate() {
                for r in [x.bajo, x.guitarra, x.bombo, x.caja, x.taiko] {
                    assert_eq!(r.len(), 16, "tema {t}, sección {s}");
                }
                // El bombo no falta en ningún tiempo: es lo que hay que seguir.
                assert!((0..4).all(|p| x.bombo[p * 4] != b'.'));
                for (c, notas) in x.melodia.iter().enumerate() {
                    assert_eq!(ESCRITOS[t].melodia[s][c].split_whitespace().count(), 8, "tema {t}, sección {s}, compás {c}");
                    // Cada compás arranca en una nota de su acorde.
                    let n = notas[0];
                    assert!(n.paso == 0 && x.acordes[c].clases().contains(&(n.midi % 12)), "tema {t}, sección {s}, compás {c}: {n:?}");
                    assert!(notas.iter().all(|n| (67..=92).contains(&n.midi) && n.paso + n.dura <= 16));
                    let dentro: usize = notas.iter().filter(|n| x.acordes[c].clases().contains(&(n.midi % 12))).map(|n| n.dura).sum();
                    assert!(dentro >= 8, "tema {t}, sección {s}, compás {c}: demasiadas notas fuera del acorde");
                }
            }
        }
    }
}

//! Personajes y ataques. Los tiempos de los ataques están en segundos del clip de
//! animación (medidos sobre el recorrido del arma) y `vel` acelera clip y golpe a la vez.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Clase {
    Luchador,
    Caballero,
    Barbaro,
    Picaro,
    Maga,
    Esbirro,
    Acechador,
    Guerrero,
    Hechicero,
    Rey,
    Bomba,
    Tambor,
    Nigromante,
}

pub const HEROES: [Clase; 5] = [Clase::Luchador, Clase::Caballero, Clase::Barbaro, Clase::Picaro, Clase::Maga];
pub const TODAS: [Clase; 13] = [
    Clase::Luchador,
    Clase::Caballero,
    Clase::Barbaro,
    Clase::Picaro,
    Clase::Maga,
    Clase::Esbirro,
    Clase::Acechador,
    Clase::Guerrero,
    Clase::Hechicero,
    Clase::Rey,
    Clase::Bomba,
    Clase::Tambor,
    Clase::Nigromante,
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Efecto {
    /// Golpe con el arma en un sector frontal.
    Tajo,
    /// Igual que un tajo, pero atraviesa y es invulnerable mientras avanza.
    Sombra,
    /// Impacto circular alrededor del atacante.
    Onda,
    Proyectil { vel: f32, radio: f32 },
    /// Cae sobre el objetivo tras un aviso.
    Meteoro,
    /// Llama a dos esbirros.
    Invocar,
    /// Varios meteoros en cascada, uno por tiempo.
    Lluvia(u8),
    /// Estalla y muere.
    Reventar,
    /// Cura a los aliados cercanos.
    Arenga,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ataque {
    pub anim: &'static str,
    pub vel: f32,
    /// Ventana en la que el golpe hace daño.
    pub desde: f32,
    pub hasta: f32,
    /// Momento en que se recupera el control.
    pub corte: f32,
    pub dano: f32,
    pub alcance: f32,
    /// Medio ángulo del sector, en grados.
    pub arco: f32,
    pub empuje: f32,
    /// Velocidad con la que avanza al golpear.
    pub avance: f32,
    pub efecto: Efecto,
    /// Veces que puede dañar al mismo enemigo.
    pub pasadas: u8,
    /// No se interrumpe al recibir golpes.
    pub firme: bool,
    /// Siempre levanta del suelo a quien alcanza.
    pub lanza: bool,
}

const BASE: Ataque = Ataque {
    anim: "",
    vel: 1.0,
    desde: 0.3,
    hasta: 0.5,
    corte: 0.8,
    dano: 10.0,
    alcance: 2.6,
    arco: 70.0,
    empuje: 4.0,
    avance: 4.0,
    efecto: Efecto::Tajo,
    pasadas: 1,
    firme: false,
    lanza: false,
};

/// De qué está hecho un golpe: decide su color, su sonido y lo que deja.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Elemento {
    Fuego,
    Rayo,
    Hielo,
    Luna,
}

impl Elemento {
    pub fn color(self) -> [f32; 3] {
        match self {
            Elemento::Fuego => [1.0, 0.32, 0.05],
            Elemento::Rayo => [1.0, 0.86, 0.22],
            Elemento::Hielo => [0.35, 0.8, 1.0],
            Elemento::Luna => [0.62, 0.52, 1.0],
        }
    }
}

/// Armas que se recogen en plena pelea. Cada una presta el estilo de otro héroe,
/// pega más, lleva un elemento y se rompe tras varios golpes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Arma {
    Espada,
    Hacha,
    Dagas,
    Baculo,
}

impl Arma {
    pub const TODAS: [Arma; 4] = [Arma::Espada, Arma::Hacha, Arma::Dagas, Arma::Baculo];
    /// Lo que pega de más respecto al héroe de su estilo.
    pub const FUERZA: f32 = 1.25;

    pub fn estilo(self) -> &'static Ficha {
        match self {
            Arma::Espada => &CABALLERO,
            Arma::Hacha => &BARBARO,
            Arma::Dagas => &PICARO,
            Arma::Baculo => &MAGA,
        }
    }

    pub fn elemento(self) -> Elemento {
        match self {
            Arma::Espada => Elemento::Luna,
            Arma::Hacha => Elemento::Fuego,
            Arma::Dagas => Elemento::Rayo,
            Arma::Baculo => Elemento::Hielo,
        }
    }

    /// Golpes que aguanta.
    pub fn usos(self) -> u8 {
        match self {
            Arma::Espada => 26,
            Arma::Hacha => 22,
            Arma::Dagas => 40,
            Arma::Baculo => 26,
        }
    }

    pub fn modelo(self) -> &'static str {
        match self {
            Arma::Espada => "armas/espada_lunar.glb",
            Arma::Hacha => "armas/hacha_volcanica.glb",
            Arma::Dagas => "armas/daga_tormenta.glb",
            Arma::Baculo => "armas/baculo_glacial.glb",
        }
    }

    pub fn icono(self) -> &'static str {
        match self {
            Arma::Espada => "espada",
            Arma::Hacha => "hacha",
            Arma::Dagas => "dagas",
            Arma::Baculo => "baculo",
        }
    }

    pub fn texto(self) -> (&'static str, &'static str) {
        match self {
            Arma::Espada => ("Espada lunar", "El último tajo del combo lanza una media luna"),
            Arma::Hacha => ("Hacha volcánica", "Quema, y el combo acaba en llamarada"),
            Arma::Dagas => ("Dagas de tormenta", "Dos golpes por tiempo y rayos"),
            Arma::Baculo => ("Báculo glacial", "Dispara hielo y el combo congela"),
        }
    }
}

/// El arma sale volando y atraviesa a quien encuentre.
pub static LANZAR_ARMA: Ataque = Ataque { anim: "Throw", vel: 2.2, desde: 0.66, hasta: 0.70, corte: 1.0, dano: 60.0, empuje: 10.0, avance: 0.0, efecto: Efecto::Proyectil { vel: 26.0, radio: 0.7 }, ..BASE };

/// Golpe fuerte en el aire: el jugador cae en picado y sacude el suelo.
pub static CAIDA: Ataque = CAIDA_BASE;
const CAIDA_BASE: Ataque = Ataque {
    anim: "2H_Melee_Attack_Chop",
    vel: 1.5,
    desde: 0.72,
    hasta: 0.84,
    corte: 1.15,
    dano: 40.0,
    alcance: 3.8,
    arco: 180.0,
    empuje: 10.0,
    avance: 0.0,
    efecto: Efecto::Onda,
    firme: true,
    ..BASE
};

/// La misma caída, con el puño por delante.
static CAIDA_PUNO: Ataque = Ataque { anim: "Martillazo", vel: 1.2, desde: 0.42, hasta: 0.54, corte: 0.8, ..CAIDA_BASE };

/// Golpe ligero al deslizarse: barre las piernas y levanta al enemigo.
pub static BARRIDA: Ataque = Ataque { anim: "Barrida", vel: 1.1, desde: 0.14, hasta: 0.36, corte: 0.56, dano: 16.0, alcance: 2.5, arco: 180.0, empuje: 3.0, avance: 5.0, lanza: true, ..BASE };

/// Golpes ligeros del luchador en el aire.
static AEREOS: [Ataque; 2] = [
    Ataque { anim: "Voladora", vel: 1.1, desde: 0.15, hasta: 0.32, corte: 0.46, dano: 20.0, alcance: 2.3, avance: 10.0, ..BASE },
    Ataque { anim: "Giratoria", vel: 1.3, desde: 0.28, hasta: 0.44, corte: 0.62, dano: 24.0, alcance: 2.4, arco: 110.0, empuje: 7.0, avance: 5.0, ..BASE },
];

pub struct Ficha {
    pub nombre: &'static str,
    pub lema: &'static str,
    pub arma: &'static str,
    pub modelo: &'static str,
    pub escala: f32,
    pub radio: f32,
    pub vida: f32,
    pub velocidad: f32,
    /// Color de sus efectos, en RGB lineal.
    pub color: [f32; 3],
    /// Nodos de armas que se ocultan: el modelo trae todas a la vez.
    pub oculta: &'static [&'static str],
    /// Armas que se añaden: (mano, modelo).
    pub armas: &'static [(&'static str, &'static str)],
    /// Longitud del filo para la estela; 0 si no deja.
    pub filo: f32,
    pub quieto: &'static str,
    pub ligeros: &'static [Ataque],
    pub fuerte: Ataque,
    pub especial: Ataque,
    pub nombre_fuerte: &'static str,
    pub nombre_especial: &'static str,
    /// Aplomo: daño que aguanta antes de tambalearse.
    pub aplomo: f32,
    pub distancia: bool,
    /// De 0 a 1: probabilidad de que la IA se defienda y encadene.
    pub habilidad: f32,
    /// Toca dos golpes por tiempo.
    pub doble: bool,
    /// Iguala a los héroes: a ritmo todos pegan las mismas veces.
    pub ritmo_x: f32,
}

impl Clase {
    pub fn es_jefe(self) -> bool {
        matches!(self, Clase::Rey | Clase::Nigromante)
    }

    /// Golpe fuerte en el aire.
    pub fn caida(self) -> &'static Ataque {
        if self == Clase::Luchador { &CAIDA_PUNO } else { &CAIDA }
    }

    /// Golpes ligeros en el aire.
    pub fn aereos(self) -> &'static [Ataque] {
        if self == Clase::Luchador { &AEREOS } else { self.ficha().ligeros }
    }

    /// Pelea sin armas.
    pub fn a_puno(self) -> bool {
        self == Clase::Luchador
    }

    pub fn es_esqueleto(self) -> bool {
        self as u8 >= Clase::Esbirro as u8
    }

    pub fn ficha(self) -> &'static Ficha {
        match self {
            Clase::Luchador => &LUCHADOR,
            Clase::Caballero => &CABALLERO,
            Clase::Barbaro => &BARBARO,
            Clase::Picaro => &PICARO,
            Clase::Maga => &MAGA,
            Clase::Esbirro => &ESBIRRO,
            Clase::Acechador => &ACECHADOR,
            Clase::Guerrero => &GUERRERO,
            Clase::Hechicero => &HECHICERO,
            Clase::Rey => &REY,
            Clase::Bomba => &BOMBA,
            Clase::Tambor => &TAMBOR,
            Clase::Nigromante => &NIGROMANTE,
        }
    }
}

static LUCHADOR: Ficha = Ficha {
    nombre: "Kael",
    lema: "Le sobran las armas",
    arma: "Puños y patadas",
    modelo: "modelos/Kael.glb",
    escala: 1.02,
    radio: 0.5,
    vida: 145.0,
    velocidad: 6.2,
    color: [1.0, 0.62, 0.12],
    oculta: &["Knife_Offhand", "1H_Crossbow", "2H_Crossbow", "Knife", "Throwable", "Rogue_Cape"],
    armas: &[],
    filo: 0.2,
    quieto: "Guardia",
    ligeros: &[
        Ataque { anim: "Jab", vel: 1.0, desde: 0.16, hasta: 0.24, corte: 0.38, dano: 18.0, alcance: 2.1, arco: 60.0, empuje: 3.0, avance: 6.0, ..BASE },
        Ataque { anim: "Cruzado", vel: 1.0, desde: 0.19, hasta: 0.28, corte: 0.44, dano: 22.0, alcance: 2.1, arco: 60.0, avance: 7.0, ..BASE },
        Ataque { anim: "Gancho", vel: 1.0, desde: 0.20, hasta: 0.30, corte: 0.48, dano: 24.0, alcance: 2.1, arco: 80.0, empuje: 5.0, avance: 6.0, ..BASE },
        Ataque { anim: "Giratoria", vel: 1.1, desde: 0.29, hasta: 0.44, corte: 0.68, dano: 36.0, alcance: 2.5, arco: 100.0, empuje: 10.0, avance: 8.0, ..BASE },
    ],
    fuerte: Ataque { anim: "Ascendente", vel: 1.0, desde: 0.36, hasta: 0.48, corte: 0.74, dano: 34.0, alcance: 2.3, arco: 65.0, empuje: 12.0, avance: 9.0, firme: true, ..BASE },
    especial: Ataque { anim: "Rafaga", vel: 1.0, desde: 0.36, hasta: 1.24, corte: 1.42, dano: 17.0, alcance: 2.5, arco: 75.0, empuje: 1.5, avance: 5.0, pasadas: 8, firme: true, ..BASE },
    nombre_fuerte: "Gancho ascendente",
    nombre_especial: "Ráfaga de puños",
    aplomo: 0.0,
    distancia: false,
    habilidad: 0.8,
    doble: false,
    ritmo_x: 1.2,
};

static CABALLERO: Ficha = Ficha {
    nombre: "Sir Aldric",
    lema: "Su escudo ha visto caer reinos",
    arma: "Espada y escudo",
    modelo: "modelos/Knight.glb",
    escala: 1.0,
    radio: 0.55,
    vida: 140.0,
    velocidad: 5.6,
    color: [0.35, 0.65, 1.0],
    oculta: &["1H_Sword_Offhand", "Rectangle_Shield", "Round_Shield", "Spike_Shield", "2H_Sword"],
    armas: &[],
    filo: 1.35,
    quieto: "Idle",
    ligeros: &[
        Ataque { anim: "1H_Melee_Attack_Slice_Diagonal", vel: 1.4, desde: 0.30, hasta: 0.48, corte: 0.74, dano: 20.0, ..BASE },
        Ataque { anim: "1H_Melee_Attack_Slice_Horizontal", vel: 1.3, desde: 0.17, hasta: 0.37, corte: 0.66, dano: 22.0, arco: 90.0, ..BASE },
        Ataque { anim: "1H_Melee_Attack_Chop", vel: 1.45, desde: 0.50, hasta: 0.70, corte: 0.95, dano: 36.0, alcance: 2.8, arco: 50.0, empuje: 9.0, avance: 6.0, ..BASE },
    ],
    fuerte: Ataque { anim: "Block_Attack", vel: 1.2, desde: 0.36, hasta: 0.56, corte: 0.86, dano: 30.0, arco: 65.0, empuje: 15.0, avance: 9.0, firme: true, ..BASE },
    especial: Ataque { anim: "1H_Melee_Attack_Stab", vel: 1.35, desde: 0.38, hasta: 0.88, corte: 1.2, dano: 85.0, alcance: 2.7, arco: 80.0, empuje: 11.0, avance: 19.0, efecto: Efecto::Sombra, ..BASE },
    nombre_fuerte: "Golpe de escudo",
    nombre_especial: "Carga real",
    aplomo: 0.0,
    distancia: false,
    habilidad: 0.75,
    doble: false,
    ritmo_x: 1.15,
};

static BARBARO: Ficha = Ficha {
    nombre: "Hroda",
    lema: "Primero el hacha, luego las preguntas",
    arma: "Hacha a dos manos",
    modelo: "modelos/Barbarian.glb",
    escala: 1.08,
    radio: 0.6,
    vida: 160.0,
    velocidad: 5.0,
    color: [1.0, 0.42, 0.10],
    oculta: &["1H_Axe_Offhand", "Barbarian_Round_Shield", "1H_Axe", "Mug"],
    armas: &[],
    filo: 1.6,
    quieto: "2H_Melee_Idle",
    ligeros: &[
        Ataque { anim: "2H_Melee_Attack_Slice", vel: 1.2, desde: 0.32, hasta: 0.52, corte: 0.85, dano: 31.0, alcance: 3.0, arco: 85.0, empuje: 6.0, ..BASE },
        Ataque { anim: "2H_Melee_Attack_Spinning", vel: 1.0, desde: 0.10, hasta: 0.52, corte: 0.64, dano: 28.0, alcance: 3.1, arco: 180.0, empuje: 6.0, ..BASE },
        Ataque { anim: "2H_Melee_Attack_Chop", vel: 1.6, desde: 0.66, hasta: 0.90, corte: 1.25, dano: 52.0, alcance: 3.2, arco: 50.0, empuje: 11.0, avance: 6.0, ..BASE },
    ],
    fuerte: Ataque { anim: "2H_Melee_Attack_Chop", vel: 1.2, desde: 0.80, hasta: 0.88, corte: 1.3, dano: 58.0, alcance: 4.3, arco: 180.0, empuje: 12.0, avance: 3.0, efecto: Efecto::Onda, firme: true, ..BASE },
    especial: Ataque { anim: "2H_Melee_Attack_Spin", vel: 1.15, desde: 0.55, hasta: 1.70, corte: 2.2, dano: 30.0, alcance: 3.5, arco: 180.0, empuje: 4.0, avance: 4.5, pasadas: 5, firme: true, ..BASE },
    nombre_fuerte: "Partetierra",
    nombre_especial: "Torbellino",
    aplomo: 0.0,
    distancia: false,
    habilidad: 0.6,
    doble: false,
    ritmo_x: 0.72,
};

static PICARO: Ficha = Ficha {
    nombre: "Sombra",
    lema: "Nadie la ha visto dos veces",
    arma: "Dagas gemelas",
    modelo: "modelos/Rogue_Hooded.glb",
    escala: 0.97,
    radio: 0.5,
    vida: 115.0,
    velocidad: 6.6,
    color: [0.25, 1.0, 0.45],
    oculta: &["1H_Crossbow", "2H_Crossbow", "Throwable"],
    armas: &[],
    filo: 0.85,
    quieto: "Idle",
    ligeros: &[
        Ataque { anim: "1H_Melee_Attack_Slice_Horizontal", vel: 1.8, desde: 0.15, hasta: 0.36, corte: 0.55, dano: 14.0, alcance: 2.4, avance: 6.0, ..BASE },
        Ataque { anim: "1H_Melee_Attack_Slice_Diagonal", vel: 1.9, desde: 0.28, hasta: 0.47, corte: 0.65, dano: 14.0, alcance: 2.4, avance: 6.0, ..BASE },
        Ataque { anim: "Dualwield_Melee_Attack_Slice", vel: 1.9, desde: 0.48, hasta: 0.78, corte: 0.95, dano: 12.0, alcance: 2.6, avance: 6.0, pasadas: 2, ..BASE },
        Ataque { anim: "Dualwield_Melee_Attack_Chop", vel: 1.8, desde: 0.40, hasta: 0.58, corte: 0.9, dano: 30.0, alcance: 2.6, empuje: 9.0, avance: 8.0, ..BASE },
    ],
    fuerte: Ataque { anim: "Throw", vel: 2.0, desde: 0.66, hasta: 0.70, corte: 1.0, dano: 26.0, empuje: 5.0, avance: 0.0, efecto: Efecto::Proyectil { vel: 24.0, radio: 0.35 }, ..BASE },
    especial: Ataque { anim: "Dualwield_Melee_Attack_Stab", vel: 1.6, desde: 0.35, hasta: 0.85, corte: 1.1, dano: 95.0, alcance: 2.6, arco: 100.0, empuje: 6.0, avance: 27.0, efecto: Efecto::Sombra, ..BASE },
    nombre_fuerte: "Daga voladora",
    nombre_especial: "Paso de sombra",
    aplomo: 0.0,
    distancia: false,
    habilidad: 0.85,
    doble: true,
    ritmo_x: 1.18,
};

static MAGA: Ficha = Ficha {
    nombre: "Ysolde",
    lema: "El cielo le debe favores",
    arma: "Bastón arcano",
    modelo: "modelos/Mage.glb",
    escala: 0.98,
    radio: 0.5,
    vida: 100.0,
    velocidad: 5.5,
    color: [0.72, 0.30, 1.0],
    oculta: &["Spellbook", "Spellbook_open", "1H_Wand"],
    armas: &[],
    filo: 0.0,
    quieto: "Idle",
    ligeros: &[
        Ataque { anim: "Spellcast_Shoot", vel: 1.6, desde: 0.26, hasta: 0.30, corte: 0.60, dano: 18.0, avance: 0.0, efecto: Efecto::Proyectil { vel: 19.0, radio: 0.4 }, ..BASE },
        Ataque { anim: "Spellcast_Shoot", vel: 1.7, desde: 0.26, hasta: 0.30, corte: 0.60, dano: 18.0, avance: 0.0, efecto: Efecto::Proyectil { vel: 19.0, radio: 0.4 }, ..BASE },
        Ataque { anim: "2H_Melee_Attack_Slice", vel: 1.3, desde: 0.34, hasta: 0.40, corte: 0.8, dano: 36.0, empuje: 9.0, avance: 0.0, efecto: Efecto::Proyectil { vel: 16.0, radio: 0.75 }, ..BASE },
    ],
    fuerte: Ataque { anim: "2H_Melee_Attack_Chop", vel: 1.6, desde: 0.80, hasta: 0.86, corte: 1.2, dano: 38.0, alcance: 4.6, arco: 180.0, empuje: 15.0, avance: 0.0, efecto: Efecto::Onda, ..BASE },
    especial: Ataque { anim: "Spellcast_Raise", vel: 1.7, desde: 0.75, hasta: 0.80, corte: 1.4, dano: 120.0, alcance: 4.8, empuje: 12.0, avance: 0.0, efecto: Efecto::Meteoro, firme: true, ..BASE },
    nombre_fuerte: "Nova arcana",
    nombre_especial: "Meteoro",
    aplomo: 0.0,
    distancia: true,
    habilidad: 0.65,
    doble: false,
    ritmo_x: 1.08,
};

const ESBIRRO: Ficha = Ficha {
    nombre: "Esbirro",
    lema: "",
    arma: "",
    modelo: "modelos/Skeleton_Minion.glb",
    escala: 0.95,
    radio: 0.5,
    vida: 55.0,
    velocidad: 3.6,
    color: [1.0, 0.85, 0.25],
    oculta: &[],
    armas: &[("handslot.r", "armas/Skeleton_Blade.gltf")],
    filo: 1.2,
    quieto: "Idle_Combat",
    ligeros: &[Ataque { anim: "1H_Melee_Attack_Slice_Diagonal", vel: 0.62, desde: 0.33, hasta: 0.47, corte: 0.95, dano: 9.0, alcance: 2.3, ..BASE }],
    fuerte: Ataque { anim: "1H_Melee_Attack_Chop", vel: 0.75, desde: 0.52, hasta: 0.68, corte: 1.05, dano: 14.0, alcance: 2.4, ..BASE },
    especial: Ataque { anim: "1H_Melee_Attack_Chop", ..BASE },
    nombre_fuerte: "",
    nombre_especial: "",
    aplomo: 0.0,
    distancia: false,
    habilidad: 0.0,
    doble: false,
    ritmo_x: 1.0,
};

static ACECHADOR: Ficha = Ficha {
    nombre: "Acechador",
    lema: "",
    arma: "",
    modelo: "modelos/Skeleton_Rogue.glb",
    escala: 0.98,
    radio: 0.5,
    vida: 70.0,
    velocidad: 5.6,
    color: [1.0, 0.30, 0.35],
    oculta: &[],
    armas: &[("handslot.r", "armas/Skeleton_Blade.gltf"), ("handslot.l", "armas/Skeleton_Blade.gltf")],
    filo: 1.2,
    quieto: "Idle_Combat",
    ligeros: &[
        Ataque { anim: "Dualwield_Melee_Attack_Slice", vel: 1.0, desde: 0.52, hasta: 0.76, corte: 1.0, dano: 10.0, ..BASE },
        Ataque { anim: "Dualwield_Melee_Attack_Chop", vel: 1.0, desde: 0.42, hasta: 0.56, corte: 1.1, dano: 13.0, avance: 6.0, ..BASE },
    ],
    fuerte: Ataque { anim: "1H_Melee_Attack_Jump_Chop", vel: 0.95, desde: 0.62, hasta: 0.80, corte: 1.25, dano: 18.0, avance: 9.0, empuje: 7.0, ..BASE },
    especial: Ataque { anim: "1H_Melee_Attack_Chop", ..BASE },
    nombre_fuerte: "",
    nombre_especial: "",
    aplomo: 0.0,
    distancia: false,
    habilidad: 0.35,
    doble: false,
    ritmo_x: 1.0,
};

static GUERRERO: Ficha = Ficha {
    nombre: "Guerrero",
    lema: "",
    arma: "",
    modelo: "modelos/Skeleton_Warrior.glb",
    escala: 1.12,
    radio: 0.6,
    vida: 140.0,
    velocidad: 3.8,
    color: [0.35, 0.9, 0.9],
    oculta: &[],
    armas: &[("handslot.r", "armas/Skeleton_Axe.gltf"), ("handslot.l", "armas/Skeleton_Shield_Large_A.gltf")],
    filo: 1.1,
    quieto: "Idle_Combat",
    ligeros: &[
        Ataque { anim: "1H_Melee_Attack_Slice_Horizontal", vel: 0.6, desde: 0.20, hasta: 0.36, corte: 0.75, dano: 14.0, ..BASE },
        Ataque { anim: "1H_Melee_Attack_Chop", vel: 0.85, desde: 0.52, hasta: 0.68, corte: 1.05, dano: 18.0, ..BASE },
    ],
    fuerte: Ataque { anim: "1H_Melee_Attack_Jump_Chop", vel: 0.8, desde: 0.72, hasta: 0.78, corte: 1.3, dano: 22.0, alcance: 3.2, arco: 180.0, avance: 6.0, empuje: 10.0, efecto: Efecto::Onda, ..BASE },
    especial: Ataque { anim: "1H_Melee_Attack_Chop", ..BASE },
    nombre_fuerte: "",
    nombre_especial: "",
    aplomo: 45.0,
    distancia: false,
    habilidad: 0.5,
    doble: false,
    ritmo_x: 1.0,
};

const HECHICERO: Ficha = Ficha {
    nombre: "Hechicero",
    lema: "",
    arma: "",
    modelo: "modelos/Skeleton_Mage.glb",
    escala: 1.0,
    radio: 0.5,
    vida: 60.0,
    velocidad: 3.4,
    color: [0.45, 1.0, 0.30],
    oculta: &[],
    armas: &[("handslot.r", "armas/Skeleton_Staff.gltf")],
    filo: 0.0,
    quieto: "Idle_Combat",
    ligeros: &[Ataque { anim: "Spellcast_Shoot", vel: 0.55, desde: 0.28, hasta: 0.32, corte: 0.85, dano: 11.0, avance: 0.0, efecto: Efecto::Proyectil { vel: 10.0, radio: 0.4 }, ..BASE }],
    fuerte: Ataque { anim: "Spellcast_Raise", vel: 0.9, desde: 0.8, hasta: 0.85, corte: 1.8, dano: 22.0, alcance: 2.8, avance: 0.0, empuje: 6.0, efecto: Efecto::Meteoro, ..BASE },
    especial: Ataque { anim: "Spellcast_Raise", ..BASE },
    nombre_fuerte: "",
    nombre_especial: "",
    aplomo: 0.0,
    distancia: true,
    habilidad: 0.2,
    doble: false,
    ritmo_x: 1.0,
};

static REY: Ficha = Ficha {
    nombre: "Vharos, Rey de los Huesos",
    lema: "",
    arma: "",
    modelo: "modelos/Vharos.glb",
    escala: 1.95,
    radio: 1.05,
    vida: 1150.0,
    velocidad: 3.9,
    color: [1.0, 0.18, 0.08],
    oculta: &[],
    armas: &[("handslot.r", "armas/espadon_real.glb"), ("handslot.l", "armas/escudo_real.glb")],
    filo: 1.6,
    quieto: "Idle_Combat",
    ligeros: &[
        Ataque { anim: "1H_Melee_Attack_Slice_Horizontal", vel: 0.5, desde: 0.20, hasta: 0.38, corte: 0.7, dano: 20.0, alcance: 4.3, arco: 90.0, empuje: 9.0, ..BASE },
        Ataque { anim: "1H_Melee_Attack_Chop", vel: 0.8, desde: 0.52, hasta: 0.70, corte: 1.05, dano: 28.0, alcance: 4.4, arco: 45.0, empuje: 9.0, ..BASE },
    ],
    fuerte: Ataque { anim: "1H_Melee_Attack_Jump_Chop", vel: 0.65, desde: 0.74, hasta: 0.80, corte: 1.33, dano: 32.0, alcance: 6.0, arco: 180.0, empuje: 14.0, avance: 9.0, efecto: Efecto::Onda, ..BASE },
    especial: Ataque { anim: "2H_Melee_Attack_Spin", vel: 0.9, desde: 0.58, hasta: 1.6, corte: 2.3, dano: 15.0, alcance: 4.6, arco: 180.0, empuje: 7.0, avance: 5.5, pasadas: 3, ..BASE },
    nombre_fuerte: "",
    nombre_especial: "",
    aplomo: 190.0,
    distancia: false,
    habilidad: 0.0,
    doble: false,
    ritmo_x: 1.0,
};

pub static INVOCACION: Ataque =
    Ataque { anim: "Taunt_Longer", vel: 1.4, desde: 1.2, hasta: 1.3, corte: 2.6, avance: 0.0, efecto: Efecto::Invocar, firme: true, ..BASE };

/// Lo usa el rey herido.
pub static CATACLISMO: Ataque = Ataque { anim: "Taunt_Longer", vel: 1.5, desde: 1.2, hasta: 1.3, corte: 2.2, dano: 20.0, alcance: 2.6, avance: 0.0, empuje: 7.0, efecto: Efecto::Lluvia(6), firme: true, ..BASE };

static BOMBA: Ficha = Ficha {
    nombre: "Bomba",
    modelo: "modelos/Skeleton_Minion.glb",
    escala: 0.72,
    radio: 0.42,
    vida: 32.0,
    velocidad: 5.4,
    color: [1.0, 0.35, 0.05],
    armas: &[],
    filo: 0.0,
    ligeros: &[Ataque { anim: "Taunt", vel: 1.0, desde: 0.95, hasta: 1.0, corte: 1.2, dano: 24.0, alcance: 2.9, arco: 180.0, empuje: 9.0, avance: 0.0, efecto: Efecto::Reventar, firme: true, ..BASE }],
    fuerte: Ataque { anim: "Taunt", vel: 1.0, desde: 0.95, hasta: 1.0, corte: 1.2, dano: 24.0, alcance: 2.9, arco: 180.0, empuje: 9.0, avance: 0.0, efecto: Efecto::Reventar, firme: true, ..BASE },
    habilidad: 0.0,
    ..ESBIRRO
};

static TAMBOR: Ficha = Ficha {
    nombre: "Heraldo",
    modelo: "modelos/Skeleton_Rogue.glb",
    escala: 1.02,
    vida: 75.0,
    velocidad: 3.6,
    color: [0.2, 1.0, 0.75],
    armas: &[("handslot.l", "armas/Skeleton_Shield_Large_A.gltf")],
    filo: 0.0,
    ligeros: &[Ataque { anim: "Taunt", vel: 0.9, desde: 0.9, hasta: 0.95, corte: 1.6, alcance: 9.0, avance: 0.0, efecto: Efecto::Arenga, ..BASE }],
    fuerte: Ataque { anim: "Taunt", vel: 0.9, desde: 0.9, hasta: 0.95, corte: 1.6, alcance: 9.0, avance: 0.0, efecto: Efecto::Arenga, ..BASE },
    distancia: true,
    habilidad: 0.0,
    ..ESBIRRO
};

static NIGROMANTE: Ficha = Ficha {
    nombre: "Morwen, el Nigromante",
    modelo: "modelos/Morwen.glb",
    armas: &[("handslot.r", "armas/guadana_almas.glb")],
    escala: 1.7,
    radio: 0.9,
    vida: 720.0,
    velocidad: 3.7,
    color: [0.65, 0.15, 1.0],
    ligeros: &[
        Ataque { anim: "Spellcast_Shoot", vel: 0.6, desde: 0.28, hasta: 0.32, corte: 0.7, dano: 15.0, avance: 0.0, efecto: Efecto::Proyectil { vel: 11.0, radio: 0.6 }, ..BASE },
        Ataque { anim: "Spellcast_Shoot", vel: 0.6, desde: 0.28, hasta: 0.32, corte: 0.7, dano: 15.0, avance: 0.0, efecto: Efecto::Proyectil { vel: 11.0, radio: 0.6 }, ..BASE },
        Ataque { anim: "Spellcast_Shoot", vel: 0.6, desde: 0.28, hasta: 0.32, corte: 0.95, dano: 18.0, avance: 0.0, efecto: Efecto::Proyectil { vel: 14.0, radio: 0.6 }, ..BASE },
    ],
    fuerte: Ataque { anim: "Spellcast_Raise", vel: 0.9, desde: 0.8, hasta: 0.85, corte: 1.8, dano: 20.0, alcance: 2.6, avance: 0.0, empuje: 6.0, efecto: Efecto::Lluvia(4), firme: true, ..BASE },
    aplomo: 140.0,
    habilidad: 0.8,
    ..HECHICERO
};

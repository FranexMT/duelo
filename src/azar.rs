/// Generador xorshift pequeño; con la misma semilla da la misma secuencia.
#[derive(bevy::prelude::Resource, Clone, Debug)]
pub struct Azar(u32);

impl Azar {
    pub fn new(semilla: u32) -> Self {
        Azar(semilla.wrapping_mul(0x9E37_79B9) | 1)
    }

    /// Número en [0, 1).
    pub fn unidad(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }

    pub fn rango(&mut self, min: f32, max: f32) -> f32 {
        min + self.unidad() * (max - min)
    }

    pub fn prob(&mut self, p: f32) -> bool {
        self.unidad() < p
    }
}

// Cada sistema visual y sonoro mantiene su propia secuencia local.
// La simulación usa el recurso Azar inicializado por Reglas.
impl Default for Azar {
    fn default() -> Self { Self::new(3721) }
}

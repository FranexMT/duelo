//! Combate 3D en tercera persona. `actor`, `ia` y `partida` contienen las reglas
//! y no necesitan ventana; el resto de módulos dibuja, suena y lee controles.

// Los sistemas de Bevy piden muchos parámetros y consultas largas.
#![allow(clippy::type_complexity, clippy::too_many_arguments)]

pub mod actor;
pub mod navegador;
pub mod animacion;
pub mod azar;
pub mod bosque;
pub mod camara;
pub mod cielo;
pub mod coliseo;
pub mod captura;
pub mod compas;
pub mod datos;
pub mod efectos;
pub mod entrada;
pub mod escenario;
pub mod escucha;
pub mod flujo;
pub mod gestos;
pub mod ia;
pub mod instrumentos;
pub mod interfaz;
pub mod jugador;
pub mod lienzo;
pub mod marcas;
pub mod musica;
pub mod mundo;
pub mod botin;
pub mod objetos;
pub mod partida;
pub mod practica;
pub mod prado;
pub mod pulso;
pub mod red;
pub mod registro;
pub mod sala;
pub mod sonido;
pub mod temas;

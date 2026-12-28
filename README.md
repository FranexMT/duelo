# Duelo 3D

Combate en tercera persona con espadas, hachas, dagas y magia, hecho en Rust con Bevy.

    cargo run --release

## Modos

- **La cripta**: diez oleadas en dos salas, con el Nigromante en la quinta y el Rey de los Huesos en la última.
- **Sin fin**: oleadas cada vez más duras, con un jefe cada cinco.
- **Duelo**: uno contra uno contra el héroe que elijas.
- **Aprender a jugar**: siete lecciones cortas; es la fila inicial la primera vez.
- **Ver demostración**: el juego se juega solo.

Hay tres dificultades: cambian el daño y la vida de los enemigos, el margen para ir a
tiempo y la puntuación. Al limpiar cada oleada eliges una de tres mejoras (teclas 1, 2 y 3).

## Controles

| Acción | Teclado y ratón | Alternativa | Mando |
|---|---|---|---|
| Moverse | WASD | | Palanca izquierda |
| Cámara | Ratón | Flechas | Palanca derecha |
| Combo ligero | Clic izquierdo | J | RB |
| Golpe fuerte | Clic derecho | K | RT |
| Especial (media barra) | Q | L | X |
| Esquivar | Espacio | | B |
| Bloquear | Mayús izquierda | U | LB |
| Fijar enemigo | Tab | Clic central | Pulsar palanca derecha |
| Elegir mejora | 1, 2, 3 | | Cruceta |
| Pausa | Esc | | Start |

F11 cambia a pantalla completa y M silencia el sonido.

Bloquear justo antes del golpe hace una parada, que aturde al rival. Esquivar en
el último momento ralentiza el tiempo y da energía.

## Combate a ritmo

Pon música en Spotify, YouTube Music o cualquier reproductor: tras unos segundos
el juego encuentra su pulso. Sin música, usa la suya. Pega cuando el aro
claro se cierre sobre tu personaje: el golpe ligero cae en ese mismo tiempo y el
fuerte, medio tiempo después. La racha sube de C a SS y multiplica el
daño, pero solo cuenta si el golpe acierta. Los enemigos también atacan a tiempo:
golpean cuando se cierra su aro rojo.

- **Cargas**: cada ligero a tiempo llena una de tres. El golpe fuerte las gasta y
  pega según cuántas tenga; repetir el fuerte rinde poco.
- **Notas doradas**: valen el doble. En los tramos intensos caen a contratiempo.
- **Sombra** toca dos golpes por tiempo si la canción va a menos de 143 pulsos por minuto.
- **Paradas y esquivas perfectas** suman racha, y la parada, una carga.
- El daño se ajusta al tempo: una canción rápida no hace el juego más fácil.

Los enemigos salen del suelo uno por tiempo, avanzan a saltos con el compás y
atacan más seguido cuando la canción sube. Los proyectiles llegan a tiempo.
Rematar a uno a tiempo cura un poco y lo hace estallar en el tiempo siguiente.

Los remates piden que al menos dos golpes de la secuencia acierten:

| Remate | Secuencia en tiempos seguidos | Efecto |
|---|---|---|
| Crescendo | ligero, ligero, ligero, fuerte | Onda expansiva |
| Armonía | ligero, fuerte, ligero, fuerte | Cura y energía |
| Síncopa | ligero, ligero, esquivar, fuerte | Lluvia de meteoros |

P pausa la música, N pasa a la siguiente y B vuelve a la anterior. Si las marcas
no coinciden con lo que oyes, toca T ocho veces al compás: corrige el retraso del
sonido (se guarda en `~/.config/duelo3d/ajuste_audio`) y, si hace falta, el pulso
de esa canción. Coma y punto lo afinan de 10 en 10 ms.

El audio se analiza en el equipo y no se guarda ni se envía. Las opciones y los
récords, con el título de cada canción, quedan en `~/.config/duelo3d/registro.json`. Necesita `pactl` y
`parec` (PulseAudio o PipeWire) y, para el título y los controles, `playerctl`.

## Fluidez

El juego se limita a 90 cuadros por segundo. Si la gráfica no llega, dibuja la
escena 3D a menor resolución (hasta el 60 %) sin tocar los textos, y la sube de
nuevo cuando puede. En Opciones se puede fijar la calidad. `DUELO_MEDIR=10` juega solo y escribe cuánto tarda
cada cuadro.

## Código

- `datos.rs`: personajes, ataques y equilibrio.
- `actor.rs`, `ia.rs`, `partida.rs`: reglas, sin gráficos; se prueban con `cargo test`.
- `practica.rs`: lecciones. `registro.rs`: opciones y récords. `entrada.rs`: menús, mando y vibración.
- `pulso.rs`: detector de tempo. `escucha.rs`: oye al reproductor. `compas.rs`: rachas y remates.
- `animacion.rs`, `efectos.rs`, `camara.rs`, `lienzo.rs`, `escenario.rs`, `interfaz.rs`, `sonido.rs`: presentación.
- `captura.rs`: `DUELO_CAPTURA=<carpeta>` guarda imágenes de una pelea automática.

Para repartir el juego, copia la carpeta `assets` junto al ejecutable.

## Créditos

Modelos y animaciones de Kay Lousberg (KayKit), CC0; véase `assets/LICENCIA-KayKit.txt`.
Tipografía Fira Sans Condensed, licencia OFL. Sonido y música sintetizados por el juego.

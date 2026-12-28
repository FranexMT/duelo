# Duelo 3D

Combate en tercera persona con espadas, hachas, dagas y magia, hecho en Rust con Bevy.

    cargo run --release

## Modos

- **La cripta**: seis oleadas de esqueletos; en la última espera el Rey de los Huesos.
- **Duelo contra un héroe**: uno contra uno contra otro de los personajes.
- **Ver demostración**: el juego se juega solo.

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
| Pausa | Esc | | Start |

F11 cambia a pantalla completa y M silencia el sonido.

Bloquear justo antes del golpe hace una parada, que aturde al rival. Esquivar en
el último momento ralentiza el tiempo y da energía.

## Combate a ritmo

Pon música en Spotify, YouTube Music o cualquier reproductor: tras unos segundos
el juego encuentra su pulso. Sin música, usa la suya. Pega cuando el aro
claro se cierre sobre tu personaje: el golpe ligero cae en ese mismo tiempo y el
fuerte, medio tiempo después. La racha sube de C a SS y multiplica el daño. Los
enemigos también atacan a tiempo: golpean cuando se cierra su aro rojo.

La música mueve también a los enemigos: salen del suelo de uno en uno, cada uno en
su tiempo; avanzan a saltos con el compás, y atacan más seguido cuando la canción
sube. Rematar a uno a tiempo cura un poco y lo hace estallar en el tiempo
siguiente, dañando a los que tenga cerca. Con más racha corres más, y esquivar a
tiempo llega más lejos.

| Remate | Secuencia en tiempos seguidos | Efecto |
|---|---|---|
| Crescendo | ligero, ligero, ligero, fuerte | Onda expansiva |
| Armonía | ligero, fuerte, ligero, fuerte | Cura y energía |
| Síncopa | ligero, ligero, esquivar, fuerte | Lluvia de meteoros |

P pausa la música, N pasa a la siguiente y B vuelve a la anterior. Si las marcas
no coinciden con lo que oyes, toca T ocho veces al compás: corrige el retraso del
sonido (se guarda en `~/.config/duelo3d/ajuste_audio`) y, si hace falta, el pulso
de esa canción. Coma y punto lo afinan de 10 en 10 ms.

El audio se analiza en el equipo y no se guarda ni se envía. Necesita `pactl` y
`parec` (PulseAudio o PipeWire) y, para el título y los controles, `playerctl`.

## Fluidez

El juego se limita a 90 cuadros por segundo. Si la gráfica no llega, dibuja la
escena 3D a menor resolución (hasta el 60 %) sin tocar los textos; vuelve al
100 % al reiniciar el juego. `DUELO_MEDIR=10` juega solo y escribe cuánto tarda
cada cuadro.

## Código

- `datos.rs`: personajes, ataques y equilibrio.
- `actor.rs`, `ia.rs`, `partida.rs`: reglas, sin gráficos; se prueban con `cargo test`.
- `pulso.rs`: detector de tempo. `escucha.rs`: oye al reproductor. `compas.rs`: rachas y remates.
- `animacion.rs`, `efectos.rs`, `camara.rs`, `lienzo.rs`, `escenario.rs`, `interfaz.rs`, `sonido.rs`: presentación.
- `captura.rs`: `DUELO_CAPTURA=<carpeta>` guarda imágenes de una pelea automática.

Para repartir el juego, copia la carpeta `assets` junto al ejecutable.

## Créditos

Modelos y animaciones de Kay Lousberg (KayKit), CC0; véase `assets/LICENCIA-KayKit.txt`.
Tipografía Fira Sans Condensed, licencia OFL. Sonido y música sintetizados por el juego.

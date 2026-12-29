# Duelo 3D

Combate en tercera persona a puño limpio, con espadas, hachas, dagas y magia, hecho en Rust con Bevy.

    cargo run --release

## Mundo abierto · Valle del Eclipse

Elige **Mundo abierto** y pulsa Enter. Para abrir el menú con esa opción seleccionada, ejecuta `cargo run --offline -- --mundo`. Explora a pie con los controles habituales. **V** amplía y reduce el mapa sin pausar. **Z** cambia el destino entre los altares disponibles y los ecos pendientes. La guía muestra distancia y dirección respecto a la cámara. Al entrar en combate, la guardia tiene prioridad. El norte queda arriba, el círculo marca tu posición y la cruz blanca indica hacia dónde mira la cámara.

- **Los tres sellos**. Sigue los caminos desde el cruce al Pinar, la Cantera y la Ermita en cualquier orden. La distancia sugiere el altar pendiente más cercano. Al entrar en su radio, derrota a la guardia antes de activar el siguiente. Los enemigos aparecen como cruces rojas. Cada altar liberado cambia a verde en el mapa, recuperas hasta un 35 % de vida y aparece un cofre en el centro.
- **Los ecos del valle**. Busca los tres cristales violeta marcados con asteriscos y acércate a ellos. El último te cura por completo y añade 35 de vida máxima durante la partida. Es opcional.
- **El Trono**. Al reunir los tres sellos, ve al norte y derrota al Rey y a sus refuerzos para ganar.

El ajuste **Calidad** también cambia el valle: Alta añade sombreado de contacto (SSAO) y Baja quita la atmósfera. Automática y Media llevan la atmósfera.

Este modo es individual. El progreso dura una partida. Pausar conserva el viaje y volver al menú o repetir lo reinicia.

## En red: cada uno en su PC

En el menú, **En red: cada uno en su PC**. Vale para duelo y para oleadas, y cada jugador
usa la pantalla completa y los controles de siempre (teclado y ratón, o mando).

1. Uno elige **Crear partida**: verá sus direcciones, y ahí mismo elige modo y dificultad.
2. El otro elige **Unirse** y teclea esa dirección. En la misma red local aparece sola.
3. Cuando el segundo está dentro, el primero pulsa **Empezar**.

- Desde casas distintas, los dos tienen que estar en la misma red de Tailscale o Hamachi; otra
  opción es abrir el puerto TCP 47800 en el router de quien crea la partida.
- Con cortafuegos, quien crea la partida debe permitir el puerto TCP 47800; y para que las
  partidas aparezcan solas, el otro necesita el UDP 47801.
- Los dos necesitan la misma versión del juego; si no, avisa.
- Quien crea la partida lleva las reglas: su pausa detiene a los dos y solo esa persona puede repetir.
- La conexión no va cifrada por sí misma ni pide contraseña: entra el primero que llame.

El formato está en `src/red.rs`; `PROTOCOLO` se cambia al tocarlo.

## Dos jugadores en un equipo

La pantalla se parte en dos: cada jugador tiene su cámara, su marcador y sus objetos.
En el menú (o con `cargo run --release -- --local`) hay dos modos:

- **Dos jugadores: duelo**: uno contra otro. Se encaran solos. Gana quien se lleva dos
  rondas; en cada una se empieza con la vida llena, y al acabar hay revancha. Cada uno lleva su
  racha, sus cargas y sus remates: a tiempo se pega hasta un 60 % más, y a destiempo, un 10 %
  menos. En red se juzga a cada uno por la música que oye él, y en el navegador, por el cuadro
  que tenía delante.
- **Dos jugadores: oleadas**: juntos contra la cripta. Salen más enemigos y los jefes aguantan
  más. No hay fuego amigo, cada uno elige su mejora y de los cofres sale una reliquia por
  jugador. Si uno cae, el otro lo levanta quedándose a su lado; también vuelve al acabar la
  oleada. Se pierde si caen los dos.

Con esas filas seleccionadas, A y D cambian el héroe de J1 y las flechas, el de J2.

| Acción | J1 | J2 | Mando |
| --- | --- | --- | --- |
| Moverse (según su cámara) | WASD | Flechas | Palanca izquierda |
| Ligero / fuerte | E / R o clics | J / K | RB / RT |
| Especial | Q | L | X |
| Bloquear y parar | F | U | LB |
| Saltar | Espacio | I | A |
| Esquivar | Mayús izquierda | O | B |
| Deslizar | C | Mayús derecha | LT |
| Lanzar el arma | G | P | Y |
| Fijar un enemigo | Tab | H | R3 |
| Girar la cámara | Ratón | Coma y punto (también gira sola) | Palanca derecha |
| Elegir mejora | 1, 2, 3 | 8, 9, 0 | Cruceta |

Un mando conectado es para J2; con dos, el primero es de J1. El teclado sigue valiendo.
Entre dos suena la música, pero no hay racha ni bonificaciones por ir a ritmo, ni se
guardan récords.

## Modos

- **La cripta**: diez oleadas en dos salas, con el Nigromante en la quinta y el Rey de los Huesos en la última.
- **Sin fin**: oleadas cada vez más duras, con un jefe cada cinco.
- **Duelo**: uno contra uno contra el héroe que elijas.
- **Aprender a jugar**: nueve lecciones cortas; es la fila inicial la primera vez.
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
| Saltar (otra vez en el aire: doble salto) | Espacio | | A |
| Deslizarse | C | Control izquierdo | LT |
| Esquivar | Mayús izquierda | | B |
| Bloquear y parry | F | U | LB |
| Lanzar el arma recogida | G | | Y |
| Fijar enemigo | Tab | Clic central | Pulsar palanca derecha |
| Elegir mejora | 1, 2, 3 | | Cruceta |
| Pausa | Esc | | Start |

F11 cambia a pantalla completa y M silencia el sonido.

**Parry**. La señal sobre el enemigo se vuelve dorada y su centro toma forma de escudo cuando va a golpear. Cada cámara prioriza los cinco avisos visibles más próximos al ataque. Bloquear en ese
momento lo aturde, y tu siguiente golpe pega el doble. También devuelve los proyectiles
a quien los lanzó y corta tus propios ataques si aún no han caído. Esquivar en
el último momento ralentiza el tiempo y da energía.

## Movimiento

- **Salto**: mantén el botón para subir más. El doble salto cambia de dirección en seco.
- **Deslizarse**: más rápido que correr, pasa entre los enemigos y por debajo de los
  proyectiles. Saltar desde ahí conserva el impulso; el golpe ligero es una barrida
  que levanta al enemigo. Pedido en el aire, sale al caer.
- **Esquivar** es una voltereta: rodar, mortal atrás o rueda según la dirección. En el
  aire impulsa sin perder altura.
- **Paredes y columnas**: salta otra vez al tocarlas para salir despedido, hasta tres
  veces por vuelo. Si empujas contra ellas, resbalas despacio.
- **Pisotón**: caer sobre un enemigo le hace daño y te rebota.

## Objetos

Los iconos de lo que llevas están sobre tu vida. Se acercan solos al pasar cerca.

- **Cofres**: aparecen en dos de cada tres oleadas y se abren al tocarlos. Dan una
  reliquia, sin repetir hasta tenerlas todas:

| Reliquia | Efecto |
|---|---|
| Botas aladas | Un salto más en el aire |
| Guantes de fuego | Los golpes queman 3 segundos |
| Anillo del trueno | Cada cuarto golpe lanza rayos que saltan entre enemigos |
| Cristal helado | Los golpes frenan al enemigo |
| Capa cometa | Deslizarte arrolla a quien atraviesas |
| Pluma cortante | Cada voltereta corta alrededor |
| Escudo lunar | Para un golpe; vuelve a los 14 segundos |
| Pluma de fénix | Te levanta una vez al caer, con media vida |

- **Armas**: aparecen en una de cada tres oleadas y las sueltan a veces sus dueños. Se
  recogen al pasar por encima, prestan sus propios ataques y especial, pegan un 25 % más
  y se rompen tras varios golpes. Con G se lanzan y atraviesan a los enemigos:

| Arma | Golpes | Qué hace |
|---|---|---|
| Espada lunar | 26 | El último tajo del combo lanza una media luna |
| Hacha volcánica | 22 | Quema, y el combo acaba en llamarada |
| Dagas de tormenta | 40 | Dos golpes por tiempo y rayos cada cuatro |
| Báculo glacial | 26 | Dispara hielo, y el combo acaba congelando |

- **Consumibles**: los sueltan a veces los enemigos. La poción cura, la estrella da
  energía para un especial y la furia sube el daño un 60 % durante 10 segundos.

## Kael, a puño limpio

Jab, cruzado, gancho y patada giratoria; el fuerte es un gancho ascendente y el
especial, una ráfaga de puños. El cuarto golpe del combo, dado a tiempo, suelta una onda de choque; con
las reliquias de fuego, trueno o hielo, los puños se encienden y ese golpe acaba en
llamarada, relámpago o nova de hielo, que congela. Con varias, se turnan. En el aire, el ligero son patadas y el fuerte, un
puñetazo contra el suelo.

## Números

Cada golpe muestra su daño junto al enemigo, más grande cuanto más pega y del color de su
elemento. Si le das varios seguidos, a su lado se suma el total.

## Combate a ritmo

La música se toca en vivo y responde a cómo peleas:

- **Si sigues el compás, crece**: al bombo y el bajo se suman la caja, las guitarras y el arpa,
  luego la melodía y por último el coro. También corre más: de 108 a 142 pulsos por minuto.
- **Si lo pierdes, se apaga**: fallar, recibir golpes o pasar más de seis tiempos sin atacar a
  ritmo le quita fuerza. Al final se frena como un disco y solo queda un latido.
- **Un golpe a tiempo la devuelve.** Cada oleada y cada ronda empiezan algo más deprisa.

Hay un tema para la cripta, otro para los duelos y los jefes y otro para el valle. En la
práctica nunca se para, y con música de otro programa el juego la sigue, pero no la cambia.

Pega cuando el aro que rodea al enemigo se
cierre: el golpe ligero cae en ese mismo tiempo y el fuerte, medio tiempo después.
La diana se ilumina en turquesa o en dorado cuando puedes acertar y se
engrosa en la zona de perfecto. Si fallas, «Muy pronto» indica que debes
esperar un poco más, «Tarde» que debes anticiparte y «Pulso repetido» que
ya usaste esa nota. Un ataque ligero o fuerte repetido en la misma nota hace un 60 % del daño base. Moverse y saltar no se juzgan. La racha sube de C a SS y multiplica el
daño, pero solo cuenta si el golpe acierta. Los enemigos también atacan a tiempo:
golpean cuando se cierra la señal sobre su cabeza. Si es roja, esquiva o bloquea;
si es violeta, también puedes saltarla.

- **Cargas**: cada ligero a tiempo llena una de tres. El golpe fuerte las gasta y
  pega según cuántas tenga. Con las tres, levanta al enemigo y puedes seguir
  pegándole en el aire. Se ven como tres puntos bajo el aro.
- **Golpe en picado**: el fuerte en pleno salto cae y sacude el suelo.
- **Notas doradas**: valen el doble. En los tramos intensos caen a contratiempo.
- **Sombra** toca dos golpes por tiempo si la canción va a menos de 143 pulsos por minuto.
- **Parries y esquivas perfectas** suman racha, y el parry, una carga.
- El daño se ajusta al tempo: una canción rápida no hace el juego más fácil.

Para defenderte de oído, escucha el tambor del primer y tercer tiempo. Los ataques
físicos fuertes de la IA buscan esos acentos cuando la preparación lo permite.
Un toque seco de madera avisa medio pulso antes del golpe si estás cerca
(entre 211 y 278 ms con la música del juego). Si varios enemigos coinciden, suena
un solo aviso. El volumen del aviso depende de Efectos. La música conserva
su propio control de volumen.

Los enemigos salen del suelo uno por tiempo, avanzan a saltos con el compás y
atacan más seguido cuando la canción sube. Los proyectiles llegan a tiempo.
Rematar a uno a tiempo cura un poco y lo hace estallar en el tiempo siguiente.

Cada ataque a tiempo que conecta suma una sola vez a la racha, aunque atraviese varios enemigos. Un proyectil conserva su nota hasta impactar. Si preparas el siguiente golpe antes de que caiga el anterior, cada uno mantiene su propia valoración.

El resumen de partida individual distingue adelantos, retrasos y pulsos repetidos. A partir de tres fallos muestra una pista para practicar.

Los remates requieren dos acciones distintas de la secuencia que hayan alcanzado al enemigo.

| Remate | Secuencia en tiempos seguidos | Efecto |
|---|---|---|
| Crescendo | ligero, ligero, ligero, fuerte | Onda expansiva |
| Armonía | ligero, fuerte, ligero, fuerte | Cura y energía |
| Síncopa | ligero, ligero, esquivar, fuerte | Lluvia de meteoros |

En Opciones, «Música que manda» permite seguir la de Spotify, YouTube Music o
cualquier reproductor: tras unos segundos el juego encuentra su pulso. Entonces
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
- `flujo.rs`: cuánto se sigue el compás. `musica.rs`: la toca en vivo, con las partituras de
  `temas.rs` y los sonidos de `instrumentos.rs`. `tests/latencia.rs` mide si el bombo se oye
  cuando toca. `marcas.rs`: indicadores sobre los enemigos.
- `objetos.rs`: cofres, reliquias y consumibles. `botin.rs`: sus iconos, avisos y auras.
- `herramientas/iconos.py`: dibuja los iconos de `assets/iconos`.
- `practica.rs`: lecciones. `registro.rs`: opciones y récords. `entrada.rs`: menús, mando y vibración.
- `pulso.rs`: detector de tempo. `escucha.rs`: oye al reproductor. `compas.rs`: rachas y remates.
- `gestos.rs`: animaciones propias (puños, patadas, deslizamiento, mortal) hechas con poses clave.
- `animacion.rs`, `efectos.rs`, `camara.rs`, `lienzo.rs`, `escenario.rs`, `interfaz.rs`, `sonido.rs`: presentación.
- `captura.rs`: `DUELO_CAPTURA=<carpeta>` guarda imágenes de una pelea automática, y con
  `DUELO_ESCENA=gestos,<héroe>`, de cada animación.

Para repartir el juego, copia la carpeta `assets` junto al ejecutable.

## Créditos

Modelos y animaciones de Kay Lousberg (KayKit), CC0 (Kael parte de su Rogue, con pelo, pañuelo y armadura propios); véase `assets/LICENCIA-KayKit.txt`.
Tipografía Fira Sans Condensed, licencia OFL. Sonido y música sintetizados por el juego.

La vegetación y las rocas del valle son de KayKit Forest Nature Pack, CC0; véase `assets/bosque/LICENCIA-KayKit-Forest.txt`.

## Modelos propios

Las cuatro armas, las piezas de Kael y los dos jefes se generan con Blender (5.3) desde
`herramientas/blender/`. `modelos.py` las modela e `injertar.py` las cuelga del esqueleto
original de KayKit sin tocar sus animaciones (el de Kael está en `base/Kael.glb`):

```sh
blender -b --factory-startup -P herramientas/blender/modelos.py -- /tmp/modelos
injertar() { python3 herramientas/blender/injertar.py $1 $2 /tmp/modelos/piezas_$1.glb $3; }
injertar kael herramientas/blender/base/Kael.glb assets/modelos/Kael.glb
injertar vharos assets/modelos/Skeleton_Warrior.glb assets/modelos/Vharos.glb
injertar morwen assets/modelos/Skeleton_Mage.glb assets/modelos/Morwen.glb
rm /tmp/modelos/piezas_*.glb && cp /tmp/modelos/*.glb assets/armas/
```

`assets/bosque/bosque.glb` junta las piezas del bosque: `python3 herramientas/bosque.py <paquete>/Assets/gltf assets/bosque/bosque.glb`.
Las paletas de cada zona están en `src/bosque.rs`; el cielo y la luz, en `src/cielo.rs`.

### Invitado desde el navegador

Ejecuta `cargo run -- --web` en la PC. En la misma WiFi, escanea el QR del menú o abre el enlace que imprime la consola y pulsa **Entrar al duelo**. Elige en la PC **Dos jugadores: duelo** u **oleadas** y pulsa Enter. J1 juega en la PC. J2 recibe su propia cámara a 640 × 360 en formato 16:9 y usa los botones táctiles o WASD, J/K/L, U/I/O, Shift derecho, P y H. Las mejoras se eligen con 1/2/3. Cada pantalla muestra una sola vista. En Linux con PipeWire, el invitado escucha también el juego y puede silenciarlo desde el navegador. Se necesitan `pw-dump` y `pw-record` en la PC anfitriona. Si no están disponibles, el video y los controles siguen funcionando.

Solo hay una plaza web. Cierra la pestaña y espera tres segundos para cambiar de dispositivo. Cierra el juego para apagar el servidor e invalidar el QR. Usa una red de confianza porque el tráfico HTTP no está cifrado. El puerto es TCP 8787. Si hay varias interfaces puedes seleccionar la IP privada con `DUELO_IP=192.168.1.10 cargo run -- --web`, sustituyendo la dirección por la de tu PC.

En el 1v1 web, J1 elige con A y D en la PC. J2 toca una de las cinco fichas en el navegador y pulsa **Confirmar personaje**. También puede usar flechas y Enter. Cuando J2 esté listo, J1 inicia con Enter. Ambos pueden elegir el mismo personaje. Cada pantalla muestra la vida del rival. Al terminar, ambos pueden cambiar de héroe para la revancha y conservar las victorias. El marcador se reinicia al volver al menú.

### Cómo ganar espacio en un 1v1

- **Finta**. Durante la preparación de un ligero o fuerte, pulsa cubrir (F en J1, U en J2). Cuesta 12 de aguante. Puedes bloquear el contraataque, pero esta cancelación no da parry.
- **Paso lateral**. El ataque deja de seguir al rival en la última parte de la preparación. Si falla un fuerte cuerpo a cuerpo, tienes 0,26 segundos desde el fin de su ventana de daño antes de que pueda encadenar otra acción.
- **Esquiva precisa**. Evita un golpe en los primeros 0,16 segundos de la esquiva y recupera 12 de aguante. Pulsa ligero o fuerte para cortar la rodada y responder.
- **Escape**. A partir de 0,16 segundos después de un impacto normal, pulsa esquivar en el suelo mientras sigues aturdido. Cuesta 44 de aguante. No sirve tras un parry ni una rotura de guardia.
- **Parry**. Cubre en los últimos 0,16 segundos antes del impacto. Tras iniciar la guardia espera 0,42 segundos antes de volver a intentarlo. El parry cuerpo a cuerpo aturde durante 0,85 segundos.

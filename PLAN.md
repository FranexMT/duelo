# Duelo 3D · Plan de mejora

**Meta propuesta** — Que en la primera partida se entienda cuándo golpear, cuándo defenderse y qué se ganó por hacerlo bien. Que al volver a jugar interese probar otra combinación de héroe, arma y reliquias.

Tras probar el multijugador, el siguiente hito será una partida corta y repetible con tres encuentros. Se conservarán los controles actuales, las partidas guardadas, los 126 pulsos de la música propia y la posibilidad de jugar con música externa o sin pulso. Las prioridades son propuestas de diseño. Los riesgos detectados en código necesitan pruebas de reproducción.

## 0. Duelo local para dos personas · máxima prioridad

**Prueba local** — Ejecutar `cargo run --offline -- --local`. Elegir J1 con A/D y J2 con las flechas horizontales. Pulsar Enter. La pausa muestra los controles. Ambos usan las estadísticas del personaje. Hay pantalla dividida, controles independientes y cooperativo por oleadas.

- Probar primero dos personajes iguales y luego puños contra magia. Intercambiar lados y comprobar el bloqueo, los especiales, las esquivas y la revancha. Comprobar teclas simultáneas en el teclado físico.
- Validar ambas cámaras en esquinas y saltos. Revisar que las etiquetas J1/J2 distinguen a dos personajes idénticos.
- Implementado el marcador por rondas: al mejor de tres, también en red y en la web. Si caen los dos a la vez, la ronda cuenta para ambos.
- Implementado el ritmo en el duelo: rachas, cargas, aciertos y remates por jugador (`Oido` en `compas.rs`). El reloj es común en un equipo; en red cada uno toca con su propia música. Falta comprobar con dos personas si el premio de daño (`factor_duelo`) se siente justo.
- Probar en dos equipos los modos de duelo y oleadas ya disponibles en red.

## 1. Hacer que cada acierto cuente · P0 · esfuerzo medio

- Corregido el caso de un perfecto al aire y un ataque tardío que cobraba sus 100 puntos. Las acciones mantienen su valoración hasta el impacto. Las pruebas cubren entradas en espera, proyectiles y múltiples víctimas.
- Los remates exigen dos ataques acertados de la secuencia. Las defensas mantienen su recompensa propia.
- Cámara, sonido y partículas usan secuencias aleatorias locales independientes de la simulación.
- Pendiente registrar la semilla y contrastar repeticiones con efectos activados y desactivados.

## 2. Hacer legible la pelea · P0 · esfuerzo medio

- Implementada la prioridad por tiempo restante para los cinco avisos visibles de cada cámara. Para proyectiles, distinguir el lanzamiento de la llegada. Señalar en el borde la amenaza inminente fuera de cámara y evitar indicadores duplicados.
- Mantener el aro para atacar. La parada ya usa un escudo. Probar dos flechas hacia arriba para el salto. El dorado actual sirve tanto para una nota doble como para una parada. Probar las formas en escala de grises.
- Reservar el espacio sobre la cabeza para avisos. Agrupar daño repetido, ofrecer una vista de números reducidos y atenuar partículas que cubran la diana. Revisar la cámara junto a columnas, durante saltos y al perder el objetivo fijado.
- Dar identidad a los impactos con poses de anticipación y recuperación, sonido de contacto y vibración diferenciados para puños, hacha y magia. Mantener el instante de daño y el reloj musical aunque haya cámara lenta.

**Salida** — Capturar duelo, oleada concurrida y jefe en pantalla horizontal y estrecha. Probar seis amenazas con la más urgente al final de la lista. Verificar que se identifica la defensa aunque se desactiven destellos, vibración y temblor.

## 3. Enseñar el ritmo y facilitar el control · P1 · esfuerzo medio

- Aprovechar las nueve lecciones de `practica.rs`. Empezar con una demostración de cuatro pulsos y permitir repetir cada lección. Tras varios fallos iguales, mostrar una sola pista contextual. Añadir práctica libre de Armonía y Síncopa.
- Hacer visible el ajuste de ocho pulsaciones que ya existe. Mostrar el desfase estimado, ofrecer repetir o deshacer y evitar guardar un ajuste si las pulsaciones son irregulares. Probar cambio de canción, pausa, pérdida del pulso y recuperación.
- Permitir reasignar acciones en teclado y mando, detectar conflictos y actualizar las indicaciones del tutorial. Añadir tamaño de texto y contraste. Leer registros antiguos con valores predeterminados y conservar récords.
- Implementado el desglose de precisión con una pista y recuentos separados de adelantos, retrasos y repeticiones.

**Salida** — Probar con cinco personas nuevas. Meta inicial de cuatro capaces de ejecutar un remate y una parada sin ayuda verbal. Registrar la lección que causa más reintentos. Verificar que el tutorial se completa solo con mando.

## 4. Dar personalidad a las oleadas y a la música · P1 · esfuerzo alto

Prototipo con las oleadas 3 a 5 de La cripta, una vez fiables los avisos y la puntuación.

| Encuentro | Decisión del jugador | Diseño de combate y sonido |
| --- | --- | --- |
| 3 · La guardia | Parar o salir del alcance | Ataques alternos con pausas para responder. Bombo y campanas despejados. |
| 4 · Dos frentes | Acercarse al tirador o usar su proyectil | Un tirador y presión cercana por turnos. El bajo responde a las entradas enemigas. |
| 5 · Nigromante | Reservar cargas o gastarlas contra invocaciones | Anticipar la invocación un compás. Abrir una oportunidad de contraataque al esquivarla. Variar la melodía al cambiar de fase. |

- Reutilizar las salas y los umbrales de vida actuales. Dar a cada zona una iluminación y una silueta reconocibles. Mantener el suelo despejado donde aparecen avisos de área.
- En `musica.rs` y `sonido.rs`, variar el arreglo al completar frases y reservar un motivo propio para cada jefe. Mantener el bombo estable. Con música externa, comunicar las fases con animación y efectos breves. Sin pulso, conservar los avisos temporales.
- Verificar volumen, detección de tempo y continuidad del bucle completo. Medir memoria y tiempo de arranque antes de añadir más pistas sintetizadas.

**Salida** — Comparar con las oleadas originales usando las mismas semillas. Medir duración, daño recibido y derrotas por héroe. Preguntar qué cambio de estrategia exigió cada encuentro. Extender al Rey y al resto de la cripta solo si se distinguen las tres peleas.

## 5. Dar motivos para volver · P2 · esfuerzo medio a alto

- Mostrar en la elección de mejoras qué cambia con el equipo actual. Probar tres estilos con las reliquias existentes, centrados en movilidad, efectos elementales y defensa. Explicar qué se conserva al romperse un arma.
- Ampliar `tests/equilibrio.rs` con armas prestadas, ataques a distancia, los tres remates y distintos tempos. Comparar supervivencia además de daño. Investigar si una combinación domina en todos los encuentros antes de ajustar valores.
- En Sin fin, probar una regla opcional por bloque de cinco oleadas. En Duelo, añadir revancha inmediata y práctica contra el último rival. Después, ofrecer un desafío de semilla fija con récords separados y recompensas cosméticas.

**Salida** — Completar partidas con dos estilos distintos por héroe, verificar que la revancha reinicia estados y que los récords de desafíos no sustituyen los normales.

## Verificación en cada entrega

1. Guardar una referencia antes de cambiar el juego. Ejecutar `cargo test --offline` y registrar aparte las pruebas ignoradas que necesitan música real.
2. Comparar capturas con `DUELO_CAPTURA` y `DUELO_ESCENA`. Usar `DUELO_MEDIR=60` en compilación de lanzamiento, con el mismo equipo y calidad. Comparar tiempo de cuadro del percentil 95, tirones y resolución efectiva. Investigar regresiones superiores al 10 % como umbral inicial.
3. Probar manualmente teclado, mando, música propia, externa y silencio. El piloto automático sirve para detectar regresiones y no mide por sí solo si una señal se entiende.
4. Antes de distribuir, arrancar desde una carpeta limpia con ejecutable y recursos, comprobar licencias, abrir un registro anterior y verificar que los ajustes y récords sobreviven al reinicio.

**Orden recomendado** — Probar primero el duelo local. Seguir con los casos de puntuación y la prioridad de amenazas. Trabajar la práctica sobre esas reglas. Validar después los tres encuentros y decidir con esos resultados cuánto contenido ampliar. Dejar nuevas salas, héroes y sistemas de progresión permanente para una revisión posterior.

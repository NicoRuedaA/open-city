# Revisión del vídeo del 22 de diciembre de 2026

Qué se ha hecho con cada punto de la revisión de `2026-12-22 20-21-11.mp4`.
Rama `revision-video`, sobre `main` 92cc0f8.
Imágenes de antes (izquierda) y después (derecha), solo en este equipo:
`/mnt/active/open-city/logs/revision-video-antes-despues.jpg`.

## Técnicas

| Punto | Causa encontrada | Qué se ha hecho |
| :--- | :--- | :--- |
| Coches que salen disparados al subir | En el primer instante el coche robado pesaba 12 kg en vez de 1.200 y la suspensión lo lanzaba | El peso se calcula antes del primer paso. Los coches volcados se tratan aparte |
| Caídas de fps (00:02-00:22 y 00:48-00:54) | Coinciden con otro proyecto compilando y con su juego llenando la memoria de vídeo, no con el edificio ni el monumento | Nada que corregir en la escena; medido otra vez abajo |
| Física y reglas | Ver el commit `cdb8469` | Coches, autobús, caídas, setos y escombros con reglas coherentes |
| Destrucción | Las fachadas se partían en láminas sin nada detrás | Habitaciones detrás, caída por partes, losas con grueso, hojas y polvo |
| Tráfico atascado | Los coches no sabían rodear un obstáculo | Rodean coches quemados y patrullas paradas; los atascados se recolocan sin que se vea; los restos se retiran a los 80 s fuera de la vista |
| Policía | Las patrullas daban vueltas a la manzana sin bajarse nadie; los agentes se pisaban y andaban en el sitio | Frenan cerca, bajan por las dos puertas, guardan distancia, detienen desde lados distintos y se cubren tras los coches. Pistola en mano desde dos estrellas |
| Caídas de personas | Giraban como una tabla | Cuerpo articulado |
| Textos en pantalla | Pequeños y sin contexto | Legibles; los controles cambian a pie y al volante |

## Gráficas

| Punto | Qué se ha hecho |
| :--- | :--- |
| Coches | Carrocerías nuevas con brillo, patrulla rotulada, coche quemado oxidado y sin lunas |
| Efectos | Explosiones, chispas, marcas, polvo y agua de la fuente rehechos |
| Pelo | La cuadrícula oscura eran tiras de mechones iluminadas como paredes; ahora reciben la luz de la cabeza (`tools/rocketbox/hair_normals.py`) |
| Hombro izquierdo | El codo se doblaba dentro del pecho; ahora pasa por delante y el hombro acompaña |
| Autobús y tótem | Letrero, frontal y cabecera nítidos encima de la textura original |
| Luz y bordes | Sombras de contacto, niebla, barrio y horizonte vestidos, y suavizado que acumula fotogramas: rejillas y barandillas salen completas |

## Comprobado en la partida

`OC_PRUEBA=reglas` recorre estas reglas dentro del juego real, en unos dos
minutos, y deja lo medido en `logs/reglas.txt`.

| Regla | Resultado |
| :--- | :--- |
| Subir al autobús por el morro, a 7,3 m de su centro | Sube a la primera; no salta |
| Autobús alcanzado por misiles | Queda al 25 % con uno y arde con el segundo |
| Subir a un vehículo quemado | No deja: «Está calcinado: no arranca» |
| Coche volcado con el jugador dentro | Se endereza solo; sigue dentro y con vida 100 |
| Caer dentro de un seto | Lo atraviesa hasta el suelo, sin daño |
| Caídas de 0,8, 3 y 9 m | Vida 100, 100 y 77 |
| Diez segundos andando sobre cascotes quietos | Sin daño |
| Reaparecer encima de los cascotes | Sitio despejado en 2 m a la redonda, sin daño |
| Autobús quemado cortando la avenida | Se retira a los 80 s, sin verse |
| Coches atascados | A los 50 s pasan a otra calle, sin verse ni antes ni después |
| Policía con cinco estrellas | Hasta 8 de 10 agentes tras un coche; ninguno encima de otro |

| Diez toneladas de hormigón sobre una palmera | Cae y se queda tendida |
| Lo mismo sobre una marquesina | Se rompe en trozos |
| Agente alcanzado por una explosión | Vuela y cae con el cuerpo suelto |

Fallos encontrados con esta prueba y corregidos:

- **Patrullas que no se iban.** Se quedaban más de un minuto paradas si otro
  coche tapaba su puerta, y las demás se amontonaban detrás. Ahora los agentes
  suben al llegar a la carrocería.
- **Agentes invisibles.** En la plaza, cada delito nuevo les pedía una ruta por
  el mapa del otro barrio; al no existir, el juego los ocultaba.
- **Palmera que se esfumaba.** El hormigón la tumbaba y la borraba en menos de
  un segundo.
- **Pared lisa tras el derrumbe.** El edificio de detrás no tenía nada dibujado
  en ese lado. Ahora enseña la huella de los pisos: pinturas, azulejos,
  forjados cortados, tabiques y escalera.
- **Cubos verdes al romper maceteros.** Los trozos son de barro; el verde sale
  solo en hojas.
- **Bloques con sombras en diagonal.** Cada cara se rompía en cuatro triángulos
  desde el centro, como papel doblado. Ahora la luz pasa suave por toda la cara.
- **Tabiques invisibles y listones en el aire.** A la mitad de los tabiques de
  los pisos solo se les dibujaba la tapa y la base: se chocaba con ellos sin
  verlos, y al romper el edificio parecían listones flotando. Los muebles, además,
  se dibujaban del revés. Corregido en el generador (v14) y rehechos los 14 frentes.
- **Taxi con manchas negras.** Algunos trozos de la chapa cogían el dibujo de las
  ventanillas. `tools/meshy/limpia_taxi.py` los manda a una zona blanca.
- **Trozos colgando sobre el vacío.** Un trozo enganchado en el borde de un piso
  se daba por apoyado tras tres empujones. Ahora se suelta y cae. En el derribo
  del primer edificio quedaban cinco; ahora ninguno desde el segundo 30.

Mirado también con la versión final, tras derribar el primer edificio: ningún
cascote dentro de la xurreria; los planos azules son las puertas de los pisos,
pegadas a su pared; mesa, sillas y sombrilla salen cada una por su lado; y con
un coche quemado en la avenida, los demás lo rodean y la cola avanza con el
semáforo durante 160 s.

## Fluidez

Escena de derribo sin límite de pantalla, una pasada por caso. «Antes» es la
rama tras corregir los fallos y antes de los cambios gráficos.

| | 1080p antes | 1080p ahora | 1440p antes | 1440p ahora |
| :--- | ---: | ---: | ---: | ---: |
| Plaza intacta (fps) | 192 | 172 | 157 | 131 |
| Derribo, media (fps) | 91 | 84 | 90 | 82 |
| Derribo, segundo más lento (fps) | 79 | 66 | 68 | 62 |
| Derribo, peor fotograma (ms) | 23 | 34 | 26 | 40 |

Con la versión final a 1080p y el ordenador libre, ocho pasadas: media de 89 fps
y entre 62 y 70 en el segundo más lento, con 1.600 trozos cayendo a la vez.

La mejora sale de no repasar en cada paso las 14.000 piezas quietas de la ciudad
(`city_physics/src/still.rs`): 1,2 ms menos por paso, con el mismo resultado.

Otros programas sí lo bajan de 60. En una novena pasada arrancó el panel de uso
del escritorio (`omarchy-agent-usage-update`, cada 15 minutos): ocupó 8 núcleos y
hasta 14 GB de memoria, y el juego cayó a 24 fps con un tirón de 179 ms.

Se probó a simplificar la física cuando el juego va lento. No mejoró (81-84 fps
de media, 59-64 en el peor segundo) y se quitó. Compilar con más optimizaciones
tampoco cambió nada.

Los dos sitios exactos del vídeo, con la versión final (una pasada por caso,
segundo más lento en fps; en el vídeo bajaban a 17-28 y a 12):

| | 1080p quieto | 1080p disparando | 1440p quieto | 1440p disparando |
| :--- | ---: | ---: | ---: | ---: |
| Primer edificio (00:02-00:22), 16 misiles | 161 | 87 | 127 | 73 |
| Monumento (00:48-00:54), 8 misiles | 136 | 92 | 108 | 79 |

El peor fotograma fue de 30 ms; en el vídeo hubo tirones de 217 a 333 ms.

## Límites

- La policía dispara desde tres estrellas (decidido el 2026-12-23), con mala puntería y por
  turnos. No tira si hay una pared, un coche u otra persona en medio, ni mientras detiene a
  alguien. Cada bala quita 8 de vida, 3 dentro de un coche. Corriendo al descubierto acierta
  más o menos una de cada cinco. Los valores están en `crates/city_app/src/police_fire.rs`.
- Las 11 pruebas automáticas que fallaban se pusieron al día el 2026-12-23: pasan las 220.
- `city_tools validate` sigue dando los mismos 13 errores de tamaño que antes
  de esta rama.

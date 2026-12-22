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

## Fluidez

Escena de derribo sin límite de pantalla, una pasada por caso. «Antes» es la
rama tras corregir los fallos y antes de los cambios gráficos.

| | 1080p antes | 1080p ahora | 1440p antes | 1440p ahora |
| :--- | ---: | ---: | ---: | ---: |
| Plaza intacta (fps) | 192 | 172 | 157 | 131 |
| Derribo, media (fps) | 91 | 84 | 90 | 82 |
| Derribo, segundo más lento (fps) | 79 | 66 | 68 | 62 |
| Derribo, peor fotograma (ms) | 23 | 34 | 26 | 40 |

## Límites

- La policía apunta, pero no dispara: cambia la dificultad y queda por decidir.
- 11 pruebas automáticas fallan igual que antes de empezar; 202 pasan.
- `city_tools validate` sigue dando 13 errores de tamaño en parcelas que esta
  rama no toca.

# Revisión del vídeo del 23 de diciembre de 2026

Qué se ha hecho con cada punto de `2026-12-23 07-19-27.mp4`. Rama
`revision-video-23`, sobre 0990d7d. Imágenes de antes y después, solo en este
equipo: `/mnt/active/open-city/logs/revision-video-23-antes-despues.jpg`.

## Importante

| Punto | Causa encontrada | Qué se ha hecho |
| :--- | :--- | :--- |
| Trozos flotando | Bastaba con que una pieza tocase algo para darla por sujeta, aunque fuese por un solo borde | Las piezas caen al perder el equilibrio; los muebles, con su suelo. En 84 bombardeos simulados: de 9 suelos colgando a 0 |
| Cámara | Miraba si había obstáculos con una línea sin grosor | Tiene grosor, se acerca suave y no entra en los muros. Farolas y troncos se vuelven transparentes si tapan. De 33 saltos (hasta 3,1 m) a algún acercamiento de medio metro |
| Pabellones | Eran un bloque macizo | Pilares, dinteles, cristales, toldo y tejado por piezas; cada una sabe en cuáles se apoya. Dentro hay mostrador, estantes y mesas |
| Estación de Sóller | Igual | Igual, con marquesina por tramos: cada uno cae si pierde su poste o su pared |
| Tren | No recibía daño | Se abolla donde pega el misil, frena y no vuelve a andar; con el segundo, arde. Lo cambian por otro a los 120 s, si nadie lo ve |
| Fogonazo | El humo salía hacia atrás, justo hacia la cámara | Pequeño y pegado al tubo; estela fina |
| Policía | — | Su forma de disparar no se ha tocado. En tres pasadas de 20 s: con tres estrellas, 14-16 disparos y 2-4 aciertos; con cinco, 9-32 y 2-7; con dos, ninguno. No se ha medido si se ponen en fila ante el que dispara |

## Detalles

| Punto | Qué se ha hecho |
| :--- | :--- |
| Avisos | Solo salen si cambia el nivel o vienen más coches |
| Reloj | Base cerrada por debajo; al caer se parte en cascotes de piedra y pizarra |
| Gente | Huía, pero seguía avanzando por su recorrido y acababa pasando por delante del que dispara. Ahora lo deja, rodea los muros y vuelve andando al calmarse. También la asustan los tiros de la policía |
| Árboles | Dejan tierra removida, terrones y raíces rotas |
| Farola caída | Se frena cuando ya está tumbada; solo la mueve un coche que la empuje |
| Monumento | Cascotes de piedra con cantos mordidos |
| Autobús quemado | Ventanas huecas, óxido y hollín (`tools/meshy/quema_bus.py`); también se abolla |
| Rectángulos negros (3:01) | Era el interior del muro gris: la cámara se metía dentro. En ese muro, 0 fotogramas dentro |

## Fluidez

1080p, sin límite de pantalla, una sola partida abierta. Media de fps de dos
pasadas (tres en el edificio grande).

| | Antes | Ahora |
| :--- | ---: | ---: |
| Plaza | 155 | 154 |
| Pabellones intactos | 172 | 168 |
| Estación intacta | 180 | 175 |
| Tres misiles a un pabellón | 172 | 160 |
| Tres misiles a un edificio | 158 | 150 |
| Derrumbe de un edificio grande | 127 | 127 |

Baja entre un 1 y un 7 %, sobre todo al romper un pabellón, que antes era
macizo y no soltaba trozos. El segundo más lento de esas escenas, 139 fps.
En el derrumbe grande: 72 antes y 73 ahora.

## Cómo repetirlo

- `OC_PRUEBA=flotan`: derriba edificios y cuenta lo que queda en el aire.
- `OC_PRUEBA=camara`: da vueltas en ocho sitios estrechos y mide saltos.
  `OC_PRUEBA_CASOS=6` empieza por el séptimo.
- `OC_GENTE="x,z"`: cuenta cada segundo la gente cerca de un punto.
- `OC_CAM="a:bus EMT;dx,dy,dz"` y `OC_MISILES="t;a:bus EMT;dx,dy,dz"`: siguen
  a un vehículo por su nombre y le disparan.

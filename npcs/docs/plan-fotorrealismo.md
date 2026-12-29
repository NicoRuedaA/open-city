# Plan: revisión nocturna de fotorrealismo (28-12-2026)

Encargo: revisar en bucle todos los aspectos del generador, rigging y animación
incluidos, para acercarlo a una fotografía.

## Reglas

- `SF1` y `SF2` no cambian: 0 píxeles distintos. No se toca `shaders/classic/`.
- `SF3` a `SF7` conservan identidad y medidas; la imagen sí puede cambiar.
- Cada cambio se compara antes/después; si no mejora a simple vista, se retira.
- Ningún material sin licencia comprobada. Sin commits ni push.

## Diagnóstico de partida

Retratos de 900 a 1 800 px y cuerpos de 2 000 px, jugadores y gente de un pueblo.

| N.º | Defecto | Dónde se ve |
|---|---|---|
| 1 | El busto es una capa sin brazos: hombros de poncho y cuello de aro | Todos los retratos |
| 2 | Nadie mira a la cámara: los ojos miran al frente de una cabeza girada 22° | Retratos por defecto |
| 3 | Pelo de peluca: masas laterales separadas, borde duro en la frente | Melenas y medias melenas |
| 4 | Cejas dibujadas: línea oscura en el extremo, pelos gruesos | Primeros planos |
| 5 | Línea negra dentada y muesca en el contorno de la mandíbula | Adultos, lado lejano |
| 6 | Pestañas de muñeca: iguales, largas y en abanico, también en hombres | Primeros planos |
| 7 | Blanco del ojo visible bajo el iris | Mirada al frente |
| 8 | Piel lisa a media distancia: poco contraste especular | Primeros planos |
| 9 | Triángulo negro entre las puntas del cuello de la camisa | Ropa de calle |
| 10 | Ropa inflada, sin arrugas finas; pellizcos en el pecho | Cuerpos |
| 11 | Rigging y animación: por revisar | `BodyGenerator::rigged` |

## Seguimiento

| N.º | Estado | Resultado |
|---|---|---|
| 1 | Hecho | Los retratos llevan el cuerpo vestido hasta el pecho (`--body bust`); los hombros giran respecto a la cabeza |
| 2 | Hecho | La mirada va a la cámara (`Gaze::Toward`), también en cuerpos enteros |
| 3 | Hecho | Tono más natural, volumen que crece poco a poco desde la raya y raíces claras en el pelo claro y cano; pelos cortos en la raya y en el nacimiento del pelo, degradados en el pelo rapado y rizos que siguen la cabeza. |
| 4 | Hecho | Las puntas de cejas y barba se desvanecen |
| 5 | Hecho | Contorno limpio con el doble de resolución interna |
| 6 | Hecho | Pestañas más finas y desiguales |
| 7 | Hecho | Globos oculares rígidos y párpados que siguen al ojo |
| 8 | Hecho | Color vivo de la piel; brillo completo y exposición propia en las pieles oscuras; interior de la boca en sombra |
| 9 | Hecho | Cuellos abiertos con piel debajo |
| 10 | Hecho | Arrugas en el sombreado, bajos limpios, camisas de faldón curvo, rayas rectas hasta la sisa y calcetines bajo el pantalón; pliegues desde el cuello y cuellos que ceden ante la garganta |
| 11 | Hecho | 68 músculos de la cara, parpadeo y habla; diez movimientos con pasos medidos en personas reales; huesos de torsión y movimientos en `Rig`; ritmo según la estatura y velocidad real de cada persona; pelo largo con inercia y películas con el obturador abierto (`--takes`) |
| Suelo | Hecho | Hierba y tierra nítidas junto a los pies, desenfocadas con la distancia y movidas al paso en las películas |
| Biblioteca y editor | Hecho | `bevy_face` viste los retratos y mira a la cámara; el editor tiene los 68 músculos y la mirada a la cámara |
| Edad | Hecho | Segunda capa en `wrinkles.png` con las arrugas que solo tiene la piel mayor (labios, mejillas, párpados y comisuras), según la edad y el rasgo de cada persona; las barbas blancas ya no oscurecen la piel |
| Infancia | Hecho | Los niños tienen el nacimiento del pelo bajo y redondeado, y las primeras barbas son cortas, claras y con las mejillas casi limpias |
| Cabeza y cuello | Hecho | Sin el bulto que el cierre de la boca dejaba en la nuca de casi todos, sin manchas en el cuello por tela que no se dibuja y sin pliegues oscuros en triángulos grandes |
| Ropa | Hecho | Tela vaquera con lavado y costuras; el dibujo de la tela va fijo a ella al moverse; rayas y cuadros siguen la tela sobre los hombros; cuellos de camisa con bordes rectos; pantalones que ya no se enganchan en las botas |
| Nacimiento del pelo | Hecho | Baja por detrás de las orejas hasta la nuca, con patillas según la persona; el pelo de detrás de la oreja se queda detrás; los lados de la cresta son un rapado con sus puntos |
| Rizos y afro | Hecho | El cráneo ya no se transparenta en el afro; los rizos largos varían de grosor y paso, y su peso redondea la silueta |
| Trenzas, rastas y recogidos | Hecho | Trenzas tupidas de tres cabos planos que se cruzan, atadas y con la punta suelta; rastas y torcidos cortos que caen y cubren la cabeza; raíces del tono del pelo en las sienes |
| Barba | Hecho | La luz atraviesa las barbas claras; bigotes más poblados y de pelo más grueso que el de la barba |
| Gorros y cintas | Hecho | La oreja ya no atraviesa el pelo largo que sale por debajo |
| Boca | Hecho | El interior del labio ya no asoma por las comisuras al sonreír, tampoco en las películas ni en las mezclas de músculos |
| Gafas | Hecho | Los cristales con antirreflejo ya no devuelven el foco entero |
| Saludo | Hecho | Codo doblado, golpes desiguales y el cuerpo que acompaña |
| Otros | Hecho | Suelo del estudio con sombra, gafas de sol en la calle y manos relajadas |

## Comprobación final

- `cargo clippy` sin avisos, todas las pruebas correctas y 156 imágenes de `SF1` y `SF2` sin un píxel distinto.
- Tiempo por retrato de 400 px, en tandas de 60: 0,064 s antes; 0,087 s ahora con el busto vestido (1,34 veces) y 0,056 s con `--body no`. La tela da el mismo resultado exacto que antes de acelerarla.
- Datos: 46,0 MB antes y 47,3 MB ahora.

## Defectos corregidos al final

- Raya de los semirrecogidos rubios: raíces cálidas en lugar de oliva.
- Sienes canosas: ya no tiñen toda la melena suelta.
- Oreja bajo los gorros: con pelo largo queda aplastada junto al borde.
- Sonrisa de los niños: sin hoyo oscuro junto a la comisura.
- Barbas delante de cuellos claros: sin píxeles sueltos brillantes.

## Pendiente

- Alguna mota suelta bajo la barbilla con barba negra y cuello blanco, visible solo al ampliar.

# Plaza realista, fase 1: suelo y trazado

Fase 1 de [PLAN_PLAZA_REALISTA.md](PLAN_PLAZA_REALISTA.md): carriles, isletas, pasos de peatones y
losas en toda la plaza.

## Qué se ha mirado

- **Ortofoto PNOA del IGN** (CC BY 4.0): qué hay en la avenida real. No se distribuye ni se copia.
  La planta del juego está recolocada a mano, así que guía el aspecto, no la posición al metro.
- **Texturas nuevas**, todas anotadas en [FUENTES_Y_LICENCIAS.md](FUENTES_Y_LICENCIAS.md): asfalto y
  hormigón de Poly Haven (CC0); pintura, «BUS», botones táctiles y tapa de registro, dibujo propio.

## Diferencias encontradas y qué se ha hecho

| Zona | Antes | En la ortofoto | Ahora |
| :--- | :--- | :--- | :--- |
| Calzada | Gris liso | Asfalto con parches | Asfalto con relieve, parches y tapas de registro |
| Líneas | Trazos torcidos y una línea amarilla en el centro | Blancas y alineadas | Blancas y paralelas a la calle; continuas antes de pasos y semáforos |
| Centro de la avenida | Nada | Isletas con setos | Cinco isletas con bordillo, césped, setos y bolas rompibles, con huecos para cruzar |
| Pasos de peatones | Tres, con bandas irregulares | Anchos, con línea de detención | Siete, con bandas iguales, línea de detención, bordillo rebajado y suelo de botones |
| Paradas y giros | Sin marcas | «BUS», zigzag y flechas | Rótulo, zigzag amarillo y flechas según los giros que hacen los coches |
| Aceras y explanadas | Losa casi negra o suelo desnudo | Suelo claro en paños | Baldosa clara con bordillo de piedra e hiladas oscuras; las losas grandes siguen en el monumento |

## Errores de trazado corregidos

Al superponer calles, edificios y tráfico aparecieron fallos que la pintura no podía tapar:

- **Calle del borde este:** atravesaba cuatro edificios y los coches pasaban por dentro. Se quita; la
  avenida termina con un cambio de sentido.
- **Calle junto al parque:** la tapaban el césped, la zona infantil y una losa, y tenía en medio el
  reloj, una farola, un banco, una papelera y pilares del Intermodal. Ahora está libre: el parque es
  7,6 m más estrecho por ese lado, la cubierta del Intermodal pasa de 60 a 44 m de ancho y los
  pabellones se mueven 3 m.
- **Calle entre el Intermodal y los pabellones:** pasa a ser peatonal, como en la ortofoto.
- **Avenida:** la calzada pasa de 22 a 17 m, con cuatro carriles de unos 3,5 m. Las aceras ganan 2,5 m por
  lado y los coches ya no rozan el edificio del norte.
- **Marquesinas:** más cerca del bordillo. Una tapaba media salida de un paso de peatones.
- **Coches:** ya no se quedan parados encima de los pasos de la avenida.

Líneas de detención, flechas y paradas se dibujan a partir de los mismos datos que usan los coches,
así que no pueden dejar de coincidir.

## Comprobado (2026-12-22)

| Prueba | Cómo se repite | Resultado |
| :--- | :--- | :--- |
| Andar por las calles | `OC_PRUEBA=paseo OC_PRUEBA_CALLES=1` | Llega a los 18 puntos: dos pasos de la avenida, un hueco de la mediana y la calle del parque |
| Romper la mediana | `OC_PRUEBA=explosion OC_PRUEBA_CLASES=Planter OC_PRUEBA_CALLES=1` | El seto se rompe en trozos |
| Carriles libres | `cargo test -p city_render plaza` | Prueba nueva: nada con choque en los carriles y ningún coche sobre acera o mediana |
| Tráfico | `cargo test -p city_sim traffic` | Sin choques en cuatro tráficos distintos, dos de los cuales chocaban antes. Coches parados sobre los pasos: de 14.192 a 6 instantes en la misma simulación |
| Tests | `cargo test --release --workspace` | 175 pasan y 11 fallan: los mismos 11 de antes |

`reload_with_saved_collapses_spawns_no_debris` falla a veces con el equipo cargado (1 de 16). Es un
fallo de carga de parcelas, en código que esta fase no toca.

### Fluidez

RTX 4060, 1920x1080, `OC_PRUEBA=1`, pasadas alternadas. El equipo estaba retransmitiendo la pantalla,
así que las cifras son más bajas que las de la fase 0 y solo sirven para comparar entre sí. Se
descartan las pasadas con otros programas pesados y una de antes que salió a 3 fps.

| Medida | Antes (`4d52c94`), 2 pasadas | Después, 3 pasadas |
| :--- | :--- | :--- |
| Plaza intacta, media | 166 y 152 fps | 164, 165 y 165 fps |
| Derribo, media | 56 y 54 fps | 57, 54 y 54 fps |
| Derribo, segundo más lento | 40 y 34 fps | 39, 39 y 35 fps |
| Derribo, peor fotograma | 44 y 50 ms | 44, 41 y 51 ms |

Lo nuevo no cuesta fluidez. Falta confirmar el mínimo del plan (60 fps y 33 ms en el derribo) con el
equipo sin retransmitir.

## Qué queda pendiente

- La planta del edificio de la acera norte, hacia x 319, sobresale unos 30 cm sobre el bordillo y
  corta ahí la acera. Moverlo es cambiar la parcela, no el suelo.
- El bus articulado puede quedarse sobre un paso si para él solo en el semáforo.
- Coches, árboles de copa redonda y los demás edificios siguen como estaban: son de otras fases.

## Decisión

Nico dio el visto bueno a esta fase el 2026-12-22. Lo siguiente es la fase 2 del plan.

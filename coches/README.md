# Los coches y car-editor

Aquí está todo lo de los coches de Open City: los coches, sus modelos de Blender, cómo se conducen y **car-editor**, un programa para verlos, conducirlos y cambiarlos en una explanada cuadrada con líneas, sin abrir el juego.

El juego y car-editor usan los mismos archivos. Lo que guardas en car-editor sale en el juego la próxima vez que lo abras.

## Abrirlo

```bash
coches/abrir.sh
```

La primera vez tarda varios minutos en prepararse. Después abre en segundos, con el último coche que estuviste probando.

## Qué se ve

- **Izquierda:** los coches, con foto, buscador y filtro por clase. Los que tienen cambios sin guardar llevan un punto amarillo.
- **Derecha:** lo que se puede cambiar, en cinco pestañas.
- **Abajo:** velocidad, marcha, nitro y dos gráficas con lo que ha hecho el coche en los últimos 15 segundos.

| Pestaña | Para qué |
| :--- | :--- |
| Conducción | Motor, frenos, agarre, peso, suspensión y ruedas. Se nota al momento, sin parar el coche |
| Ficha | Nombre, clase, etiquetas, frecuencia, colores y postura del conductor |
| Modelo | Los tres niveles de detalle, las piezas, las medidas y la vuelta por Blender |
| Ensayos | El coche se conduce solo y mide 0 a 100, 400 metros, frenada y agarre. Compara con la vez anterior |
| Ver | Cámaras, sitios de la explanada, sonido, humo, llamas del nitro, cámara lenta y dibujos encima del coche (caja de choque, suspensión, fuerzas…) |

## Teclas

| Tecla | Qué hace |
| :--- | :--- |
| W S A D o flechas | Conducir |
| Espacio | Freno de mano |
| Mayús | Nitro |
| C | Cámara lenta mientras se pulsa |
| G | Conducción de ciudad (con ayudas) o clásica |
| V | Cambiar de cámara |
| R | Enderezar el coche |
| Inicio | Volver al centro, sin golpes |
| Re Pág y Av Pág | Coche anterior y siguiente |
| P y punto | Pausa, y avanzar un paso |
| M, + y − | Silencio y volumen. Se recuerda para la próxima vez |
| Ctrl+S | Guardar |
| F1 | Esconder los paneles |

El ratón gira la cámara al arrastrar y acerca con la rueda. En la cámara libre, con el botón derecho pulsado, W A S D y Q E la mueven. También vale un mando.

## La explanada

Un kilómetro de lado, con líneas cada 1, 10 y 100 metros. La línea roja va de lado a lado y la azul, de delante atrás. Tiene una recta de 960 m, eslalon, rampas, badenes, suelo irregular, cuestas, esquinas de calle, círculos para girar, y un muro con cajas para chocar. Se va a cada sitio desde la pestaña Ver.

## Qué se guarda y dónde

Nada se escribe hasta pulsar Guardar. Si cierras con cambios pendientes, pregunta.

| Archivo | Qué lleva |
| :--- | :--- |
| `listos/<coche>/ficha.toml` | La ficha y la velocidad punta |
| `listos/<coche>/conduccion.toml` | Los demás ajustes de conducción, solo los que cambian |

El juego los lee al abrirse: si lo tienes abierto, ciérralo y vuelve a abrirlo. Las patrullas no usan `conduccion.toml` en el juego: corren más o menos según las estrellas que lleves.

## Cambiar el dibujo de un coche

1. Pestaña Modelo, «Abrir en Blender». Abre `modelos/<coche>/2_aligerado/<coche>.blend`.
2. Cambia lo que quieras y guarda en Blender.
3. «Rehacer desde Blender». Tarda alrededor de medio minuto y el coche se actualiza solo.

Lo que había antes queda en `copias/<coche>/<fecha>/`. Para volver atrás, copia esos archivos a `listos/<coche>/`. Si algo falla a medias, el coche sigue como estaba.

En las seis `patrulla`, no cambies el nombre de las piezas ni de los materiales: el conversor las reconoce por él.

## Añadir un coche nuevo

Está en [COCHES.md](../docs/COCHES.md). Para poder rehacerlo desde el panel, guarda además su `.blend` en `modelos/<coche>/2_aligerado/<coche>.blend`.

## Remolques, orugas y gigantes

117 vehículos llevan remolque, se doblan, van sobre orugas o son enormes (`conjunto.json` y `remolque1/`… en su carpeta). **Solo se ven enteros en car-editor.** El juego aún no lee ese archivo, así que llevan `frecuencia = 0` y no salen por sus calles ([pendientes](docs/pendientes.md)).

## Carpetas

| Carpeta | Qué hay | ¿En git? |
| :--- | :--- | :--- |
| `listos/` | Los [619 coches](docs/vehiculos.md), listos para el juego y para car-editor | Sí |
| `modelos/` | Los `.blend`: `1_original` (como venían) y `2_aligerado` (los que se editan) | No |
| `miniaturas/` | Las fotos de la lista | Sí |
| `fotos/` | Las de la guía de car-editor | Sí |
| `docs/` | Lo que falta por hacer y por traer | Sí |
| `copias/` | Lo que se sustituye al rehacer un modelo | No |
| `tools/` | Los conversores de Blender al juego | Sí, menos `ktx/` |
| `ficha/` | Lee la ficha, los ajustes y las medidas de cada coche | Sí |
| `conduccion/` | Cómo se conduce un coche, con sus ajustes ([CONDUCCION.md](../docs/CONDUCCION.md)) | Sí |
| `efectos/` | Cómo suena un coche, el humo de las ruedas, y las llamas y estelas del nitro | Sí |
| `src/`, `tests/` | Car-editor y sus pruebas | Sí |

`modelos/*/1_original` comparte espacio en disco con la biblioteca `coches-open-city`: no ocupa el doble, y borrar una de las dos no afecta a la otra. **No los edites encima**: trabaja siempre sobre `2_aligerado`. Los originales de los siete coches que se citan más arriba son copias de los de `Downloads/MW-Coches-Blender`.

## Pendiente

- [ ] Probar con un mando de verdad
- [ ] Oír el motor, las ruedas y los golpes, y decir si el volumen está bien (`efectos/src/sound.rs`)
- [ ] Probar los botones «Abrir en Blender» y «Abrir carpeta»
- [ ] Conductor visible, con un NPC propio por defecto para ver cómo queda dentro. Espera a que el movimiento de las personas esté en `npcs/` ([README](../npcs/fabrica/README.md), «Pendiente»). Aquí solo se usan sus personas ya hechas

El tráfico y la gente no van aquí: son otro módulo.

## El repositorio car-editor

[car-editor](https://github.com/NicoRuedaA/car-editor) es una copia de esta carpeta para usarla sin el juego. Da igual dónde se haga un cambio: `tools/sincronizar.sh` lo lleva al otro, si no se ha tocado en los dos a la vez. Lo que se cambia aquí se manda allí como PR ([AGENTS.md](../AGENTS.md#módulos-con-repositorio-propio)). Solo son suyos su `Cargo.toml`, su guía, sus licencias y el cielo.

## Para programar

- `cargo test --release -p car-editor -p car_driving -p car_effects -p car_files` pasa las pruebas de esta carpeta. Las del coche completo están en `crates/city_app/tests/f1_vehicle.rs`.
- `CE_GUION="coche seat_ibiza; tecla KeyW 3; foto /tmp/a.png"` lo maneja sin manos y sin abrir ventana. Las órdenes están en `src/script.rs`. No suena por los altavoces, salvo con `CE_SONIDO=1`.
- `CE_GUION=miniaturas` rehace las fotos de la lista.
- `python3 coches/tools/lista.py` rehace [docs/vehiculos.md](docs/vehiculos.md), la lista de todos. Con `--comprobar` solo dice si está al día.

## Licencias

- **Los 619 vehículos** son obra de [Cdevida](https://github.com/Cdevida), [@NecesitaTu](https://x.com/NecesitaTu) en X. Todos los créditos, en [docs/CREDITOS.md](docs/CREDITOS.md).
- **198 y sus fotos** son de sus colecciones «Coches 3D» y se publican con su permiso. Su ficha aún dice `privado`.
- **Los otros 421 y sus fotos** salen de [Vehículos 3D de España](https://github.com/Cdevida/vehiculos-3D-espa-a), por Cdevida, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/deed.es). Se han modificado: aligerados, con tres niveles de detalle y con su ficha de conducción.
- **Las marcas** son de sus dueños, que no tienen relación con este proyecto.

Todo lo que se pone en `listos/` va a git, y el repositorio es público: no metas un coche que no se pueda publicar. `tools/ktx` es KTX-Software, de Khronos (Apache 2.0).

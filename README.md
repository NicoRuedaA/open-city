# Open City

Juego de ciudad en mundo abierto, de código abierto, hecho con Rust y Bevy. Se recorre a pie o en coche, con policía, encargos, edificios que se derrumban e interiores a los que se entra desde la calle sin pantalla de carga. Cualquiera puede añadir su ciudad, sus coches, sus canciones o su periódico sin programar.

Está en desarrollo: [qué hay y qué falta](#qué-hay-hoy).

## Jugar

Hacen falta [Rust](https://rustup.rs), Git con [Git LFS](https://git-lfs.com) (descarga los modelos, las texturas y el sonido: unos 620 MB, más 1,6 GB de coches, que en disco ocupan unos 7 GB) y una tarjeta gráfica con los controladores al día. Los paquetes de cada sistema están en [ENTORNO_DESARROLLO.md](docs/ENTORNO_DESARROLLO.md); Blender, uv y Claude Code, que también salen ahí, no se necesitan para jugar.

```bash
git clone https://github.com/NicoRuedaA/open-city.git
cd open-city
git lfs install --local
git lfs pull
cargo jugar
```

No hay que preparar nada más. La primera vez tarda, porque compila el juego entero. En los primeros segundos pueden faltar paredes: la tarjeta gráfica prepara sus dibujos y los guarda para las siguientes. La luz de cada barrio también se calcula sola mientras se juega, más o menos un minuto por barrio y una sola vez; hasta entonces se ve con una luz más sencilla. Se abre en Palma. Para ir a Murcia, a Santander, a El Burgo de Osma o a la ciudad de ejemplo: «Elegir localidad», en el menú de inicio.

## Controles

| A pie | |
| :--- | :--- |
| W A S D o flechas, ratón | Andar y mirar |
| Mayús / Espacio / C | Correr / saltar / agacharse |
| E | Abrir, comprar, leer, aceptar |
| F | Subir a un vehículo o bajar |
| Clic izquierdo | Puñetazo; apuntando, disparar |
| Clic derecho o R | Apuntar; de cerca, atracar. Con el fusil de francotirador, la rueda acerca |
| 1, 2, 3, 4 / 5 / T | Cambiar de arma / manos vacías / recargar |
| O / N | Color de la mira / cómo se comporta |

| Al volante | |
| :--- | :--- |
| W / S, A / D | Acelerar y frenar, girar |
| Espacio / Mayús / C | Freno de mano / nitro / cámara lenta |
| G | Cambiar el tipo de conducción |
| Q / X | Encender la radio y cambiar de emisora / siguiente canción |

Siempre: **Esc** pausa, **F5** guarda, **F9** carga y **F11** pone la pantalla completa. La lista entera está en el menú, en **Controles**. Las teclas no se pueden cambiar y no hay soporte para mando.

## Comandos

Para jugar basta con el primero. Todos se escriben en una consola abierta en la carpeta del proyecto.

| Para | Comando |
| :--- | :--- |
| **Jugar** | `cargo jugar` |
| Ver, conducir y ajustar los coches | `cargo coches` |
| Probar al protagonista sin ciudad: andar, armas, golpes, coche | `cargo gameplay` |
| Crear y retocar personas | `npcs/abrir.sh` |
| Comprobar que ciudades, coches, canciones y periódicos están bien | `cargo comprobar` |
| Comprobar solo una ciudad | `cargo comprobar murcia` |

**Para quien programa o hace contenido**

| Para | Comando |
| :--- | :--- |
| Pasar las pruebas | `cargo test --workspace` |
| Pasar las pruebas de aceptación, más lentas | `tools/tests-manuales.sh` |
| Jugar viendo la velocidad, con un resumen al salir | `tools/rendimiento.sh` |
| Medir el rendimiento en cualquier ordenador y comparar commits | `python3 tools/benchmark.py` ([guía](docs/BENCHMARK.md)) |
| Rehacer `CREDITS.md` | `cargo run -p city_tools -- credits` |
| Rehacer la gente del juego | `npcs/fabrica.sh` |
| Comparar dos versiones del juego en las mismas vistas | `python3 tools/comparar/comparar.py` (los pasos, al principio del fichero) |
| Medir un edificio de verdad y compararlo con fotos | [reconstructor/LEEME.md](reconstructor/LEEME.md) |
| Rehacer Palma, Manacor, Algaida, Montuïri, Sant Joan o Vilafranca de Bonany desde los datos oficiales, o hacer otro municipio | `python3 tools/ciudades/municipio/rehaz.py manacor` ([cómo](tools/ciudades/municipio/LEEME.md)) |
| Rehacer las demás ciudades | `tools/ciudades/<ciudad>/LEEME.md` |
| Igualar `coches/`, `npcs/` y `reconstructor/` con sus repositorios | `tools/sincronizar.sh` |
| Grabar el tráiler | [tools/trailer/README.md](tools/trailer/README.md) |

**Opciones al arrancar.** Son opcionales; casi todo está también en los menús. Se ponen delante: `OC_CIUDAD=murcia cargo jugar`. En Windows, con PowerShell: `$env:OC_CIUDAD="murcia"; cargo jugar`.

| Opción | Qué hace |
| :--- | :--- |
| `OC_CIUDAD=murcia` | Abre esa ciudad: el nombre de su carpeta en `ciudades/` |
| `OC_TITULO=0` | Entra directamente a jugar, sin la pantalla de inicio |
| `OC_TURISTA=1` | Entra directamente en el modo turista |
| `OC_HORA=21` / `OC_LLUVIA=0` | Empieza a esa hora / sin lluvia |
| `OC_CALIDAD=baja` | Calidad gráfica: `baja`, `media` o `alta` |
| `OC_MUTE=1` | Sin sonido |
| `OC_LUZ=0` / `OC_DESGASTE=0` | Sin la luz calculada / sin el desgaste de las fachadas |

Las demás, para pruebas y capturas, están en [ENTORNO_DESARROLLO.md](docs/ENTORNO_DESARROLLO.md#8-partidas-ajustes-y-variables).

## Qué hay hoy

| | Estado |
| :--- | :--- |
| **Policía** | Cinco niveles de búsqueda, con testigos, persecuciones, detenciones y controles de carretera |
| **Armas y dinero** | Puñetazos, pistola, rifle y lanzacohetes; tienda de armas y taller |
| **Atracos** | A la gente y a los puestos de la calle. Falta atracar tiendas por dentro |
| **Encargos** | Reparto, contrarreloj y aguantar a la policía. Faltan misiones con historia |
| **Vehículos** | Coches, taxi y autobús, con radio. Faltan motos y camiones |
| **Ciudad** | Tráfico con semáforos, gente que reacciona, día y noche, y lluvia |
| **Interiores** | En los edificios hechos por parcelas y en las casas de una ciudad preparadas para entrar (`rooms.toml`). Los de relleno no tienen |
| **Destrucción** | Los edificios por parcelas pierden muros y se derrumban. En los de relleno solo se rompen las fachadas preparadas para ello |
| **Minijuegos** | Uno, de ritmo: «Farmear aura» |
| **Modo turista** | Recorrer la ciudad a pie o con cámara libre (V), sin policía, armas ni daño, y sin tocar la partida |
| **Prensa** | Quioscos con periódicos de verdad, que se descargan al abrirlos |
| **Partidas** | Se guardan por separado para cada ciudad |
| **Agentes de IA** | Un servidor MCP local, apagado de serie, para que un agente mire la partida y actúe en ella: [MCP.md](docs/MCP.md) |
| **Multijugador** | Previsto, sin empezar |

La meta es que se pueda entrar en todos los edificios y derribarlos todos. Lo pendiente está en la [hoja de ruta](docs/06_HOJA_DE_RUTA.md).

## Añadir contenido sin programar

| Qué | Cómo | Comprobarlo |
| :--- | :--- | :--- |
| Una ciudad | Copiar `ciudades/ejemplo` y cambiarla: [CIUDADES.md](docs/CIUDADES.md) | `cargo comprobar mi_ciudad` |
| Un coche | Soltar su carpeta en `coches/listos`: [COCHES.md](docs/COCHES.md). Para verlo, conducirlo y ajustarlo, `cargo coches` | `cargo comprobar coches --all` |
| Una canción | Escribirla en un archivo de texto: [minijuegos/LEEME.md](minijuegos/LEEME.md) | `cargo comprobar minijuegos --all` |
| Un periódico | Decir en un archivo de texto de dónde se descarga: [prensa/LEEME.md](prensa/LEEME.md) | `cargo comprobar prensa --all` |

**Un problema que se repite con los modelos:** si al abrir una ciudad la consola dice `Unsupported vertex attribute format`, algún `.glb` trae las normales en un formato que Bevy no lee. El juego lo abre igual, pero lo carga con muchos más vértices. Se arregla con una orden: [cómo hacerlo](assets/meshy/README.md#problema-recurrente-normales-que-bevy-no-lee).

## Programar

Las pruebas se pasan con `cargo test --workspace`. En GitHub se lanzan a mano, no con cada cambio.

| Carpeta | Qué contiene |
| :--- | :--- |
| `crates/city_app` | El juego: menús, policía, tráfico, gente y encargos |
| `crates/city_render` | Materiales, calles, decorado, tiempo y destrucción visible |
| `crates/city_physics` | Personaje y escombros |
| `crates/city_sim` | Estructura de los edificios, daños, tráfico, rutas de la gente y testigos |
| `crates/city_stream` | Carga y descarga de zonas y niveles de detalle |
| `crates/city_procgen` | Generador de edificios |
| `crates/city_proto` | Formatos de ciudades, parcelas, canciones, periódicos y partidas |
| `crates/city_types` | Tipos básicos compartidos |
| `crates/city_tools` | Comprobador de contenido, créditos e importación |
| `coches/` | Los coches, cómo se conducen y car-editor, el programa para probarlos ([README](coches/README.md)) |
| [`gameplay/`](gameplay/README.md) | Lo que hace el protagonista: moverse, armas, golpes, coche, cámara, sensaciones y mira. Trae su campo de pruebas, sin ciudad |
| `npcs/` | El generador de personas, con su editor, y la fábrica que las convierte en gente del juego ([README](npcs/fabrica/README.md)). Aparte del espacio de Cargo y con otra licencia |
| `reconstructor/` | Herramientas para copiar edificios de verdad: medir, modelar en Blender y comparar con fotos ([guía](reconstructor/LEEME.md)). El juego no las usa |
| `ciudades/`, `minijuegos/`, `prensa/`, `assets/` | Contenido |
| [`data/`](data/LEEME.md) | Los números del motor: distancias de carga y de detalle, en ficheros de texto |
| `tools/` | Programas para preparar modelos y texturas |

Piezas principales: Bevy 0.20.1 (motor), Avian 0.8.0 (física), bevy-tnua 0.33.2 (personaje), y rerecast 0.5.1 con polyanya 0.18.0 (rutas de la gente). Las versiones están fijadas en [Cargo.toml](Cargo.toml), y la de Rust, en [rust-toolchain.toml](rust-toolchain.toml).

## Documentación

Quien trabaje con una IA tiene sus instrucciones en [AGENTS.md](AGENTS.md), y las guías por tarea, en [`skills/`](skills).

- [Visión y alcance](docs/01_VISION_Y_ALCANCE.md)
- [Arquitectura](docs/02_ARQUITECTURA_RUST_BEVY.md) y [estructuras de datos](docs/03_ESTRUCTURAS_DE_DATOS.md)
- [Arte y parcelas](docs/04_PIPELINE_ARTE_Y_PARCELAS.md)
- [Gobernanza y contribuciones](docs/05_GOBERNANZA_Y_CONTRIBUCIONES.md)
- [Hoja de ruta](docs/06_HOJA_DE_RUTA.md) y [registro de decisiones](docs/DECISIONES_FASE1.md)
- [Conducción](docs/CONDUCCION.md) y [aspecto visual](docs/ASPECTO.md)
- [Game feel (`city_feel`)](gameplay/docs/FEEL.md): sacudida, hitstop, cámara lenta, post-FX, conmoción, haptics y ondas de choque
- [Mira CS:GO](gameplay/docs/MIRA.md): cruz nativa con shader WESL, apertura dinámica, hitmarker y ajustes

### Aprendizaje

[`docs/aprendizaje/`](docs/aprendizaje) reúne lo aprendido al hacer cada ciudad: qué se probó, qué falló y cómo se resolvió, para no repetir los mismos errores en la siguiente. [Palma](docs/aprendizaje/palma.md) se hizo desde cero y trae los pasos para hacer otra; [Manacor](docs/aprendizaje/manacor.md), con los programas de Palma, sin dibujar nada a mano; [Algaida](docs/aprendizaje/algaida.md) es un pueblo, con sus monumentos modelados; [Montuïri](docs/aprendizaje/montuiri.md), otro, con el campo del color que tiene y los edificios medidos en fotos; [Sant Joan](docs/aprendizaje/sant_joan.md) y [Vilafranca de Bonany](docs/aprendizaje/vilafranca_de_bonany.md), dos más hechos a la vez con todo lo anterior; [Murcia](docs/aprendizaje/murcia.md) y [Santander](docs/aprendizaje/santander.md) explican cómo traer mapas de otras personas a nuestro motor. [El Burgo de Osma](docs/aprendizaje/burgo_de_osma.md) cuenta cómo se hizo un pueblo real casa a casa.

## Proyectos que lleva dentro

Tres carpetas son proyectos con su propio repositorio. Lo que se cambia en ellas se manda también allí ([cómo](AGENTS.md#módulos-con-repositorio-propio)).

| Carpeta | Proyecto | Autor y licencia | Fuentes |
| :--- | :--- | :--- | :--- |
| `coches/` | [car-editor](https://github.com/NicoRuedaA/car-editor) | NicoRuedaA. Código, MIT o Apache-2.0 | Los 619 vehículos son de [Cdevida](https://github.com/Cdevida), [@NecesitaTu](https://x.com/NecesitaTu) en X: [Vehículos 3D de España](https://github.com/Cdevida/vehiculos-3D-espa-a), CC BY 4.0, modificados ([créditos](coches/docs/CREDITOS.md)) |
| `npcs/` | [npc-generator](https://github.com/NicoRuedaA/npc-generator) | NicoRuedaA. [GPL-2.0](npcs/LICENSE) | Cabeza y cuerpo de Google GNM, piel de Lee Perry-Smith, movimientos de Microsoft Rocketbox y complementos de MakeHuman, entre otras ([lista completa](npcs/README.md#credits)). 30 personas y 901 movimientos de [Cdevida](https://github.com/Cdevida), [@NecesitaTu](https://x.com/NecesitaTu) en X: [Personas 3D](https://github.com/Cdevida/personas-3D), CC BY 4.0 ([cuáles y qué se ha cambiado](docs/PERSONAS_3D.md)) |
| `reconstructor/` | [city-reconstruction](https://github.com/rubmoyanop/city-reconstruction) | Rubén Moyano. [MIT](reconstructor/LICENSE) | Catastro, IGN y OpenStreetMap, que consulta para medir. Los créditos de sus fotos están en [`reconstructor/docs/`](reconstructor/docs) |

## Licencias

- **Código:** [MIT](LICENSE-MIT) o [Apache-2.0](LICENSE-APACHE), a elección de quien lo use. **Menos `npcs/`, que es [GPL-2.0](npcs/LICENSE)**: el juego no lo enlaza, solo lee los modelos que deja hechos. Y `reconstructor/`, que es solo [MIT](reconstructor/LICENSE).
- **Ciudades y parcelas que se aporten:** `CC0-1.0` o `CC-BY-4.0`. Las ciudades hechas con OpenStreetMap van con `ODbL-1.0`.
- **Modelos, texturas y sonido incluidos:** cada conjunto tiene la suya, y no todos se pueden reutilizar libremente. Los de `assets/meshy`, por ejemplo, dependen de las condiciones de Meshy. Antes de usar algo fuera del juego, consulta [FUENTES_Y_LICENCIAS.md](docs/FUENTES_Y_LICENCIAS.md), [CREDITS.md](CREDITS.md) y el archivo de créditos o licencia de su carpeta.

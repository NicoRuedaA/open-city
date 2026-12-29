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
cargo run --release -p city_app
```

La primera vez tarda, porque compila el juego entero. Se abre en Palma. Para ir a Murcia, a Santander o a la ciudad de ejemplo: «Elegir localidad», en el menú de inicio.

## Controles

| A pie | |
| :--- | :--- |
| W A S D o flechas, ratón | Andar y mirar |
| Mayús / Espacio | Correr / saltar |
| E | Abrir, comprar, leer, aceptar |
| F | Subir a un vehículo o bajar |
| Clic izquierdo | Puñetazo; apuntando, disparar |
| Clic derecho o R | Apuntar; de cerca, atracar |
| 1, 2, 3 / 4 / T | Cambiar de arma / manos vacías / recargar |

| Al volante | |
| :--- | :--- |
| W / S, A / D | Acelerar y frenar, girar |
| Espacio / Mayús / C | Freno de mano / nitro / cámara lenta |
| G | Cambiar el tipo de conducción |
| Q / X | Cambiar de emisora / siguiente canción |

Siempre: **Esc** pausa, **F5** guarda, **F9** carga y **F11** pone la pantalla completa. La lista entera está en el menú, en **Controles**. Las teclas no se pueden cambiar y no hay soporte para mando.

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
| **Multijugador** | Previsto, sin empezar |

La meta es que se pueda entrar en todos los edificios y derribarlos todos. Lo pendiente está en la [hoja de ruta](docs/06_HOJA_DE_RUTA.md).

## Añadir contenido sin programar

| Qué | Cómo | Comprobarlo |
| :--- | :--- | :--- |
| Una ciudad | Copiar `ciudades/ejemplo` y cambiarla: [CIUDADES.md](docs/CIUDADES.md) | `cargo run -p city_tools -- validate mi_ciudad` |
| Un coche | Soltar su carpeta en `coches/listos`: [COCHES.md](docs/COCHES.md). Para verlo, conducirlo y ajustarlo, `coches/abrir.sh` | `cargo run -p city_tools -- validate coches --all` |
| Una canción | Escribirla en un archivo de texto: [minijuegos/LEEME.md](minijuegos/LEEME.md) | `cargo run -p city_tools -- validate minijuegos --all` |
| Un periódico | Decir en un archivo de texto de dónde se descarga: [prensa/LEEME.md](prensa/LEEME.md) | `cargo run -p city_tools -- validate prensa --all` |

## Programar

Las pruebas se pasan con `cargo test --workspace`. En GitHub se lanzan a mano, no con cada cambio.

| Carpeta | Qué contiene |
| :--- | :--- |
| `crates/city_app` | El juego: controles, menús, policía, encargos y sonido |
| `crates/city_render` | Materiales, calles, decorado, tiempo y destrucción visible |
| `crates/city_physics` | Personaje y escombros |
| `crates/city_sim` | Estructura de los edificios, daños, tráfico, rutas de la gente y testigos |
| `crates/city_stream` | Carga y descarga de zonas y niveles de detalle |
| `crates/city_procgen` | Generador de edificios |
| `crates/city_proto` | Formatos de ciudades, parcelas, canciones, periódicos y partidas |
| `crates/city_types` | Tipos básicos compartidos |
| `crates/city_feel` | Game feel: trauma, hitstop, cámara lenta, curvas, feedbacks, haptics y ondas de choque (sin Bevy) |
| `crates/city_crosshair` | Mira CS:GO: estilos, apertura, hitmarker y tick sintetizado (sin Bevy) |
| `crates/city_tools` | Comprobador de contenido, créditos e importación |
| `coches/` | Los coches, cómo se conducen y car-editor, el programa para probarlos ([README](coches/README.md)) |
| `npcs/` | El generador de personas, con su editor, y la fábrica que las convierte en gente del juego ([README](npcs/fabrica/README.md)). Aparte del espacio de Cargo y con otra licencia |
| `ciudades/`, `minijuegos/`, `prensa/`, `assets/` | Contenido |
| `tools/` | Programas para preparar modelos y texturas |

Piezas principales: Bevy 0.20.1 (motor), Avian 0.8.0 (física), bevy-tnua 0.33.2 (personaje), y rerecast 0.5.1 con polyanya 0.18.0 (rutas de la gente). Las versiones están fijadas en [Cargo.toml](Cargo.toml), y la de Rust, en [rust-toolchain.toml](rust-toolchain.toml).

## Documentación

- [Visión y alcance](docs/01_VISION_Y_ALCANCE.md)
- [Arquitectura](docs/02_ARQUITECTURA_RUST_BEVY.md) y [estructuras de datos](docs/03_ESTRUCTURAS_DE_DATOS.md)
- [Arte y parcelas](docs/04_PIPELINE_ARTE_Y_PARCELAS.md)
- [Gobernanza y contribuciones](docs/05_GOBERNANZA_Y_CONTRIBUCIONES.md)
- [Hoja de ruta](docs/06_HOJA_DE_RUTA.md) y [registro de decisiones](docs/DECISIONES_FASE1.md)
- [Conducción](docs/CONDUCCION.md) y [aspecto visual](docs/ASPECTO.md)
- [Game feel (`city_feel`)](docs/FEEL.md): sacudida, hitstop, cámara lenta, post-FX, conmoción, haptics y ondas de choque
- [Mira CS:GO](docs/MIRA.md): cruz nativa con shader WESL, apertura dinámica, hitmarker y ajustes

### Aprendizaje

[`docs/aprendizaje/`](docs/aprendizaje) reúne lo aprendido al hacer cada ciudad: qué se probó, qué falló y cómo se resolvió, para no repetir los mismos errores en la siguiente. [Palma](docs/aprendizaje/palma.md) se hizo desde cero y trae los pasos para hacer otra; [Murcia](docs/aprendizaje/murcia.md) y [Santander](docs/aprendizaje/santander.md) explican cómo traer mapas de otras personas a nuestro motor.

## Licencias

- **Código:** [MIT](LICENSE-MIT) o [Apache-2.0](LICENSE-APACHE), a elección de quien lo use. **Menos `npcs/`, que es [GPL-2.0](npcs/LICENSE)**: el juego no lo enlaza, solo lee los modelos que deja hechos.
- **Ciudades y parcelas que se aporten:** `CC0-1.0` o `CC-BY-4.0`. Las ciudades hechas con OpenStreetMap van con `ODbL-1.0`.
- **Modelos, texturas y sonido incluidos:** cada conjunto tiene la suya, y no todos se pueden reutilizar libremente. Los de `assets/meshy`, por ejemplo, dependen de las condiciones de Meshy. Antes de usar algo fuera del juego, consulta [FUENTES_Y_LICENCIAS.md](docs/FUENTES_Y_LICENCIAS.md), [CREDITS.md](CREDITS.md) y el archivo de créditos o licencia de su carpeta.

# Open City — Proyecto Comunitario en Rust + Bevy

Proyecto de simulación urbana en mundo abierto de estilo sandbox, **100 % open source**, con enfoque en **realismo**, **interiores visitables en todos los edificios**, **destrucción estructural modular de todos los edificios** y **colaboración comunitaria desacoplada**.

## Visión del Proyecto
- **Licencia libre:** Código bajo `MIT OR Apache-2.0` (licencia dual, a elección de quien lo use) y assets bajo `CC0-1.0` / `CC-BY-4.0`. Las ciudades hechas con OpenStreetMap van con `ODbL-1.0`. Prohibido cualquier asset, nombre o mapa derivado de propiedades intelectuales comerciales. Los créditos exigidos por `CC-BY-4.0` se generan automáticamente en cada build (documento 05).
- **Todos los edificios visitables y destruibles:** Generación procedural base y reemplazo manual por parcelas estándar. Ambos orígenes producen el mismo contrato de datos (nodos estructurales, portales, volúmenes de habitación y enlaces de navegación).
- **Destrucción estructural modular:** Basada en un grafo dirigido acíclico (DAG) de apoyos, desactivación sincronizada de mallas/colisionadores y fractura modular por nodos con presupuesto por *tick*.
- **Colaboración sin bloqueos:** Separación estricta entre el núcleo en Rust (`crates/`) y el contenido: cada ciudad es una carpeta de `ciudades/`, blindada por validación automática en CI.

## Haz tu propia ciudad
Copia `ciudades/ejemplo`, cambia lo que quieras y ábrela desde el menú, sin programar: [docs/CIUDADES.md](docs/CIUDADES.md).

Los minijuegos tienen su carpeta y sus canciones se escriben en un archivo de texto: [minijuegos/LEEME.md](minijuegos/LEEME.md).

Los coches también se añaden soltando una carpeta: [docs/COCHES.md](docs/COCHES.md).

## Solo pasear
En la pantalla de inicio, **Modo turista** recorre la ciudad a pie o con la cámara libre, sin policía, armas ni daño, y no toca la partida guardada.

## Versiones de Referencia
| Componente | Versión | Estado | Fuente de compatibilidad |
| :--- | :--- | :--- | :--- |
| Bevy | 0.20.1 | Fijada | — |
| Avian3D (física) | 0.8.0 | Fijada | `avian3d` 0.8.0 → `bevy ^0.20` |
| bevy-tnua + bevy-tnua-avian3d (controlador de personaje) | 0.33.2 + 0.13.2 | Fijada | `bevy-tnua-avian3d` 0.13.2 → `avian3d ^0.8`, `bevy ^0.20` |
| lightyear + lightyear_avian3d (red, Fase 4) | 0.31.0 | Candidata; fijar al iniciar la Fase 4 | `lightyear_avian3d` 0.31.0 → `avian3d ^0.8`, `bevy_app ^0.20` |
| bincode (serialización de deltas) | 2.0.1 | Fijada (la 3.0.0 solo contiene `compile_error!`) | — |
| bevy_audio (audio) | La de Bevy 0.20 | Fijada (incluida en Bevy) | — |
| *Backend* de *NavMesh* | `vleue_navigator` 0.17.0 / `bevy_rerecast` 0.6.1 / `bevy_landmass` 0.13.0 | Candidatas; selección por prueba comparativa en la Fase 1 (documento 02 §4) | Las tres → Bevy `^0.20` |

Fuente de compatibilidad: crates.io, campo `dependencies` de la versión (consulta 2026-12-18). Migración de Bevy 0.19 a 0.20 aprobada el 2026-12-18, sin código previo que migrar (documento 02 §1).

## Índice de Documentación
1. [01_VISION_Y_ALCANCE.md](01_VISION_Y_ALCANCE.md) — Pilares de diseño, alcance y límites técnicos.
2. [02_ARQUITECTURA_RUST_BEVY.md](02_ARQUITECTURA_RUST_BEVY.md) — Workspace en Rust, versiones fijadas, capas de dependencia y tecnología por subsistema.
3. [03_ESTRUCTURAS_DE_DATOS.md](03_ESTRUCTURAS_DE_DATOS.md) — Coordenadas, rejilla de módulos y viales, identificadores, parcelas, interiores procedurales, grafo DAG de destrucción, `ChunkDeltaLog` y navegación.
4. [04_PIPELINE_ARTE_Y_PARCELAS.md](04_PIPELINE_ARTE_Y_PARCELAS.md) — Contrato de parcelas (`Plot Spec`), presupuestos, niveles `LOD0`/`LOD1`/`LOD2`, nomenclatura Blender/glTF y streaming.
5. [05_GOBERNANZA_Y_CONTRIBUCIONES.md](05_GOBERNANZA_Y_CONTRIBUCIONES.md) — Perfiles, CI (`city_tools`), Git LFS, reserva de parcelas, créditos y gobernanza.
6. [06_HOJA_DE_RUTA.md](06_HOJA_DE_RUTA.md) — Fases, criterios de aceptación y parámetros pendientes.

## Fuentes
- crates.io, API de dependencias por versión: https://crates.io/api/v1/crates/<crate>/<versión>/dependencies
- Avian: https://github.com/avianphysics/avian
- lightyear: https://github.com/cBournhonesque/lightyear
- bevy-tnua: https://github.com/idanarye/bevy-tnua

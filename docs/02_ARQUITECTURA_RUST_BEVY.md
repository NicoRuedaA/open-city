# 02. Arquitectura del Workspace (Rust + Bevy)

El repositorio se organiza como un **Cargo Workspace** modular con dependencias acíclicas en una dirección fija. Las versiones de las dependencias externas se fijan en `[workspace.dependencies]` del `Cargo.toml` raíz y se versiona `Cargo.lock`. Ningún paquete de contenido puede romper la compilación del núcleo.

## 1. Versiones Fijadas
| Componente | Versión | Fuente de compatibilidad |
| :--- | :--- | :--- |
| Bevy | 0.20.1 | — |
| Avian3D | 0.8.0 | `avian3d` 0.8.0 → `bevy ^0.20` (crates.io, campo `dependencies` de la versión (consulta 2026-12-18)) |

Condición de actualización: Bevy publica versiones con cambios de API aproximadamente cada 3 meses. Antes de migrar a la siguiente versión de Bevy hay que comprobar en crates.io que **todas** las dependencias de la sección 4 tienen versión compatible, y actualizarlas en un único cambio. La migración 0.19 → 0.20 se aprobó el 2026-12-18, con la condición cumplida y sin código previo.

## 2. Estructura
```text
open-city/
├── Cargo.toml                 # Workspace root (versiones fijadas)
├── Cargo.lock                 # Versionado
├── crates/
│   ├── city_types/            # Tipos base, IDs deterministas, coordenadas, eventos (sin Bevy)
│   ├── city_proto/            # Esquemas de serialización (TOML/bincode), manifiestos, registros de distrito
│   ├── city_procgen/          # Generador procedural de interiores, determinista (sin Bevy)
│   ├── city_sim/              # Lógica ECS pura: tráfico, IA peatonal, navegación, integridad estructural (DAG), daño
│   ├── city_stream/           # Carga/descarga asíncrona de chunks y parcelas, caché de deltas y LOD
│   ├── city_physics/          # Integración con Avian3D, colisiones compuestas, fractura y personaje
│   ├── city_render/           # Materiales PBR, decals de daño, iluminación, interior mapping, culling, HUD
│   ├── city_net/              # Red cliente-servidor autoritativa (Fase 4)
│   ├── city_tools/            # CLI de validación en CI, generación de créditos y budgets.toml
│   └── city_app/              # Binario ejecutable principal (ensamblaje de plugins y audio)
├── coches/                    # Los coches y car-editor, el programa para probarlos (coches/README.md)
│   ├── ficha/                 # car_files: ficha, ajustes y medidas de cada coche (sin Bevy)
│   ├── conduccion/            # car_driving: cómo se conduce un coche
│   ├── efectos/               # car_effects: cómo suena, el humo de las ruedas y las llamas del nitro
│   └── listos/                # Una carpeta por coche
├── gameplay/                  # Lo que hace el protagonista, y gameplay-lab, el programa para probarlo (gameplay/README.md)
│   ├── protagonista/          # gameplay: moverse, cámara, armas, golpes, explosiones, coche, vida y figuras
│   ├── sensaciones/           # city_feel: sacudidas, parones, cámara lenta, muelles y ondas (sin Bevy)
│   ├── mira/                  # city_crosshair: la mira, su apertura y su aviso de acierto (sin Bevy)
│   ├── movimientos/           # city_moves: los 901 movimientos de assets/movimientos, a la medida de cada persona (sin Bevy)
│   ├── src/                   # gameplay_lab: el campo de pruebas
│   └── escenario/             # Su suelo llano, en el formato de las ciudades
├── npcs/                      # npc-generator: inventa personas; trae un editor. GPL-2.0 y fuera del workspace: el juego no usa su código
│   └── fabrica/               # Las convierte en los modelos de assets/npcs (npcs/fabrica/README.md)
├── assets/
│   ├── districts/             # Registros de distrito: reservas de parcelas y rejilla de cotas
│   ├── parcels/               # Contenido comunitario aislado por parcela (<carpeta de parcela>/)
│   └── prefabs/               # Props reutilizables, vehículos base, kits de fractura
└── docs/                      # Documentación técnica, guías de contribución y RFC
```

## 3. Reglas de Dependencia entre Crates
| # | Crate | Crates internos permitidos | Dependencias externas principales |
| :--- | :--- | :--- | :--- |
| 1 | `city_types` | Ninguno | XXH64 (p. ej. `xxhash-rust`); sin Bevy |
| 2 | `city_proto` | `city_types`, `car_files` | `serde`, `toml`, `bincode` |
| 3 | `city_procgen` | `city_types`, `city_proto` | `rand_chacha`, `libm`; sin Bevy |
| 4 | `city_sim` | `city_types`, `city_proto` | `bevy_ecs`, `bevy_app` (sin render: permite servidor *headless*) |
| 5 | `city_stream` | `city_types`, `city_proto`, `city_procgen`, `city_sim` | `bevy_ecs`, `bevy_app`, `bevy_asset`, `gltf` |
| 6 | `city_physics` | `city_types`, `city_proto`, `city_sim`, `city_stream`, `car_driving` | `avian3d`, `bevy-tnua`, `bevy-tnua-avian3d` |
| 7 | `city_render` | `city_types`, `city_proto`, `city_sim`, `city_stream`, `car_files`, `car_effects` (las bocanadas de humo) | `bevy` (completo). Observa sin mutar el estado autoritativo |
| 8 | `city_net` | `city_types`, `city_proto`, `city_sim`, `city_stream`, `city_physics` | `lightyear` |
| 9 | `city_tools` | `city_types`, `city_proto`, `city_sim`, `city_procgen` | `gltf`, `clap` |
| 10 | `city_app` | Todos | `bevy` (incluido `bevy_audio`) |
| 11 | `car_files` | Ninguno | `serde`, `toml`; sin Bevy |
| 12 | `car_driving` | `car_files` | `bevy`, `avian3d` |
| 13 | `car_effects` | `car_driving` | `bevy`, `avian3d` |
| 14 | `car-editor` | `car_files`, `car_driving`, `car_effects` | `bevy`, `avian3d`, `bevy_egui` |
| 15 | `city_feel` | Ninguno | `glam`; sin Bevy |
| 16 | `city_crosshair` | Ninguno | Ninguno; sin Bevy |
| 17 | `gameplay` | `city_types`, `city_proto`, `city_sim`, `city_stream`, `city_physics`, `city_render`, `car_effects`, `city_feel`, `city_crosshair`, `city_moves` | `bevy`, `avian3d`, `rodio` |
| 18 | `gameplay_lab` | `gameplay`, `city_types`, `city_proto`, `city_stream`, `city_physics`, `city_render`, `car_files` | `bevy`, `avian3d` |
| 19 | `city_moves` | Ninguno | `flate2`, `glam`, `serde_json`; sin Bevy |

Del 11 al 14 están en `coches/` y no usan nada del juego: es el juego quien los usa a ellos. Del 15 al 19, en `gameplay/`. `gameplay` no conoce el juego: ni policía, ni tráfico, ni misiones, ni menús. Lo que necesita saber de ellos lo mira en sus propios tipos (`gameplay::{game, cars, persons, crime}`), que rellena `city_app`. `city_proto` y `city_physics` reexportan los dos primeros como `city_proto::{cars, tuning}` y `city_physics::{vehicle, tuning}`.

`city_procgen` no depende de Bevy. Así `city_tools` puede ejecutar el generador en CI (documento 05) y `city_stream` puede usarlo en tiempo de carga sin romper las reglas 3, 5 y 9.

## 4. Tecnología por Subsistema
| Subsistema | Crate | Solución | Estado |
| :--- | :--- | :--- | :--- |
| Física | `city_physics` | Avian3D 0.8.0 | Fijada |
| Controlador de personaje | `city_physics` | `bevy-tnua` 0.33.2 + `bevy-tnua-avian3d` 0.13.2 (`avian3d ^0.8`, `bevy ^0.20`) | Fijada |
| Vehículo | `car_driving` | Controlador propio de suspensión por *raycast* sobre cuerpos rígidos de Avian3D | Implementación propia |
| Navegación | `city_sim` | Grafo jerárquico propio (documento 03 §7) sobre un *backend* de *NavMesh* intercambiable (`trait NavMeshBackend`): `rerecast` 0.5.1 + `polyanya` 0.18.0 | Fijada el 2026-12-18 por prueba comparativa (docs/PRUEBA_NAVMESH.md) |
| Audio | `gameplay` y `city_app`; el de los coches, `car_effects` | `bevy_audio` (incluido en Bevy 0.20) | Fijada |
| Red | `city_net` | `lightyear` + `lightyear_avian3d` 0.31.0 (`avian3d ^0.8`, Bevy `^0.20`) | Candidata; fijar al iniciar la Fase 4 |

**Nota de navegación:** candidatas con versión para Bevy 0.20 en crates.io (consulta 2026-12-18):

| Crate | Versión | Dependencias declaradas |
| :--- | :--- | :--- |
| `vleue_navigator` | 0.17.0 | `bevy ^0.20`, `polyanya ^0.18`, `avian3d ^0.8` (opcional) |
| `bevy_rerecast` | 0.6.1 | `bevy_app ^0.20.0`, `bevy_rerecast_core ^0.6` |
| `bevy_landmass` | 0.13.0 | subcrates `bevy_* ^0.20`, `landmass ^0.9.0` |

Descartada: `oxidized_navigation` (última versión 0.12.0, de 2024-12-25, con `bevy ^0.15`).

Regla de selección: en la Fase 1 se implementa `NavMeshBackend` para las candidatas y se elige por prueba comparativa sobre el edificio piloto. Hay que medir el tiempo de generación y de regeneración de teselas tras `WallBreached` y el tiempo de consulta de ruta. También hay que verificar la licencia (compatible con `MIT OR Apache-2.0`). Los enlaces entre regiones (portales, escaleras) los gestiona el grafo jerárquico propio, de modo que no dependen de que la crate soporte *off-mesh links*.

## 5. Verificación de Capas
Cargo rechaza por sí mismo los ciclos de dependencias entre paquetes. Lo que verifica el CI es la **dirección permitida**: `city_tools` ejecuta `cargo metadata` y comprueba que cada crate solo depende de los crates internos de la tabla de la sección 3.

## Fuentes
- Avian: https://github.com/avianphysics/avian
- bevy-tnua: https://github.com/idanarye/bevy-tnua
- lightyear: https://github.com/cBournhonesque/lightyear
- crates.io, API de dependencias por versión: https://crates.io/api/v1/crates/<crate>/<versión>/dependencies
- vleue_navigator: https://crates.io/crates/vleue_navigator
- bevy_rerecast: https://crates.io/crates/bevy_rerecast
- bevy_landmass: https://crates.io/crates/bevy_landmass
- oxidized_navigation: https://crates.io/crates/oxidized_navigation

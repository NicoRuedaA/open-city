# Prueba comparativa de *backends* de NavMesh (Fase 1, tarea 1.6)

## Índice
1. Objeto y regla de selección
2. Candidatas y licencias
3. Método
4. Resultados
5. Observaciones
6. Decisión
7. Reproducción
8. Fuentes

## 1. Objeto y regla de selección
Documento 02 §4: elegir el *backend* de NavMesh por prueba comparativa sobre el edificio piloto, midiendo el tiempo de generación, el de regeneración tras `WallBreached` y el de consulta de ruta, y verificando la licencia. Los enlaces entre regiones (portales, escaleras) los gestiona el grafo jerárquico propio (documento 03 §7), así que el *backend* solo resuelve rutas **dentro de una región** (una planta).

## 2. Candidatas y licencias
Datos de crates.io, consulta del 2026-12-18.

| Id | Candidata | Generación de la malla | Consulta de ruta | Licencia | Dependencia de Bevy |
| :--- | :--- | :--- | :--- | :--- | :--- |
| A | `vleue_navigator` 0.17.0 | Triangulación 2D de `polyanya` 0.18.0 (contorno + obstáculos) | `polyanya` 0.18.0 | MIT OR Apache-2.0 | `bevy ^0.20` completo |
| B | `bevy_rerecast` 0.6.1 + `polyanya` | `rerecast` 0.5.1 (port de Recast) | `polyanya` 0.18.0 | MIT OR Apache-2.0 | Núcleos sin Bevy |
| C | `bevy_rerecast` 0.6.1 + `bevy_landmass` 0.13.0 | `rerecast` 0.5.1 | `landmass` 0.9.4 | MIT OR Apache-2.0 | Núcleos sin Bevy |

`bevy_landmass` no genera mallas y `bevy_rerecast` no calcula rutas: B y C combinan ambas funciones. Se miden los núcleos (`rerecast`, `polyanya`, `landmass`), que son los que ejecutan el trabajo.

## 3. Método
| Elemento | Valor |
| :--- | :--- |
| Geometría | `ciudades/ejemplo/parcels/d0_0_m01_01/collision.glb` (puerta abierta: sin `portal_1_col`) + suelo de la parcela y 4 m de acera, cota 0 |
| Regiones | Plantas a cota 0; 3,5; 7,0 m. B y C limitan el campo de alturas a [cota − 0,5; cota + 2,4] m. A usa como obstáculo la proyección XZ de cada pieza que ocupa [cota + 0,2; cota + 1,9] m y, en plantas altas, los huecos del forjado detectados en una rejilla de 0,25 m |
| Agente | Radio 0,30 m, altura 1,70 m, escalón 0,20 m (`city_physics::character`) |
| `WallBreached` | Nodo 100 y su cascada (14 nodos, `crates/city_sim/tests/f1_delta_log.rs`); se regeneran las regiones P1 y P2 |
| Consultas | 4 rutas: acera → vestíbulo (por la puerta); vestíbulo → `nav_link_1_a`; `nav_link_1_b` → `nav_link_2_a` (rodea el hueco de escalera); `nav_link_2_b` → habitación P2 |
| Medida | Mediana de 11 ejecuciones (generación) y de 1.001 (consulta); compilación `--release` |
| Equipo | MacBook Pro, Apple M1 Pro, macOS 26.5.1 (equipo de desarrollo, no la plataforma de referencia) |

## 4. Resultados
### 4.1 Tiempos (ms)
| Medida | A | B | C |
| :--- | ---: | ---: | ---: |
| Generación, 3 regiones | 2,05 | 65,80 | 65,30 |
| Regeneración tras `WallBreached` (P1 + P2) | 0,53 | 4,13 | 4,14 |
| Consulta acera → vestíbulo | 0,0079 | 0,0035 | 0,0033 |
| Consulta vestíbulo → `nav_link_1_a` | 0,0113 | 0,0053 | 0,0059 |
| Consulta P1 (rodea el hueco) | 0,0148 | 0,0063 | 0,0055 |
| Consulta P2 | 0,0003 | 0,0017 | 0,0018 |

### 4.2 Longitud de las rutas (m)
| Consulta | A | B | C |
| :--- | ---: | ---: | ---: |
| Acera → vestíbulo | 23,68 | 23,68 | 23,68 |
| Vestíbulo → `nav_link_1_a` | 14,01 | 14,02 | 14,19 |
| P1, `nav_link_1_b` → `nav_link_2_a` (línea recta 6,32) | 7,33 | 7,38 | 7,38 |
| P2, `nav_link_2_b` → habitación | 7,20 | 7,20 | 7,20 |

Las 4 rutas existen en las 3 candidatas, y la de P1 rodea el hueco de escalera (más larga que la recta).

## 5. Observaciones
1. **A no genera desde la geometría 3D.** Su malla parte de contornos 2D: las reglas de la franja del cuerpo y la detección de huecos del forjado de §3 son código propio de esta prueba, no de la crate. Con edificios de la comunidad (Fase 2) habría que mantener ese código. Además, `vleue_navigator` depende de `bevy` completo, y `city_sim` solo admite `bevy_ecs` y `bevy_app` (documento 02 §3, regla 4).
2. **B y C generan desde la geometría 3D** de `collision.glb` con Recast, sin reglas propias, y sus núcleos no dependen de Bevy, por lo que pueden vivir en `city_sim`.
3. **Calidad de ruta:** `polyanya` (A, B) calcula rutas óptimas de cualquier ángulo; `landmass` (C) da una ruta un 1,2 % más larga en vestíbulo → escalera (14,19 m frente a 14,02 m).
4. **`landmass` incluye agentes con evasión local** (RVO, crate `dodgy_2d`), útil para multitudes de peatones (Fase 3). `polyanya` no la incluye.
5. **Incompatibilidad:** `landmass` 0.9 y `polyanya` 0.18 no compilan en el mismo binario (exigen `geo` 0.31 y 0.33, con `i_overlay` incompatible). Solo afecta a esta prueba: el juego usa un único *backend*.
6. Los tiempos de generación de B y C (≈ 22 ms por región) superan el presupuesto de un fotograma (16,7 ms): la generación y la regeneración deben ejecutarse fuera del hilo principal (tarea asíncrona), como ya prevé `bevy_rerecast`.

## 6. Decisión
**B: `rerecast` 0.5.1 (generación) + `polyanya` 0.18.0 (rutas)**, tras el `trait NavMeshBackend` de `city_sim`. Motivos: genera desde la geometría 3D sin reglas propias (obs. 1 y 2), da rutas óptimas (obs. 3), no depende de Bevy (regla 4) y su regeneración tras `WallBreached` es de 4,1 ms para dos regiones. C queda como alternativa si la Fase 3 necesita la evasión local de `landmass` (obs. 4); el cambio se limita a la implementación del *trait*.

Decisión técnica tomada por delegación del usuario (2026-12-18).

## 7. Reproducción
```
cd tools/navbench && cargo run --release            # candidatas A y B
cd tools/navbench_landmass && cargo run --release   # candidata C
```
Ambos proyectos están fuera del workspace (no afectan a las reglas de dependencias del documento 02 §3).

## 8. Fuentes
- crates.io, API de versiones y dependencias: https://crates.io/api/v1/crates/<crate>/<versión>/dependencies
- `vleue_navigator`: https://crates.io/crates/vleue_navigator
- `polyanya`: https://crates.io/crates/polyanya
- `bevy_rerecast` / `rerecast`: https://crates.io/crates/bevy_rerecast, https://crates.io/crates/rerecast
- `bevy_landmass` / `landmass`: https://crates.io/crates/bevy_landmass, https://crates.io/crates/landmass
- Documentos del proyecto: 02 §3–§4, 03 §7, 06 §1.

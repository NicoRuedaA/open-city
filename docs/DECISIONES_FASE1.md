# Decisiones técnicas de la Fase 1

## Índice
1. Dependencias
2. Convenciones de datos
3. Arquitectura de sincronización
4. Valores del edificio piloto
5. Estado de la Fase 1

## 1. Dependencias
| # | Decisión | Motivo | Fuente |
| :--- | :--- | :--- | :--- |
| 1.1 | `bincode` fijado en 2.0.1 (no 3.0.0) | La 3.0.0 (2025-12-16) solo contiene `compile_error!`; verificado compilándola el 2026-12-18 | crates.io, `bincode` 3.0.0, `src/lib.rs` |
| 1.2 | `xxhash-rust` 0.8.21 (característica `xxh64`) | Documento 03 §2; vectores contrastados con una implementación independiente en Python según la especificación de xxHash | https://github.com/Cyan4973/xxHash/blob/dev/doc/xxhash_spec.md |
| 1.3 | `city_types` serializa con `serde` tras la característica opcional `serde` | `city_types` no depende de `serde` por defecto (documento 02 §3, regla 1) | — |

## 2. Convenciones de datos
| # | Decisión |
| :--- | :--- |
| 2.1 | Origen local de parcela: centro de la huella, a la cota base. La fachada (−Z local) queda en `z = −lado/2`. |
| 2.2 | `ChunkDeltaLog` en disco: cabecera `OCDL` + versión de formato `u16` LE (1) + bincode 2 estándar. Se rechazan bytes sobrantes y `seq` no creciente. |
| 2.3 | `ChunkDeltaLog::revision` se incrementa en cada guardado. |
| 2.4 | `Collapsed` es terminal: un `NodeDamaged` posterior no lo revierte. |
| 2.5 | Al reproducir se descartan también los registros sin huella guardada (`MissingHash`) y los de parcelas no cargadas (`NotLoaded`). |
| 2.6 | `manifest.toml`: `rooms` es una lista (TOML no tiene nulo): 1 elemento = exterior ↔ habitación; 2 = habitación ↔ habitación; 0 = inválido. |
| 2.7 | `budgets.toml`: una clave ausente significa «pendiente»; no hay valores por defecto. |
| 2.8 | Colisionador de varias piezas convexas: `struct_<id>_col` es un nodo vacío con hijos `struct_<id>_col_part<n>`. Con una sola pieza, `struct_<id>_col` es la propia malla. |
| 2.9 | Las escaleras son mallas de `interior.glb` (no de LOD0/LOD1). LOD2 es una caja proxy única (`lod2_proxy`). |
| 2.10 | Pivote de `portal_<uid>_leaf` en la bisagra (lado −X del hueco), a cota 0. |
| 2.12 | La selección de LOD actúa sobre la raíz de cada `.glb` (`ParcelLayerRoot`); el colapso oculta la malla del nodo en todas las capas. |
| 2.13 | Escombros: se generan solo en un colapso en vivo y con la capa visible en LOD0 o interior; en la recarga no se regeneran (el nodo ya llega colapsado): se restauran los guardados (2.20). Fragmentos = caja del nodo dividida en piezas de ~1,5 m (máx. 4 por eje). |
| 2.14 | Suelo físico: plano a cota 0; calzada y manzanas a cota 0 (coinciden con la planta baja de las parcelas); aceras elevadas 0,15 m con colisionador. |
| 2.15 | Entrada y cámara en `city_app` (`player.rs`); el personaje en `city_physics::character` recibe solo `MoveIntent`. El componente `Debris` está en `city_stream` para respetar la regla 7 del documento 02 §3. |
| 2.16 | En `room_vol_<planta>_<id>`, `<id>` es único dentro de la parcela y es el identificador que usa `PortalDef::connects_rooms`. Piloto: `room_vol_00_01`, `room_vol_01_02`, `room_vol_02_03`. |
| 2.17 | Oclusión Etapa 1: visibles las habitaciones alcanzables desde la del observador (o desde el exterior si está fuera) por portales abiertos y por los pares `nav_link_<id>_a/_b`, que se tratan como huecos siempre abiertos (escaleras). El contenido de `interior.glb` se asigna a la habitación que contiene el centro de su caja. |
| 2.18 | Streaming por chunk: un chunk se activa si la distancia en planta del observador a su cuadrado es ≤ 256 m (un distrito) y se desactiva a > 288 m (histéresis de 32 m). Una parcela descargada conserva su estado en `ParcelStateCache` y lo recupera al volver. La entidad se oculta al instante y se elimina cuando Avian termina de construir sus colisionadores. |
| 2.19 | Medición F1: modo `OC_BENCH=1`, sin sincronía vertical, recorrido fijo de 10 s, p99 por rango más cercano (docs/MEDICION_F1.md). |
| 2.20 | Persistencia de escombros (aprobada por el usuario el 2026-12-18, opción A; sustituye a la RFC del documento 05 §6 mientras no exista el proceso). Archivo de guardado del chunk `saves/chunk_<x>_<z>.ocsv`: cabecera `OCSV` + versión `u16` LE (1) + bincode 2 de `ChunkSave { log: ChunkDeltaLog, debris: Vec<DebrisRecord> }`; `DebrisRecord` = parcela, nodo, posición, rotación (cuaternión) y tamaño. El formato `OCDL` (2.2) no cambia y se sigue leyendo (sin escombros). Al recargar, los escombros se recrean en su posición y se duermen con `SleepBody` (desplazamiento máximo medido: 1 mm). Al descargar una parcela, sus escombros pasan a `DebrisCache` y vuelven al cargarla. Los escombros son estado local: no van en `ChunkDeltaLog` ni por red. |
| 2.21 | Calzada y manzanas (piezas planas provisionales) con la cara superior a −0,03 m, bajo la losa de planta baja de las parcelas (cota 0); antes coincidían y el suelo parpadeaba (*z-fighting*). Las aceras visuales ocupan de 0 a 0,15 m, igual que su colisionador. |
| 2.22 | CI (GitHub Actions, `.github/workflows/tests.yml`): `cargo test --workspace --locked` en Ubuntu, Windows y macOS, **solo con ejecución manual** (`workflow_dispatch`), sin disparo automático por push o PR y sin despliegue (decisión del usuario, 2026-12-18). Difiere del documento 05 §2 y §6 (CI en cada PR); se revisará al abrir contribuciones externas (Fase 2). |
| 2.23 | `city_tools` (Fase 2, adelantado): `validate` aplica las comprobaciones 1–7 del documento 05 §2 y `credits` genera `CREDITS.md`. Para respetar la regla 9 del documento 02 §3 (`city_tools` solo depende de `city_types`, `city_proto` y `city_procgen`), las reglas 1–4 del grafo, el `structural_hash` y el clasificador de nombres glTF pasan de `city_sim`/`city_stream` a `city_types` (mismo algoritmo; test `hash_matches_game`). La comprobación 1 lee `cargo metadata` y no cuenta las dependencias de desarrollo. La orientación del portal de acceso se comprueba con una tolerancia de 1,0 m. Registro de distrito: decisión 2.24; límites: decisión 2.25. |
| 2.24 | Esquema del registro de distrito `assets/districts/d<x>_<z>.toml` (documento 05 §5; aprobado por el usuario el 2026-12-18): `district = [x, z]`, `heights` (17 × 17 cotas, `heights[mz][mx]`) y `[[parcel]]` con `module = [mx, mz]`, `size`, `status` (`free`/`claimed`/`merged`), `holder` (obligatorio salvo en `free`) y `expires` (`AAAA-MM-DD`, obligatorio en `claimed`). `d0_0.toml` recoge las 48 parcelas de la disposición de referencia; el piloto `d0_0_m01_01` figura como `merged`. `city_tools validate` comprueba reserva, caducidad, solapes, bordes de cotas con los vecinos y pendiente de la huella. |
| 2.25 | Límites de `budgets.toml` por tamaño de parcela (`[parcel.s16]`, `[parcel.s32]`, `[parcel.s64]`), aprobados por el usuario el 2026-12-18; valores en el documento 04 §2.2. Cambia el esquema de `budgets.toml` (antes un valor por clave). |
| 2.26 | Gobernanza (documento 05 §6): `.github/CODEOWNERS` con un único mantenedor (`NicoRuedaA`) para todas las áreas; plantilla de PR con comprobaciones automáticas, DCO y revisión humana de licencias; `CODE_OF_CONDUCT.md` = traducción oficial al español del Contributor Covenant 2.1 (repositorio EthicalSource/contributor_covenant), sin cambios; plantilla de RFC en `docs/rfcs/0000-plantilla.md`. Pendiente: medio de contacto del código de conducta. |
| 2.27 | `city_procgen` v1 (documento 03 §4): arquetipo `bloque_residencial` (huella 12 / 24 / 48 m según tamaño; 2–3, 2–5 o 3–6 plantas de 3,5 m; pilares perimetrales con 1, 3 o 5 vanos por fachada; muros con ventanas en LOD0 y un bloque por vano en LOD1 y colisión; puerta de acceso en el vano central de la fachada; escalera recta por planta con los parámetros del piloto, CTE DB-SUA 1 §4.2; un volumen de habitación por planta). La semilla (ChaCha8) fija plantas, ancho de ventana (1,0 / 1,2 / 1,5 m) y sentido de la escalera. Escritor `.glb` propio y determinista; las mallas no llevan nombre (Bevy copia el nombre de la malla a la entidad de la primitiva y la etiquetaría dos veces). El juego escribe los `.glb` en `assets/generated/<carpeta>/` (fuera de git) al crear el catálogo; `city_tools validate` regenera y valida igual que una parcela manual. Parcelas: `d0_0_m03_01` (S32, semilla 1011, 5 plantas), `d0_0_m05_01` (S16, 1009, 3 plantas), `d0_0_m06_01` (S32 Este, 1002, 4 plantas). Limitación: luces de forjado sin pilares interiores (hasta 48 m en S64). |
| 2.28 | Distrito `d0_0` completo: las 44 parcelas libres pasan a procedurales (`bloque_residencial`, semilla `2000 + 16·mz + mx`, fachada según la disposición de referencia) y figuran como `merged` en `assets/districts/d0_0.toml`. Total: 48 parcelas (piloto y 47 procedurales), 2.563 nodos estructurales; plantas: 12 de 2, 17 de 3, 6 de 4 y 12 de 5. Triángulos del distrito: LOD0 165.764, LOD1 46.028, LOD2 576, interior 27.648, colisión 47.702. Carga sin ventana (test `full_district_loads_through_streaming`, M1 Pro, perfil dev): catálogo 83 ms, carga 282 ms. |
| 2.29 | Navegación peatonal jerárquica (documento 03 §7), `city_sim::pednav`: Nivel 1 = grafo de extremos de enlaces (portales `nav_offmesh_link`, escaleras `nav_link_<id>_a/_b`) más origen y destino, con A* (heurística euclídea); Nivel 2 = NavMesh por planta (`RecastPolyanya`, agente r = 0,3 m, h = 1,7 m, escalón 0,2 m). Regiones: cota 0 y cotas de los enlaces de escalera. Geometría: `city_stream::navsource` lee `collision.glb` (propietario por nodo: estructural, hoja de puerta o estática) e `interior.glb`, y añade el suelo de la parcela y 4 m de acera frontal. Invalidación local: un colapso o un cambio de puerta marca sucias solo las regiones cuya franja [cota − 0,5, cota + 2,4] m corta la pieza; se regeneran al consultar. La hoja cerrada bloquea la NavMesh; el portal se cruza por su enlace. Resultados (tests `f3_pednav`): piloto, acera → planta 2 por portal y 2 escaleras, 55,68 m, 89 ms con 3 regiones generadas; `WallBreached` del muro 20: de 10,21 m (por la puerta) a 4,00 m (por el hueco), 1 región regenerada; procedural de 5 plantas: 85,10 m por portal y 4 escaleras. Alcance: una parcela; la red de aceras entre parcelas queda pendiente. |
| 2.30 | Red peatonal del distrito y peatones (Fase 3). `DistrictNav`: NavMesh de aceras (3 m a cada lado de la calzada, cara superior 0,15 m) y pasos de peatones en los cruces, celda 0,3 m (`cell_size_fraction = 1`); cada parcela se conecta a la acera en el centro de esta, frente a su portal. Rutas entre interiores de edificios distintos (tests: piloto planta 2 → vecino planta 1, 128,8 m; → otra manzana por paso de peatones, 320,2 m). Peatones: hilo `pednav` con la red del distrito; destinos al azar (60 % interior, 40 % acera); 40 cápsulas a 1,3 m/s (valor provisional); al colapsar un nodo, quienes cruzan esa parcela piden ruta; sin ruta, reaparecen en una acera. Limitaciones: sin colisión física, sin evasión entre peatones (puertas: ver 2.32); las parcelas con fachada al borde del distrito (sin calle en d0_0) no tenían acceso peatonal (resuelto en 2.33). |
| 2.31 | Tráfico (Fase 3, `city_sim::traffic`). Grafo de carriles desde la rejilla de viales: un carril por sentido a 2,5 m del eje, conducción por la derecha; conectores de cruce (recto y giros, curvas de Bézier cuadráticas), sin cambio de sentido en cruces; cambio de sentido en los extremos del borde del distrito. Conducción: Intelligent Driver Model (Treiber, Hennecke y Helbing, 2000, Phys. Rev. E 62) con a = 1,0 m/s², b = 1,5 m/s², s0 = 2 m, T = 1,5 s; límite urbano 50 km/h (RD 1428/2003, art. 50), giros 6 m/s. Semáforos: fase protegida por acceso, verde 10 s, ámbar 3 s, todo rojo ≥ 1 s hasta que el cruce queda libre; prohibido entrar sin hueco a la salida. Obstáculos: jugador, su vehículo y peatones. Criterio de la Fase 3: 0 colisiones en 10.000 ticks (60 vehículos, semilla 42; 28 pasos por el cruce de 4 accesos) y en 6 semillas × 5.000 ticks con 90 vehículos. En el juego: 30 vehículos IA cinemáticos y semáforos visibles. Tiempos y parámetros IDM: valores provisionales. Limitaciones: sin cambio de carril ni adelantamientos; los vehículos IA no reaccionan a daños ni a colapsos. |
| 2.32 | Peatones: puertas, escaleras y destinos (prueba del usuario, 2026-12-18: atravesaban puertas y no se les veía subir). **Puertas:** la hoja bloquea siempre la NavMesh peatonal; el paso es el enlace del portal y `DistrictRoute::doors` marca el tramo. El peatón abre la puerta (`city_stream::DoorHolds`), espera 0,5 s si estaba cerrada (valor provisional), la cruza y la suelta al llegar al otro lado. Estas aperturas no generan `DoorStateChanged` ni entran en el `ChunkDeltaLog`; física, LOD y oclusión usan el estado efectivo (`door_open`). **Alturas:** los tramos de escalera (cada 0,25 m) y de calle (cada 0,5 m) se ajustan a la cara superior de la geometría de colisión al calcular la ruta (`pednav::surface_y`): hundimiento máximo en escalera de 0,276 m a 0,007 m (`f3_pednav::route_points_follow_stairs_and_mark_the_door`). Se calcula en el hilo de navegación y no con un rayo por fotograma, porque los colisionadores solo existen en las parcelas cercanas. **Destinos:** punto uniforme por área sobre la NavMesh de la planta, dentro de la huella de la parcela. Rutas entre parcelas con acceso peatonal: 166 de 166 (132 a plantas superiores, todas por escalera). Causa medida de las rutas fallidas: 12 de las 48 parcelas tienen la fachada al borde del distrito, sin calle en d0_0 (limitación de 2.30); 0 de 107 rutas con alguna de ellas. Resuelto en 2.33. |
| 2.33 | Viales de linde Este y Sur (opción A, aprobada por el usuario el 2026-12-18). Causa: 12 de las 48 parcelas de d0_0 tienen la fachada a los lindes Este o Sur, cuyo vial es la columna/fila 0 del distrito vecino, inexistente; no tenían acceso peatonal. Solución: `city_types::district_street_cells` añade la columna y la fila 16 (33 celdas, cruces en (0, 16), (8, 16), (16, 0), (16, 8) y (16, 16)); la usan la geometría de viales (`city_render::roads`) y la red de aceras (`city_sim::pednav`). No se modifica ninguna parcela. Resultado: 273 de 273 rutas al azar con éxito, 107 de 107 con alguna parcela de linde (`f3_pednav::random_walkable_targets_are_reachable`). Cuando exista el distrito vecino, ese vial es su columna/fila 0 y no se duplica. Limitación: el tráfico (2.31) no circula por los viales de linde; los vehículos siguen cambiando de sentido en el borde del distrito. |
| 2.11 | `nav_offmesh_link` del acceso: del borde de la parcela (z = −16) al interior (z = −11). |

## 3. Arquitectura de sincronización
`city_stream` calcula `StructActive` (nodo no `Collapsed`) y `LayerShown` (LOD/interior seleccionado). `city_render` aplica `Visibility` y `city_physics` aplica `ColliderDisabled` de Avian3D. Así se respetan las reglas 5–7 del documento 02 §3.

## 4. Valores del edificio piloto
Valores provisionales del vehículo (`city_physics::vehicle`): chasis 1,8 × 0,6 × 4,2 m, 1.200 kg, ruedas r 0,35 m, suspensión de 0,30 m con compresión estática 0,10 m (k = 29.430 N/m, ζ = 0,5), tracción 3 m/s², frenada 7 m/s², velocidad máxima 13,9 m/s (50 km/h, límite genérico en vía urbana, RD 1428/2003 art. 50), giro máximo 0,55 rad, μ = 0,9; cámara a 7 m; alcance para subir 3 m.

Valores provisionales del streaming: radio de carga 256 m, de descarga 288 m.

Valores provisionales del personaje y los escombros (no aprobados; ajustables): cápsula r 0,30 m y altura 1,70 m; flotación 1,0 m; andar 1,5 m/s; correr 5,0 m/s; salto 0,8 m; alcance de interacción 2,0 m; cámara a 4,0 m; fragmento objetivo 1,5 m, máximo 4 por eje.

Uso: residencial vivienda (decidido 2026-12-18 por delegación del usuario). Escalera según CTE DB-SUA 1 §4.2: huella 0,28 m, contrahuella 0,175 m, ancho 1,00 m (tabla 4.1); altura libre ≥ 2,20 m (CTE DB-SUA 2 §1.1). Puerta: paso libre 0,90 m (≥ 0,80 m, CTE DB-SUA Anejo A).

Aprobados por el usuario el 2026-12-18 («confío en tu criterio»). Se sustituyen por los del modelo de Blender cuando exista.

| Valor | Dónde | Uso |
| :--- | :--- | :--- |
| `max_hp` de los nodos del piloto (5000/1500/800/300) | `assets/parcels/d0_0_m01_01/manifest.toml` | Pruebas |
| Altura de planta 3,5 m; huella 24 × 24 m | `crates/city_app/src/pilot.rs` | Geometría provisional hasta disponer de los `.glb` |
| Altura visual de acera 0,15 m | `crates/city_render/src/roads.rs` | Geometría provisional |

## 5. Estado de la Fase 1 (2026-12-18)
| Tarea (doc. 06 §1) | Estado |
| :--- | :--- |
| Workspace (7 crates, Bevy 0.20.1, Avian3D 0.8.0) | Hecho |
| `ParcelId`, vectores, coordenadas, viales | Hecho |
| Streaming 4 × 4 chunks con LOD0/1/2 | Hecho: catálogo desde `assets/parcels/*/manifest.toml`, carga y descarga por chunk con histéresis y estado conservado (test `chunk_streaming_unloads_far_and_restores_state_on_return`). Con una sola parcela en el catálogo, solo el chunk del piloto tiene contenido |
| Controlador 3.ª persona y vehículo | Hecho. Controlador probado por el usuario; vehículo propio por rayos con test (`f1_vehicle.rs`), pendiente de prueba del usuario |
| Escombros físicos (añadido a la Fase 1) | Hecho y probado por el usuario |
| Plantilla mínima de Blender | Hecho: `tools/blender/plantilla_minima.py` (crear / validar y exportar), probado sin interfaz en Blender 5.3.0 |
| Edificio piloto 3 plantas | Hecho: grafo de 21 nodos y los 5 `.glb` (Bonsai) cargados en el juego; puerta (tecla E), escaleras y destrucción probadas por el usuario. Oclusión Etapa 1 hecha (`city_stream::occlusion`, test `stage1_occlusion_by_rooms_and_door_state`) |
| Selección de backend NavMesh | Hecho: `rerecast` + `polyanya` (docs/PRUEBA_NAVMESH.md), `city_sim::nav::RecastPolyanya` |
| `ChunkDeltaLog` serialización/recarga/cascadas | Hecho |

| Criterio F1 (doc. 06 §5) | Estado |
| :--- | :--- |
| Destruir, guardar y recargar → `Collapsed`, malla LOD0/LOD1 oculta y colisionador desactivado | Superado: `crates/city_app/tests/f1_ecs_collapse.rs`, `crates/city_sim/tests/f1_delta_log.rs` |
| Huella no coincidente → no se aplica | Superado: `crates/city_sim/tests/f1_delta_log.rs` |
| `ParcelId` = vectores en todas las plataformas del CI | Superado en macOS/aarch64. CI de 3 plataformas configurada (2.22); pendiente de su primera ejecución manual |
| Interior sin pantalla de carga, p99 ≤ 16,7 ms, máx. ≤ 33,3 ms | Pendiente de ejecutar en la RTX 4060: modo de medición listo (docs/MEDICION_F1.md) |

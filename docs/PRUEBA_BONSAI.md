# Prueba de Bonsai / IfcOpenShell con el edificio piloto

## Índice
1. Objeto y alcance
2. Entorno
3. Procedimiento
4. Resultados medidos
5. Incidencias y carencias frente al contrato
6. Conclusión

## 1. Objeto y alcance
Prueba aprobada el 2026-12-18 (`docs/RECURSOS_REUTILIZABLES.md` §7.3): medir la conversión de un modelo BIM al contrato `.glb` (documento 04 §5) y sus triángulos, antes de adoptar Bonsai.

## 2. Entorno
| Elemento | Versión |
| :--- | :--- |
| Blender | 5.3.0 (macOS, Apple M1 Pro) |
| Bonsai | extensión de extensions.blender.org (GPL-3.0-or-later) |
| IfcOpenShell | 0.9.0.post1 |
| MCP de Blender | Blender Lab 1.0.3 |

## 3. Procedimiento
Script: `tools/blender/pilot_bonsai_test.py`.
1. Genera `pilot.ifc` (IFC4, en metros): un elemento IFC por nodo estructural de `ciudades/ejemplo/parcels/d0_0_m01_01/manifest.toml`, más una puerta y 3 `IfcSpace`.
2. Lo carga con Bonsai (`bim.load_project`).
3. Copia cada elemento con el nombre del contrato: `struct_<id>_mesh`, `struct_<id>_col`, `portal_1_*` y `room_vol_<planta>_01`.
4. Exporta `exterior_lod0.glb`, `collision.glb` e `interior.glb` (glTF +Y arriba).

## 4. Resultados medidos
| Magnitud | Valor |
| :--- | :--- |
| Nodos estructurales mapeados | 19 / 19; ningún objeto sin mapear |
| Portales / volúmenes de habitación | 1 / 3 |
| Triángulos `exterior_lod0.glb` | 420 (presupuesto LOD0 de 32 × 32 m: 25.000, documento 04 §2.1 → 1,7 %) |
| Triángulos `collision.glb` / `interior.glb` | 420 / 36 |
| Tiempo total (generar + cargar + convertir + exportar) | 0,27 s |
| Orientación | Fachada en glTF z = −12 … −11,8 (−Z local, documento 04 §2) ✓ |
| Medidas comprobadas | Pilar 0,6 × 0,6 × 3,2 m; muro 22,8 × 0,2 × 3,2 m; forjado 24 × 24 × 0,3 m; puerta 1,05 × 0,115 × 2,125 m |

## 5. Incidencias y carencias frente al contrato
| # | Hecho | Consecuencia / acción |
| :--- | :--- | :--- |
| 5.1 | `bim.load_project` reinicia el archivo `.blend` abierto. | Ejecutar solo con un archivo vacío o ya guardado (aviso en el script). |
| 5.2 | `unit.assign_unit()` sin argumentos fija el milímetro; los perfiles creados a mano salían 1000 veces menores. | Corregido: unidad de longitud en metros. |
| 5.3 | La puerta IFC es una sola malla. | El contrato exige `portal_<uid>_frame` y `portal_<uid>_leaf` por separado. Falta separarlas. |
| 5.4 | El muro con hueco (28 triángulos) y la puerta (116) no son convexos. | `collision.glb` exige primitivas convexas (documento 04 §3). Falta descomponerlos en cajas en el convertidor. |
| 5.5 | No se generan `exterior_lod1.glb` ni `exterior_lod2.glb`. | Falta en el convertidor (para cajas, LOD1 = LOD0). |
| 5.6 | El grafo del piloto no tiene escaleras ni `nav_link_*`. | Para que el interior de 3 plantas sea accesible hacen falta escaleras (`IfcStair`) y nuevos nodos en el manifiesto, lo que cambia el `structural_hash`. |
| 5.7 | Las dimensiones por defecto del marco de la puerta (1,05 × 2,125 m) superan el hueco (1,00 × 2,10 m). | Ajustar `lining_properties`. |

## 6. Conclusión
Bonsai cumple las dos condiciones que motivaron la prueba: un objeto por elemento y volúmenes de habitación. Las carencias 5.3–5.7 no son de Bonsai sino del convertidor propio. La decisión de adoptarlo está pendiente del usuario.

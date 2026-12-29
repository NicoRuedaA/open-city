# 04. Pipeline de Arte, Streaming y Contrato de Parcelas

## 1. Estados de Vida de un Edificio (Streaming y Oclusión)
Distancias medidas desde la cámara hasta la caja envolvente de la parcela:
1. **Estado lejano (> 150 m):** se renderiza `LOD2` (malla proxy simplificada) con *Interior Mapping* en los shaders de ventanas. **Excepción:** una parcela con algún nodo de su exterior en `Collapsed` usa `LOD1` en lugar de `LOD2`, para que el daño se siga viendo.
2. **Estado medio (60 m – 150 m):** se renderiza `LOD1` con los nodos colapsados ocultos y se carga `collision.glb` (colisión exterior).
3. **Estado cercano / interior (< 60 m o línea de visión a un portal abierto):** se activa `LOD0`. Por debajo de 30 m, o al abrir un portal de acceso, se carga de forma asíncrona el interior (manual o procedural). La oclusión interior funciona en dos etapas:
   - **Etapa 1 (Core):** activación/desactivación de visibilidad por habitaciones y plantas con volúmenes AABB (`room_vol_*`) y el estado abierto/cerrado de sus `PortalDef`.
   - **Etapa 2 (Optimización avanzada):** recorte geométrico fino del *frustum* a través de los polígonos de cada portal visible.

## 2. Contrato de Parcela (`Plot Spec`)
Todo edificio manual aportado por la comunidad debe cumplir estas especificaciones para pasar la validación automática:
- **Medidas de parcela:** `16x16m`, `32x32m` o `64x64m` (1, 2 o 4 módulos; documento 03 §1.3).
- **Escala y orientación:** `1 unidad = 1 metro`, eje `+Y` arriba. La fachada principal se modela hacia `−Z` en el espacio local de la parcela. La orientación en el mundo se declara con `facing` en `manifest.toml`.
- **Convención de ejes frente a glTF:** la especificación glTF 2.0 define el frente de un asset hacia `+Z`. La orientación `−Z` es convención del proyecto: la plantilla de Blender y el exportador aplican la conversión, y `city_tools` valida la orientación de los portales de acceso.
- **Fachada a vial:** los portales de acceso desde la calle están en el lado `−Z` local, que tras aplicar `facing` debe lindar con un vial (documento 03 §1.3).
- **Cota de acceso:** los umbrales de las puertas a nivel de calle están exactamente en `Y = 0.0` local, que coincide con la cota base de la parcela (documento 03 §1.4).
- **Formato de exportación:** `glTF 2.0` (`.glb`) con materiales PBR estándar (`BaseColor`, `Normal`, `MetallicRoughness`).

### 2.1 Presupuesto de triángulos del exterior
El presupuesto escala **proporcionalmente al área** de la parcela (densidad constante de LOD0 ≈ 24,4 triángulos/m²; LOD1 = 30 % y LOD2 = 6 % de LOD0):

| Parcela | Área | Exterior `LOD0` | Exterior `LOD1` | Exterior `LOD2` |
| :--- | :--- | :--- | :--- | :--- |
| `16x16m` | 256 m² | 6.250 | 1.875 | 375 |
| `32x32m` | 1.024 m² | 25.000 | 7.500 | 1.500 |
| `64x64m` | 4.096 m² | 100.000 | 30.000 | 6.000 |

- Texturas: máx. `2048x2048` comprimidas (KTX2 / Basis Universal).

### 2.2 Presupuesto del interior y de la colisión
Los límites de triángulos y de tamaño de archivo de `interior.glb` y `collision.glb`, y el número máximo de nodos estructurales por parcela, se declaran en `crates/city_tools/budgets.toml`. `city_tools` rechaza una parcela cuando el archivo de presupuestos no contiene el límite aplicable. Valores aprobados el 2026-12-18 (docs/DECISIONES_FASE1.md, decisión 2.25), proporcionales al área como en §2.1:

| Parcela | Triángulos `interior.glb` | Bytes `interior.glb` | Triángulos `collision.glb` | Bytes `collision.glb` | Nodos estructurales |
| :--- | ---: | ---: | ---: | ---: | ---: |
| `16x16m` | 6.250 | 2.000.000 | 625 | 250.000 | 64 |
| `32x32m` | 25.000 | 8.000.000 | 2.500 | 1.000.000 | 256 |
| `64x64m` | 100.000 | 32.000.000 | 10.000 | 4.000.000 | 1.024 |

Criterio: interior = presupuesto de `LOD0`; colisión = 10 % de `LOD0`; nodos = 1 por cada 4 m² de parcela. Se revisan con la medición de rendimiento en la plataforma de referencia (documento 06 §6.1).

## 3. Estructura de una Carpeta de Parcela
```text
ciudades/<ciudad>/parcels/d0_0_m01_01/
├── manifest.toml        # Coordenadas (district, module), size, facing, autor, licencia SPDX,
│                        # procedencia, BuildingSource, grafo StructuralNode y portales
├── exterior_lod0.glb    # Fachada detallada + sub-mallas destructibles etiquetadas
├── exterior_lod1.glb    # Detalle medio + las mismas sub-mallas destructibles, simplificadas
├── exterior_lod2.glb    # Proxy lejano para Interior Mapping
├── interior.glb         # Malla interior + volúmenes de habitación
└── collision.glb        # Primitivas convexas estáticas y colisionadores vinculados a nodos
```
- El nombre de la carpeta sigue el formato `d<district.x>_<district.z>_m<mx:02>_<mz:02>` (documento 03 §2).
- En parcelas `Procedural`, la carpeta contiene solo `manifest.toml` (con `archetype`, `seed` y `generator_version`). El generador produce el resto de los datos (documento 03 §4).
- En parcelas `Imported` (docs/PLAN_IMPORTAR_MAPA.md) la carpeta contiene solo `manifest.toml`: `[source] kind = "imported"` con semilla, versión del generador, lugar, origen lon/lat, giro aplicado y un `[[source.buildings]]` por volumen (referencia catastral, plantas, uso, año y polígono de huella en metros locales). La escribe `city_tools import` desde el Catastro INSPIRE BU; la geometría la genera `city_procgen` y se valida con las mismas comprobaciones y presupuestos por clase de tamaño. La licencia es `CC-BY-4.0` por la atribución de los datos (docs/FUENTES_Y_LICENCIAS.md).

## 4. Control de Versiones y Binarios
- **Git LFS obligatorio** para `.glb`, `.ktx2`, `.png`, `.ogg` y `.wav`, salvo en `coches/`, que va en Git normal para no agotar la cuota de LFS (`coches/.gitattributes`).
- En CI (GitHub Actions) se descarga de LFS (`git lfs pull --include=...`) solo lo modificado en cada PR, para preservar la cuota de ancho de banda del repositorio.
- El `ParcelId` se calcula a partir de las coordenadas de `manifest.toml` (documento 03 §2). Cada parcela vive en su propia carpeta, de modo que dos colaboradores no editan los mismos archivos.

## 5. Anexo Técnico: Convención de Nomenclatura en Blender / glTF
Para que el motor vincule automáticamente visuales, colisiones, portales y navegación sin configuración en código, los nodos de los `.glb` deben respetar estos prefijos (y opcionalmente el campo `extras.structural_node_id` de glTF). El `<id>` se interpreta como `u32`; el relleno con ceros es opcional.

| Elemento | Archivo `.glb` | Nombre del nodo | Función en el motor (`city_stream` / `city_physics`) |
| :--- | :--- | :--- | :--- |
| **Sub-malla destructible** | `exterior_lod0.glb` / `exterior_lod1.glb` / `interior.glb` | `struct_<id>_mesh` (ej. `struct_012_mesh`) | Malla visual que se oculta cuando `StructuralNode(12)` pasa a `Collapsed`. |
| **Colisionador destructible** | `collision.glb` | `struct_<id>_col` (ej. `struct_012_col`) | Primitiva convexa de `StructuralNode(12)`; se desactiva en Avian3D al colapsar para abrir paso físico. |
| **Mueble suelto** | `interior.glb` / `collision.glb` | `prop_<uid>_mesh`, `prop_<uid>_col` | Mueble con vida propia: cae con el suelo que lo sostiene y se mueve o rompe con las explosiones. No es un nodo estructural. |
| **Colisionador estático** | `collision.glb` | `static_col_<n>` (ej. `static_col_001`) | Geometría convexa permanente (cimientos, suelos indestructibles). |
| **Marco de portal / puerta** | `exterior_lod0.glb` / `interior.glb` | `portal_<uid>_frame` | Marco fijo del acceso; define el plano de paso del `PortalDef`. |
| **Hoja de puerta móvil** | `exterior_lod0.glb` / `interior.glb` | `portal_<uid>_leaf` | Pivote rotatorio/deslizante animado con `DoorStateChanged`. |
| **Colisionador de puerta** | `collision.glb` | `portal_<uid>_col` | Cuerpo cinemático que bloquea el paso cuando `is_open == false`. |
| **Volumen de habitación** | `interior.glb` | `room_vol_<planta>_<id>` (ej. `room_vol_01_03`) | Caja AABB invisible para la oclusión de Etapa 1. |
| **Anclaje de navegación** | `interior.glb` | `nav_link_<id>_a` y `nav_link_<id>_b` | Pares de vacíos (*Empties*) que generan aristas del grafo de navegación (escaleras, umbrales). |

> **Reglas de validación:**
> 1. Todo `struct_<id>_mesh` declarado en `manifest.toml` tiene su `struct_<id>_col` en `collision.glb`, y viceversa. `city_tools` rechaza las parcelas con nodos huérfanos.
> 2. El conjunto de `struct_<id>_mesh` de `exterior_lod1.glb` es igual al de `exterior_lod0.glb`.

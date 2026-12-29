# 05. Gobernanza y Flujo de Contribuciones Comunitarias

## 1. Perfiles y Cómo Contribuir sin Fricciones
| Perfil | Carpeta de trabajo | Herramientas | Conocimiento de Rust |
| :--- | :--- | :--- | :--- |
| **Programador core / sistemas** | `crates/city_sim`, `city_stream`, `city_physics`, `city_procgen`, `city_net` | Rust toolchain (`cargo`), Git | Alto |
| **Programador gráficos / shaders** | `crates/city_render`, `assets/shaders/` | Rust + WGSL | Medio-alto |
| **Artista 3D / arquitecto** | `ciudades/<ciudad>/parcels/<carpeta>/`, `ciudades/<ciudad>/models/` | Blender + plantilla oficial + validador CLI (`city_tools`) | **Ninguno** |
| **Creador de ciudades** ([CIUDADES.md](CIUDADES.md)) | `ciudades/<ciudad>/` | Editor de texto + `city_tools` | **Ninguno** |
| **QA / documentación** | `docs/`, Issues y pruebas de builds | Cliente compilado desde CI | **Ninguno** |

## 2. Validación Automática en CI (`city_tools`)
`cargo run -p city_tools -- validate` comprueba todas las ciudades y los modelos del juego; `validate <ciudad>`, solo una. Enseña los errores; con `--all`, también lo que está bien. Se pasa antes de enviar cada *Pull Request*:
1. **Capas:** con `cargo metadata`, comprueba que las dependencias entre crates siguen la tabla del documento 02 §3. Los ciclos de paquetes los rechaza Cargo por sí mismo.
2. **Registro y colocación:** la carpeta coincide con las coordenadas de `manifest.toml`. La parcela existe y está reservada en el registro del distrito con el mismo tamaño. Queda dentro de una manzana, sin pisar viales ni solaparse con otra parcela, y cumple la regla de fachada (documento 03 §1.3).
3. **Cotas:** los bordes de la rejilla de cotas coinciden con los de los distritos vecinos, y la pendiente dentro de la huella no supera `max_footprint_slope_m` (documento 03 §1.4).
4. **Presupuestos:** `exterior_lod0/1/2.glb` según la tabla del documento 04 §2.1; texturas, `interior.glb` y `collision.glb` según `budgets.toml`.
5. **Nomenclatura y estructura:** emparejamiento `struct_<id>_mesh` ↔ `struct_<id>_col`, igualdad de sub-mallas destructibles entre LOD0 y LOD1, `portal_<uid>_*`, `room_vol_*`, orientación de los portales de acceso y reglas 1–4 del grafo estructural (documento 03 §5.2). Calcula y publica el `structural_hash`.
6. **Parcelas procedurales:** ejecuta `city_procgen` con `(archetype, seed, generator_version, size)` y aplica las comprobaciones 4 y 5 a su salida.
7. **Licencia:** `manifest.toml` declara una licencia SPDX admitida (`CC0-1.0` o `CC-BY-4.0`), autor y procedencia.
8. **Ciudad:** `city.toml`, calles, piezas y paseos se pueden leer y encajan entre sí; existen los modelos, rótulos y minimapa que nombran; ninguna casa pisa la calzada (margen de 0,4 m), y el comienzo, las tiendas y los encargos no caen dentro de un edificio. Usa las mismas reglas que el juego al abrirla (`city_proto::city`).
9. **Coches:** los de `coches/listos/` de cada uno ([COCHES.md](COCHES.md)): ficha, licencia, modelo, medidas, ruedas y luces. `validate coches` mira solo esto.
10. **Minijuegos:** las canciones de `minijuegos/aura/` ([guía](../minijuegos/LEEME.md)): licencia, acordes, notas y niveles. `validate minijuegos` mira solo esto.
11. **Prensa:** los periódicos de `prensa/` ([guía](../prensa/LEEME.md)): nombre, quién lo hace, color, dirección `https` e imágenes (que estén, medidas y peso). No descarga nada. `validate prensa` mira solo esto.

**Alcance de la verificación de licencias:** el CI valida únicamente los campos declarados. Que el contenido no deriva de propiedad intelectual comercial lo comprueba una **revisión humana** del PR, con lista de verificación en la plantilla de Pull Request.

## 3. Créditos (`CC-BY-4.0`)
`cargo run -p city_tools -- credits` genera `CREDITS.md` a partir de los campos autor, licencia y procedencia de todos los `city.toml` y `manifest.toml` de `ciudades/`. El archivo se incluye en cada build distribuida, para cumplir la obligación de atribución de `CC-BY-4.0`.

## 4. Optimización de Git LFS en GitHub Actions
- `actions/checkout` se configura con `lfs: false` y `fetch-depth: 0`. Hace falta el historial completo para que `git diff origin/main...HEAD` encuentre la base común; con el valor por defecto (`fetch-depth: 1`) no la encuentra.
- Se obtienen los archivos modificados (`git diff --name-only origin/main...HEAD`) y se ejecuta `git lfs pull --include="<archivos_modificados>"` (patrones separados por comas), de modo que solo se descargan los binarios de las parcelas afectadas por el PR.

## 5. Sistema de Reserva de Parcelas
- Cada distrito tiene un registro `ciudades/<ciudad>/districts/d<x>_<z>.toml` con su `DistrictCoord`, su rejilla de cotas (documento 03 §1.4) y la lista de parcelas: coordenadas de módulo, tamaño, estado (`free` / `claimed` / `merged`), titular de la reserva y fecha de caducidad.
- **Reserva:** el colaborador abre un Issue con el código de la parcela (p. ej. `d0_0_m01_01`). Un mantenedor actualiza el registro.
- **Caducidad:** una reserva caduca a los **30 días** si no hay un PR (borrador o definitivo) que la referencie. Puede renovarse una vez por otros 30 días a petición del titular. Una reserva caducada vuelve a `free`.
- El colaborador desarrolla su edificio en local, lo valida con `city_tools` y envía un PR con su carpeta aislada.

## 6. Gobernanza
- **Roles:** *contribuidor* (cualquiera que envía un PR); *mantenedor de área* (núcleo, render, contenido, documentación), con permiso de fusión en su área según `CODEOWNERS`; *comité técnico* (mantenedores del núcleo), que decide los cambios de contrato.
- **Cambios de contrato:** toda modificación de los formatos de los documentos 03 y 04 (estructuras serializadas, nomenclatura glTF, `ParcelId`, `structural_hash`) requiere un RFC en `docs/rfcs/` aprobado por el comité técnico, porque puede invalidar parcelas o partidas guardadas.
- **Revisión:** cada PR requiere la aprobación de al menos 1 mantenedor del área afectada, y CI en verde.
- **Origen de las contribuciones:** *Developer Certificate of Origin* 1.1 (firma `Signed-off-by` en cada commit, comprobada en CI). No se exige CLA.
- **Código de conducta:** Contributor Covenant 2.1.

## Fuentes
- Developer Certificate of Origin 1.1: https://developercertificate.org/
- Contributor Covenant 2.1: https://www.contributor-covenant.org/version/2/1/code_of_conduct/
- Creative Commons BY 4.0, sección 3(a) (atribución): https://creativecommons.org/licenses/by/4.0/legalcode

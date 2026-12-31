# Materiales realistas propios (CC0)

Texturas calculadas por `python3 tools/materials/generate_realista.py` (sin fotos ni red; regeneración parcial: `... teja mares`). Cada superficie es un relieve en metros del que salen el mapa de relieve y la sombra de los huecos. Las de interior, `fachada` y `lona` son de tono neutro: el color lo pone el juego. Hashes en `manifiesto.json`.

| Archivo | Uso | Cubre |
| :--- | :--- | :--- |
| `escombro` | Siete capas: yeso, hormigón, ladrillo, piedra, tierra, teja y tabla (orden de `rubble::Surface`) | 1,4 m |
| `teja` | Tejados de pabellones, estación y rellenos; la pendiente sube hacia +U | 3,6 m |
| `mares` | Hostal Términus y rellenos | 3,2 m |
| `piedra` | Estación de Sóller, pabellones, andén y vías | 3,0 m |
| `mamposteria` | Muros de piedra sin labrar de las casas de pueblo (`palma_mamposteria`) y de los modelos | 3,0 m |
| `mamposteria_vieja` | Muros viejos de los modelos: piedra clara y menuda en un mortero comido por la lluvia | 3,0 m |
| `enlosado` | Plazas y calles de losas claras de un pueblo (`pale_slabs` en `municipio.toml`) y suelos de los modelos | 4,0 m |
| `empedrado` | Suelos de cantos de los modelos: la terraza de una iglesia, un patio | 2,4 m |
| `fachada` | Enfoscado de calle con churretes, remiendos y fisuras (`palma_revoco*`) | 6,0 m |
| `pared` | Paredes y techos pintados de dentro | 4,0 m |
| `parque`, `hidraulica`, `azulejo` | Suelos y alicatados | 2,0 / 1,6 / 2,4 m |
| `tablas`, `veta` | Tablazón bajo los tejados y zócalos; chapa de muebles y puertas | 1,2 m |
| `ladrillo`, `hormigon` | Tabiques y forjados a la vista | 1,4 m |
| `suelo_parque` | Césped y tierra pisada del parque y la mediana (dos capas, orden de `lawn.wesl`; el azul del `arm` es la altura) | 2,4 m |
| `lona` | Toldos y sombrillas | 1,6 m |
| `tienda_fondo` | Pared del fondo de las ocho tiendas que se ven tras los cristales, una capa por rótulo (`tools/materials/tiendas.py`, `glass.wesl`) | 6 × 3 m |
| `tienda_muestra` | Lo expuesto junto al cristal en esas tiendas, con transparencia | 3 × 1,5 m |
| `suciedad` | Manchas del suelo (4×4): aceite, grietas, chicles, cercos de agua, hojas y frenazos | por mancha |

CC0 1.0 Universal: https://creativecommons.org/publicdomain/zero/1.0/

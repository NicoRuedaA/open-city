# Materiales realistas propios (CC0)

Texturas calculadas por `python3 tools/materials/generate_realista.py` (sin fotos ni red; regeneración parcial: `... teja mares`). Cada superficie es un relieve en metros del que salen el mapa de relieve y la sombra de los huecos. Hashes en `manifiesto.json`.

| Archivo | Uso | Cubre |
| :--- | :--- | :--- |
| `escombro` | Seis capas: yeso, hormigón, ladrillo, piedra, tierra y teja (orden de `rubble::Surface`) | 1,4 m |
| `teja` | Tejados de pabellones, estación y rellenos; la pendiente sube hacia +U | 3,6 m |
| `mares` | Hostal Términus y rellenos | 3,2 m |
| `piedra` | Estación de Sóller, pabellones, andén y vías | 3,0 m |
| `suciedad` | Manchas del suelo (4×4): aceite, grietas, chicles, cercos de agua, hojas y frenazos | por mancha |

CC0 1.0 Universal: https://creativecommons.org/publicdomain/zero/1.0/

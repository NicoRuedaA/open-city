# Materiales héroe de la Plaça d'Espanya (CC0)

Texturas PBR procedurales propias del Proyecto Open City (CC0-1.0),
generadas con `python3 tools/materials/generate_hero.py` (solo stdlib,
reproducible; regeneración parcial: pasar nombres, p. ej. `... mares teja`).
Sin fotos ni assets de terceros: las referencias visuales de Nico solo
guiaron color y ritmo. Cada material lleva albedo + normal + roughness
(`<nombre>_albedo.png`, `_normal.png`, `_rough.png`); hashes en
`manifiesto.json`. Los PNG van por Git LFS.

| Material | Uso |
| :--- | :--- |
| `mares` | Sillería de marès claro del Hostal Términus |
| `piedra_soller` | Piedra de la estación de Sóller y pabellones |
| `crema_curvo` | Revoco crema del edificio curvo |
| `celosia_intermodal` | Celosía metálica clara del Intermodal |
| `celosia_torre` | Celosía de cristal oscuro en retícula de la torre SE |
| `persiana_verde` / `persiana_negra` | Persianas del curvo / del Términus |
| `teja` | Cubiertas de teja (Sóller, pabellones, rellenos) |
| `pavimento_oscuro` | Losas oscuras con piezas claras salteadas |
| `acera_gris` | Aceras y paseo de losas grises |
| `cesped` | Franjas del Parc de ses Estacions |
| `seto_claro` | Setos recortados salvia del monumento y el parque (hoja fina estampada, tile de 0,9 m) |
| `roca` | Pedestal rocoso del monumento |
| `agua` | Lámina ovalada del monumento |
| `rotulo_*` | Rótulos legibles Términus / Sóller / Intermodal / torre |
| `banda_morada` | Banda morada «pl. d'Espanya» de las marquesinas del kit modular |
| `inscripcion` / `escudo` | Inscripción en relieve y escudo azulado del monumento a Jaume I |

CC0 1.0 Universal: https://creativecommons.org/publicdomain/zero/1.0/

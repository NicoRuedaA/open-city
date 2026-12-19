# Peatones generados (MakeHuman CC0)

Datos para la generación procedural de peatones (`crates/city_app/src/pedestrian_gen.rs`):
malla base con morphs (sexo, edad, peso, músculo), prendas reales ajustadas al
cuerpo y texturas difusas, generados por semilla.

## Archivos

- `peatones.bin` (4,2 MB): cuerpo por conjunto (caras bajo la ropa eliminadas
  con el `delete_verts` del `.mhclo`), 10 conjuntos, 3 calzados y 5 peinados,
  cada pieza con base + 6 deltas de morph, UV y zonas de tinte. Diezmado con
  meshoptimizer (error geométrico + peso en UV) desde las mallas héroe
  (cuerpo 26.756 triángulos → 6.500 por conjunto; peatón vestido completo
  ≤ 14.108 triángulos; subido el 2026-12-19 porque a ~10.400 la cara se
  facetaba en primer plano). La versión anterior, diezmada por clustering a
  760 vértices / 1.533 triángulos sin UV, deformaba los contornos a distancia
  de juego y no tenía texturas; sustituida el 2026-12-19.
- `atlas.png` (4096×4096, 11 MB): 4 pieles a 1024² (clara/oscura ×
  masculina/femenina) y 10 conjuntos, 3 calzados, 5 peinados y ojo a 768².
  El color por vértice actúa solo como tinte suave sobre la textura. En las
  pieles van borrados los párpados pintados y las cuencas rojas del original
  (doble ojo con el globo procedural), suavizados los labios y añadidas
  cejas suaves; en la ropa, el fondo de textura sustituido por el color
  dominante (parches grises en costuras). Retoque 2026-12-19: borrados los
  logos «MAKE HUMAN» de las camisetas, ojo repintado sin el brillo blanco
  horneado (brillaba en sombra) y mechones en las teselas de pelo.

## Procedencia y licencia

- Malla base, targets de morph, ropa, calzado, pelo y texturas difusas:
  proyecto MakeHuman (malla base de `makehumancommunity/mpfb2`,
  `src/mpfb/data/3dobjs/base.obj`; prendas, pelo y pieles de los *system
  assets* de MakeHuman, pack `makehuman_system_assets_cc0`). Liberados como
  **CC0-1.0** (assets explícitamente CC0 desde septiembre de 2020, cabecera
  CC0 en cada `.obj`/`.mhclo`), uso comercial incluido. No se usa código de
  MPFB (GPL): solo datos CC0 y código propio de Open City.
- Al ser CC0 no requieren entrada en `CREDITS.md` (que recoge parcelas); esta
  nota deja constancia de procedencia conforme al documento 05 §3.
- Presupuesto de triángulos provisional (≤ 14.500) pendiente de aprobación,
  anotado en `crates/city_tools/budgets.toml`.

## Límites

Sin rig ni animación esquelética todavía (balanceo procedural al caminar),
sin simulación de tela (la ropa sigue al cuerpo vía morphs), sin LOD de
peatón y una sola base étnica variada por textura de piel y tinte.

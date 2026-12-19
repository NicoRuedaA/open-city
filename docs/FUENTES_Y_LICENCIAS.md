# Fuentes de datos externos y licencias (fase 0 del plan de importación)

Estado a 2026-12-19. Este documento fija qué datos externos pueden entrar en Open City y con
qué atribución. Lo genera la fase 0 de [PLAN_IMPORTAR_MAPA.md](PLAN_IMPORTAR_MAPA.md).

## Qué entra y qué no

| Fuente | Qué se usa | Licencia / condiciones | Entra |
| :--- | :--- | :--- | :--- |
| Catastro INSPIRE BU (D. G. del Catastro) | Huella de edificios y partes (`Building`/`BuildingPart`), plantas sobre rasante, uso, año | Datos no protegidos reutilizables con atribución a la Dirección General del Catastro; metadatos CC BY 4.0 | **Sí** |
| Ortofoto IGN/PNOA | Solo referencia visual del importador | CC BY 4.0 con atribución al IGN | Referencia; no se distribuye |
| OpenStreetMap | Nada | ODbL (share-alike): una base derivada distribuida quedaría bajo ODbL y rompería el esquema CC0/CC-BY de assets | **No** |
| Modelos Meshy de Nico (bus, tren, marquesina, banco, farola, reloj, estatua) | Props y vehículos | **Pendiente de confirmar** que su plan permite uso y redistribución en un proyecto open source | No, hasta confirmarlo |
| Fachadas, interiores y geometría generados | Todo lo demás | CC0 (procgen propio, `city_procgen`) | Sí |

## Atribución

- Cada parcela importada declara en su `manifest.toml` la procedencia catastral, la referencia
  de cada volumen y la licencia `CC-BY-4.0`, con la D. G. del Catastro entre los autores.
- `cargo run -p city_tools -- credits` genera en `CREDITS.md` la sección «Datos externos»
  con la atribución al Catastro, la exclusión de OpenStreetMap y el estado pendiente de Meshy.
- La pantalla de créditos del juego deberá incluir «Datos de edificios: Dirección General
  del Catastro» cuando exista; hoy la atribución vive en `CREDITS.md` y en los manifiestos.

## Cómo se importa (y qué no se copia)

`city_tools import` descarga el WFS INSPIRE BU del bbox pedido (con caché local en
`.cache/catastro/`, el servicio no está para volcados), se queda con los volúmenes
(`BuildingPart`) con plantas sobre rasante y escribe una parcela `Imported`: solo
`manifest.toml` con polígono simplificado, plantas, uso, año, semilla y procedencia.
La geometría jugable (fachada, LODs, colisión, interior, DAG) la genera `city_procgen`,
igual que en una parcela procedural. No se importa geometría de ningún mapa web.

Servicio usado: `https://ovc.catastro.meh.es/INSPIRE/wfsBU.aspx` (WFS 2.0, `bu:Building` y
`bu:BuildingPart`, EPSG:4326). Las plantas vienen en `BuildingPart`; en `Building` el campo
`numberOfFloorsAboveGround` viene sin poblar.

## Pendientes

- [ ] Confirmar la licencia Meshy (Nico): sin eso, ningún modelo Meshy entra en `assets/`.
- [ ] Pantalla de créditos en el juego con la atribución al Catastro.

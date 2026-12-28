# Plan: importar un mapa real (Plaça d'Espanya, Palma) con destrucción e interiores

Estado: aprobado por Nico el 2026-12-19 para las fases 0 y 1 (y la 2 si la 1 sale limpia).
Fase 0 hecha: [FUENTES_Y_LICENCIAS.md](FUENTES_Y_LICENCIAS.md) y créditos generados.
Fase 1 hecha con la manzana piloto del Hostal Términus: `city_tools import` + parcela
`Imported` generada por `city_procgen`.
Reconstrucción fiel (2026-12-19, tras rechazar Nico la primera versión por no
reconocerse: cruz ortogonal inventada con isla cuadrada y filas separadas): el
conjunto real se gira ~45° para que el eje NW-SE de la plaza quede E-O en el
distrito —les Avingudes bordean por el norte con quiebro al este (Gran i General
Consell -> Alexandre Rosselló), banda peatonal alargada pegada a su sur, frente
viejo continuo al sur, triángulo de Porta Pintada y Sant Miquel al oeste,
Fontsanta/Rosselló al este—. Los veinte edificios importados se agrupan por
frentes en 14 parcelas (frentes en parcelas 64 con línea de fachada común y
medianeras contiguas; traseras como skyline; polígonos de facing South espejados
en X para no invertir la huella E-O). `city_render::plaza` dibuja como dato
propio CC0, sin OSM ni Meshy: banda peatonal crema con despiece y trazado de la
muralla, monumento rocoso a Jaume I en el tercio oeste mirando al oeste-suroeste
con fuente de lámina y barandilla y almogàver a pie, reloj-barómetro de
Bennàssar, quiosco de doble cubierta piramidal blanca con reloj (posición
aproximada en el sector sureste, no verificada al metro), marquesinas EMT,
celosía cerámica del Intermodal, estación de Sóller con andén cubierto y vías
en superficie hacia el noreste, Parc de les Estacions, ficus de copa ancha,
palmeras datileras, parterres arenosos, bancos y farolas de racimo. Fachadas
con identidad en el generador v3: marès/ocre/salmón/gris oficina según
uso/año/plantas, azotea plana con peto en bloques altos, teja solo en
bajos/históricos, persianas verdes en el frente viejo y negras en el Términus.
Limitaciones: la planta está comprimida en el distrito de 256 m (el entorno
real mide ~420x330 m), las posiciones no son georreferenciadas exactas, el
interior es cascarón con escalera a la planta 1 (despejada desde la v17 del
generador: ni tabiques ni muebles en medio, y salida abierta al piso; desde la
v18 sus ventanas dejan ver la calle en esas dos plantas) y quedan fuera el grafo de
tráfico/peatones de la plaza y los props de Nico (licencia Meshy).
Para verlo: `cargo run -p city_app` arranca ya en la plaza, al sur del
monumento mirando al norte; la parcela piloto antigua queda en
`OC_START="32,14"`. (El antiguo arranque de Porta Pintada, 312,150, quedó
dentro de la parcela del frente sur tras la 2ª iteración de la planta.)

## Idea central

No se importa la geometría del mapa web. Se importan **datos** (huellas y plantas del
Catastro) y el juego **genera** los edificios con su propio procgen, como parcelas
normales. Así cada edificio nace con interior, muros destructibles con DAG de apoyos,
colisión y navegación, porque lo construye el mismo pipeline que el distrito procedural.
El mapa real aporta *dónde* y *cuánto*; Open City aporta *cómo se juega*.

## 1. Fuentes y licencias

| Fuente | Qué se usa | Licencia | Entra |
| :--- | :--- | :--- | :--- |
| Catastro INSPIRE (edificios BU) | Huella, plantas sobre rasante, uso, año | Datos no protegidos, reutilizables con atribución a la D. G. del Catastro; metadatos CC BY 4.0 | **Sí** |
| Ortofoto IGN/PNOA | Solo referencia visual para el importador y, si acaso, textura de suelo lejana | CC BY 4.0 con atribución al IGN | Referencia; textura solo si se decide |
| OpenStreetMap | Nada en Palma. Desde el 2026-12-28 se admite en ciudades publicadas enteras como `ODbL-1.0` (`ciudades/santander`) | ODbL share-alike: los datos derivados se comparten igual | **Solo en esas ciudades** |
| Modelos Meshy de Nico (bus, tren, taxi, marquesina, banco, farola, reloj, estatua) | Props y vehículos | Plan Pro con permiso comercial confirmado por Nico el 2026-12-19; no son CC0 | **Sí** (en `assets/meshy/`) |
| Fachadas/interiores generados | Todo lo demás | CC0 (procgen propio) | Sí |

Atribución: archivo `CREDITS` generado por `city_tools` (ya existe el test manual de
créditos CC-BY) + pantalla de créditos en el juego con «Datos de edificios: Dirección
General del Catastro» y, si se usa ortofoto, «Ortofoto PNOA © IGN». Cada parcela
importada declara en su `manifest.toml` la procedencia (`BuildingSource`) y la licencia,
como ya exige el contrato de parcela (doc 04 §3).

Palma se hizo sin OSM y así sigue. Lo que se pierde con ello: nombres de calles/comercios, carriles y sentidos de
circulación, paradas, arbolado y mobiliario posicionado. Todo eso se **dibuja a mano una
vez** sobre la planta catastral (ver fase 3) o se genera por reglas. Es trabajo, pero así
Palma puede ir con CC-BY; una ciudad con datos de OSM tiene que ir con ODbL.

## 2. De huella irregular a edificio jugable

El contrato actual es parcela cuadrada de 16/32/64 m en rejilla de módulos de 16 m
(doc 04 §2). Una manzana real no encaja. La propuesta no rompe el contrato: lo extiende
con un tipo de parcela nuevo.

### 2.1 Parcela `Imported` (nuevo `BuildingSource`)

- La unidad ya no es el cuadrado: es la **manzana** (o el edificio, si la manzana es
  grande), con su polígono de huella real en coordenadas locales.
- Para streaming y presupuestos se le asigna la clase de tamaño que la cubre
  (16/32/64; si supera 64 m, se parte por edificios o por junta de dilatación ficticia).
- `manifest.toml` guarda: polígono, plantas, uso, año, semilla, versión del generador y
  procedencia catastral. Como en las procedurales, la carpeta puede contener solo el
  manifiesto y el resto se genera; los GLB prehorneados son caché, no fuente de verdad.

### 2.2 Generación del edificio (offline en `city_tools`, reproducible por semilla)

1. **Regularizar la huella**: simplificar el polígono (Douglas-Peucker, tolerancia
   ~0,3 m), eliminar entrantes menores de 1 m y alinear aristas casi ortogonales. La
   huella real manda en planta; la regularización solo quita ruido de digitalización.
2. **Extruir por plantas**: altura de planta según uso y año (vivienda ~3 m, comercial
   baja ~4 m); plantas del Catastro, no estimadas. Cubierta plana con peto o tejado
   según arquetipo mallorquín.
3. **Fachada procedural mallorquina** sobre cada arista: ritmo de huecos por planta
   (balcones, persianas mallorquinas, miradores en edificios nobles), zócalo comercial
   en planta baja si el uso lo dice, cornisa. Materiales PBR del atlas propio, tinte por
   semilla. Nada de textura fotográfica de fachada: no hay fuente limpia y se notaría.
4. **Interior por planta**: subdivisión del polígono en viviendas/locales alrededor de
   un núcleo de escalera; tabiques, puertas (`PortalDef`), volúmenes `room_vol_*` y
   `nav_link_*` según la nomenclatura del doc 04 §5. Planta baja comercial = local
   diáfano con escaparate; vivienda = portal + escalera + pisos.
5. **Destrucción**: la envolvente se trocea en módulos estructurales —paños de fachada
   por planta y crujía, forjados, núcleo de escalera como elemento rígido— cada uno un
   `StructuralNode` con su `struct_<id>_mesh`/`struct_<id>_col`. El DAG de apoyos se
   deriva de la geometría: cada paño apoya en el de abajo y en los forjados; romper la
   planta baja de una crujía deja sin apoyo lo de encima, que es justo el comportamiento
   que el sistema ya sabe simular. Presupuesto de nodos: 1 por 4 m² como ahora; una
   manzana de 64 m da 1.024 nodos, suficiente para paños de ~4×3 m por planta.
6. **Colisión y navegación**: `collision.glb` de primitivas convexas por módulo;
   NavMesh interior por planta enlazado por escaleras; la calle entra por el portal.
7. **LOD**: LOD2 = extrusión simple con Interior Mapping (como ahora); LOD1 = fachada
   simplificada con los mismos `struct_<id>`; LOD0 = completo. Reglas de distancia y
   excepción por colapso, las del doc 04 §1, sin cambios.

### 2.3 Calles, plaza y tráfico

- **Suelo**: la plaza y las calles se modelan como parcela especial `Ground` con el
  pavimento de la reforma de 2024 generado por reglas (losas, parterres, alcorques),
  no con la ortofoto pegada. La ortofoto sirve de calco para dibujar.
- **Carriles y aceras**: grafo dibujado a mano una vez en un editor mínimo (o en QGIS
  exportando GeoJSON propio) sobre la planta catastral: carriles con sentido, pasos de
  peatones, aceras como polígonos de navegación peatonal, paradas EMT y vía del tren de
  Sóller. Es dato nuestro, licencia CC0, y alimenta los sistemas de tráfico y peatones
  que ya existen. Para la Plaça d'Espanya es un grafo pequeño: una rotonda/plaza y
  media docena de calles.
- **Props**: marquesinas, bancos, farolas, reloj-barómetro, estatua y quiosco como
  props instanciados en posiciones dibujadas en el mismo editor. Bus y tren como
  vehículos con su ruta sobre el grafo. Licencia Meshy confirmada el
  2026-12-19 (plan Pro, permiso comercial): los modelos están en la plaza.

### 2.4 Streaming y presupuestos

- El distrito importado es un distrito más (`d1` o el que toque): chunks de módulos de
  16 m para streaming, aunque las parcelas sean manzanas irregulares que cruzan módulos;
  una parcela se carga cuando cualquier módulo que toca entra en rango.
- Prehorneado offline: GLB por parcela (LOD0/1/2, interior, colisión) generados por
  `city_tools import` y validados contra `budgets.toml` igual que una parcela manual.
  En runtime no se genera geometría de edificios: solo se carga, como ahora.
- Presupuestos: los de parcela por área (doc 04 §2) aplicados a la clase asignada.
  Una manzana real densa puede pasarse de triángulos en LOD0; la palanca es bajar
  detalle de fachada por arista no visible desde calle y compartir atlas.

## 3. Herramienta: `city_tools import`

```bash
city_tools import --bbox <lon,lat,lon,lat> --district 1 --seed <n> --out ciudades/<ciudad>/parcels/
```

Descarga INSPIRE BU del bbox (con caché local; el servicio no está para volcados),
agrupa por manzana, genera manifiestos y GLB, valida presupuestos y créditos, y deja
un informe de qué edificios entraron, cuáles se descartaron y por qué. Reproducible:
misma semilla + mismos datos = mismos bytes, como ya exige el procgen.

## 4. Fases, aceptación y esfuerzo

Estimaciones honestas en sesiones de trabajo conmigo, no en días de calendario.

| Fase | Qué | Aceptación verificable | Esfuerzo |
| :--- | :--- | :--- | :--- |
| 0 | Confirmar licencia Meshy y atribución Catastro/IGN por escrito en el repo | Nota en `docs/` y créditos generados | 1 sesión corta |
| 1 | `city_tools import` mínimo: una manzana → parcela `Imported` con extrusión, fachada, LODs y colisión, sin interior | Captura en el juego: la manzana se reconoce, sin defectos de cerca; `validate` pasa | 2–3 sesiones |
| 2 | Interior por planta + portal/escalera + NavMesh interior en esa manzana | Entrar andando hasta la última planta; peatón NPC sube; captura interior | 2–3 sesiones |
| 3 | Destrucción por módulos con DAG en la manzana piloto | Romper planta baja y ver caer la crujía sin que el resto se mueva; captura antes/después | 1–2 sesiones |
| 4 | Plaza completa: suelo, grafo de carriles/aceras dibujado, props, bus y tren en ruta | Dar la vuelta a la plaza en coche y a pie con tráfico y peatones; capturas a pie | 3–4 sesiones |
| 5 | Pulido visual al listón: fachadas héroe (Sóller, Términus, monumento), vegetación, noche | Comparación a pie con fotos de referencia, sin defectos visibles de cerca | 2–3 sesiones |

Total orientativo: 11–16 sesiones. La fase 1 es la que decide si el enfoque aguanta;
si la manzana piloto no se reconoce o no pasa presupuestos, se para ahí y se replantea.

## 5. Riesgos y pérdidas

- **No encaja en la rejilla**: las manzanas cruzan módulos; el streaming por módulos
  debe tolerar parcelas multi-módulo. Es el cambio de motor más delicado.
- **Interiores inventados**: el Catastro no da distribución interior; serán plausibles,
  no los reales. Para comercios conocidos se puede forzar un local héroe a mano.
- **Fachadas genéricas**: sin foto de fachada, un edificio concreto se reconoce por
  planta, altura y ritmo, no por su cara exacta. Los héroes se modelan aparte.
- **Datos con ruido**: huellas con patios, plantas que no cuadran, usos genéricos.
  El importador necesita informe de descartes y ajustes manuales por edificio.
- **Se pierde del mapa web**: la ortofoto como suelo, el arbolado y mobiliario en su
  posición OSM exacta, y la inmediatez de «todo Palma de un vistazo». Se gana que se
  puede entrar, romper y jugar.
- **Licencia Meshy**: confirmada el 2026-12-19 (plan Pro de Nico con permiso
  comercial); los props estrella están integrados en `assets/meshy/`.

## 6. Segunda iteración (2026-12-19, aérea cenital de Nico como fuente)

La primera reconstrucción giraba el conjunto ~45° y no era reconocible contra
la aérea. Ahora la planta es norte-arriba: Parc de ses Estacions al norte con
dos franjas de césped, vías y estación de Sóller N-S a su oeste, abanico del
Intermodal y pabellones al sur del parque, les Avingudes en diagonal WNW-ESE
y el monumento a Jaume I al sur de la avenida con lámina de agua ovalada,
barandilla y setos. Pavimento de losas grises. Parcelas Catastro recolocadas
a las manzanas del borde (huella/plantas sin cambios); masa de manzana de
relleno declarada, sin interior, donde la aérea muestra densidad pero no hay
parcela. Capturas de Nico solo como referencia visual, sin texturas copiadas.
Defectos declarados: arbolado simplificado, fachadas genéricas salvo héroes
(edificio curvo, torre de lamas, en posición aproximada), distrito de 256 m
frente a una aérea que abarca más.

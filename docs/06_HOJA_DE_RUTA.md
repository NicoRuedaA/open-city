# 06. Hoja de Ruta por Fases

## 1. Fase 1: Vertical Slice — 1 Distrito (`256x256m`, 4 manzanas)
**Objetivo:** demostrar que la arquitectura soporta interiores visitables y destrucción estructural antes de escalar el mapa.
- [x] Configurar el Cargo Workspace (`city_types`, `city_proto`, `city_sim`, `city_stream`, `city_physics`, `city_render`, `city_app`) con Bevy 0.20.1 y Avian3D 0.8.0 (documento 02).
- [x] Implementar `ParcelId` con XXH64 y su test de vectores, coordenadas (`ChunkCoord`, `ModuleCoord`, `WorldPos`), viales generados desde la rejilla de módulos y streaming de una cuadrícula de 4x4 chunks con `LOD0`/`LOD1`/`LOD2`. *(Streaming por chunk: `city_stream::streaming`.)*
- [x] Crear 1 controlador en tercera persona (caminar, correr, interactuar con puertas) y 1 vehículo básico.
- [x] Generar escombros físicos con reposo (`sleep`) al colapsar un nodo (documento 03 §5.3). *(Añadido a la Fase 1 el 2026-12-18.)*
- [x] Publicar una **plantilla mínima de Blender**: escala 1 m, conversión de orientación y nomenclatura `struct_*`, `portal_*`, `room_vol_*`, `nav_link_*`. *(`tools/blender/plantilla_minima.py`.)*
- [x] Construir 1 edificio piloto manual de 3 plantas con interior accesible sin pantallas de carga, oclusión Etapa 1 y al menos 1 muro destructible (`struct_<id>_mesh` + `struct_<id>_col`) visible también en `LOD1`.
- [x] Seleccionar el *backend* de *NavMesh* (`vleue_navigator`, `bevy_rerecast` o `bevy_landmass`) por prueba comparativa sobre el edificio piloto (documento 02 §4). *(Elegido `rerecast` + `polyanya`: docs/PRUEBA_NAVMESH.md.)*
- [x] Implementar la serialización y recarga de `ChunkDeltaLog` (`seq`, `tick`, `origin`, `structural_hashes`) con recálculo de cascadas.

Estado detallado: [docs/DECISIONES_FASE1.md](docs/DECISIONES_FASE1.md) §5.

## 2. Fase 2: ModKit y Tubería Comunitaria
**Objetivo:** que artistas 3D y diseñadores añadan edificios sin tocar código Rust.
- [x] Desarrollar el CLI `city_tools` (`validate`, `credits`) con las comprobaciones 1–7 del documento 05 §2. *(docs/DECISIONES_FASE1.md 2.23–2.25 y 2.27.)*
- [ ] Configurar GitHub Actions con descarga selectiva de Git LFS, comprobación DCO y builds jugables automáticas.
- [x] Implementar `city_procgen` conforme al documento 03 §4 (edificio completo, determinista y versionado con `generator_version`). *(Arquetipo `bloque_residencial`, `generator_version = 1`; docs/DECISIONES_FASE1.md 2.27. La reproducibilidad multiplataforma del criterio 2 se comprueba con el test `golden_digests` en la CI manual.)*
- [ ] Publicar la **plantilla oficial completa de Blender**: jerarquía de colecciones, materiales PBR base y exportador con validación previa.
- [ ] Publicar `CODEOWNERS`, la plantilla de PR, el código de conducta y la plantilla de RFC (documento 05 §6). *(Publicados el 2026-12-18; falta el medio de contacto del código de conducta.)*

## 3. Fase 3: Vida Urbana y Tráfico Sistémico
**Objetivo:** dar densidad y realismo a la ciudad.
- [x] Generar el grafo de carriles (`LaneId`) desde los viales y simular el tráfico con detección de obstáculos y semáforos. *(Decisión 2.31.)*
- [x] Implementar la navegación peatonal jerárquica (documento 03 §7) con invalidación local de *NavMesh* y aristas dinámicas ante `WallBreached`. *(Decisiones 2.29 y 2.30: navegación por parcela y por el distrito, peatones en el juego.)*
- [x] Añadir propagación de alerta policial / testigos a partir de eventos `WorldDelta`. *(Decisión 2.34.)*

## 4. Fase 4: Expansión por Distritos y Multijugador
**Objetivo:** escalar la ciudad con aportaciones masivas de la comunidad.
- [x] Cargar las ciudades distrito a distrito, todas con el mismo sistema (`city_stream::districts`, decisión 2.52). Medido con `OC_PRUEBA=distritos` en una ciudad de prueba de 80 distritos (RX 7900 XTX, 1920 × 1080): a 100 km/h, 4,3 ms de media y ningún fotograma de más de 33 ms; entera, 25,8 ms. Pendiente: mirar en pantalla el borde de lo montado y medir en un equipo modesto.
- [ ] Implementar la Etapa 2 de oclusión interior (recorte de *frustum* por portales).
- [ ] Abrir el registro público del primer distrito completo (disposición de referencia: 32 parcelas de 32×32 m y 16 de 16×16 m en 4 manzanas; documento 03 §1.2).
- [ ] Crear `city_net` con `lightyear` y sincronizar `ChunkDeltaLog` y entidades dinámicas sobre red cliente-servidor autoritativa.

## 5. Criterios de Aceptación
Cada fase se cierra cuando se cumplen todos sus criterios.

| Fase | Criterio | Método de verificación |
| :--- | :--- | :--- |
| 1 | Tras destruir un nodo, guardar y recargar, el nodo y los colapsados en cascada siguen `Collapsed`, con malla (LOD0 y LOD1) y colisionador desactivados | Test automático de integración sobre `ChunkDeltaLog` |
| 1 | Un `ChunkDeltaLog` cuyo `structural_hash` no coincide con la parcela no se aplica | Test automático |
| 1 | El interior del edificio piloto es accesible desde la calle sin pantalla de carga: en los 5 s de la transición, percentil 99 del tiempo de fotograma ≤ 16,7 ms y ningún fotograma > 33,3 ms | Medición en la plataforma de referencia (sección 6) |
| 1 | `ParcelId` coincide con los vectores de prueba en todas las plataformas del CI | Test unitario en `city_types` |
| 2 | Una parcela con nodos huérfanos, ciclo en `supports`, nodo no anclado, presupuesto excedido, solape, vial pisado o sin fachada a vial es rechazada | Test con parcelas de ejemplo válidas e inválidas |
| 2 | La salida de `city_procgen` es idéntica, byte a byte, con los mismos `(archetype, seed, generator_version, size)` en todas las plataformas del CI | Test automático de reproducibilidad multiplataforma |
| 2 | `CREDITS.md` contiene una entrada por cada parcela `CC-BY-4.0` | Test automático |
| 3 | Un peatón calcula y recorre una ruta desde la acera hasta una habitación de la planta 2 del edificio piloto, pasando por portal y escalera | Test de integración *headless* |
| 3 | Tras un `WallBreached` que abre un hueco entre dos regiones, la ruta más corta pasa por el hueco | Test de integración *headless* |
| 3 | 0 colisiones entre vehículos IA en una intersección semaforizada durante 10.000 *ticks* con semilla fija | Test de simulación *headless* |
| 4 | El distrito completo se mantiene a 60 FPS (percentil 99 ≤ 16,7 ms) en un recorrido de referencia por calle, vehículo e interiores | Medición en la plataforma de referencia (sección 6) |
| 4 | Con un servidor y 2 clientes, una destrucción provocada por el cliente A produce el mismo estado de nodos en el cliente B | Test de integración de red |
| 4 | Un cliente que se conecta tarde reconstruye el estado reproduciendo `ChunkDeltaLog` | Test de integración de red |

## 6. Plataforma de Referencia y Parámetros
### 6.1 Plataforma de referencia (aprobada)
| Elemento | Valor |
| :--- | :--- |
| Objetivo de rendimiento | 60 FPS (presupuesto de 16,7 ms por fotograma) |
| GPU | NVIDIA GeForce RTX 4060 (8 GB) |
| CPU | 6 núcleos / 12 hilos |
| RAM | 16 GB |
| Resolución | 1920 × 1080 (criterio). Medición adicional a 2560 × 1440, solo informativa (aprobado 2026-12-18; pantalla del PC de referencia: 2560 × 1440) |
| Criterio «sin pantalla de carga» | En los 5 s de la transición calle → interior: percentil 99 ≤ 16,7 ms y máximo ≤ 33,3 ms (2 × presupuesto) |

Cambio aprobado el 2026-12-18: la GPU de referencia pasa de RTX 3060 (12 GB) a RTX 4060 (8 GB), el equipo de desarrollo disponible para medir. CPU y RAM de la tabla están pendientes de confirmar con ese equipo.

Dato histórico (justificación de la RTX 3060 original): la RTX 3060 es la 2.ª GPU más usada en la encuesta de hardware de Steam de noviembre de 2026 (3,74 %; 1.ª, RTX 5070, con 3,91 %). Fuente: Valve, Steam Hardware & Software Survey (https://store.steampowered.com/hwsurvey), según la recopilación de HotHardware del 2 de diciembre de 2026.

### 6.2 Parámetros
Deben fijarse antes de cerrar el criterio que los usa. Los de presupuesto y simulación se registran en `crates/city_tools/budgets.toml`.

| Parámetro | Usado en | Estado |
| :--- | :--- | :--- |
| Objetivo de FPS y plataforma de referencia | Doc. 01 pilar 2; criterios F1 y F4 | Aprobado (sección 6.1) |
| Criterio «sin pantalla de carga» | Criterio F1 | Aprobado (sección 6.1) |
| Presupuesto de triángulos y tamaño de archivo de `interior.glb` y `collision.glb` | Doc. 04 §2.2 | Aprobado 2026-12-18 (por tamaño de parcela; decisión 2.25) |
| Número máximo de nodos estructurales por parcela | Doc. 04 §2.2 | Aprobado 2026-12-18: 64 / 256 / 1.024 (decisión 2.25) |
| Presupuesto máximo de colapsos por *tick* | Doc. 03 §5.3 | Pendiente |
| `damaged_hp_ratio` | Doc. 03 §5.3 | Aprobado: 0,5 |
| `max_footprint_slope_m` | Doc. 03 §1.4 | Pendiente (sin efecto en F1–F2: terreno plano) |
| Radio de percepción de testigos | Fase 3 | Aprobado (provisional): 60 m con línea de visión; 150 m de oído para derrumbes (decisión 2.34) |
| Versión de `bevy-tnua-avian3d` | Doc. 02 §4 | Verificada: 0.13.2 (crates.io, 2026-12-18) |
| *Backend* de *NavMesh* | Doc. 02 §4 | 3 candidatas con soporte de Bevy 0.20; selección en la Fase 1 |
| Versión de Bevy | Doc. 02 §1 | Aprobada: 0.20.1 con Avian 0.8.0 (2026-12-18) |
| Plazos estimados por fase | Hoja de ruta | Fase 1 sin fecha. Los plazos de las fases 2–4 se estiman al cerrar la Fase 1, con la velocidad medida del equipo |

## 7. Pendiente: vehículos
A petición del usuario el 2026-12-27, para más adelante. El sistema de carpetas, fichas y grupos ([COCHES.md](COCHES.md)) ya está.
- [x] **Coches de distinto tamaño** (2026-12-28). Cada uno choca y ocupa carril según su modelo, de 2,4 a 7,5 m.
- [ ] **Altura de los furgones.** Todos los coches chocan con la misma altura: falta que la parte alta de un furgón pare balas y golpes.
- [x] **Camiones** (2026-12-28). 26, con su peso, su tamaño y su giro. Uno de cada diez vehículos de la calle es un camión.
- [ ] **Calles estrechas.** El tráfico no mira el ancho de la calle al elegir por dónde va un camión.
- [ ] **Remolques.** Cinco camiones van sin el suyo: `camion_iveco_turbostar`, `camion_pegaso_troner`, `camion_volvo_forestal`, `camion_daf_xf` y `camion_mercedes_actros`. El juego no sabe engancharlos.
- [x] **Cisterna de leche** (2026-12-28). El original no trae la chapa del depósito: la pone el guion, entre los bordes de los dos fondos.
- [x] **Patinetes y monorruedas** (2026-12-28). 26. Se va encima, se inclinan en las curvas y un golpe fuerte tira a quien lo lleva.
- [x] **Ambulancias y camionetas** (2026-12-28). 14 y 20.
- [ ] **Ambulancias de servicio.** Hoy circulan como un coche más: falta que acudan a los heridos.
- [ ] **Motos.** Hay 94 modelos en el Drive del usuario, sin descargar. Con ellas irán el triciclo Bonet y el cuadriciclo Clément, de la colección de históricos, que llevan manillar. Conducción y equilibrio propios, caída del piloto, y personas montadas en vez de sentadas dentro.
- [ ] **Grupos por tipo de persona.** Cuando existan tipos de personas, cada uno dirá qué grupo de coches lleva (`coches/listos/grupos.toml`).
- [ ] **Policía Local.** Ya hay de Murcia, San Pedro del Pinatar, Castilleja de la Cuesta y Aldaia (2026-12-27). Falta la de Palma, y que cada ciudad saque solo la suya.
- [x] **Guardia Civil** (2026-12-27). Cuatro coches: SEAT Ateca, Citroën C4, Alfa Romeo Stelvio y KGM Rexton.
- [ ] **TIB.** Autobuses interurbanos de Mallorca, además del de la EMT que ya circula.
- [ ] **Renovar los coches de antes.** Hechos el 2026-12-30: `bmw`, `skyline` y `aspire` son ahora `bmw_m3_gtr`, `nissan_skyline_r34` y `ford_aspire`. El 2026-12-31, `pizza` pasó a ser `toyota_aygo_reparto`. Faltan las seis patrullas, que esperan a los dos puntos siguientes.
- [ ] **Clasificar las patrullas.** Repasar una por una las etiquetas de las 34 publicadas (`normal`, `alto`, `pesado`, `potente`, `rapido`, `especial`) y qué sale con cada número de estrellas (`coches/listos/grupos.toml`). Hoy, con cinco estrellas solo pueden salir nueve furgones, entre ellos la oficina móvil del DNI; con cuatro, esos nueve y dos todoterrenos potentes.
- [ ] **Patrullas rápidas.** Ninguna de las publicadas lleva `rapido` ni `especial`, las etiquetas de las persecuciones de cuatro y cinco estrellas. Buscar o preparar modelos con licencia que se pueda repartir.
- [ ] **Conductores al lado contrario del volante.** `land_rover_defender_svx`, `barredora_citycat`, `barredora_dulevo`, `barredora_swingo` y `barredora_tenax` tienen el volante a la derecha y el asiento a la izquierda en su ficha. Se corrige cambiando de signo el primer número de `cadera`, como en `nissan_skyline_r34` (2026-12-30), y en `coches/tools/colecciones.py`, que lo volvería a poner mal si se rehacen.
- [ ] Coches con licencia libre para repartir en un zip con cada versión.

## 8. Pendiente: que la ciudad responda
Lista aprobada por el usuario el 2026-12-27, por orden de lo que más se nota.
- [x] **1. Gente con vida propia** (2026-12-27, decisión 2.45). Conductores visibles en los coches de la calle, a los que se saca al robarlos; voces; gente que insulta, grita o planta cara. Las voces son inventadas y no dicen palabras: lo dicho se lee en un bocadillo. Quedaría grabar voces de verdad.
- [x] **2. Pelear y robar** (2026-12-27, decisión 2.45). Puñetazos, quitar el dinero a la gente y atracar puestos con dependiente. Quedaría atracar tiendas por dentro, cuando haya interiores de tienda.
- [ ] **3. Misiones con historia.** Personajes que llaman, cuentan algo y llevan de una misión a otra.
- [ ] **4. Algo que sea tuyo.** Casa, garaje para guardar coches y ropa.
- [ ] **5. Bandas y barrios.** Zonas con gente distinta, coches propios (grupos de [COCHES.md](COCHES.md)) y enemigos que no sean la policía.
- [ ] **6. Más formas de moverse.** Motos y camiones (sección 7). Barcos y helicópteros, mucho más adelante.
- [ ] **7. Mapa grande** para marcar un destino y seguir la ruta.

## 9. Minijuegos
Pedidos por el usuario el 2026-12-27. Van en `minijuegos/` ([guía](../minijuegos/LEEME.md)).
- [x] **Farmear aura** (2026-12-27, decisión 2.46). Notas que caen al ritmo, en el corro del chaval y Aqua Paws.

## 10. Pendiente: memoria de la gente

- [ ] **Hacer sitio para más gente** (apuntado el 2026-12-27). Las texturas de todas las personas ocupan 215,2 MB de los 216 MB que se permiten, a 6,6 MB cada una: no cabe ningún vecino más. Vestir a los que ya hay no gasta más. A estudiar: subir el tope midiendo antes en la gráfica de referencia, bajar a la mitad las texturas de lejos o cargar solo a la gente que está cerca.
- [ ] **Sacar a la calle a las 30 personas de Cdevida** (apuntado el 2026-12-31). Están en reserva y no gastan memoria, pero cada una que salga suma 6,6 MB: antes hay que hacer sitio, o quitar a otra persona.

## 11. Murcia
Pedida por el usuario el 2026-12-27. Cómo se hace: [tools/ciudades/murcia/LEEME.md](../tools/ciudades/murcia/LEEME.md). Las calles de los tres cuadrados nuevos las escribe `traza.py`; las del primero, (1, 0), se editan a mano porque su programa se perdió.
- [x] **Catedral, Belluga y Glorieta** (2026-12-27). Primer cuadrado de 256 × 256 m, con edificios de murcia3d (mazarzycki).
- [x] **Lo que faltaba de mazarzycki** (2026-12-28). Fuentes con chorros, estanques y bandera de la Glorieta; río 3,2 m más bajo, con embarcadero y barcas; Catedral y una casa por dentro; ventanas y fachada de la Catedral con luz de noche.
- [x] **Permiso de mazarzycki** (2026-12-28). El usuario confirma que ya lo tiene.
- [x] **Nombre del puente de la avenida** (2026-12-28). Es la pasarela Miguel Caballero, no el Puente Viejo; solo cabe su arranque.
- [x] **Fluidez** (2026-12-28). 60 imágenes por segundo, el tope de la pantalla, de día y de noche en diez sitios de los cuatro cuadrados, a 1920 × 1080 con una RTX 4060 y el ordenador libre.
- [ ] **Segunda versión, más detallada, con OpenStreetMap.** La primera no lo usa, pero no es una fuente prohibida: se admite desde el 2026-12-28 (decisión del usuario). De ahí salen las calles, los comercios, los árboles y los arriates de murcia3d que hoy descarta `exporta.ts`. La ciudad entera tendría que pasar de `CC-BY-4.0` a `ODbL-1.0`, licencia que el juego ya acepta en la rama `santander`, sin mezclar todavía.
- [ ] **Vida en los interiores.** Gente dentro de la Catedral y de la casa, y usar la cama, la ducha o el armario.
- [x] **Trapería, Gran Vía y ayuntamiento** (2026-12-28). Tres cuadrados más, (0, 0), (0, −1) y (1, −1): 512 × 512 m en total. Los coches pasan de uno a otro por la avenida del río y la Gran Vía. San Bartolomé y San Lorenzo son de Fedeparg.
- [x] **Puente Viejo** (2026-12-28). Se cruza a pie por las dos aceras; los coches no lo usan.
- [x] **Nueve casas en las que se entra y que se rompen** (2026-12-28), con la planta, los pisos y el año del Catastro. El interior y la fachada los pone el juego. Se pisan la planta baja y la primera; a las demás no sube la escalera.
- [x] **Altitud** (2026-12-28, pedida por el usuario). El suelo sube y baja como el de verdad, con las alturas del IGN y el mismo sistema que Santander (`relief.toml`). El centro es casi llano: 4,4 m entre lo más alto, Martínez Tornel, y lo más bajo, Alejandro Séiquer.
- [ ] **Coches en el Puente Viejo.** La boca real no deja sitio a los dos carriles con los márgenes que pide el comprobador, y la otra orilla queda fuera de los cuadrados.
- [ ] **Lo de Fedeparg** (dejado para más adelante por el usuario el 2026-12-28). Ya están puestas sus iglesias de San Bartolomé y San Lorenzo. Queda comparar su Catedral, el Palacio, el edificio Moneo, el Ayuntamiento y el suelo de Belluga con lo que hay. Las cuestas ya están, con las alturas del IGN. Su código es libre; `app/data` no se puede usar.
- [ ] **Material de antroc** (murcia-calle-a-calle), cuando lo comparta.

## 12. Pendiente: el motor
Para más adelante, por decisión del usuario el 2026-12-29 y el 2026-12-30. La idea de fondo: un solo sistema para todas las ciudades, los números en [`data/`](../data/LEEME.md) y el mapa, solo mapa (decisiones 2.52 y 2.53).
- [ ] **Versión ligera de los distritos hechos a mano.** Hoy están enteros o, de lejos, son bultos lisos. Con una intermedia, como la que ya tienen los que hace el juego, se verían mejor a media distancia y costarían menos.
- [ ] **Un solo sistema de puentes.** Hay dos: `decks.rs`, con los de Palma, y `bridge.rs`, con los que se ponen a mano en `[[bridge]]`.
- [ ] **Posición del sol**, la gente de la calle y el máximo de coches: decidir dónde van. Para el sol hay un trabajo hecho y sin meter, de Javier Abad: el de cada sitio y fecha, con su cielo calculado (commit `bdee243` de la PR 3).
- [ ] **Cada objeto, con sus versiones de detalle en su carpeta**, y quitar de los mapas las distancias que aún llevan: `hide_beyond` y los nombres acabados en `@150m`, en Santander. El Burgo de Osma ya no lleva ninguna.
- [ ] **Calidad gráfica** que estire o encoja las distancias de `detalle.toml`.
- [ ] **Ordenadores de dos hilos.** El juego se cierra al arrancar: el único hilo que lee ficheros se queda sin memoria de trabajo. Con cuatro no pasa. Visto el 2026-12-30; ya ocurría antes.
- [ ] **Cierre a medio preparar.** Si se sale del juego mientras la tarjeta gráfica aún prepara dibujos (los primeros segundos tras una versión nueva), el controlador de NVIDIA puede fallar y el sistema avisa de un cierre inesperado. No afecta a la partida. Visto el 2026-12-30; ya ocurría antes.
- [ ] **Suelo con la textura de otra cosa.** Tras saltar de golpe unos 10 km dentro de un municipio, a veces el suelo sale cambiado: asfalto que parece agua, o acera con otro enlosado. En una ocasión tampoco se veía el cuerpo del protagonista. Pasó en tres de seis intentos, en Manacor, con `OC_CIUDAD=manacor OC_PRUEBA=municipio OC_PRUEBA_CASOS="160:95,10700:3050"`; yendo directamente al segundo sitio no pasó en ninguno de tres. Falta buscar la causa y ver si ocurre también en un viaje normal, sin salto. Visto el 2026-12-31; ya ocurría antes.
- [ ] **Coches a más de 300 m.** En todas las ciudades circulan solo alrededor de quien juega (`coches.alrededor` en `data/carga.toml`). En las pequeñas se nota desde lejos o desde el aire: las calles de más allá están vacías. Ver si se puede alargar, o poner de lejos coches más sencillos.
- [ ] **Límite de detalle de los mapas.** Revisar cuántos triángulos se admiten por edificio y qué se hace con los que se pasan. En El Burgo de Osma son 93, con la Catedral a la cabeza (707.554), y aun así va fluido: o el límite se queda corto, o hay que aligerarlos.

## 13. Pendiente: el módulo de gameplay
Pedido por el usuario el 2026-12-30. Lo que hace el protagonista ya está en [`gameplay/`](../gameplay/README.md), con su campo de pruebas. Falta:
- [ ] **Las reglas de la ciudad.** Policía, estrellas, controles, misiones, tiendas, atracos, bandas y aura. Hoy dependen de las calles, el tráfico y la gente: antes de moverlas hay que separarlas, y pensar qué necesita la explanada para probarlas.
- [ ] **Repositorio propio**, como car-editor y npc-generator, cuando el módulo funcione dentro de open-city.

## 14. Pendiente: modelos de Cdevida

Apuntado por el usuario el 2026-12-31. La lista, pieza a pieza, está en [MODELOS_PENDIENTES.md](MODELOS_PENDIENTES.md).

- [ ] **Contenedores, señales, carteles y semáforos**, para las calles de las ciudades.
- [ ] **Barcos** civiles y militares (46).
- [ ] **Aviones de combate, helicópteros, avionetas y aviones comerciales** (39).
- [ ] **Trenes, metro y tranvías** (14).

## 15. Pendiente: personas, movimientos y gestos de Cdevida

Apuntado por el usuario el 2026-12-31. Está todo dentro del juego, pero nada lo usa todavía. La lista completa está en [PERSONAS_3D.md](PERSONAS_3D.md#pendiente-cuándo-usarlos).

- [ ] **Cuándo se usan los 901 movimientos**: vecinos, policía, miedo, oficios, de dos en dos y con objetos.
- [ ] **Cuándo se usan los gestos de la cara**: parpadear, mirar, hablar y poner cara de miedo o de enfado.
- [ ] **Cuándo y dónde salen las 30 personas.** Depende de la [memoria de la gente](#10-pendiente-memoria-de-la-gente).
- [ ] **Brazos y manos.** Un brazo puede atravesar una barriga, un bolso o una mochila, y las dos manos no siempre encajan con el objeto.
- [ ] **Equipo de los uniformes.** El casco no se puede quitar ni la pistola sale de la funda.
- [ ] **Repasar en pantalla los 901 movimientos.** Todos se leen y se ajustan al cuerpo, pero solo se han mirado unos pocos.
- [ ] **Gestos de Aqua Paws**, que no tiene.
- [ ] **Personas sin terminar.** Cdevida publica más, aún a medias (`Sin-terminar.zip`), y avisa de que mejorará nueve peinados.

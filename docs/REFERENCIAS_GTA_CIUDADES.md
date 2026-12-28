# Referencias GTA de ciudades reales — qué puede coger prestado Open City

Consulta: 2026-12-18. Proyectos revisados: los localizados en X y en la web entre noviembre y diciembre de 2026, con revisión de código cuando había repositorio público.

## 0. Resumen ejecutivo

Los proyectos tipo «GTA de ciudad real» de esta oleada son juegos de navegador hechos en días, muchos con ayuda de IA. Ninguno tiene interiores reales en todos los edificios ni destrucción estructural: son fachadas, conducción y referencias locales. Open City (Rust + Bevy 0.20, interiores visitables, destrucción modular con DAG, licencias MIT/Apache-2.0 y assets CC0/CC-BY) juega en otra liga técnica.

Por tanto, de estos proyectos se cogen **ideas de producto, de streaming y de presentación**, no arquitectura ni código:

1. Streaming por zonas con preparación en segundo plano (worker).
2. Panel de tuning en vivo para ajustar parámetros jugando.
3. Parcelas «héroe» (landmarks) con textura propia sobre ciudad genérica.
4. Interiores con función jugable, no solo transitables.
5. Misiones declarativas con humor y referencias locales.
6. Detalles baratos de sensación GTA: radio, taxi, mapa/minimapa, misiones cortas.
7. Publicar algo jugable pronto, aunque sea una manzana.

Y se descartan: datos de OpenStreetMap como fuente de geometría (ODbL, incompatible con la regla de licencias del proyecto), copiar código de repos sin licencia, y bajar el listón técnico a «fachadas y conducción».

## 1. Inventario de proyectos revisados

### 1.1 Con repositorio público en GitHub

| Proyecto | Ciudad | Repo | Qué hay realmente en el repo | Licencia |
| :--- | :--- | :--- | :--- | :--- |
| Murcia Driver | Murcia | https://github.com/dperezcabrera/murcia-driver | Solo la build publicada: HTML, JS minificado, datos binarios por zonas (476 archivos, ~14 MB en `data/`), texturas y landmarks. Sin código fuente legible. | Sin licencia en el repo |
| Taipei Rush | Taipéi | https://github.com/jaychtw/taipei-rush | Un único `index.html` (~17 KB) con canvas. | Sin licencia localizada |
| GTA Shibuya | Shibuya, Tokio | https://github.com/tetsu/gta-shibuya | Repo casi vacío: README de una línea. | — |

Conclusión: ningún repo de la lista sirve como base de código. Murcia Driver sirve como referencia de **cómo se empaqueta y se streamea** una ciudad grande en el navegador.

### 1.2 Jugables sin código público

| Proyecto | Ciudad | Enlace | Notas |
| :--- | :--- | :--- | :--- |
| Sete Colinas (GTA Lisboa) | Lisboa | gtalisbon.vercel.app | Ciudad 1:1 desde datos abiertos (OSM, Overture, Câmara, DGT), radios portuguesas reales, ~300 MB de descarga inicial. Autor: Gonçalo Canhoto. |
| PortoSlop | Oporto | https://porto.tremocogames.com/ | Multijugador gratis en navegador y móvil, Gran Oporto sobre OSM. Controles WASD/E/M/T. |
| Grand Theft Ria | Aveiro | https://grandtheftria.vercel.app/ | Versión pacífica: saludar en vez de disparar, coches prestados. Tiendas, moliceiro, tren, discoteca, misiones. Autor: Ricardo Carvalho. |
| Spain Videogame | Toda España | https://spainvideogame.com/ | Mundo abierto generado desde OSM, Catastro e IGN; WebGPU; versión Windows descargable. Autor: Picateclas (Forocoches). |
| GTA Albacete / Albacete 1935 | Albacete | Post en X de @franmilla | Demo jugable y variante histórica. |
| GTA Tudela / Viciocity | Tudela | Post en X de @alextoquero | Publicado/difundido; autoría sin verificar. |
| GTA Las Palmas | Las Palmas de Gran Canaria | Post en X de @DotCSV | Preview en desarrollo. |
| COO | Toronto | Post en X de @yegor | Eres una paloma robótica espía; 438.819 edificios reales. |
| Bah City | Porto Alegre | bahcity.jogada.studio | Mundo abierto en navegador y móvil. |
| CrimeWorld | Cualquier ciudad | Post en X de @nicosbuild | GTA sobre Google Earth; precursor del formato. |

### 1.3 Vídeo o concepto, no jugable

Tomelloso Vice (tráiler IA), GTA: Valencia de @Monle85 (concepto satírico), Malas Calles (indie en Godot recreando el Eixample de Barcelona, en desarrollo), GTA Barcelona en Unreal (vídeo de conducción), GTA Madrid de @photogarrido (recreación IA con el Bernabéu), Valencia estilo SimCity de @13ug1mb y Castellón con IA.

## 2. Ideas aprovechables, una a una

### 2.1 Streaming por zonas con worker (Murcia Driver)

Qué hacen: la ciudad se divide en zonas con datos binarios propios (`data/murcia-zones-*/X_Y.bin.gz`). En el cliente hay un `zone-worker` y un `zone-baker`: el trabajo pesado de preparar una zona (descomprimir, construir geometría) ocurre en un hilo aparte, y el hilo principal solo activa el resultado. Por eso un mapa de ~110 km² cabe en un navegador: en memoria solo está el entorno del jugador.

Cómo encaja en Open City:

- `city_stream` ya prevé streaming de chunks con LOD0/LOD1/LOD2 (documento 04). La lección es **dónde** se prepara cada chunk: nunca en el hilo que renderiza. En Bevy eso significa tareas en el pool asíncrono (`AsyncComputeTaskPool`) que devuelven mallas/colisionadores listos, y un presupuesto de activaciones por fotograma, igual que ya existe presupuesto de colapsos por tick.
- Empaquetar cada chunk/parcela como unidad de datos cerrada y versionada, cargable sin tocar el resto. Murcia usa binarios por zona; Open City ya tiene manifest TOML por parcela y `ChunkDeltaLog`: el siguiente paso natural es un formato binario de chunk compilado por `city_tools` (el «baker») para que el cliente no parsee texto en caliente.
- Medir el cruce de zona como criterio de aceptación: el documento 06 ya exige percentil 99 ≤ 16,7 ms al entrar en un interior; añadir el mismo criterio al cruzar de chunk conduciendo.

Prioridad: alta. Es la pieza que separa «distrito de 256×256 m» de «ciudad».

### 2.2 Panel de tuning en vivo (Murcia Driver)

Qué hacen: la build incluye un `tuning-panel` para cambiar parámetros mientras juegas, sin recompilar ni recargar.

Cómo encaja en Open City:

- Un panel de depuración (egui ya está en la lista de crates candidatos: `bevy-inspector-egui`) con los parámetros que hoy viven en `budgets.toml` y en constantes: presupuesto de colapsos por tick, distancias de LOD, velocidad de activación de chunks, parámetros del vehículo y del controlador de personaje.
- Cada ajuste desde el panel debería poder volcarse de vuelta al TOML, para que el tuning de una sesión se convierta en configuración versionada.

Prioridad: alta y barata. Ahorra ciclos de recompilación en toda la Fase 1.

### 2.3 Parcelas «héroe» sobre ciudad genérica (Murcia Driver, Sete Colinas)

Qué hacen: la ciudad base es genérica y de bajo detalle, pero 2-5 landmarks (catedral, castillo, puente, estadio) llevan modelo/textura dedicados y son reconocibles al instante. Murcia los guarda aparte (`assets/landmarks/`) con su `CREDITS.md`.

Cómo encaja en Open City:

- El sistema de parcelas manuales ya permite esto: una parcela héroe por manzana en la vertical slice, con el resto procedural. La manzana se lee como «ciudad real» por el landmark, no por la perfección de cada fachada.
- Mantener la disciplina de créditos por asset que Murcia aplica de forma informal y Open City ya automatiza para CC-BY-4.0.

Prioridad: media-alta para la presentación de la Fase 1.

### 2.4 Interiores con función jugable (Grand Theft Ria)

Qué hacen: entrar en edificios tiene un para qué: tiendas, turno de repartidor desde una pastelería, tren a un pueblo para jugar un partido, discoteca para cerrar la noche. El interior es contenido, no solo geometría transitable.

Cómo encaja en Open City:

- El pilar del proyecto es «todo edificio visitable». El riesgo es que visitable se quede en vacío. El edificio piloto de la Fase 1 debería incluir **una** función completa: por ejemplo, una tienda con un NPC, un mostrador y una interacción, usando el mismo contrato de portales/habitaciones/nav-links que el resto.
- Definir en el Plot Spec un campo declarativo de «uso» por habitación (tienda, vivienda, oficina) para que la Fase 2 (ModKit) herede interiores con sentido sin tocar Rust.

Prioridad: alta para diferenciarse; es justo lo que ninguno de estos proyectos tiene.

### 2.5 Misiones declarativas con identidad local (Grand Theft Ria, Tomelloso Vice, GTA: Valencia)

Qué hacen: el gancho no es la tecnología, es la referencia local: paparajotes y limoneros en Murcia, ovos moles en Aveiro, la Ruta del Bakalao en el concepto de Valencia. Una misión tonta y local se comparte sola.

Cómo encaja en Open City:

- Las misiones ya están previstas como archivos declarativos TOML para diseñadores (documento 01). Incluir **una** misión corta y con humor en la vertical slice, aunque el distrito sea ficticio: demuestra el pipeline entero (disparador, objetivo, recompensa) y da algo que enseñar en vídeo.
- La identidad puede venir del distrito ficticio: nombres de calles, negocios y radios inventados pero coherentes, sin tocar IP ajena (regla ya fijada en el README).

Prioridad: media. Barata y con mucho retorno en comunicación.

### 2.6 Detalles baratos de sensación GTA (Sete Colinas, PortoSlop, Grand Theft Ria)

Qué hacen: radio al conducir (Sete Colinas usa emisoras reales portuguesas), tecla T para llamar un taxi (PortoSlop), mapa con Tab, saludar/pedir prestado como mecánica social (Aveiro), controles WASD + E universales.

Cómo encaja en Open City:

- Radio: emisoras ficticias con audio CC0/CC-BY de Freesound (ya en la lista de recursos) y cambio con una tecla. Coste bajo, efecto alto.
- Taxi/teletransporte diegético: útil además como herramienta de depuración para saltar entre parcelas.
- Controles estándar desde el día uno: WASD, E interactuar, M mapa, F entrar/salir de vehículo. Que nadie tenga que aprender un esquema nuevo para probar la build.

Prioridad: media-baja, pero son los detalles que la gente recuerda.

### 2.7 Publicar jugable pronto y recortar alcance (todos)

Qué hacen: salieron en días, imperfectos, y la gente los juega y los comparte. PortoSlop es multijugador y funciona en el móvil con un alcance mucho menor que el de Open City.

Cómo encaja en Open City:

- La Fase 1 actual apunta a un distrito de 256×256 m con 4 manzanas antes de enseñar nada. Recortar el primer hito público a **una manzana jugable** (edificio piloto con interior y un muro destructible, una calle, un vehículo, una misión) y publicarla como build descargable.
- La documentación del proyecto es excelente y a la vez es el riesgo: meses de diseño sin ciudad que pisar. Cada fase debería cerrar con algo que un extraño pueda abrir y jugar en 2 minutos.

Prioridad: alta. Es la lección principal de toda la oleada.

### 2.8 Multijugador ligero como imán (PortoSlop)

Qué hacen: entrar y ver a otros jugadores en tu ciudad, sin registro, desde el navegador.

Cómo encaja en Open City: la red está prevista en la Fase 4 con lightyear y sincronización de `ChunkDeltaLog`, que es el diseño correcto para destrucción compartida. No adelantarla; pero sí diseñar desde ya los deltas pensando en que otro cliente los reproducirá (ya está en los criterios de aceptación de la Fase 4). La lección de PortoSlop es de producto —la gente vuelve por los otros jugadores—, no de implementación.

Prioridad: baja ahora; no tocar el orden de fases por esto.

## 3. Lo que no hay que coger

### 3.1 Datos de OpenStreetMap, Catastro o Google Earth como fuente

Sete Colinas, PortoSlop y Spain Videogame construyen la ciudad desde OSM/Catastro/IGN, y CrimeWorld sobre Google Earth. Es su atajo principal y está cerrado para Open City por decisión propia: la geometría derivada de OSM es ODbL y el proyecto solo admite assets CC0/CC-BY (decisión 7.4 de `docs/RECURSOS_REUTILIZABLES.md`). Usarlos como referencia visual para diseñar un distrito ficticio es legítimo; importar su geometría, no. **Cambiado el 2026-12-28**: se admite en ciudades publicadas enteras como `ODbL-1.0` ([FUENTES_Y_LICENCIAS.md](FUENTES_Y_LICENCIAS.md)).

### 3.2 Código de repos sin licencia

Murcia Driver y Taipei Rush no incluyen licencia: por defecto, todos los derechos reservados. Se pueden estudiar las ideas y la estructura de empaquetado; no se copia código ni assets. GTA Shibuya no contiene nada aprovechable.

### 3.3 El nivel técnico como techo

Ninguno de estos proyectos tiene interiores reales, destrucción, ni simulación sistémica. Son fachadas y conducción con buena presentación. Open City no debe recortar sus pilares para parecerse a ellos; debe recortar el **alcance del primer hito**, no la ambición del modelo.

### 3.4 Descargas enormes sin aviso

Sete Colinas descarga ~300 MB en la primera visita. Si Open City publica build web algún día, el streaming por zonas (2.1) debe hacer que la primera carga sea la manzana inicial, no la ciudad entera.

## 4. Tabla de adopción

| Idea | Origen | Encaje en Open City | Fase | Prioridad |
| :--- | :--- | :--- | :--- | :--- |
| Preparación de chunks en hilo aparte + presupuesto de activación | Murcia Driver | `city_stream`, pool asíncrono de Bevy | 1 | Alta |
| Formato binario de chunk compilado por `city_tools` | Murcia Driver | `city_proto` + `city_tools` | 1-2 | Alta |
| Panel de tuning en vivo con volcado a TOML | Murcia Driver | egui + `budgets.toml` | 1 | Alta |
| Una parcela héroe por manzana | Murcia, Lisboa | Parcelas manuales | 1 | Media-alta |
| Interior piloto con función (tienda + NPC) | Grand Theft Ria | Edificio piloto, Plot Spec | 1 | Alta |
| Campo «uso» por habitación en el Plot Spec | Grand Theft Ria | Documento 04 | 1-2 | Media |
| Una misión TOML corta con humor local | Aveiro, Tomelloso | Misiones declarativas | 1 | Media |
| Radio ficticia CC0/CC-BY + tecla de cambio | Sete Colinas | Audio | 1-3 | Media-baja |
| Taxi/teletransporte diegético (también depuración) | PortoSlop | `city_app` | 1 | Media-baja |
| Controles estándar WASD/E/M/F | Todos | Entrada | 1 | Media |
| Hito público recortado a una manzana jugable | Todos | Hoja de ruta, documento 06 | 1 | Alta |
| Multijugador | PortoSlop | lightyear + `ChunkDeltaLog` | 4 (sin adelantar) | Baja |

## 5. Checklist inmediata propuesta

- [ ] Recortar el hito público de la Fase 1 a una manzana jugable y fijar fecha.
- [ ] Añadir criterio de aceptación: cruzar de chunk conduciendo sin superar 16,7 ms en percentil 99.
- [ ] Prototipar la preparación de un chunk en `AsyncComputeTaskPool` con activación presupuestada.
- [ ] Panel egui mínimo: presupuestos de colapso, LOD y vehículo, con volcado a `budgets.toml`.
- [ ] Edificio piloto con una función completa (tienda + NPC + interacción).
- [ ] Una misión TOML de 3-5 minutos con identidad del distrito.
- [ ] Parcela héroe de la manzana inicial con créditos CC-BY en su sitio.

## 6. Fuentes

- Murcia Driver: https://github.com/dperezcabrera/murcia-driver y https://dperezcabrera.github.io/murcia-driver/
- Taipei Rush: https://github.com/jaychtw/taipei-rush
- GTA Shibuya: https://github.com/tetsu/gta-shibuya
- PortoSlop: https://porto.tremocogames.com/
- Grand Theft Ria: https://grandtheftria.vercel.app/ y https://techbit.pt/grand-theft-ria-gta-pacifico-recria-cidade-aveiro/
- Sete Colinas: https://salaodejogos.net/sete-colinas-e-o-gta-que-lisboa-merecia-um-mundo-aberto-portugues-para-explorar-no-browser/
- Spain Videogame: https://spainvideogame.com/
- Open City: https://github.com/NicoRuedaA/open-city (README, documentos 01 y 06, `docs/RECURSOS_REUTILIZABLES.md`)

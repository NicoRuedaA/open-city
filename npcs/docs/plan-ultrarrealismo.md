# Plan: salto al ultrarrealismo en retratos y cuerpo entero

**Dónde:** rama `feat/ultrarealism-v4`, creada desde `main` (`5a6a101`). Pasos 0 a 10 ejecutados el 23-12-2026, sin commit; medidas y puntos hechos de otra forma en la sección 7.

## Índice
1. Diagnóstico visual de partida
2. Reglas e invariantes
3. Auditoría de activos y licencias
4. Pasos de ejecución (0 a 10)
5. Cómo sabremos que funciona
6. Riesgos y mitigaciones
7. Seguimiento de resultados

---

## 1. Diagnóstico visual de partida

El análisis de las 13 imágenes actuales del `README.md` muestra una brecha clara entre el nivel ya alcanzado (PBD textil, Marschner capilar, refracción corneal, SSS, 170 identidades GNM) y un resultado verdaderamente fotográfico:

### Retratos (`closeups.jpg`, `faces.jpg`, `hairstyles.jpg`, `expressions.jpg`, `accessories.jpg`, `places.jpg`)
- **Piel cerosa/plástica y textura repetida:** el brillo especular en frente, nariz y pómulos resulta demasiado uniforme (especialmente en piel oscura), el micro-relieve se percibe granulado/mosaico y las zonas finas (orejas, aletas nasales, párpados) carecen de translucidez realista y vello fino rasante (*peach fuzz*).
- **Ojos en el valle inquietante:** el pliegue del párpado superior se percibe pintado (solo *bump* procedural), las pestañas proyectan poca presencia y sombra en primeros planos, el reflejo del entorno en la córnea está borroso y los párpados no acompañan el cambio de mirada.
- **Cejas, hairline y pelo:** en perfiles femeninos/neutros las cejas parecen dibujadas con lápiz por exceso de sombra pintada en la piel; la raya central es una rendija demasiado recta; las trenzas (*cornrows*) carecen de tensión radial y *baby hairs*; el pelo largo cae en "cortinas" de puntas demasiado uniformes; y los tonos rubios/grises adquieren un brillo pajizo o metálico/ruidoso.
- **Boca y expresiones estáticas:** los labios cerrados se ven aplanados en las comisuras con una línea oscura demasiado rígida; los dientes en *Smile* parecen una banda demasiado continua; y las expresiones no generan arrugas dinámicas de compresión (patas de gallo, entrecejo, frente).
- **Busto e integración de fondos:** el busto del retrato es un cono liso con arrugas solo por *bump* y equipaciones con colores excesivamente saturados; el estadio nocturno procedural se nota sintético; y *Sunset* muestra halos duros en los bordes del sujeto y desajuste entre la luz clave y el entorno HDRI.

### Cuerpo entero (`players.jpg`, `bodies.jpg`, `bodies-street.jpg`, `poses.jpg`, `editor-body.jpg`)
- **A-pose simétrica y clónica:** en *Standing* todos los jugadores comparten la misma postura rígida de rig (brazos abiertos, manos planas con dedos separados como paletas, peso 50/50 sin *contrapposto*). Al levantar los brazos (`waving`, `celebrating`) los hombros pinzan.
- **Ropa con pliegues artificiales y brillo sintético:** el anclaje rígido del cuello y los puños genera pliegues en abanico desde la clavícula, mangas abullonadas en las muñecas y efecto "camiseta mojada" pegada al torso; algunos pantalones se estrangulan en el tobillo; faltan ribetes con volumen real y un BRDF textil con micro-tejido real.
- **Calzado tipo bloque:** la envolvente convexa de `shoes.rs` deja zapatillas y botas con aspecto de plastilina (sin lengüeta, ojales, cordones 3D ni suela diferenciada), y las medias carecen de relieve de espinillera o borde doblado.
- **Pérdida de nitidez en figura completa:** el mapa de sombras de 2048 cubre 2 metros completos, el AO del cuerpo no se suaviza (`bust_neighbors` es `None`), y la piel de brazos/piernas solo usa ruido 3D procedural.

---

## 2. Reglas e invariantes

- **Retrocompatibilidad total de códigos:**
  - `SF1` y `SF2` deben seguir generando resultados idénticos a las referencias existentes (`cargo test`).
  - `SF3`, `SF4` y `SF5` conservan su identidad facial y sus medidas corporales; reciben mejoras de sombreado, texturas, pelo, ropa, pose natural e iluminación sin romper el formato de código.
- **Verificación estricta de licencias:** ningún archivo derivado de `scans-raw/` se integra en `crates/*/data/` sin verificar antes que su licencia permite redistribución compatible con GPL-2.0-only (o sustituirlo por un equivalente CC0 / CC-BY / generado propio).
- **Presupuesto de tamaño y rendimiento:**
  - Estado base actual de datos empaquetados: `face-core/data` (17 MB) + `face-render/data` (13 MB) + `body-core/data` (4,3 MB) = **34,3 MB**.
  - Objetivo: mantener el incremento total por debajo de **+25–35 MB** (compresión PNG/BC/quantización adecuada) y el tiempo por retrato en 400 px dentro de **≤ 1,35×** el tiempo actual para que la galería siga siendo fluida.
- **Validación visual obligatoria en cada paso:** todo paso se compara con antes/después; si un cambio no mejora claramente a simple vista en primer plano y a tamaño medio, se ajusta o se descarta.
- **No subir nada a GitHub** hasta que el usuario lo pida explícitamente.

---

## 3. Auditoría de activos y licencias

### Material ya presente en `scans-raw/` (revisar licencias antes de empaquetar)
| Material en `scans-raw/` | Potencial en el plan | Notas de licencia / acción |
|---|---|---|
| `01_emily2_female_young_light/` (6K/16K EXR) | Piel joven clara (displacement, micro-poros, specular) | USC ICT Wikihuman — suele ser uso académico/no comercial; verificar términos antes de incluir derivados o usar solo como referencia de calibración |
| `02_digital_rob_male_older_light/` (8K EXR) | Piel mayor clara (arrugas reales, specular) | USC ICT — misma verificación de licencia |
| `03_scanstore_male_adult_light/` (8K TGA/TIF) | Roughness, specular y micro-normal reales de piel | 3D Scan Store / Ten24 — verificar licencia del paquete gratuito descargado |
| `04_lee_perry_smith_male_adult_light/` | Ya en uso (CC BY 3.0) | Mantener crédito en `LICENSE-SCAN.txt` |
| `05..12_multiface_*` y `expressions/` | Diversidad de fototipos/edades y 6 gestos reales | Meta Multiface — habitualmente licencia no comercial/investigación; verificar antes de derivar mapas |
| `ict_facekit/` | 53 blendshapes FACS | Verificar licencia de redistribución (USC ICT) |
| `iris/` y `lips/` | Mapas macro de iris (4K) y labios polarizados | Revisar licencias individuales (CC BY / estudio) |
| `ia/` (`20yo`, `40yo`, `70yo` 4K) | Uso comercial libre (ya usado en `skin-micro.png`) | Ampliable o combinable con mapas fotométricos limpios |

### Activos nuevos necesarios (preferiblemente CC0 o CC BY)
1. **Calzado base (3–4 mallas limpias):** bota de fútbol con tacos, zapatilla urbana tipo *low-top*, zapatilla deportiva; con UVs separadas para suela, mediasuela, cuerpo, lengüeta y cordones.
2. **Texturas tileables PBR de tejidos (512–1024 px):** piqué/mesh deportivo microperforado, sarga denim con trama diagonal, algodón/felpa de sudadera, punto acanalado para cuellos/medias y piel corporal (brazos/piernas).
3. **Panorama HDRI de estadio nocturno (CC0 / CC BY):** o entorno de campo nocturno fotográfico con bokeh óptico real para reemplazar el fondo procedural de `background.frag`.
4. **Escaneos de piel alternativos con licencia abierta** (si alguno de `scans-raw/` no permite redistribución): derivar bancos multi-edad/fototipo a partir de fuentes CC0/CC-BY verificadas o síntesis normalizada calibrada contra las métricas de los escaneos HD.

---

## 4. Pasos de ejecución

### Paso 0 — Línea base y banco de comparación ampliado
- **Objetivo:** congelar métricas e imágenes "antes" de todo lo que vamos a mejorar (no solo cara, también cuerpo, poses y lugares).
- **Archivos:** `tools/compare_realism.sh`, `reference/realism-codes.txt`.
- **Cambios:**
  - Ampliar `tools/compare_realism.sh` para generar montajes antes/después (`*-both.png`) también para `bodies`, `street`, `poses` (añadir tanda con las 7 poses) y los 5 lugares (`passport`, `stadium`, `daylight`, `overcast`, `sunset`), además de imprimir tamaño total de datos y tiempo medio por imagen.
  - Guardar una carpeta de referencia `before` antes de tocar shaders o geometría.
- **Aceptación:** `cargo test` en verde y carpeta `before` completa con tiempos registrados.

---

### Paso 1 — Tonemapping AgX, óptica sutil y calibración textil de color
- **Problema visible:** luces altas en piel viran a aspecto plástico/amarillento, colores neón de equipaciones delatan el CGI (`faces.jpg`, `bodies.jpg`), y falta transición suave en luces fuertes (`places.jpg`).
- **Archivos:** `crates/face-render/shaders/composite.frag`, `crates/face-render/src/portrait.rs`, `crates/face-render/src/pipelines.rs`, `crates/face-render/src/model.rs`, `crates/body-core/src/wardrobe.rs`.
- **Cambios:**
  1. Sustituir el ajuste ACES de `composite.frag` por **AgX** (matriz *inset* + curva sigmoide + matriz *outset*, con opción *Punchy* moderada) solo para caras variadas (`varied`), manteniendo ACES intacto para `SF1`/`SF2`.
  2. Añadir un pase de **bloom / halation físico muy sutil** (umbral alto > 1,2 lineal, radio estrecho y baja mezcla) para reflejos corneales, focos de estadio y borde solar en atardecer.
  3. Calibrar los colores de equipación (`uKitPrimary`, `uKitSecondary` y `wardrobe.rs`) al convertir a lineal para acotar el albedo textil a valores físicamente realistas (luminancia lineal `0.025..0.72` y compresión suave de cromas extremos).
- **Aceptación:** pieles claras y oscuras mantienen riqueza de tono en altas luces; las camisetas se integran con la luz de estudio sin parecer fluorescentes; `SF1`/`SF2` siguen 0 píxeles distintos.

---

### Paso 2 — Piel fotorrealista: banco multi-edad/fototipo, roughness real, SSS con grosor y *peach fuzz*
- **Problema visible:** piel con brillo céreo/grasiento uniforme (muy notorio en piel oscura en `closeups.jpg`), mismo patrón de poros espejado en todas las personas, micro-ruido artificial y orejas/aletas nasales opacas.
- **Archivos:** `tools/build_skin_scan.py`, `tools/build_skin_micro.py`, `crates/face-render/src/scan.rs`, `crates/face-render/src/model.rs`, `crates/face-render/shaders/mesh.frag`, `crates/face-render/shaders/scatter.frag`, `crates/face-core/src/face.rs`.
- **Cambios:**
  1. **Banco multi-piel (textura array):** pasar de un único escaneo (Lee Perry-Smith) a un conjunto de mapas por edad/sexo/piel con canales limpios de **normal/relieve de poros real, cavidad y mapa de roughness/sebo anatómico** (zona T más brillante, mejillas/mandíbula más secas, párpados mates). Sustituir el micro-relieve derivado de brillo IA donde haya poros fotométricos reales (respetando licencias verificadas).
  2. **Calibración del especular en piel oscura y media:** usar el mapa de roughness real en los dos lóbulos GGX de `mesh.frag`, reducir el exceso de `specularScale` y ajustar el balance entre lóbulo estrecho (sebo) y ancho (epidermis) según la luminosidad de la piel y el rasgo de edad/oleosidad.
  3. **Vello facial fino (*peach fuzz / vellus hair*):** añadir un término de **sheen rasante** (distribución Charlie / Estevez-Kulla) con máscara anatómica (mejillas, mandíbula, labio superior, orejas, puente nasal) y tinte cálido/suave que capture la luz de contra (*rim* y entorno) sin volver a crear la línea dura en la mandíbula.
  4. **SSS con mapa de grosor (*thickness map*):** precalcular el grosor aproximado por vértice de la malla GNM (raycast invertido en `face-core` o horneado en `face-render/data`) para:
     - Modular el radio de difusión en `scatter.frag` (mayor en orejas, nariz, labios y mejillas; menor en frente/mentón/párpados para preservar poros).
     - Impulsar transmisión trasera (*back-scattering* cálido) real en orejas y aletas nasales según la luz clave y trasera.
  5. **Separación limpia albedo/irradiancia en `scatter.frag`:** evitar artefactos rojizos en comisuras y conservar nitidez en bordes de ojos/labios.
- **Aceptación:** desaparición del efecto plástico/látex en piel oscura y clara en `closeups.jpg`; poros orgánicos sin ruido de mosaico; sutil luminosidad cálida en bordes de orejas y mejillas a contraluz.

---

### Paso 3 — Ojos, párpados, labios y dientes
- **Problema visible:** pliegue palpebral pintado, pestañas casi ausentes en `closeups.jpg`, reflejo corneal poco nítido, labios sellados con línea plana y dientes demasiado planos/continuos en `expressions.jpg`.
- **Archivos:** `crates/face-core/src/aging.rs`, `crates/face-core/src/eyes.rs`, `crates/face-core/src/face.rs`, `crates/face-render/src/places.rs`, `crates/face-render/shaders/mesh.frag`.
- **Cambios:**
  1. **Pliegue del párpado geométrico:** trasladar parte de `lidCrease()` a desplazamiento geométrico real en la malla del párpado superior (`aging.rs`) para que proyecte oclusión y sombra real, conservando el normal-map solo para el surco fino.
  2. **Acoplamiento párpado–mirada (*eye-lid coupling*):** al rotar los ojos con `Gaze` en `eyes.rs`, desplazar sutilmente el párpado superior (baja al mirar abajo, sube al mirar arriba) y ajustar el contacto lagrimal.
  3. **Pestañas con presencia real y sombra:** restaurar ligeramente el grosor basal en `LashStyle::finer()` (manteniendo puntas finas y micro-agrupamiento irregular) y añadir una banda analítica de sombra de pestañas/párpado superior sobre córnea y esclerótica en `mesh.frag` (compensando `lashes: false` en AO).
  4. **Reflejo corneal nítido:** subir la resolución angular del entorno en `places.rs` (o añadir mapa de reflejo nítido) y samplear mip `0` en la córnea (`uComponent == 5`) para mostrar reflejos nítidos de ventanas, cielo y focos. Refinar la humedad del lago lagrimal y carúncula.
  5. **Labios orgánicos:** eliminar el aplanamiento brusco de normales de `lipInside` en comisuras, suavizar `lipSeam()` con oclusión geométrica y usar mapas de relieve/color relativo derivados de fotografías reales de labios en polarización cruzada (`scans-raw/lips/`).
  6. **Dientes y cavidad bucal realistas:** añadir mapa/función de separación interdental (cavidad vertical entre piezas), ligera **translucidez gris-azulada en el milímetro incisal**, menor rugosidad húmeda (`0.12–0.18`), mejor sombreado de encías/papilas y oscurecimiento profundo de la cavidad bucal detrás de premolares.
- **Aceptación:** mirada viva con reflejo nítido y párpados naturales en `closeups.jpg` y `expressions.jpg`; sonrisa creíble sin aspecto de "dentadura en bloque".

---

### Paso 4 — Arrugas dinámicas de expresión (*wrinkle maps*)
- **Problema visible:** en `expressions.jpg`, las expresiones *Smile*, *Angry*, *Alert* y *Sad* deforman la silueta pero la piel permanece lisa donde debería comprimirse.
- **Archivos:** `tools/build_wrinkles.py` (nuevo), `crates/face-render/src/scan.rs`, `crates/face-render/src/model.rs`, `crates/face-render/shaders/mesh.frag`, `crates/face-core/src/expression.rs`.
- **Cambios:**
  1. Generar un mapa compacto de **4 regiones de arrugas dinámicas** (canales R/G/B/A): frente horizontal (*Alert*), entrecejo/glabela (*Angry*, *Focused*), patas de gallo (*Smile*, *Focused*) y surco nasolabial/mejilla (*Smile*, *Sad*).
  2. Pasar los pesos de activación por región desde `Expression` (+ factor de edad) en los uniforms y mezclar las normales + cavidad fina de compresión en `mesh.frag`, reduciendo o reemplazando `ageCreases()` procedural.
- **Aceptación:** las 8 expresiones en `expressions.jpg` muestran pliegues naturales solo donde el músculo comprime la piel, sin rayas dibujadas artificiales.

---

### Paso 5 — Cejas, nacimiento del pelo, raya y modelo físico de cabello
- **Problema visible:** cejas tipo delineador (`closeups.jpg`, `editor.jpg`), raya central demasiado recta, trenzas sin tensión radial, pelo largo cortado en bloque uniforme y brillos ruidosos/metálicos en pelos grises y rubios (`gallery.jpg`, `faces.jpg`).
- **Archivos:** `crates/face-core/src/facial_hair/brow.rs`, `crates/face-core/src/facial_hair/modelled.rs`, `crates/face-core/src/appearance.rs`, `crates/face-core/src/hair/mod.rs`, `crates/face-core/src/hair/groom.rs`, `crates/face-core/src/hair/structures.rs`, `crates/face-render/shaders/hair.frag`, `crates/face-render/src/model.rs`.
- **Cambios:**
  1. **Cejas en doble capa y menos pintura:** bajar `underlay()` en `brow.rs` de `0.58` a `~0.20–0.28`; aumentar la densidad real de hebras añadiendo una segunda capa de pelos finos de transición en bordes y cabeza de la ceja; revisar la tabla `MODELS` en `appearance.rs` para evitar arcos ultrafinos artificiales en perfiles femeninos.
  2. **Hairline con *baby hairs* / *vellus*:** generar una banda dedicada de cabellos cortos, finos y semitransparentes (4–8 mm) delante de la línea de nacimiento con asimetría real en las entradas y menor contraste en la pintura del cuero cabelludo (`hairCoverage`).
  3. **Raya natural y mechones largos desiguales:** añadir ligera trayectoria orgánica en zigzag y **hebras cruzadas (*cross-over*)** sobre el canal de la raya; introducir variación de longitud por mechón y despuntado gradual en estilos largos (`groom.rs`) para eliminar el corte en cortina; y añadir pelos tensados radialmente desde ambos lados hacia el eje en *cornrows* (`structures.rs`).
  4. **Shading físico del cabello (`hair.frag`):**
     - Pasar a parametrización de absorción por **eumelanina/feomelanina** (Chiang 2016) para corregir rubios amarillentos y brillos metálicos en pelo gris.
     - Mejorar la auto-sombra volumétrica (más muestras/profundidad adaptativa en `hairShadow` o mapa de transmitancia de 2–3 capas) + aproximación de **dispersión múltiple** (*dual scattering*) para dar volumen real a masas oscuras y suavidad a cabellos claros.
     - Mitigar el ruido de `alpha_to_coverage` con mejor distribución de dither por toma (`TAKES` en `portrait.rs`).
- **Aceptación:** cejas legibles pelo a pelo en primer plano; nacimiento y raya indistinguibles de cabello real; pelo gris y rubio suaves y sin ruido metálico.

---

### Paso 6 — Iluminación coherente con HDRI y fondos fotográficos
- **Problema visible:** en `places.jpg`, la dirección/color de la luz clave no siempre coincide con el HDRI de fondo, el estadio nocturno procedural canta como 3D y *Sunset* tiene un halo/borde duro alrededor del rostro y pelo.
- **Archivos:** `tools/build_places.py`, `crates/face-render/src/places.rs`, `crates/face-render/src/lighting.rs`, `crates/face-render/shaders/background.frag`, `crates/face-render/shaders/composite.frag`.
- **Cambios:**
  1. **Extracción de luz clave desde cada HDRI:** calcular automáticamente (en `build_places.py` o al cargar `Place`) la dirección, color e intensidad angular del foco dominante de cada panorama real y usarlo como luz clave física, reduciendo la mezcla sintética en `place_harmonics()` (actualmente 55% real + 70% fijo + 30% reflector).
  2. **Prefiltrado especular GGX real:** reemplazar `halved()` (promedio simple 2×2 en `places.rs`) por convolución de entorno prefiltrada por rugosidad GGX para reflejos suaves físicamente consistentes en piel, gafas y ojos.
  3. **Estadio nocturno fotográfico:** sustituir `stadium()` procedural en `background.frag` por un panorama HDRI/fotografía real de estadio o campo nocturno (licencia CC0/CC-BY) con bokeh óptico real.
  4. **Eliminar halos de borde en *Sunset* y DOF:** evitar el sangrado de fondo brillante sobre la silueta enfocada ajustando el criterio de mezcla por profundidad en `blur.frag` / `composite.frag` (separación foreground/background por diferencia de profundidad + *bloom* del Paso 1).
- **Aceptación:** los 6 ambientes de `places.jpg` se ven como fotografías reales en locación, con sombras coherentes y sin borde recortado.

---

### Paso 7 — Cuerpo entero: posturas naturales, manos relajadas y Dual Quaternion Skinning
- **Problema visible:** A-pose rígida e idéntica en los 12 jugadores de `bodies.jpg` y `bodies-street.jpg`, dedos extendidos como paletas y pinzamiento de hombros en `poses.jpg` (`waving`, `celebrating`).
- **Archivos:** `tools/body-poses.json`, `tools/fit_body.py`, `tools/build_body.py`, `crates/body-core/src/anatomy.rs`, `crates/body-core/src/lib.rs`, `crates/body-core/src/math.rs`.
- **Cambios:**
  1. **Pose `Standing` natural:** sustituir los brazos rígidos en A-pose por una postura de retrato de cuerpo entero natural: brazos relajados cerca de los costados con ligera flexión de codos, palmas orientadas hacia los muslos y dedos en curvatura natural en reposo (`curl` progresivo del índice al meñique + pulgar relajado).
  2. **Contrapposto y micro-variación por semilla:** añadir un desplazamiento sutil de peso a una pierna, leve inclinación de pelvis/hombros, micro-giro de torso/cabeza y apertura natural de pies, con una pequeña variación determinista por semilla (manteniendo la misma postura para un mismo código) para eliminar el efecto "ejército de clones".
  3. **Dual Quaternion Skinning (DQS) + correctivos de hombro:** reemplazar la mezcla lineal de transformaciones en `anatomy.rs` (`Transform::blend`) por DQS para preservar volumen en hombros, codos y muñecas, y añadir un ajuste correctivo de clavícula/deltoides cuando el brazo supera los 70° de elevación.
- **Aceptación:** poses humanas y variadas en `bodies.jpg`, `bodies-street.jpg` y `poses.jpg`; manos relajadas y hombros sin colapso al levantar los brazos.

---

### Paso 8 — Ropa: patronaje limpio, PBD estable, BRDF textil, calzado real y busto coherente
- **Problema visible:** pliegues en abanico desde el cuello, efecto "camiseta mojada", sudaderas tipo bata con puños estrangulados, penetraciones en tobillos, brillo plástico en equipaciones, zapatillas tipo bloque y busto rígido en retratos.
- **Archivos:** `crates/body-core/src/wardrobe.rs`, `crates/body-core/src/cloth.rs`, `crates/body-core/src/shoes.rs`, `crates/body-core/src/data.rs`, `tools/build_body.py`, `crates/face-render/shaders/mesh.frag`, `crates/face-render/src/scan.rs`, `crates/face-core/src/outfit.rs`.
- **Cambios:**
  1. **Arreglar anclajes y caída PBD (`wardrobe.rs`, `cloth.rs`):**
     - Dejar de fijar rígidamente todo el anillo bajo el cuello (`above_collar > -0.024`) y los puños; anclar solo la costura de hombros/escote superior y dar una holgura de patrón más estructurada en pecho/cintura para que la tela caiga con peso propio sin marcar la concavidad pectoral ni fruncir desde el cuello.
     - Aumentar rigidez de flexión según tejido (algodón/denim más firmes que poliéster ligero) y ajustar la colisión en tobillos/zapatillas para cero estrangulamientos en pantalones.
     - Dar **grosor y volumen geométrico real** a ribetes de cuello, puños, cinturillas, bolsillos/bragueta insinuados y borde doblado de medias (más volumen ligero de espinillera en equipación deportiva).
  2. **BRDF textil y texturas PBR de tejidos (`mesh.frag`):**
     - Implementar **sheen de tela (Charlie / Estevez-Kulla)** para algodón, denim, sarga y punto; eliminar el brillo plástico de las equipaciones deportivas.
     - Añadir un atlas pequeño de texturas tileables reales (normal + roughness + variación de trama) para piqué deportivo, denim diagonal con pespuntes, algodón/felpa y punto acanalado.
  3. **Calzado modelado real (`shoes.rs` / `body.bin`):**
     - Reemplazar `Shoe::over` (envolvente convexa) por **3–4 mallas base limpias** (bota de fútbol con tacos, zapatilla urbana *low-top*, zapatilla deportiva) ajustadas al pie mediante deformación suave (jaula/FFD por longitud, anchura y empeine), con piezas diferenciadas para suela, mediasuela, lengüeta, ojales y cordones 3D.
  4. **Busto coherente en retratos:**
     - En retratos de caras nuevas (`SF4`/`SF5`), usar el cuello/hombros reales y la parte superior simulada de la camiseta (o actualizar `Bust::fit` en `outfit.rs` con cuello acanalado con volumen y caída anatómica real de clavículas/trapecios) para que el torso en `faces.jpg` y `closeups.jpg` tenga el mismo realismo que la cara.
- **Aceptación:** prendas con caída natural y lectura inmediata del tipo de tela; calzado reconocible y detallado; < 0,05% de penetraciones en los extremos de `Measure::ALL`.

---

### Paso 9 — Calidad de render de cuerpo entero: sombras en cascada, AO suavizado y piel corporal
- **Problema visible:** pérdida de definición en rostro/ropa al renderizar cuerpo entero, sombreado irregular por vértice en ropa/manos y piel de brazos/piernas demasiado lisa o sintética.
- **Archivos:** `crates/face-render/src/portrait.rs`, `crates/face-render/src/occlusion.rs`, `crates/face-render/src/model.rs`, `crates/face-render/shaders/mesh.frag`, `crates/face-render/shaders/background.frag`.
- **Cambios:**
  1. **Sombras de alta resolución en figura completa:** usar un shadow map principal de `4096×4096` en modo `Framing::Figure` o una segunda cascada dedicada a cabeza y hombros (`Volume::HEAD`) para que el rostro no pierda calidad al alejar la cámara.
  2. **Suavizado de AO en todo el cuerpo:** construir el buffer de vecinos (`bust_neighbors`) también para la malla de `body-core` en `model.rs` (hoy es `None`) y subir la resolución del pase de AO del cuerpo en `occlusion.rs` (por ejemplo de `192` a `256` o `320`), logrando sombras de contacto limpias en pliegues, axilas y entre dedos.
  3. **Piel corporal detallada:** añadir textura tileable real de piel corporal (poros suaves, micro-relieve, pliegues de nudillos/rodillas/codos) y activar el SSS suave también en manos y antebrazos (`bareBody` en `mesh.frag`).
  4. **Suelo y sombra de contacto:** ajustar la sombra de contacto de las suelas en `background.frag` (`floorShade()`) con las dimensiones reales de la nueva horma y añadir un gradiente/micro-grano sutil de ciclorama de estudio para que los pies asienten con peso real.
- **Aceptación:** un recorte de la cara desde una imagen de cuerpo entero a 1024 px mantiene calidad cercana al retrato; manos, brazos y pliegues sin artefactos de vértice; pies asentados firmemente en el suelo.

---

### Paso 10 — Cierre, verificación y regeneración de imágenes del README
- **Tareas:**
  1. Ejecutar suite completa (`cargo test`, pruebas de `face-core`, `body-core`, `face-render` y `bevy_face`).
  2. Ejecutar `tools/compare_realism.sh` contra la línea base del Paso 0 y verificar mejoras en retratos pequeños (128 px), medios (400 px), primeros planos (640 px zoom 1,4), los 6 lugares, equipación, ropa de calle y poses.
  3. Auditar peso final de binarios/datos y tiempos de render en lote.
  4. Actualizar `crates/*/data/LICENSE-*.txt` y sección de **Credits** en `README.md` con cualquier nuevo activo incorporado.
  5. Regenerar todas las imágenes de `docs/` mostradas en el `README.md`.

---

## 5. Cómo sabremos que funciona

| Comprobación | Criterio objetivo |
|---|---|
| Compatibilidad `SF1`/`SF2` | 0 píxeles distintos respecto a `reference/images` (`cargo test`) |
| Compatibilidad códigos `SF3`/`SF4`/`SF5` | Todos los códigos existentes cargan y conservan identidad y medidas |
| Retratos primer plano (`close`) | Piel sin brillo plástico (claros y oscuros), poros orgánicos, reflejo corneal nítido, cejas pelo a pelo y labios/dientes naturales |
| Retratos miniatura (`small` 128 px) | Sin aliasing/chisporroteo en pelo, cejas ni poros |
| Lugares (`places`) | Iluminación coherente con el fondo HDRI, estadio fotográfico y sin halos en *Sunset* |
| Cuerpo entero (`bodies`, `street`, `poses`) | Pose natural variada, sin pinzamiento de hombros, ropa con caída realista y < 0,05% de penetración en extremos, calzado modelado real |
| Rendimiento | Tiempo por retrato (400 px) ≤ 1,35× respecto a la línea base del Paso 0 |
| Tamaño de datos | Incremento total ≤ 35 MB sobre los 34,3 MB base |

---

## 6. Riesgos y mitigaciones

- **Licencias de `scans-raw/`:** varios escaneos HD de estudio (Wikihuman, Multiface, Ten24) pueden restringir uso comercial o redistribución GPL.
  - *Mitigación:* auditar cada licencia antes del Paso 2; para los no redistribuibles, usarlos solo como referencia métrica de calibración y generar/obtener sustitutos CC0 o CC-BY.
- **Coste de render en galería (muchos retratos simultáneos):** añadir bloom, cascada de sombras, *wrinkle maps* o más muestras en `hairShadow` puede ralentizar el modo galería o lotes grandes.
  - *Mitigación:* activar pases costosos (bloom, scatter fino, doble cascada, resolución alta de sombras) solo en modo alta calidad (`!draft` y `size > 320`), manteniendo una ruta rápida limpia para miniaturas.
- **Sobreaumento de peso del binario (`include_bytes!`):** texturas 4K o demasiadas mallas de calzado dispararían el tamaño del ejecutable.
  - *Mitigación:* mantener texturas de piel/tejidos en resoluciones eficientes (1024–2048 px, 8 bits bien normalizados en rango relativo), compartir texturas tileables y cuantizar vértices en `.bin` como ya hace `accessories.bin` y `body.bin`.
- **Simulación de tela al cambiar anclajes y poses:** soltar el cuello o cambiar a *contrapposto* puede reintroducir penetraciones en cuerpos extremos (peso/músculo 0 o 100).
  - *Mitigación:* probar cada ajuste de `wardrobe.rs` y `cloth.rs` sobre la batería de extremos de `Measure::ALL` en las 7 poses (métrica automática de penetración como en `plan-cuerpo.md`).

---

## 7. Seguimiento de resultados

| Paso | Estado | Notas / medición frente a línea base |
|---|---|---|
| 0. Línea base y `compare_realism.sh` | Hecho | 23 series (cara, 5 lugares, 7 expresiones, equipación, calle y 6 poses), montaje antes/después, tiempo por imagen y tamaño de datos |
| 1. AgX, bloom sutil y calibración textil | Hecho | AgX con algo de *punchy*, pase de brillo (`glow.frag`) y luminancia textil de 0,025 a 0,72. Las caras clásicas usan copias fijas de los shaders (`shaders/classic/`) |
| 2. Piel multi-sujeto, roughness, SSS grosor y *peach fuzz* | Hecho en parte | Grosor por vértice (`gnm-thickness.bin`), vello rasante, zona T y especular según la piel. **No hay banco de varios escaneos:** no se verificó una licencia que permita redistribuirlos; los poros varían por semilla y edad sobre el escaneo actual |
| 3. Ojos, párpados, pestañas, labios y dientes | Hecho, salvo un punto | Ojos entrecerrados y reflejo tapado, corregidos en `plan-mejoras-visuales.md`. Pliegue en la malla, párpado que sigue la mirada, sombra de pestañas, reflejo nítido y dientes separados. No se usan los mapas de `scans-raw/lips/`, por la misma razón de licencia |
| 4. Arrugas dinámicas de expresión (*wrinkle maps*) | Hecho | 4 regiones en `wrinkles.png` (77 KB), dibujadas por código, con peso por expresión y edad |
| 5. Cejas, hairline, raya y pelo físico | Hecho | Cejas en bloque gris, corregidas en `plan-mejoras-visuales.md`. Pintura bajo las cejas de 0,58 a 0,18-0,26; pelos finos en cejas y frente, raya irregular, puntas a capas, absorción por melanina (Chiang 2016) y sombra de 8 muestras con color |
| 6. Iluminación HDRI coherente y fondos | Hecho, con un cambio | Luz principal medida en cada panorama (`lamps.txt`), reflejos GGX y desenfoque sin halo. **El estadio nocturno** parte de una fotografía diurna CC0 oscurecida, con focos, lámparas y paneles dibujados |
| 7. Posturas naturales, manos y DQS | Hecho | Contrapposto por semilla, brazos junto al cuerpo, cuaterniones duales y corrección de hombro por encima de 70° |
| 8. Ropa, BRDF textil, calzado real y busto | Hecho, con un cambio | Bajos atravesados por la zapatilla, corregidos en `plan-mejoras-visuales.md`. Penetración de 0,013 % a 0,040 % según la pose (límite 0,05 %). 5 tejidos fotografiados CC0. **El calzado** (bota, zapatilla urbana y deportiva) se modela por código, sin mallas externas |
| 9. Sombras, AO suavizado y piel corporal | Hecho | Mapa de sombras de 4096 en cuerpo entero (sin segunda cascada), AO de 384 con suavizado, poros en brazos, manos y piernas, y sombra de contacto |
| 10. Cierre, pruebas y capturas del README | Hecho | 39 pruebas correctas y 0 fallos, Clippy sin avisos, 13 imágenes de `docs/` regeneradas y licencias actualizadas |

### Medidas finales

Son las de este plan. Las posteriores están en `plan-mejoras-visuales.md`, punto 8.

| Criterio | Límite | Resultado |
|---|---|---|
| Códigos `SF1`/`SF2` frente a la versión anterior | 0 píxeles | 0 píxeles en 150 imágenes |
| Retratos de 400 px (60 caras, 3 repeticiones) | ≤ 1,35× | 3,2 s → 3,6 s: 1,13× |
| Cuerpo entero de 1100 px (24 jugadores) | sin límite en el plan | Equipación 11,2 s → 12,8 s; calle 15,5 s → 17,6 s: 1,14× |
| Datos | ≤ +35 MB | 36,6 MB → 41,1 MB: +4,5 MB |

Puntos de tela que entran más de 2 mm en el cuerpo, con medidas extremas y las dos ropas:

| De pie | Preparado | Saludando | Celebrando | Hablando | Andando | Corriendo |
|---|---|---|---|---|---|---|
| 0,021 % | 0,040 % | 0,014 % | 0,026 % | 0,025 % | 0,013 % | 0,020 % |

La medida no cuenta la cinturilla ni los puños, que van ceñidos, ni el contacto de la manga con el tronco. La prueba `clothes_stay_outside_of_all_builds_and_poses` la repite, alternando las poses.

### Defectos conocidos
- En `sunset` queda un borde fino visible al ampliar al 400 %.

Corregidos después en `plan-mejoras-visuales.md`: la camiseta que se arrugaba por detrás al correr (0 de 24 imágenes) y los cordones que tocaban el bajo del pantalón (0 de 189 960 puntos).

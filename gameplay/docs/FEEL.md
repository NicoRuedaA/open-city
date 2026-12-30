# Game feel (`city_feel`)

Game feel unificado en Rust + Bevy sobre el núcleo puro `city_feel`, con un solo árbitro por mundo.

## Qué incluye

- **Trauma de cámara al cuadrado**: desplazamiento local y giro por suma de senos no periódicos,
  con decaimiento y perfil configurables (`decay`, `freq_hz`, amplitud máxima).
- **Hitstop y cámara lenta**: hitstop con prioridad al de mayor duración restante; cámara lenta
  suave con `slowmo_target`/`blend_speed`; pila de tokens `TimeScale` con prioridad (desempate por
  escala más baja) que se limpia siempre al terminar o cancelar el feedback.
- **Warpeo de tono de audio**: `audio_pitch_scale = clamp(0.45 + 0.55·time_scale, 0.35, 1.5)`,
  aplicado a efectos de un solo uso y a sirena.
- **Muelles y curvas**: muelles semi-implícitos para FOV y retroceso; `FloatSpring`
  exacto en forma cerrada (independiente de los FPS) y 14 curvas analíticas
  (`FeelCurveKind`, más curvas horneadas `BakedCurve`).
- **Feedbacks temporizados estilo MMF**: retardo inicial con arrastre de tiempo sobrante, duración,
  tiempo escalado o sin escalar, probabilidad, cooldown por feedback y atenuación por distancia
  (`att²`). Tipos: FOV kick, radial kick, upwards kick, radial blur, camera shake, time scale,
  chromatic flash, haptics, shockwave (onda de choque 3D), directional flinch y audio concussion.
  Secuencias (`FeelSequence`) y presets por nombre (`FeelRuntime::trigger_preset`).
- **Post-FX de pantalla**: `FeelPostFx` (`city_render/src/feel_postfx.wesl`) en un `FullscreenMaterial`
  de Bevy: desenfoque radial por calidad (Baja/Media/Alta → 4/8/16 muestras), aberración cromática,
  viñeta, destello de impacto y arco direccional de daño. Se ordena después de `SpeedBlur` y antes
  de `tonemapping`, y solo se inserta en la cámara mientras algún efecto esté activo.
- **Viñetas, FOV a pie y agacharse**: viñeta sutil al apuntar (0,14, `ADS_VIGNETTE_STRENGTH`; se
  anula mientras la mira del francotirador está activa) y al agacharse (0,08, `CROUCH_VIGNETTE`,
  escalada por el peso de `Crouching`). FOV dinámico a pie: +8° al correr (`speed_fov_boost_rad`,
  rampa suave 1,8→5,0 m/s; sin boost apuntando o con la mira). El aterrizaje duro del coche añade
  desenfoque radial proporcional a la dureza (0 a 0,30 desde 3,5 m/s, 0,3 s).
- **Conmoción auditiva**: filtro paso bajo de corte vivo (`MuffledClip` + `LiveLowPass` sobre
  `BltFilter` de rodio) para los efectos del juego y motor/derrape/ambiente/sirena/lluvia, con curva
  `ConcussionMuffle` y recuperación automática. En reposo es bypass literal (no colorea el sonido).
  La radio de música va aparte y no se filtra. Cuando el corte baja de 2,6 kHz suena un zumbido
  sutil de oído (~3,3 kHz) que también pasa por el filtro vivo (se aclara según vuelve el oído) y
  por el tono en vivo.
- **Tono en vivo**: los efectos de un solo uso llevan `OneShotBaseSpeed` y se actualizan cada fotograma
  (`warp_oneshot_pitch` con `AudioSink::set_speed`), así un sonido empezado durante un hitstop no se
  queda grave al acabar; el motor y el derrape también multiplican su tono por `audio_pitch_scale`,
  y el zumbido de oído usa el mismo mecanismo.
- **Cámara de acción al conducir** (`city_feel::DriveCamera`): seguimiento con inercia, FOV que
  sube con velocidad/aceleración/nitro y baja al frenar, acercamiento y rigidez al frenar («pegarse
  detrás»), balanceo y desplazamiento lateral en curva/derrape, vibración breve al cambiar de marcha
  y rumor de velocidad. Se ajusta en Ajustes (`Cámara de acción` Sí/No e `Intensidad` Suave/Normal/
  Marcada) y se puede apagar con `OC_CAMARA_ACCION=0`; al apagarla vuelve la cámara de conducción
  clásica. Los clics de mando del cambio de marcha siguen en `collect_driving_cues`.
- **Haptics de mando**: tabla `HapticCue` con patrones por familia de mando (genérico, PlayStation,
  Switch), ritmo mínimo por cue y global (25 ms), atenuación por distancia y pulsos programados que
  toman precedencia sobre el zumbido continuo. Un rumor ambiente (`set_ambient_haptics`, p. ej. la
  vibración de alta velocidad) se mezcla por máximo con los pulsos sin taparlos. Se envían a Bevy
  con `GamepadRumbleRequest` (`strong` = motor grave, `weak` = motor agudo) y se cortan en
  pausa/menú. `trigger_resistance` se conserva en la salida, pero no se envía al hardware
  (Bevy/rodio no exponen gatillos adaptativos).
- **Explosión y ondas de choque**: `eval_sphere_blast_batch` (caída `t²`) para cálculo por lotes, y
  `Shockwave` con frente de onda que se expande a `speed_mps`, sondas verticales de 3 puntos con
  rayos de línea de vista (Avian `SpatialQuery`), impulsos a cuerpos dinámicos según llega la onda
  (sin tocar el daño estructural de `blast.rs`), efectos de cámara/conmoción al cruzar la cámara y
  anillo visual en el suelo.

## Cómo está dividido

| Pieza | Dónde | Dependencias |
| --- | --- | --- |
| Núcleo puro (`FeelRuntime`, curvas, muelles, feedbacks, haptics, blast) | `gameplay/sensaciones` | Solo `glam` (sin Bevy, sin estáticos globales) |
| Material de post-FX (`FeelPostFx`) | `crates/city_render/src/feel_postfx.rs` y `.wesl` | `FullscreenMaterial` de Bevy |
| `FeelPlugin`, adaptación a Bevy/Avian, collectors y prueba | `gameplay/protagonista/src/feel.rs` | Bevy, Avian, `city_feel` |

La cámara aplica sus offsets en `PostUpdate` (antes de `TransformSystems::Propagate`) restaurando
primero la pose y FOV limpios del fotograma anterior, así `MainCamera.yaw/pitch` y el FOV base no
acumulan deriva y funciona en tercera persona, apuntado, conducción y cámara libre.

El reloj entra como factor multiplicativo (`relative_speed` y paso fijo) sin pisar la cámara lenta
de conducción (`C`), los cambios de reloj de otras pruebas ni la pausa del menú.

## Cámara de acción al conducir

- **Núcleo puro** (`gameplay/sensaciones/src/drive_cam.rs`): `DriveCamera::step(&DriveCamInput) ->
  DriveCamFrame` con muelles `FloatSpring`; sin Bevy, determinista y reutilizable desde fuera.
  Escala distancias/altura con el tamaño del vehículo y la velocidad con `max_speed_ms`.
- **FOV**: parte de 58° en reposo; sube con la velocidad normalizada, el gas/aceleración y el nitro
  (hasta ~75–88° según intensidad) y baja unos grados al frenar.
- **Frenada**: con freno de servicio yendo hacia delante (no en marcha atrás ni con freno de mano)
  la cámara se acerca hasta un 22 % (Normal), baja el foco, estrecha el FOV y endurece el
  seguimiento del rumbo; al soltar vuelve con muelle. El freno de mano/derrape no activa el
  acercamiento: abre la vista y acompaña el deslizamiento.
- **Curvas y derrape**: yaw con retardo (inercia) y mirada sesgada hacia dirección/derrape, con
  `roll` y desplazamiento lateral acotados.
- **Muelle vertical y relieve**: la Y del foco no va rígidamente pegada al coche: un `FloatSpring`
  independiente (2,6 Hz, amortiguación 0,72, retraso máximo ±0,85 m) absorbe badenes, saltos y
  aterrizajes, y se engancha sin muelle si el coche salta más de 3 m (teletransporte). La cámara
  acompaña parcialmente la pendiente del terreno (`city::up`, ignorada en el aire) y el
  cabeceo/balanceo del coche: pitch `0,28·pendiente + 0,20·coche`, roll
  `0,16·pendiente + 0,22·coche`, con topes ±0,24 rad / ±0,14 rad para no volcarse con él.
- **Cambio de marcha**: pulso de ~0,16–0,20 s con tirón de FOV/altura y vibración de pitch/roll
  escalada por RPM y carga; al subir y al bajar cambia de signo/duración. En `feel.rs` el mismo
  cambio dispara un pulso corto de haptics; a baja velocidad, marcha atrás o con `Sacudida`
  apagada no se dispara. El FOV sostenido del nitro lo lleva la cámara (Feel mantiene trauma,
  blur radial y haptics de entrada).
- **Rumor de velocidad**: envolvente `speed_rumble_envelope` (expuesta en
  `DriveCamFrame::speed_rumble`) que empieza al 50 % de la velocidad máxima del coche
  (`SPEED_RUMBLE_START = 0,50`), sube suave (smoothstep) hasta el máximo al 88 %
  (`SPEED_RUMBLE_FULL = 0,88`), es 0 por debajo y con el coche en el aire (`grounded = false`), se
  corta al saltar y vuelve con suavidad al aterrizar. En la cámara se suma en el mismo fotograma a
  cambios de marcha, derrape, baches y aterrizajes sin taparlos: capas no periódicas de pitch, roll
  y guiñada (~23/31/43, 29/37/47 y 21/35 Hz con modulación lenta de amplitud) más un micro-jitter
  vertical muy leve en `focus_y_m` (~±5 mm). Pico a intensidad Normal ≈ ±0,18° de pitch, ±0,13° de
  roll y ±0,09° de guiñada (0,0032 / 0,0023 / 0,0016 rad); Suave ≈ ×0,6 y Marcada ≈ ×1,3. Solo con
  Cámara de acción activa, `grounded` y `Sacudida` encendida (`K` / ajuste / `OC_SACUDIDA=0`); se
  apaga con Cámara de acción = No o `OC_FEEL=0`.
- **Rumor de velocidad en el mando**: la misma envolvente alimenta un rumor continuo suave (motor
  agudo 0,12·envolvente y grave 0,07·envolvente, escalados por la intensidad ×0,6 Suave / ×1,3
  Marcada; ~0,08–0,14 y ~0,04–0,08 en el pico), solo con Cámara de acción activa, coche en el
  suelo y haptics activados; respeta `OC_FEEL_HAPTICS=0`, el ajuste de haptics de Feel y la
  pausa/menú. Se mezcla por máximo con los pulsos de nitro/cambio/derrape/aterrizaje, que
  conservan la prioridad, y se corta al bajar del 50 % o entrar en menú/pausa.
- **Integración** (`player.rs`): rama de conducción de `third_person_camera`; pasa a `DriveCamera`
  la altura, el cabeceo/balanceo del coche y la pendiente del terreno (`city::up`), y usa
  `focus_y_m` como pivote vertical suavizado. Conserva órbita manual con ratón (que vuelve sola
  tras ~0,85 s), zoom con rueda, colisión con `Obstacles::place` y `see_through`. La cámara a
  pie/ADS no cambia. `dt` real acotado para no volverse gelatinosa durante la cámara lenta `C`.
- **Ajustes**: `camara_accion` (Sí/No, por defecto Sí) y `camara_accion_intensidad`
  (`suave`/`normal`/`marcada`, por defecto `normal`) en `ajustes.json`; variables de arranque
  `OC_CAMARA_ACCION=0` y `OC_CAMARA_INTENSIDAD=...`. Con `OC_FEEL=0` o la cámara apagada se usa la
  cámara de conducción clásica y no hay rumor de velocidad (ni en cámara ni en el mando).

## Viñetas, FOV a pie y agacharse

- **Viñeta ADS**: `weapon::GripState::aim_weight()` (muelle 5 Hz/0,7) alimenta
  `set_ads_hold_modulation` con `ADS_VIGNETTE_STRENGTH = 0,14`; se desvanece sola al soltar y se
  anula mientras `ScopeView.active` está activo (el visor dibuja su propia viñeta).
- **Viñeta de agachado**: `player::Crouching { on, weight }` (C a pie, peso suavizado a 10 Hz) →
  `sync_stance_vignette` escribe `StanceVignette(weight * CROUCH_VIGNETTE)` (`CROUCH_VIGNETTE =
  0,08`) → `FeelRuntime::set_stance_vignette`; se suma a las viñetas transitorias por la regla de
  merge existente y respeta `OC_FEEL=0`. Agachado: 1,2 m/s, sin salto, cámara −0,45 m y clip
  `crouch` del protagonista; se levanta al conducir o salir de tercera persona.
- **FOV dinámico a pie**: `speed_fov_boost_rad` (0 por debajo de 1,8 m/s, smoothstep hasta +8° a
  5,0 m/s, solo velocidad horizontal) se suma al FOV base en `third_person_camera` si no se apunta,
  no se apunta con el lanzamisiles y la mira no está activa; el muelle de FOV existente lo suaviza.
  Conduciendo no cambia (`DriveCamera` y la clásica mantienen su FOV).
- **Blur radial al aterrizar**: en `collect_driving_cues`, con `impact = (-min_vy).clamp(1,5,
  12,0)` se calcula `harsh = ((impact − 3,5) / 8,5).clamp(0,1)`; si `harsh > 0` se lanza un
  `RadialBlur` de `0,30 · harsh` durante 0,3 s: nada en aterrizajes suaves (< 3,5 m/s), ~0,15 a
  mitad y 0,30 al máximo. Respeta `Sacudida`, `OC_FEEL=0` y la calidad (taps del shader).

## Controles y variables

| Tecla o variable | Qué hace |
| --- | --- |
| `C` (a pie) | Agacharse: 1,2 m/s, sin correr ni saltar, cámara −0,45 m y viñeta de postura (~0,08); se levanta al conducir o en cámara libre |
| `1`–`4` / `5` | Armas: lanzamisiles, rifle, pistola, francotirador (con mira) / manos vacías |
| `K` / ajustes de sacudida / `OC_SACUDIDA=0` | Enciende o apaga la sacudida de cámara (unificado con `CameraShake`); también apaga el rumor de velocidad y su vibración de mando |
| `J` | Recorre los presets de prueba (`heavy_hit`, `recoil`, `explosion`, `dash_blur`, `landing`, `heavy_shotgun`, `concussion`, `punch`, `shockwave`) con aviso en pantalla |
| `U` | Lanza una onda de choque física con anillo 5 m delante del jugador |
| `OC_FEEL=0` | Apaga todo el paquete (incluido el rumor de velocidad en cámara y mando) |
| `OC_FEEL_HAPTICS=0` | Apaga la vibración de mando (incluido el rumor continuo de alta velocidad) |
| `OC_REDUCE_FLASHES=1` | Reduce la intensidad de los destellos de pantalla (accesibilidad) |
| `OC_FEEL_BLOOM=0` | Apaga la dispersión de tiro por ráfaga |
| Ajustes → Cámara de acción / Intensidad | Enciende/apaga la cámara de acción y elige Suave/Normal/Marcada (la intensidad también escala el rumor de alta velocidad; apagada no hay rumor) |
| `OC_CAMARA_ACCION=0`, `OC_CAMARA_INTENSIDAD=suave\|normal\|marcada` | Fija la cámara de acción para ese arranque |
| `OC_PRUEBA=feel OC_TITULO=0` | Ejecuta la prueba automática completa: deja `logs/feel.txt` y `logs/feel-*.png` y sale |
| `OC_PRUEBA=scope OC_TITULO=0` | Prueba la mira del francotirador, zoom, patada, viñetas ADS/agachado y blur radial; deja `logs/scope.txt`, `logs/scope-*.png` y `logs/showcase-*.png` y sale |

Desde código, o bien `Commands` con mensajes `TriggerFeelPreset { name, pos, intensity }` y
`TriggerFeelCue { cue }`, o directamente `ResMut<Feel>` llamando a sus métodos (`add_trauma`,
`trigger_hitstop`, `play_feedback_cue`, `play_haptic_cue`, etc.).

## Cues conectados hoy en el juego

- Disparos del jugador (`ShotFired` con `from = None`): retroceso, sacudida y FOV por arma
  (pistola, rifle, lanzamisiles y francotirador) más patrón de haptics; con cooldown para no saturar.
- Apuntado y postura: viñeta ADS sutil (0,14) que se cancela con la mira activa, y viñeta de
  agachado (0,08) desde `Crouching.weight`; ambas se suman al resto de viñetas.
- Explosiones (`Explosion`): trauma, FOV, empuje radial con desenfoque, giro/daño direccional y
  conmoción auditiva según cercanía (el daño estructural y físico de la explosión sigue en `blast.rs`).
- Golpes del jugador (`Punched`): hitstop breve, trauma y haptics (más fuerte si tumba al objetivo).
- Impactos de bala propios (`BulletHit` tras disparo reciente): hitstop muy corto con cooldown.
- Daño al jugador (`PlayerHurt.source`): el arco rojo y el giro de flinch apuntan al origen real
  (`PlayerHurt` lleva `source: Option<Vec3>` rellenado por disparos, puñetazos y escombros), además
  de flash/viñeta, trauma y haptics.
- Retroceso del arma: muelles `FloatSpring` de empuje en Z y subida de boca sobre el modelo del arma
  y las manos (por IK). Dispersión de ráfaga opcional (`FeelBloom`, máximo 1,6° en disco, decae rápido;
  `OC_FEEL_BLOOM=0` la apaga).
- Apuntado (ADS): el peso del arma y la transición de cámara (FOV, distancia y hombro) los mueve un
  `FloatSpring` (5 Hz, amortiguación 0,7), con un ligero rebote al entrar y al salir en vez de una
  interpolación lineal.
- Conducción: golpe de nitro al arrancar (FOV + blur radial breve), microimpulso de cambio de marcha,
  vibración leve de neumáticos en derrape (`drift`), compresión de suspensión al aterrizar de un salto
  (con `grounded` y velocidad vertical; si la caída supera 3,5 m/s añade blur radial 0..0,30 según la
  dureza), golpes/baches (`Bump`), rumor continuo de alta velocidad
  (cámara en la cámara de acción y haptics en el mando) y pulso de entrada de la cámara lenta `C`
  con curva `AnticipationDip`.
- Choques del coche que conduces (`CollisionStart` por encima de 5 m/s, con cooldown) y piezas que caen:
  las grandes generan un `Shockwave` (con anillo color polvo) cuyo frente sacude la cámara al llegar,
  con guarda anti-duplicado que no vuelve a empujar cuerpos dentro del radio de una `Explosion` reciente
  de `blast.rs`.
- Cámara en interiores: el desplazamiento posicional de la cámara se barre con `cast_shape_predicate`
  (esfera de 12 cm, ignorando jugador, peatones y cámara) para que los empujes no atraviesen paredes.
- Carga de partida (`LoadGameRequest`, F9 o menú): reinicia `FeelRuntime` y el reloj a 1,0.

## Pruebas

- `cargo test -p city_feel`: comprobaciones numéricas de referencia, curvas, muelles
  independientes de FPS, prioridad de hitstop y tokens, cooldown, post-FX, haptics, ondas y
  cámara de acción de conducción (FOV, frenada, derrape, cambios de marcha, intensidad, FPS y
  rumor de velocidad: umbral 50→88 % de la velocidad máxima, coches con distinta punta, suelo/aire,
  sacudida e intensidades).
- `cargo test -p city_app --lib feel`: restauración limpia de cámara, composición del reloj,
  inserción/eliminación del material post-FX, paso bajo de conmoción (bypass transparente y atenuación)
  y envolvente de haptics de alta velocidad (cero bajo el umbral, en el aire o sin cámara de acción;
  positivo a alta velocidad).
- `OC_PRUEBA=feel OC_TITULO=0 ./target/release/open-city`: verificación en juego real con capturas.
- `OC_PRUEBA=scope OC_TITULO=0 ./target/release/open-city`: verificación en juego real de la mira
  del francotirador, zoom con rueda, patada de disparo, viñetas ADS/agachado y blur radial.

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
- **Haptics de mando**: tabla `HapticCue` con patrones por familia de mando (genérico, PlayStation,
  Switch), ritmo mínimo por cue y global (25 ms), atenuación por distancia y pulsos programados que
  toman precedencia sobre el zumbido continuo. Se envían a Bevy con `GamepadRumbleRequest`
  (`strong` = motor grave, `weak` = motor agudo). `trigger_resistance` se conserva en la salida,
  pero no se envía al hardware (Bevy/rodio no exponen gatillos adaptativos).
- **Explosión y ondas de choque**: `eval_sphere_blast_batch` (caída `t²`) para cálculo por lotes, y
  `Shockwave` con frente de onda que se expande a `speed_mps`, sondas verticales de 3 puntos con
  rayos de línea de vista (Avian `SpatialQuery`), impulsos a cuerpos dinámicos según llega la onda
  (sin tocar el daño estructural de `blast.rs`), efectos de cámara/conmoción al cruzar la cámara y
  anillo visual en el suelo.

## Cómo está dividido

| Pieza | Dónde | Dependencias |
| --- | --- | --- |
| Núcleo puro (`FeelRuntime`, curvas, muelles, feedbacks, haptics, blast) | `crates/city_feel` | Solo `glam` (sin Bevy, sin estáticos globales) |
| Material de post-FX (`FeelPostFx`) | `crates/city_render/src/feel_postfx.rs` y `.wesl` | `FullscreenMaterial` de Bevy |
| `FeelPlugin`, adaptación a Bevy/Avian, collectors y prueba | `crates/city_app/src/feel.rs` | Bevy, Avian, `city_feel` |

La cámara aplica sus offsets en `PostUpdate` (antes de `TransformSystems::Propagate`) restaurando
primero la pose y FOV limpios del fotograma anterior, así `MainCamera.yaw/pitch` y el FOV base no
acumulan deriva y funciona en tercera persona, apuntado, conducción y cámara libre.

El reloj entra como factor multiplicativo (`relative_speed` y paso fijo) sin pisar la cámara lenta
de conducción (`C`), los cambios de reloj de otras pruebas ni la pausa del menú.

## Controles y variables

| Tecla o variable | Qué hace |
| --- | --- |
| `K` / ajustes de sacudida / `OC_SACUDIDA=0` | Enciende o apaga la sacudida de cámara (unificado con `CameraShake`) |
| `J` | Recorre los presets de prueba (`heavy_hit`, `recoil`, `explosion`, `dash_blur`, `landing`, `heavy_shotgun`, `concussion`, `punch`, `shockwave`) con aviso en pantalla |
| `U` | Lanza una onda de choque física con anillo 5 m delante del jugador |
| `OC_FEEL=0` | Apaga todo el paquete |
| `OC_FEEL_HAPTICS=0` | Apaga la vibración de mando |
| `OC_REDUCE_FLASHES=1` | Reduce la intensidad de los destellos de pantalla (accesibilidad) |
| `OC_FEEL_BLOOM=0` | Apaga la dispersión de tiro por ráfaga |
| `OC_PRUEBA=feel OC_TITULO=0` | Ejecuta la prueba automática completa: deja `logs/feel.txt` y `logs/feel-*.png` y sale |

Desde código, o bien `Commands` con mensajes `TriggerFeelPreset { name, pos, intensity }` y
`TriggerFeelCue { cue }`, o directamente `ResMut<Feel>` llamando a sus métodos (`add_trauma`,
`trigger_hitstop`, `play_feedback_cue`, `play_haptic_cue`, etc.).

## Cues conectados hoy en el juego

- Disparos del jugador (`ShotFired` con `from = None`): retroceso, sacudida y FOV por arma
  (pistola, rifle y lanzamisiles) más patrón de haptics; con cooldown para no saturar.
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
  (con `grounded` y velocidad vertical), golpes/baches (`Bump`) y pulso de entrada de la cámara lenta `C`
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
  independientes de FPS, prioridad de hitstop y tokens, cooldown, post-FX, haptics y ondas.
- `cargo test -p city_app --lib feel`: restauración limpia de cámara, composición del reloj,
  inserción/eliminación del material post-FX y paso bajo de conmoción (bypass transparente y atenuación).
- `OC_PRUEBA=feel OC_TITULO=0 ./target/release/open-city`: verificación en juego real con capturas.

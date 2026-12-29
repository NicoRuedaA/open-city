# Mira CS:GO (nativa)

Mira estilo CS:GO dibujada con **UI nativa de Bevy** (`MaterialNode<ReticleMaterial>` +
shader WESL), sin CEF.

## Comportamiento

- **Solo apuntando (ADS)**: se ve con `Aiming.0` y un arma en la mano; en cadera, en
  pausa/menú, en cámara libre/minijuego o con `OC_HIDE_HUD=1` queda oculta.
- **Apertura CS:GO** (`Dynamic` por defecto): cada disparo propio (`ShotFired`) suma
  apertura al hueco según la cadencia del arma (pistola 0,32 s, rifle 0,14 s,
  lanzamisiles 0,8 s) con tope de 24 px de referencia; durante la ráfaga se sostiene y
  al soltar el gatillo recupera en ~0,3 s. Correr o estar en el aire también abre.
  `ClassicStatic` nunca abre, `Hybrid` solo abre al disparar y `DotOnly` dibuja un punto.
- **Centro fijo**: la mira no se desplaza con el retroceso (el retroceso lo aplica la
  cámara de `PC`; el rayo de puntería sale del centro de la pantalla).
- **Hitmarker de 4 trazos**: en cualquier acierto confirmado (`BulletHit` sobre una
  persona o `Punched`), también disparando desde cadera. Blanco (cuerpo), dorado
  (cabeza, `zone > 2`) o rojo (golpe fuerte/derribo). Se dibuja en el mismo shader con
  `base_alpha = 0` cuando la cruz no se ve. Las paredes, fachadas, coches y escombros
  no dan hitmarker.
- **Sonido de tick**: clip sintetizado en código (sin assets) por tipo de acierto,
  limitado a un tick cada 28 ms y con el volumen/silencio de `SoundBank`. Respeta el
  tono global (hitstop/cámara lenta) y el filtro de conmoción (`MuffledClip`, vía
  `OneShotBaseSpeed`), igual que el zumbido de oído de Feel.
- **Colores de objetivo**: blanco si hay algo con lo que
  interactuar (`Counter::takes_e`: puerta, tienda, encargo o minijuego), rojo si una
  persona está bajo la línea de puntería a menos de 60 m (sin pared en medio), dorado
  reservado para un futuro bloqueo de objetivos (`locked`).

## Controles y ajustes

| Entrada | Efecto |
|---|---|
| `O` | Recorre los 8 colores de `ReticleColors` (aviso en pantalla) |
| `N` | Recorre los modos: Dinámica → Clásica fija → Híbrida → Solo punto |
| Clic derecho / `R` | Apuntar (la mira solo aparece así) |
| Clic izquierdo | Disparar: abre el hueco y, si aciertas a una persona, marca el golpe |
| Ajustes del menú | Color de la mira, borde oscuro y comportamiento (también con ratón) |

En `ajustes.json` (con valores de fábrica para ficheros antiguos):

```json
{
  "crosshair_color": "light_blue",
  "crosshair_outline": true,
  "crosshair_style": "dynamic"
}
```

`crosshair_color` acepta la clave o el nombre de cualquier preset (`light_blue`,
`white`, `mint_green`, `sun_yellow`, `tangerine`, `rose_pink`, `cherry_red`, `aqua`) o
su posición 0–7. `crosshair_style`: `dynamic`, `classic_static`, `hybrid`, `dot_only`.

## Piezas

- `crates/city_crosshair`: lógica pura sin Bevy (formas SDF, paleta, resolución
  `clamp(alto/1080, 0.5, 3)`, apertura, hitmarker, síntesis del tick y pruebas).
  Estilo por defecto: cruz fina de 4 brazos (`gap 2.5`, `arm_length 9`, `thickness 1.8`,
  sin punto central, borde oscuro `1.3`), tamaños en px de referencia a 1080 líneas.
- `crates/city_render/src/reticle.rs` + `reticle.wesl`: `ReticleMaterial` (`UiMaterial`)
  y shader SDF (cruz, punto, anillo, estrella, chevrones, corchetes, borde crecido hacia
  fuera y trazos del hitmarker), con antialiasing de un píxel de pantalla pasado como
  uniforme (`1 / scale`), sin `fwidth()`.
- `crates/city_app/src/crosshair.rs`: `CrosshairPlugin`, nodo único centrado con
  `GlobalZIndex(100)`, lectura de `ShotFired`/`BulletHit`/`Punched`, velocidad del
  jugador, objetivo bajo la mira y ajustes; teclas `O`/`N` con `Notice`.
- `crates/city_app/src/menu.rs` y `menu_view.rs`: filas de Ajustes para color, borde y
  comportamiento; `settings.rs` las guarda en `ajustes.json`.
- `crates/city_app/src/prueba_crosshair.rs`: prueba visual automática.

## Pruebas

```sh
cargo test --release -p city_crosshair
cargo test --release -p city_app --lib crosshair
OC_PRUEBA=crosshair OC_TITULO=0 ./target/release/open-city
```

La prueba en juego real deja `logs/crosshair.txt` y capturas `logs/crosshair-*.png`:
oculta en cadera, apuntando en reposo, ráfaga con el hueco abierto, recuperación,
acierto desde cadera, acierto a la cabeza apuntando y cámara libre tapándola.

# Entorno de desarrollo

## Índice
1. Equipos
2. Común a todos los equipos
3. Windows 11 (PC con RTX 4060)
4. Omarchy / Arch Linux (PC con RTX 4060)
5. macOS (MacBook Pro M1 Pro)
6. Blender y MCP de Blender
7. Comprobación final

## 1. Equipos
| Equipo | Sistema | GPU | API gráfica (wgpu) |
| :--- | :--- | :--- | :--- |
| MacBook Pro | macOS 26 | Apple M1 Pro (16 núcleos de GPU) | Metal |
| PC | Windows 11 | NVIDIA RTX 4060 (8 GB) | Vulkan / DX12 |
| PC | Omarchy (Arch Linux, Wayland) | NVIDIA RTX 4060 (8 GB) | Vulkan |

La plataforma de referencia de rendimiento es la RTX 4060 de este PC (documento 06 §6.1; cambio aprobado el 2026-12-18).

## 2. Común a todos los equipos
| Herramienta | Versión | Motivo |
| :--- | :--- | :--- |
| Rust (rustup) | 1.99.1, fijada en `rust-toolchain.toml` | Se instala sola al primer `cargo` |
| Git + Git LFS | — | Binarios de arte en LFS (documento 04 §4) |
| Blender | ≥ 5.1.0 (en uso: 5.3.0) | Requisito del MCP de Blender Lab |
| uv | — | Ejecuta el servidor MCP de Blender (`uvx`) |
| Claude Code | — | Asistente con el MCP de Blender |

```bash
git clone https://github.com/NicoRuedaA/open-city.git
cd open-city
git lfs install --local
git lfs pull
cargo test --workspace
```

## 3. Windows 11
En PowerShell:
```powershell
winget install --id Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install --id Rustlang.Rustup
winget install --id Git.Git
winget install --id GitHub.GitLFS
winget install --id BlenderFoundation.Blender
winget install --id astral-sh.uv
irm https://claude.ai/install.ps1 | iex
```
- El enlazador de Rust en Windows (destino `x86_64-pc-windows-msvc`) requiere las herramientas de compilación de C++ de Visual Studio (primera línea).
- Bevy no necesita dependencias de sistema adicionales en Windows.
- **Pendiente:** en GitHub, `cargo test` se para en `save_files::tests::each_system_has_its_own_folder`: la prueba usa `/datos`, que en Windows no es una ruta absoluta. Lo que va detrás no se ha llegado a ejecutar.

## 4. Omarchy / Arch Linux
```bash
sudo pacman -S --needed rustup git git-lfs base-devel uv blender \
  libx11 pkgconf alsa-lib libxcursor libxrandr libxi wayland libxkbcommon \
  vulkan-icd-loader vulkan-tools
rustup default stable
curl -fsSL https://claude.ai/install.sh | bash
```
- Dependencias de Bevy para Arch: documentación de Bevy, `docs/linux_dependencies.md`. Audio: `pipewire-alsa` o `pulseaudio-alsa`, según el servidor de sonido.
- Bevy 0.20.1 incluye por defecto los soportes `x11` y `wayland`. Omarchy usa Hyprland (Wayland).
- GPU NVIDIA: comprobar que el controlador Vulkan está activo con `vulkaninfo --summary`. Debe listar la RTX 4060.
- Comprobar que `blender --version` es ≥ 5.1.0.

## 5. macOS
```bash
xcode-select --install
brew install git git-lfs uv
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```
- **Pendiente:** en GitHub, `cargo test` se para en `mcp::server::tests::going_too_fast_is_slowed_down`: las 40 peticiones seguidas se aceptan y la prueba espera que alguna se rechace. Lo que va detrás no se ha llegado a ejecutar.

## 6. Blender y MCP de Blender
Servidor oficial de Blender Lab: https://projects.blender.org/lab/blender_mcp (v1.0.3, GPL-3.0-or-later). **No** usar el paquete `blender-mcp` de PyPI, que es otro proyecto.

1. En Blender: Edit → Preferences → System → Network → activar **Allow Online Access**.
2. Instalar el complemento. Opción A: Preferences → Get Extensions → Repositories → «+» → añadir `https://lab.blender.org/`, buscar «MCP», instalar y activar. Opción B: generar el `.zip` desde el código fuente:
   ```bash
   git clone --depth 1 --branch v1.0.3 https://projects.blender.org/lab/blender_mcp.git
   blender --command extension build --source-dir blender_mcp/addon/blender_mcp_addon
   ```
   Después: Get Extensions → ▾ → Install from Disk… → `mcp-1.0.3.zip`.
3. El complemento arranca un servidor TCP en `localhost:9876` (Auto Start activado por defecto).
4. Registrar el servidor MCP en Claude Code (una vez por equipo):
   ```bash
   claude mcp add blender -s user -- uvx --from "git+https://projects.blender.org/lab/blender_mcp.git@v1.0.3#subdirectory=mcp" blender-mcp
   ```
5. Reiniciar Claude Code.

Seguridad: el complemento ejecuta código Python dentro de Blender a petición del cliente MCP.

## 7. Comprobación final
| Comprobación | Resultado esperado |
| :--- | :--- |
| `cargo test --workspace` | Todos los tests superados |
| `cargo run -p city_app` | Ventana «Open City» en la ciudad de ejemplo (o en Palma, si está instalada) |
| `claude mcp list` | `blender` conectado |

## 8. Partidas, ajustes y variables
Los ajustes (`ajustes.json`), la ciudad elegida (`ciudad.txt`) y las partidas (`partidas/<ciudad>/`, con `partida.json` y `chunk_<x>_<z>.ocsv`) van en la carpeta de cada usuario:

| Sistema | Carpeta |
| :--- | :--- |
| Linux | `$XDG_DATA_HOME/open-city` o `~/.local/share/open-city` |
| Windows | `%APPDATA%\open-city` |
| macOS | `~/Library/Application Support/open-city` |

Si Palma no tiene partida ahí, se busca donde se guardaba antes (suelta en esa misma carpeta y, si no, en `./saves`); esas nunca se modifican ni se borran.

En Linux, lo que prepara la tarjeta gráfica NVIDIA se guarda en `~/.cache/open-city/grafica` y no en la carpeta común de todos los programas, que al llenarse deja de guardar (`gpu_cache.rs`). Se puede borrar: se vuelve a hacer.

| Variable | Qué hace |
| :--- | :--- |
| `OC_SAVES=<carpeta>` | Partidas y ajustes en otra carpeta |
| `OC_CIUDAD=<carpeta>` | Abre esa ciudad ([CIUDADES.md](CIUDADES.md)). Sin ella: la elegida en el menú, `palma` si está o `ejemplo` |
| `OC_CIUDADES=<carpeta>` | Dónde están las ciudades (por defecto, `ciudades/`) |
| `OC_TITULO=0` | Entra a jugar sin pantalla de inicio |
| `OC_TURISTA=1` | Entra directo en el modo turista, sin pantalla de inicio |
| `OC_PANTALLA=inicio\|ciudades\|pausa\|controles\|ajustes\|mcp` | Arranca con esa pantalla abierta, para capturas |
| `OC_VISIBLE=1` | Muestra la ventana también en capturas y mediciones (`OC_SCREENSHOT`, `OC_PRUEBA`, `OC_RODAJE`): en macOS Metal una ventana oculta captura en negro |
| `OC_CALIDAD=baja\|media\|alta` | Fija la calidad gráfica sin guardarla |
| `OC_LUZ=0`, `OC_DESGASTE=0` | Sin la luz calculada de cada rincón, sin el desgaste de las fachadas ([ASPECTO.md](ASPECTO.md)) |
| `OC_HORNEAR=1` | Calcula la luz de la ciudad entera y sale. No hace falta: jugando se calcula sola. Con `=jugando`, también en mediciones y capturas |
| `OC_PRUEBA=guardado` con `OC_PRUEBA_CASOS=rompe` y después `=carga` | Rompe, guarda y carga; la segunda, en otro arranque. Las dos con la misma `OC_SAVES`. Resultado en `logs/guardado-*.txt` |
| `OC_PRUEBA=calle` | Conductores, peleas y atracos con las teclas del juego. Resultado en `logs/calle.txt` y fotos en `logs/calle-*.png`. `OC_PRUEBA_CASOS=2-4` hace solo esos pasos |
| `OC_PRUEBA=aura` | Juega entera una canción del minijuego de aura con las teclas del juego (unos 80 s). Resultado en `logs/aura.txt` y fotos en `logs/aura-*.png`. `OC_PRUEBA_CASOS=0`, `1` o `2` elige nivel; `golpe` comprueba que un golpe acaba con el baile |
| `OC_PRUEBA=turista OC_PANTALLA=inicio` | Elige el modo turista y comprueba con las teclas del juego que solo se puede pasear (unos 40 s). Resultado en `logs/turista.txt` y fotos en `logs/turista-*.png` |
| `OC_PRUEBA=cuestas` | En una ciudad con relieve (`OC_CIUDAD=santander`): sube y baja a pie y en coche la calle más empinada, llama a la policía, mide lo que se separan del suelo coches y gente y, si hay un paso inferior, anda por dentro y por encima (de uno a dos minutos). `OC_PRUEBA_CASOS=x,z,x,z` prueba ese tramo de 20 m, del pie a la cima; si sube más de un 20 % es una escalera, y el coche no se prueba. Resultado en `logs/cuestas.txt` y fotos en `logs/cuestas-*.png` |
| `OC_PRUEBA=municipio` | En una ciudad con `territorio/`: va a unos cuantos sitios, espera a que estén puestos, da una vuelta con la cámara y sigue la calle a 20 m/s; mide fotogramas y si falta suelo. Sin más, los de Palma. En otra se le dan puntos: `OC_CIUDAD=manacor OC_PRUEBA_CASOS=160:95,10700:3050`. Resultado en `logs/municipio.txt` y fotos en `logs/municipio-*.png` |
| `OC_PRUEBA=interiores` | En una ciudad con `rooms.toml` (`OC_CIUDAD=santander`): entra andando en seis casas, sube, baja y sale, y llama a la policía desde el último piso (minuto y medio). `OC_PRUEBA_CASOS=0-21` prueba esas; con `,sola` detrás, sin policía. Resultado en `logs/interiores.txt` y fotos en `logs/interiores-*.png` |
| `OC_PRUEBA=prensa` | Abre el periódico en el primer quiosco y pasa noticias con las teclas del juego (unos 50 s, con conexión). Resultado en `logs/prensa.txt` y fotos en `logs/prensa-*.png` |
| `OC_PRUEBA=distritos` | En una ciudad que se carga por partes: la cruza a pie, a 100 km/h y con la cámara libre, y mide fotogramas, memoria y entidades (unos cuatro minutos). Resultado en `logs/distritos.txt`. Una ciudad donde probarlo: `tools/ciudades/prueba_grande/genera.py` |
| `OC_DATA=<carpeta>` | Otra carpeta con los números del motor (por defecto, [`data/`](../data/LEEME.md)), para probar sin tocar los del proyecto |
| `OC_PRUEBA=menus OC_PANTALLA=inicio` | Recorre los menús con pulsaciones y clics. Resultado en `logs/menus.txt`. Con `OC_PRUEBA_CASOS=ciudad`, Palma abierta y `OC_SAVES` en una carpeta vacía, cambia de ciudad y sigue en la otra |
| `OC_BENCH=1` | Escenario `interiores` del [benchmark](BENCHMARK.md): mide una parcela piloto. Solo en ciudades con parcelas |
| `OC_BENCH=tour` con `OC_BENCH_TOUR="x,y,z;lx,ly,lz\|…"` y `OC_BENCH_SECS=12` | Escenario `ciudad` del [benchmark](BENCHMARK.md): recorrido fijo de cámara por la ciudad entera, durante esos segundos. Las paradas salen de `tools/comparar/vistas.json` |
| `OC_BENCH_JSON=<ruta>`, `OC_BENCH_TAG=<nombre>`, `OC_BENCH_RES=1920x1080` | Cómo escribe el [benchmark](BENCHMARK.md): dónde van sus números, la etiqueta de la corrida y la resolución |
| `OC_ROCKETBOX_BENCH=30` | Escenario `multitud` del [benchmark](BENCHMARK.md): 30 peatones animados en rejilla |

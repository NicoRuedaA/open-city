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
| `cargo test --workspace` | 24 tests superados |
| `cargo run -p city_app` | Ventana «Open City» en la Plaça d'Espanya (distrito 1); piloto antiguo con `OC_START="32,14"` |
| `claude mcp list` | `blender` conectado |

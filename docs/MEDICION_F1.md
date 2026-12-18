# Medición del criterio de rendimiento de la Fase 1

## Índice
1. Criterio
2. Equipo y condiciones
3. Procedimiento
4. Qué hace el modo de medición
5. Resultados
6. Referencias

## 1. Criterio
Documento 06 §5: entrar en el edificio piloto sin pantalla de carga con el 99 % de los fotogramas ≤ 16,7 ms (p99) y ningún fotograma > 33,3 ms, en la plataforma de referencia (documento 06 §6.1) a 1920 × 1080. La medición a 2560 × 1440 es solo informativa.

## 2. Equipo y condiciones
| Elemento | Valor |
| :--- | :--- |
| GPU | NVIDIA GeForce RTX 4060 (8 GB) |
| Resolución | 1920 × 1080 (criterio); 2560 × 1440 (informativa) |
| Compilación | `--release` |
| Sincronía vertical | Desactivada (`PresentMode::AutoNoVsync`), para medir el coste real |
| Ventana | Fija, no redimensionable, escala 1,0 (píxeles físicos = resolución pedida) |
| Otras aplicaciones | Cerradas; equipo conectado a la red eléctrica; controlador NVIDIA actualizado |

## 3. Procedimiento
Requisito: entorno instalado según `docs/ENTORNO_DESARROLLO.md`.

Windows 11 (PowerShell):
```
cd open-city
git pull
$env:OC_BENCH="1"; cargo run --release -p city_app
$env:OC_BENCH_RES="2560x1440"; cargo run --release -p city_app
```
Omarchy:
```
cd open-city && git pull
OC_BENCH=1 cargo run --release -p city_app
OC_BENCH=1 OC_BENCH_RES=2560x1440 cargo run --release -p city_app
```
No tocar teclado ni ratón durante la ejecución (≈ 15 s; el juego se cierra solo). Repetir 3 veces cada resolución. Enviar los archivos de `bench/`.

## 4. Qué hace el modo de medición
Código: `crates/city_app/src/bench.rs`.
1. Espera a que las 5 capas del piloto estén cargadas y abre la puerta.
2. Calentamiento de 60 fotogramas sin medir.
3. Mide 10 s con la cámara en un recorrido fijo: 2 s en la calle a 28 m de la fachada, 5 s de transición hasta el vestíbulo cruzando la puerta y 3 s dentro.
4. Calcula media, p50, p99 (rango más cercano) y máximo, y escribe `bench/f1_<ancho>x<alto>_<fecha>.csv` (tiempo de cada fotograma) y `.txt` (resumen con GPU, sistema y resultado CUMPLE / NO CUMPLE).

## 5. Resultados
| Fecha | Sistema | Resolución | p99 (ms) | Máx. (ms) | Resultado |
| :--- | :--- | :--- | ---: | ---: | :--- |
| — | — | — | — | — | Pendiente de ejecución en el equipo con RTX 4060 |

## 6. Referencias
- Documento 06 §5 y §6.1.
- Bevy 0.20.1, `bevy_window::PresentMode::AutoNoVsync`: https://docs.rs/bevy_window/0.20.1/bevy_window/enum.PresentMode.html

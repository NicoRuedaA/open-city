# Benchmark del motor

`tools/benchmark.py` mide cuánto cuesta mover el juego en un ordenador y avisa cuando un cambio lo empeora. Funciona igual en Windows, Linux y macOS, y solo necesita Python 3.

## Correrlo

```bash
python3 tools/benchmark.py            # compila si hace falta, mide y escribe bench/
python3 tools/benchmark.py --rapido   # lo mismo, pero solo calidad alta y 8 s por recorrido
```

Compila el juego si no existe (`cargo build --release -p city_app`) y arranca una vez cada escenario a cada calidad. Al acabar escribe:

- `bench/eval-<procesador>-<commit>-<fecha>.json`: el informe completo. Es el que se usa para comparar.
- El mismo nombre en `.md`: para leerlo con calma.
- `bench/runs/`: el JSON crudo de cada corrida.
- En pantalla, una tarjeta Markdown lista para copiar y pegar en Discord.

Opciones habituales:

| Opción | Qué hace |
| :--- | :--- |
| `--ciudad murcia` | Mide esa ciudad (por defecto, `palma`) |
| `--calidades alta` | Solo esas calidades (por defecto, las tres) |
| `--escenarios ciudad,multitud` | Solo esos escenarios (por defecto, los tres) |
| `--segundos 20` | Duración de cada recorrido (por defecto, 12) |
| `--res 2560x1440` | Resolución de la medida (por defecto, `1920x1080`) |
| `--gpu-passes` | Mide también cada pasada de la GPU |
| `--salida carpeta` | Dónde escribir el informe (por defecto, `bench/`) |
| `--bin <ruta>` | Dónde está el juego, si no es el de `target/release/` |
| `--timeout 180` | Segundos antes de cortar una corrida |

Sin subcomando, corre `correr`. Los otros dos subcomandos están abajo.

## Los escenarios

| Escenario | Qué hace |
| :--- | :--- |
| `interiores` | Mide una parcela con interior. Hace falta que la ciudad tenga parcelas (`ciudades/<ciudad>/parcels/`) |
| `ciudad` | Recorrido fijo de cámara por la ciudad entera, con tráfico y gente. Las paradas salen de `tools/comparar/vistas.json`; no hay coordenadas en ningún otro sitio |
| `multitud` | 30 peatones animados en rejilla: el coste de la gente sola |

Si la ciudad no puede con un escenario (sin parcelas, o sin vistas), se salta con un aviso en vez de fallar.

## Qué mide cada número

| Número | Qué es | Para qué sirve |
| :--- | :--- | :--- |
| **FPS medio** | La media de fotogramas por segundo | La sensación general |
| **1 % low** | Los FPS del 1 % de fotogramas más lentos | Los tirones: un buen medio con un 1 % low bajo se siente mal |
| **p99 ms** | El 99 % de los fotogramas tarda menos que eso | El fotograma lento de cada cien: para 60 fps tiene que quedar bajo 16,7 ms |
| **Carga** | Segundos hasta poder jugar | Cuánto se espera al abrir |
| **Veredicto** | `bien` o `mal` | El motor lo dicta: si la corrida pasa los 60 fps |

El objetivo es 60 FPS: p99 por debajo de 16,7 ms y ningún fotograma por encima de 33,3 ms. La plataforma de referencia es la RTX 4060 del PC ([ENTORNO_DESARROLLO.md](ENTORNO_DESARROLLO.md#1-equipos)).

## Pegar los resultados en Discord

Al acabar, la herramienta imprime una tarjeta como esta. Se copia tal cual. Del ordenador solo dice el hardware; su nombre no sale ni en la tarjeta ni en los informes, porque puede ser el de una persona.

```
**Open City · benchmark** · `4111ddd8`
NVIDIA GeForce RTX 4060 (Vulkan) · AMD Ryzen 5 7600X 6-Core Processor · 30 GB RAM · palma · 1920x1080

| escenario | calidad | FPS | 1 % low | p99 ms | carga s | veredicto |
| --- | --- | --- | --- | --- | --- | --- |
| interiores | alta | 158.5 | 119.8 | 7.6 | 4.2 | bien |
| ciudad | alta | 105.0 | 57.5 | 15.0 | 13.1 | bien |
| multitud | alta | 114.6 | 63.9 | 14.6 | 2.1 | bien |
```

## Comparar dos commits (A/B)

Para saber si un cambio empeoró algo: se mide en el commit de antes, se mide en el de después y se enfrentan los dos informes.

```bash
git checkout <antes>    && python3 tools/benchmark.py
git checkout <después>  && python3 tools/benchmark.py
python3 tools/benchmark.py comparar bench/eval-…-antes.json bench/eval-…-después.json
```

Empareja por escenario, ciudad y calidad, y dictamina cada fila:

| Estado | Cuándo |
| :--- | :--- |
| `MEJORA` | Algo mejoró más del umbral |
| `IGUAL` | Todo dentro de lo tolerado |
| `AVISO` | Empeoró, pero menos del umbral |
| `REGRESIÓN` | Algo empeoró más del umbral |

El umbral es del 5 % por defecto: `--umbral-fps` para el FPS medio y el 1 % low, `--umbral-p99` para el p99. Sale con código `0` si no hay regresiones y `2` si hay alguna, así que sirve para automatizarlo en CI. Con `--formato json` escribe el veredicto a máquina.

## Tabla de varios ordenadores

```bash
python3 tools/benchmark.py tabla bench/eval-*.json                  # todos los informes
python3 tools/benchmark.py tabla bench/eval-*.json --calidad alta    # solo alta, ordenada por FPS
```

Una fila por ordenador y corrida: GPU, CPU, SO, resolución, FPS medio, 1 % low, p99 y carga. Con `--calidad`, se queda solo con esa calidad y ordena por FPS.

## Detalles para quien programe

- La herramienta solo usa la biblioteca estándar de Python 3.10+.
- Cada corrida arranca el juego con las variables `OC_BENCH…` de [ENTORNO_DESARROLLO.md](ENTORNO_DESARROLLO.md#8-partidas-ajustes-y-variables) y limpia las `OC_*` previas, como `tools/comparar/comparar.py`.
- El juego escribe un JSON por corrida en `OC_BENCH_JSON` (`schema_version: 1`): `scenario`, `city`, `quality`, `resolution`, `load_ms`, `warmup_frames`, `duration_s`, `gpu`, `system` y `stats` (`frames`, `fps_mean`, `fps_1pct_low`, `fps_01pct_low`, `mean_ms`, `p50_ms`, `p95_ms`, `p99_ms`, `max_ms`, `over_16_7ms`, `over_33_3ms`, `passes_60fps`); con `OC_PERF_GPU=1`, además `gpu_passes_ms`. Si cambia algo de eso, cambia el `schema_version`.
- Las pruebas de la herramienta están en `tools/tests/test_benchmark.py`: `python3 -m unittest discover -s tools/tests -v`.

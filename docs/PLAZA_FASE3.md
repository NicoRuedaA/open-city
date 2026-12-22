# Plaza realista, fase 3: fachadas

Fase 3 de [PLAN_PLAZA_REALISTA.md](PLAN_PLAZA_REALISTA.md): miradores, balcones, persianas,
cornisas y bajos comerciales en todos los frentes que dan a la plaza.

## Fotos consultadas

Todas de Wikimedia Commons. Solo se han mirado; ninguna se copia ni se distribuye.

| Foto | Para qué |
| :--- | :--- |
| Arxiduc, Palma, Illes Balears, Spain - panoramio (25) | Esquina curva: galería seguida de ventanales, balaustrada y toldo corrido |
| PALMA de MALLORCA (AB) 009 | Torre oscura: franja ciega, rejilla clara y lamas verticales; bloque de terrazas al lado |
| PALMA de MALLORCA (AB) 010 y Mercat (17) | Balcones de forja, persianas mallorquinas y miradores de obra |

Los demás edificios no tienen foto libre. Llevan un estilo creíble de Palma, **no una copia** del
real. La huella y las plantas siguen siendo las del Catastro.

## Qué ha cambiado

| Zona | Antes | Ahora |
| :--- | :--- | :--- |
| Edificios del Catastro (14 parcelas) | Muro liso con ventanas; solo una fachada de muestra | Tres estilos: miradores, balcones y bloque moderno con terrazas; cinco colores |
| Bajos | Paneles sueltos plantados delante de los edificios | Tiendas en el propio edificio: escaparate, puerta, toldo y rótulo |
| Bloques de relleno | Cajas con ventanas solo por el sur | Fachada en las cuatro caras; se rompen las que se pisan desde la plaza |
| Edificio curvo | Cajas con balcones simples | Galería de ventanales en curva y tiendas debajo |
| Torre | Bloque negro liso | Muro de cristal que refleja el cielo, lamas, rejilla y bloque de terrazas |
| Hostal Términus | Revestimiento que quedaba en pie al caer el edificio | La fachada es del edificio y cae con él; rótulo sobre la cornisa |
| Pabellones e Intermodal | Paños oscuros | Escaparates con marco y puerta |
| Rótulos | Letra de píxeles | Letra Noto, con nombres genéricos de comercio y sin marcas |

## Cómo está hecho

- El dibujo de cada fachada se elige en el `manifest.toml` de la parcela:
  `facade = { style = "balcones", tone = "ocre", edges = [0, 3] }`. Estilos: `palma`, `balcones` y
  `moderna`. Colores: `sillar`, `crema`, `ocre`, `rosa` y `blanco`. En `edges` van las paredes con
  todo el relieve; el resto del edificio usa el mismo dibujo, más ligero.
- Los edificios que no son parcela usan las mismas piezas (`crates/city_render/src/plaza/facades.rs`).
- Cada paño de esas fachadas se apoya en el de abajo. Al volar una tienda, lo de encima se despega
  y se hace pedazos al caer.
- Los rótulos los dibuja `tools/materials/import_polyhaven.py rotulos`.

## Comprobado (2026-12-22)

| Prueba | Cómo se repite | Resultado |
| :--- | :--- | :--- |
| Rodear el monumento | `OC_PRUEBA=paseo` | Llega a los 17 puntos |
| Andar por las calles | `OC_PRUEBA=paseo OC_PRUEBA_CALLES=1` | Llega a los 18 puntos |
| Derribar un edificio del Catastro | `OC_PRUEBA=derrumbe OC_PRUEBA_FACHADA=1` | Caen 395 de 726 piezas, con miradores y persianas |
| Romper un bloque de relleno | `OC_PRUEBA=explosion OC_PRUEBA_CLASES=Facade,Bench` | Cae la columna entera y deja escombros |
| Pasar bajo toldos y balcones | Test `people_walk_under_awning_and_balconies` | Nada sobresale por debajo de 2,3 m |
| Tests | `cargo test --release --workspace` | 180 pasan y 11 fallan: los mismos 11 de antes |

`reload_with_saved_collapses_spawns_no_debris` falló una vez con todas las pruebas a la vez y pasó
las cinco repeticiones por separado y la siguiente pasada completa. Parece un choque de tiempos al
cargar; la causa está sin confirmar.

### Fluidez

RTX 4060, `OC_PRUEBA=1` en 4K (`OC_BENCH_RES=3840x2160`), pasadas alternadas de cada versión, con
el equipo retransmitiendo la pantalla. El antes sale de tres pasadas y el ahora, de dos.

| Escena en 4K | Antes | Ahora |
| :--- | :--- | :--- |
| Plaza intacta | 85,0, 86,9 y 87,5 fps | 78,2 y 78,6 fps |
| Derribo, media | 48,5, 48,7 y 52,1 fps | 54,9 y 57,1 fps |
| Derribo, segundo más lento | 25, 40 y 39 fps | 43 y 40 fps |

Las fachadas cuestan alrededor de un 9 % con la plaza intacta. Se descarta otra pasada del antes, a
10 fps, por una interferencia ajena al juego. Después se ha quitado la sombra de cristales,
carpinterías y rótulos: da 1 fps más, dentro del margen de error.

**Pendiente:** el mínimo del plan (60 fps en el segundo más lento y nada por encima de 33 ms) sigue
sin cumplirse en el derribo, ni antes ni ahora. Falta medirlo sin retransmisión.

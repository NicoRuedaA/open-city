# Murcia: de dónde sale y cómo se rehace

`ciudades/murcia` son cuatro cuadrados de 256 × 256 m a tamaño real:

| Cuadrado | Qué hay |
| :--- | :--- |
| (1, 0) | Catedral, plaza de Belluga, ayuntamiento, Glorieta y avenida junto al Segura |
| (0, 0) | Gran Vía, plaza de las Flores, Martínez Tornel y Puente Viejo |
| (0, −1) | Gran Vía norte, plaza de Julián Romea, Santa Catalina y San Bartolomé |
| (1, −1) | Trapería, Platería, plaza de Santo Domingo, Casino, San Lorenzo y Alejandro Séiquer |

El borde corta tres edificios: del teatro Romea queda dentro el 30 % de la planta, de la iglesia de Santo Domingo el 47 % y de San Lorenzo el 54 %.

## Fuentes
| Qué | De dónde |
| :--- | :--- |
| Casas, Catedral, Palacio, edificio Moneo, toldos, cruz, fuentes, puentes y estatua del cardenal | [murcia3d](https://github.com/mazarzycki/murcia3d), de mazarzycki, con su permiso (versión `8fda0c2`). Las plantas son del Catastro |
| Bandera y globo de la Glorieta; embarcadero, barcas y sardina; interior de la Catedral y la casa | murcia3d también. Sus medidas salen de la foto aérea |
| Iglesias de San Bartolomé y San Lorenzo | [murcia-3d](https://github.com/Fedeparg/murcia-3d), de Fedeparg (Unlicense), en `.glb` exportados por su autor |
| Planta, pisos y año de las nueve casas en las que se entra | Catastro INSPIRE BU (D. G. del Catastro, CC BY 4.0). El interior y la fachada los inventa el juego |
| Calles, aceras, dibujo del suelo, río y sitio de los árboles | Trazados sobre la foto aérea oficial (PNOA, CC-BY 4.0 scne.es). La foto no se guarda aquí; `pnoa.py` la baja |
| Alto de las casas | Medido con láser: MDSnE 2,5 m (IGN, CC-BY 4.0 scne.es), en las 81 en las que no cuadraba con las plantas del Catastro |
| Altura del suelo | Modelo Digital del Terreno de 5 m (MDT05, IGN, CC-BY 4.0 scne.es) |
| Nombres de las calles | CartoCiudad (CC-BY 4.0 scne.es) |
| Piedra, ladrillo, teja y revoco | Fotos de Poly Haven (CC0), las que ya usa murcia3d |

**Esta versión no lleva nada de OpenStreetMap.** No es una fuente prohibida: se admite desde el 2026-12-28 y se deja para una segunda versión más detallada, que tendrá que publicarse con la licencia ODbL. murcia3d saca de ahí sus calles, comercios, árboles y arriates; `exporta.ts` los tira nada más abrir la ciudad. Los nombres de las tiendas son inventados.

## Medidas
murcia3d mide desde lon −1,1285, lat 37,9838, con x al este y z al sur. Para pasar al juego: `x + 434`, `z + 120`.

## El terreno
`suelo.py` escribe `relief.toml` con `../santander/relieve.py`, la misma cuenta que usa Santander. La altura 0 son 42 m sobre el mar. El centro es casi llano: de −1,9 m en Alejandro Séiquer a +2,5 m en Martínez Tornel, con una cuesta típica del 0,7 % y una máxima del 5,7 %.

- El modelo del IGN viene casi redondeado al metro, así que se busca la superficie más suave que cabe en ese redondeo. Se quitan los fosos sueltos y, sobre el río, el suelo es el que hay entre una orilla y la otra: por ahí pasa el tablero del Puente Viejo.
- Quedan a nivel las nueve casas en las que se entra, la Catedral, las dos iglesias, las fuentes, el ático y el embarcadero (`flats`).
- El agua va 3,2 m por debajo del embarcadero, para que su escalera se pueda subir. El río de verdad queda unos 6 m por debajo de la calle.
- `levanta.py` sube los modelos, que murcia3d hace sobre un suelo llano: cada punto sube lo que el suelo de debajo. Los muros se entierran 15 cm.
- `catedral.py` corrige la Catedral, que `levanta.py` deja con las alturas de murcia3d: baja las naves y el crucero unos 3 m, sube 3 m la capilla de los Vélez y cambia la cúpula redonda de detrás de la fachada (26 m) por el tambor octogonal de verdad (33 m). La torre y la fachada no se tocan. Las alturas se midieron con `reconstructor/` sobre el modelo de edificios del IGN.

## Rehacer la ciudad
Hacen falta Node, Chromium, `playwright-core` instalado en la carpeta desde la que se lanza, KTX-Software (`OC_KTX_BIN`), ffmpeg con las letras Noto, y Python con shapely, pyproj, httpx, lxml, pillow, numpy y scipy. `$M` es la copia de murcia3d, `$S` una carpeta de salida y `$C`, `ciudades/murcia`.

1. Montar la ciudad real de murcia3d, como dice su README (`mapbuilder/build_city.py build`). Sin eso sale su ciudad de muestra. Antes, `python3 alturas.py $M/data/raw/heights.json.gz $S/plantas.json $S/laser medidas.json.gz` y poner `medidas.json.gz` en lugar del original, para que las casas tengan el alto medido; `casas.py` sigue usando el original.
2. Copiar `exporta.ts` en `$M/game/src/`, dejar a la vista el interior de la Catedral con `sed -i 's/^function cathedral(b/export &/' $M/game/src/interiors.ts` y crear `$M/game/exporta.html`:
   ```html
   <!doctype html><meta charset="utf-8">
   <script type="module">import '/src/style.css'; import { run } from '/src/exporta.ts'; window.run = run; window.ready = true</script>
   ```
3. `node corre.mjs $M/game $S` saca los `.glb`, las imágenes, `plantas.json` y `salas.json`.
4. `python3 casas.py $M/data/raw/heights.json.gz $S/plantas.json $S/monumentos.json $C $M/game/public/quitar.json` hace las nueve casas y apunta en `quitar.json` las que el paso 3 no tiene que dibujar. Si `quitar.json` cambia, hay que repetir el paso 3. `monumentos.json` viene con los `.glb` de Fedeparg. Para cambiar una casa se edita su lista, `HOUSES`: tiene que caber en 32 × 32 m sin pisar los módulos 0 y 8 del distrito, no pasar de 512 piezas (unos 1.250 m² construidos), dar a sitio libre por el lado de `facing` y tener dentro un tramo recto de 8,3 × 1,2 m para la escalera.
5. Pasar las imágenes: `python3 texturas.py $S/tex $C/models/tex`.
6. `python3 rotulos.py $S/rotulos` y `python3 texturas.py $S/rotulos $C/signs`: los letreros en castellano de las casas en las que se entra.
7. En este orden: `traza.py $S/plantas.json $C` (calles, suelos, paseos y mobiliario de los tres cuadrados nuevos), `suelo.py $S/mdt05.asc $S/monumentos.json $C` (el terreno; el `.asc` es el recorte del MDT05 en EPSG:25830, del servicio WCS del IGN), `levanta.py $S $C` (copia los `.glb` a `$C/models/` ya apoyados en él), `catedral.py $C` (pide shapely 2.1), `choques.py $S/plantas.json $S/salas.json $C $S/monumentos.json` (paredes e iglesias), `piezas.py $S/salas.json $C/scenery/d1_0.toml` (Glorieta, embarcadero y salas) y `mapa.py $S/plantas.json $C` (minimapa).

En `scenery/`, cada programa cambia solo lo que va entre sus marcas (`traza`, `choques`, `modelos`, `piezas`). `streets/` y `crowd/` de los cuadrados nuevos los escribe `traza.py` enteros: lo que se toque a mano ahí se pierde. `city.toml` y las calles del cuadrado (1, 0) se editan a mano.

La nave de la Catedral está 200 m por encima de la de verdad, porque dentro de la planta real no cabe; la casa es un ático de verdad, en (292, 116).

## Comprobar
- `cargo run -p city_tools -- validate murcia`
- `OC_CIUDAD=murcia OC_PRUEBA=cuestas ./target/release/open-city`: sube y baja la calle más empinada a pie y en coche, y mide si algo flota o se hunde.
- `cargo test -p city_app --test murcia_andando`: se anda por el embarcadero, el río, las salas y el Puente Viejo, y la puerta de cada casa da a sitio libre.
- `cargo test -p city_sim drawn`: los coches circulan sin chocar y llegan a todos los carriles.
- `cargo test -p city_stream --test f3_pednav murcia`: desde la calle se entra en cada casa y se sube a la primera planta.
- `cargo test -p city_stream --test fase4_derrumbe`: las casas se rompen y caen como deben.

## Lo que falta
- Las casas del fondo, fuera de los cuatro cuadrados, siguen sobre una llanura: el terreno baja hasta ella en los 64 m de alrededor.
- Solo se rompen las nueve casas, y en ellas se pisan la planta baja y la primera: el generador de casas importadas hace una sola escalera. En la Catedral y en el ático no hay gente, y la cama, la ducha y el espejo son de adorno.
- Por el Puente Viejo y la pasarela Miguel Caballero no pasan coches.
- Las calles con coches son de dos sentidos, porque el juego no sabe hacerlas de uno.
- Fuera de los cuadrados hay unas manzanas reales de fondo y, más lejos, las casas de relleno del juego.

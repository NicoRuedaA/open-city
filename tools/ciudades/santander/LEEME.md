# Santander: de dónde sale y cómo se rehace

`ciudades/santander` es el centro de Santander a tamaño real: 768 × 256 m más el muelle del Centro Botín para andar y conducir, y toda la ciudad y la bahía alrededor, de fondo.

| Qué | De dónde |
| :--- | :--- |
| Calles, edificios, costa, árboles y alturas | [vuela-santander-mapas](https://github.com/diegoctal/vuela-santander-mapas) (versión `63bdc05`), con datos de OpenStreetMap (ODbL) |
| Alto de las casas | Medido con láser: MDSnE 2,5 m del IGN (CC-BY 4.0 scne.es). `alturas.py` lo apunta en `alturas.json`. De 13.509 casas salen 9.045; las demás siguen con la estimación del mapa, por número de plantas |
| Cuestas y montes | El mismo proyecto, a partir de MDT05 y MDT25 (CC-BY 4.0 scne.es) |
| Cuestas junto a la Catedral | MDT05 del IGN, un punto cada 5 m (CC-BY 4.0 scne.es). El recorte está en `catedral_mdt05.json` |
| Glorieta, Paseo de Pereda al este de ella, muros y escaleras de la Catedral y rampas del túnel, en planta | Medidos en la ortofoto PNOA (CC-BY 4.0 scne.es) |
| Túnel de Antonio López | OpenStreetMap y la nota de la Fundación Botín del 21-06-2014: 219 m cubiertos, rampas de 87 y 66 m, 17,50 m entre muros y 5 m de altura libre. Las alturas se calculan con esas medidas y el suelo del MDT05; el grueso del techo, 0,9 m, es una estimación |
| Monumentos | El mismo proyecto (CC BY 4.0). `genera.py` les quita los rótulos de empresas (`BRANDS`) |
| Fachadas, tejados y césped | Propios: `texturas.py` y `assets/materials/propios` |
| Interiores de las casas | Inventados: el mapa no dice cómo son |

Las licencias y el texto que hay que citar están en `ciudades/santander/LEEME.md`.

## Rehacerlo
```bash
git clone https://github.com/diegoctal/vuela-santander-mapas $M
uv venv $V && uv pip install --python $V/bin/python numpy scipy shapely pyproj tifffile imagecodecs mapbox_earcut contourpy etcpak zstandard pillow
$V/bin/python -I tools/ciudades/santander/genera.py $M ciudades/santander
$V/bin/python tools/ciudades/comprime.py ciudades/santander
cargo run -p city_tools -- validate santander
```
Tarda alrededor de un minuto y siempre sale igual.

| Archivo | Qué hace |
| :--- | :--- |
| `genera.py` | Todo: calles, casas, monumentos, paredes que paran, jardines, fondo y minimapa |
| `trazado/d*.toml` | Calles con tráfico, seguidas a mano sobre el mapa. `genera.py` les añade aceras y asfalto |
| `alturas.py` | Mide el alto de las casas. Solo hace falta repetirlo si cambia el mapa |
| `relieve.py` | El suelo con cuestas por el que se anda y se conduce |
| `catedral.py` | Lo que rodea la Catedral: la calle Somorrostro, la plaza alta, la escalinata, las gradas y los muros. También abre el paso bajo la torre |
| `interiores.py` | Las casas en las que se entra: la puerta, la tienda, la escalera y el piso |
| `texturas.py` | Pinta las fachadas |
| `../glb.py` | Escribe los modelos; lo usan también otras ciudades |

**No se edita a mano** nada de `streets/`, `scenery/`, `models/`, `relief.toml`, `rooms.toml` ni `mapa.png`: se pierde al regenerar. **A mano van** `city.toml`, `crowd/` y `ciudades/santander/LEEME.md`. Si cambian árboles o paredes, conviene repasar los paseos de `crowd/`.

## Medidas
- El mapa viene en longitud y latitud. Se pasa a metros (UTM 30N) desde lon −3,80, lat 43,465, y en el juego es `x + 848`, `z − 256`.
- La cota 0 del juego son 4,1 m sobre el mar, la altura del Paseo de Pereda. El agua está a −3,6.
- El centro tiene sus cuestas de verdad. `relief.toml` es una cuadrícula de 2 m sacada del relieve real, con tres retoques para que se pueda conducir:
  - Cada calle es llana de acera a acera.
  - Las calles con tráfico suben como mucho un 14 % (`STEEPEST` en `genera.py`).
  - Alrededor de cada monumento el suelo está a la altura que trae su modelo. La Catedral, no: tiene el terreno real.
- El relieve general tiene un punto cada 21 m: escalones, muros y escaleras más pequeños no salen. Junto a la Catedral sí, porque ahí se usa el de 5 m y se ponen a mano en `catedral.py`.
- En una casa en cuesta, las ventanas van a la misma altura en toda la fachada y cada escaparate arranca de su trozo de acera.

## Casas en las que se entra
Se entra en 67 de las 135 casas del centro, y 65 tienen además el piso de encima. `interiores.py` busca, en cada casa, un escaparate con la acera llana delante y sitio detrás para la tienda.

- **Por fuera no cambia nada.** De la fachada solo se quita la hoja de una puerta de cristal que ya estaba pintada. Todos los demás triángulos son los mismos.
- Las ventanas de dentro están donde las pintadas por fuera, y por ellas se ve la calle.
- Paredes, suelos y techos van en la malla de la casa y se ven siempre. Los muebles y la escalera (`models/interiores_d*.glb`), a menos de 40 m.
- Hay cuatro tiendas (librería, café, ultramarinos y ropa) y un piso con cocina, cama y sofá, con los muebles repartidos al azar, siempre igual en cada casa.

## Fotogramas
Medidos el 28-12-2026 a 1920 × 1080 sin sincronía vertical, con una NVIDIA GeForce RTX 4060, sin nada más compilando. Son los de los últimos 16 segundos de cada sitio.

| Sitio | Mínimo | Mediana | Máximo |
| :--- | ---: | ---: | ---: |
| Muelle | 102 | 105 | 107 |
| Paseo de Pereda | 99 | 102 | 104 |
| Plaza del Ayuntamiento | 94 | 104 | 106 |
| Calle con más casas abiertas (10 a menos de 40 m), con las casas cerradas | 82 | 100 | 102 |
| La misma, con las casas abiertas | 98 | 100 | 100 |
| Dentro de una de esas casas | 101 | 104 | 105 |

## Lo que falta
- No se entra en las otras 68 casas: no tienen escaparate a la calle, la acera está en cuesta delante de la puerta o no cabe la tienda. En las que sí, solo se sube al primer piso.
- Las casas no se rompen, y la gente de la calle no entra en ellas. La policía sí: pasa por la puerta y la escalera, pero puede atravesar un mueble.
- Por la calle, los agentes a pie van en línea recta y atraviesan los edificios que haya en medio. Es así en todos los distritos de calles a mano. Los pretiles del túnel sí los rodean.
- No hay ninguna medida de lo hondo que va el túnel: los −6,0 m están calculados con su altura libre y un techo estimado.
- La mediana del Paseo de Pereda se corta 30 m antes que la de verdad, porque ahí acaba la zona jugable, y su franja de aparcamiento no tiene coches.

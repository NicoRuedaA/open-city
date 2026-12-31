# Vilafranca de Bonany: de dónde sale y cómo se rehace

`ciudades/vilafranca_de_bonany` es el término municipal de Vilafranca de Bonany, en el llano de Mallorca, a tamaño real y con sus cuestas: el pueblo de calles rectas, la iglesia con su cúpula, la plaza de las palmeras, el Molí Nou, las casas de Sant Martí y el campo. Las calles, las casas, los árboles y el color de cada finca salen de datos oficiales. Los monumentos llevan modelo propio.

```bash
python3 tools/ciudades/municipio/rehaz.py vilafranca_de_bonany --hilos 6
cargo comprobar vilafranca_de_bonany
```

Tarda unos dos minutos con los datos ya bajados. Los archivos son como los de Sant Joan: qué es cada uno está en [su ficha](../sant_joan/LEEME.md). Las plantas se sacan con `python -I tools/ciudades/plantas.py vilafranca_de_bonany`.

A mano solo van `city.toml`, `streets/`, `crowd/` y `territorio/municipio.toml`. **`scenery/` no**: lo escribe `monumentos.py`.

## Cómo se colocan los datos
- Coordenadas ETRS89 / UTM 31N (EPSG:25831), sin girar: el norte del juego es el norte de verdad.
- El punto 507470 E, 4379808 N, junto a la iglesia, cae en (128, 128) del juego. O sea: `x = E − 507342` y `z = 4379936 − N`.

## Los modelos

| Sitio | Referencia catastral | Medido | Visto en fotos | A ojo |
| :--- | :--- | :--- | :--- | :--- |
| Iglesia de Santa Bàrbara, su escalinata y su jardín | 7500925ED0870S | Planta, escalera y alto de la nave; molduras, portal, torre y cúpula, cuadrando dos fotos con la planta | Rosetones y cupulitas | La pared del norte y el fondo del jardín |
| Plaza de las palmeras y el edificio de la esquina | 7600410ED0870S | Planta y altos; fuente, pérgola, arriate y palmeras, en la foto aérea | La fachada del norte | La de levante y las traseras |
| Molí Nou | 7698430ED0779N | Planta, radio de la torre y alto de las casas | Torre, base y portón | Alto de la torre |
| Casas de Sant Martí | 07065A00500345 | Planta y altos; tejados, terrados y patios, en la foto aérea | — | **Todas las fachadas** |
| Cementerio | 7597402ED0779N | Tapias, capilla, paseos y nichos, en la foto aérea | — | Las tumbas, sin nombres, y la capilla |
| Polideportivo y parque | — | Campo, pistas, cubiertas y parque, en la foto aérea; alto de las naves | — | Paredes, grada, bar y juegos |
| Pou de Viguet | — | El sitio | Una foto | Todas sus medidas |

Las plantas son del Catastro. Las alturas, del láser del IGN o de las fotos, según lo que dice cada programa. Los colores van a ojo. Las tiendas son inventadas.

## Fotos que se miraron
Ninguna está en el proyecto, ni en los modelos ni en las texturas. Son de Wikimedia Commons, y sus autores están en la [ficha de Sant Joan](../sant_joan/LEEME.md#fotos-y-textos-que-se-miraron).

# Montuïri: de dónde sale y cómo se rehace

`ciudades/montuiri` es el término municipal de Montuïri, en el centro de Mallorca, a tamaño real y con sus cuestas: el pueblo en su cerro, el polideportivo, Son Fornés, la ermita del Puig de Sant Miquel y el campo. Las calles, las casas, los árboles y el color de cada finca salen de datos oficiales. Los monumentos llevan modelo propio.

```bash
python3 tools/ciudades/municipio/rehaz.py montuiri --hilos 6
cargo comprobar montuiri
```

Tarda unos tres minutos con los datos ya bajados.

| Archivo | Qué es |
| :--- | :--- |
| [`../municipio`](../municipio/LEEME.md) | Los programas que hacen el municipio, comunes a todas las ciudades, con sus fuentes |
| [`../obra.py`](../obra.py), [`../calle.py`](../calle.py), [`../piedra.py`](../piedra.py), [`../deporte.py`](../deporte.py), [`../molino.py`](../molino.py), [`../nichos.py`](../nichos.py), [`../escena.py`](../escena.py), [`../plantas.py`](../plantas.py) | Piezas comunes: muros y tejados, faroles y verjas, paredes en seco y roca, pistas, molinos, cementerios, lo que se pone en las plazas, y las plantas del Catastro |
| `datos.toml` | Los números de Montuïri: código del Catastro, casco antiguo, calles de piedra, explanadas con su altura y edificios con modelo |
| `zonas/sitios.toml` | Dónde va cada modelo y hacia dónde mira. Si cambia: `python -I tools/ciudades/plantas.py montuiri`, que escribe `zonas/plantas.json` |
| `monumentos.py` | Hace todos los modelos y escribe `models/` y `scenery/`. Lo llama `rehaz.py`. Tarda menos de un minuto |
| Los demás `.py` | Un modelo o dos cada uno. Al principio dicen qué está medido, qué se vio en fotos y qué va a ojo |
| `planta.py` | La cuesta de cada sitio |

A mano solo van `city.toml`, `streets/`, `crowd/` y `territorio/municipio.toml`. **`scenery/` no**: lo escribe `monumentos.py`.

## Cómo se colocan los datos
- Coordenadas ETRS89 / UTM 31N (EPSG:25831), sin girar: el norte del juego es el norte de verdad.
- El punto 498430 E, 4379766 N, el centro de la parroquia, cae en (128, 128) del juego. O sea: `x = E − 498302` y `z = 4379894 − N`.
- El pie del muro de la plaça Major está a 165,5 m sobre el mar. Es la altura 0 de la iglesia, la rectoría y las casas de la plaza.

## Los modelos

| Sitio | Referencia catastral | Medido | Visto en fotos | A ojo |
| :--- | :--- | :--- | :--- | :--- |
| Iglesia de Sant Bartomeu, su terraza y es Graons | 8500006DD9880S | Planta; alturas, huecos y peldaños, cuadrando cuatro fotos con la planta | Portadas, relojes, busto y torre | El costado del norte |
| Ajuntament y su placeta | 8600701DD9880S | Planta; placeta y árboles, en la foto aérea | Porche, balcón y colores | Las otras tres fachadas |
| Plaça Major, números 2, 4, 6 y 7 | 8699801, 8699818, 8699817 y 8699809DD9789N | Plantas | Las fachadas, menos parte de la 7 | Patios y traseras |
| Rectoría y la casa de al lado | 8500007 y 8500008DD9880S | Plantas, alturas y una fachada | Portón, piedra y tejados | Las fachadas a la calle |
| Ca Dona Maria Ferrando | 8702703DD9880S | Planta, alturas y la fachada del jardín | Tribuna, alero y ventanas | Las otras tres fachadas |
| Molinos del Molinar y d'en Gospet | 8598017, 8597035, 8597037, 8595305DD9789N, 07038A00100034 y 07038A00500059 | Plantas, radios y alturas | Can Nofre y su patio | Las casas de los demás |
| Can Ferrando, con su plaza | 8595303DD9789N | Torre, plaza y edificio | Capucha, celosía y hormigón | Altura del edificio nuevo |
| Molí des Fraret y torre del des Velar | No constan | Plantas y paredes, en la foto aérea | Las fachadas a la explanada | Las de detrás |
| Son Fornés | No consta | Talaiots y paredes, en la foto aérea | Piedras, alturas, columnas | Qué piedra va en cada sitio |
| Ermita de la Bona Pau | 07038A01000383 y 384 | Plantas, tejados y cuesta | Fachada y un costado | Alturas y huecos del convento |
| Cementerio | — | Tapias, paseos e hileras, en la foto aérea | Las tumbas y capillas | Cada lápida, sin nombres |
| Polideportivo | No consta | Todo lo que se ve desde arriba; alturas, por su sombra | El pabellón | Gradas, vestuarios y bar |
| Escaleras de la Penya, y la cruz de la plaça des Pou des Dau | — | El hueco, el desnivel y la placeta | Tramos, muros y cruz | Los peldaños |

Las plantas son del Catastro. Las alturas, del láser del IGN, de las fotos o de las sombras, según lo que dice cada programa. Los colores van a ojo. Los rótulos y las tiendas son inventados.

## Fotos y textos que se miraron
No hay ninguna foto en el proyecto, ni en los modelos ni en las texturas.

- **Wikimedia Commons** (CC BY-SA, CC BY o dominio público): fotos de Malopez 21, Christian Michelides, GMA, Josepaguilo3, Josepgomilap, Chixoy, Rafael Ortega Díaz, Olaf Meister, RafelJuan, Jürgen Schneider, Manfred Boelke, Introcompreh, Caterina Socías, Joan Gené, Carles Fargas y el Museu Arqueològic de Son Fornés.
- **Ajuntament de Montuïri:** [el núcleo urbano](https://ajmontuiri.net/en/node/2994), [los alrededores](https://ajmontuiri.net/en/node/2996) y [Son Fornés](https://ajmontuiri.net/en/node/2997).
- **Parroquia:** la [declaración del BOE](https://www.boe.es/boe/dias/2001/04/17/pdfs/A14015-14016.pdf) y [Accés Mallorca](https://accesmallorca.com/attractions/churches/sant-bartomeu-montuiri/).
- **Molinos:** [ARCA](https://arcapatrimoni.blogspot.com/2016/12/visita-als-molins-des-fraret-i-can.html) y la [restauración de Can Ferrando](https://www.ultimahora.es/noticias/part-forana/2025/05/19/2390427/molino-can-ferrando-montuiri-estrena-restauracion-sera-visitable.html).
- **Ermita:** [la Bona Pau](https://www.mallorca.com/ca/guia/lugares-de-interes/la-bona-pau).

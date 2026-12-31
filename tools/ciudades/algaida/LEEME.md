# Algaida: de dónde sale y cómo se rehace

`ciudades/algaida` es el término municipal de Algaida, en Mallorca, a tamaño real y con sus cuestas: Algaida, Pina, Randa, el santuario de Cura y el campo. Las calles, las casas y los árboles salen de datos oficiales. Diez sitios llevan modelo propio.

```bash
python3 tools/ciudades/municipio/rehaz.py algaida --hilos 6
cargo comprobar algaida
```

| Archivo | Qué es |
| :--- | :--- |
| [`../municipio`](../municipio/LEEME.md) | Los programas que hacen el municipio, comunes a todas las ciudades, con sus fuentes |
| [`../obra.py`](../obra.py) | Piezas para modelar un edificio (muros con huecos, arcos, tejados, suelos en cuesta), para cualquier ciudad |
| `datos.toml` | Los números de Algaida: código del Catastro, recuadro, cascos antiguos, plazas y edificios con modelo |
| `monumentos.py` | Hace todos los modelos y escribe `models/` y `scenery/`. Tarda medio minuto. Lo llama `rehaz.py` |
| `parroquia.py`, `moli.py`, `castell.py`, `randa.py`, `pina.py`, `cura.py`, `honorat.py`, `cementeri.py`, `cementeri_pina.py`, `canodrom.py`, `placa.py` | Un modelo cada uno. Al principio dicen qué está medido y qué va a ojo |
| [`../molino.py`](../molino.py), [`../nichos.py`](../nichos.py), [`../escena.py`](../escena.py), [`../plantas.py`](../plantas.py) | Lo común a varias ciudades: molinos, cementerios, lo que se pone en las plazas y las plantas del Catastro |
| `planta.py` | Las plantas de los edificios de Algaida, puestas en su eje |
| `zonas/` | Las plantas, y las zonas que mide [`reconstructor`](../../../reconstructor/LEEME.md) |

A mano solo van `city.toml`, `streets/`, `crowd/` y `territorio/municipio.toml`. **`scenery/` no**: lo escribe `monumentos.py`, también los bancos, las mesas y las macetas.

## Cómo se colocan los datos
- Coordenadas ETRS89 / UTM 31N (EPSG:25831), sin girar: el norte del juego es el norte de verdad.
- El punto 490883,67 E, 4378855,51 N, junto a la parroquia, cae en (128, 128) del juego. Pina queda a 5,2 km al nordeste y Cura a 4,5 km al sureste.
- Cascos antiguos: donde al menos la mitad de las casas son de 1950 o antes, según el Catastro. Hay tres, uno por pueblo.

## Los modelos

| Sitio | Referencia catastral | Medido | Visto en fotos o leído | A ojo |
| :--- | :--- | :--- | :--- | :--- |
| Parroquia de Sant Pere i Sant Pau | 0990508DD9709S | Planta; nave, capillas y torre hasta la cornisa | Costado sur, gárgolas, torre y linterna; de la fachada, solo una descripción | Medidas de los adornos de la fachada |
| Molino de viento | 1195931DD9719S | Planta; torre y casas | Cono rojo, seis aspas, portal | |
| Horno de vidrio con forma de castillo | 07004A00500390 | Planta y alturas | Almenas, arcos y galería | |
| Iglesia de Randa | 2754407DD9725S | Planta; nave y arranque de la torre | Reloj, campanas, cúpula | La portada: la tapan los árboles |
| Iglesia de Sant Cosme i Sant Damià, Pina | 3635902DD9833N | Planta; nave y torres | Descripción de la fachada | Medidas de los adornos |
| Santuario de Cura | 07004A02500141 | Planta, alturas y relieve | Iglesia, galerías, hospedería, portal | |
| Ermita de Sant Honorat | 07004A02500255 | Planta (girada 6° para casar con la foto aérea), alturas y relieve | Fachada, patio y huerto | |
| Cementerio de Algaida | 07004A02400076 y 78 | Recinto, bloques de nichos y relieve | | Lápidas, cruces y fachadas |
| Cementerio de Pina | 07004A02100252 | Recinto, bloques y capilla | | Lápidas y fachadas |
| Óvalo abandonado | 07004A02300296 | Pista, naves y sus alturas | | Peralte y fachadas |

Las plantas son del Catastro; las alturas, del láser del IGN (un punto cada 2,5 m); el sitio de los árboles, las palmeras y los setos de estos lugares, de la foto aérea del IGN. Los colores van a ojo.

Para volver a medir uno:

```bash
cd reconstructor && npm ci
npm run dossier -- ../tools/ciudades/algaida/zonas/algaida-cura.json
npm run alturas -- data/dossiers/algaida-cura --mds
```

## Fotos y textos que se miraron
No hay ninguna foto en el proyecto, ni en los modelos ni en las texturas. Son de Wikimedia Commons:

- **Parroquia:** «Església parroquial d'Algaida», de Cristianrodenas (CC BY-SA 3.0); la serie «Algaida, Balearic Islands, Spain», de trolvag, y «Algaidaviqui», de Araceli Merino. Descripción: [Viquipèdia](https://ca.wikipedia.org/wiki/Església_d'Algaida) y [la web de la parroquia](https://parroquialgaida.wordpress.com/el-temple-parroquial).
- **Molino:** «Moli Algaida», de mateu mulet (CC BY 3.0).
- **Horno de vidrio:** fotos de Ralf Roletschek (29-10-2018) y de Jürgen Schneider. En el juego no lleva nombre ni marca.
- **Randa:** «Randa de Mallorca 20150515», de Greenlindae (CC0), y «Randa (Mallorca)», de Antoni Salvà.
- **Cura y Sant Honorat:** las series de Frank Vincentz, y otras de rene boulay, Chixoy y Vicenç Salvador Torres Guerola.
- **Pina:** la [descripción de la fachada](https://accesmallorca.com/attractions/sant-cosme-sant-damian/).

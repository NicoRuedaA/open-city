# Sant Joan: de dónde sale y cómo se rehace

`ciudades/sant_joan` es el término municipal de Sant Joan, en el centro de Mallorca, a tamaño real y con sus cuestas: el pueblo, sus molinos, el santuario de Consolació, Els Calderers y el campo. Las calles, las casas, los árboles y el color de cada finca salen de datos oficiales. Los monumentos llevan modelo propio.

```bash
python3 tools/ciudades/municipio/rehaz.py sant_joan --hilos 6
cargo comprobar sant_joan
```

Tarda unos tres minutos con los datos ya bajados.

| Archivo | Qué es |
| :--- | :--- |
| [`../municipio`](../municipio/LEEME.md) | Los programas que hacen el municipio, comunes a todas las ciudades, con sus fuentes |
| [`../obra.py`](../obra.py), [`../calle.py`](../calle.py), [`../piedra.py`](../piedra.py), [`../molino.py`](../molino.py), [`../nichos.py`](../nichos.py), [`../deporte.py`](../deporte.py), [`../figura.py`](../figura.py), [`../escena.py`](../escena.py), [`../plantas.py`](../plantas.py) | Piezas comunes: muros y tejados, faroles y plantas, roca, molinos, cementerios, pistas, figuras de piedra, lo que se pone en las plazas y las plantas del Catastro |
| `datos.toml` | Los números de Sant Joan: código del Catastro, casco antiguo, plaza de losas, suelos corregidos, explanadas con su altura y edificios con modelo |
| `zonas/sitios.toml` | Dónde va cada modelo y hacia dónde mira. Si cambia: `python -I tools/ciudades/plantas.py sant_joan`, que escribe `zonas/plantas.json` |
| `monumentos.py` | Hace todos los modelos y escribe `models/` y `scenery/`. Lo llama `rehaz.py` |
| Los demás `.py` | Un modelo o varios cada uno. Al principio dicen qué está medido, qué se vio en fotos y qué va a ojo |

A mano solo van `city.toml`, `streets/`, `crowd/` y `territorio/municipio.toml`. **`scenery/` no**: lo escribe `monumentos.py`.

## Cómo se colocan los datos
- Coordenadas ETRS89 / UTM 31N (EPSG:25831), sin girar: el norte del juego es el norte de verdad.
- El punto 503288 E, 4383048 N, junto a la iglesia, cae en (128, 128) del juego. O sea: `x = E − 503160` y `z = 4383176 − N`.

## Los modelos

| Sitio | Referencia catastral | Medido | Visto en fotos | A ojo |
| :--- | :--- | :--- | :--- | :--- |
| Iglesia de Sant Joan Baptista | 3433004ED0833S | Planta; alto de la nave; torre, molduras, portal y ventanas del sur, cuadrando una foto con la planta | Cabecera, sacristías y remate curvo | Portal y rosetón del este; la pared del norte |
| Centre Catòlic | 3432023ED0833S | Planta; huecos, balcón, torreón y figura, cuadrando una foto | Colores | Fachada del norte, tejados y toldo |
| Molí d'en Martí Gran, blanco, des Mirador y de sa Torre Tronca | 07049A00900941, 001400200ED08C, 3233235ED0833S y 07049A00300004 | Plantas, radio de las torres y alto de las casas | El d'en Martí Gran y el blanco | Alto de las torres; puertas y ventanas |
| Santuario de Consolació | 002100100ED08D | Planta y altos; tejados, aljibe y escaleras, en la foto aérea | Fachada, gradas, portal, espadaña | El patio por dentro y el norte |
| Cementerio | — | Hileras, cuadros, paseos y tapias, en la foto aérea | — | Los panteones y cada lápida, sin nombres |
| Els Calderers | 07049A00601312 | Planta y altos; tejados, patio y estanque, en la foto aérea | Fachada del sur, hiedra y muro de los arcos | El patio y el norte |
| Polideportivo | 2928001ED1822N | Plantas, pistas y placas, en la foto aérea; alto del pabellón | — | Paredes y vallas |

Las plantas son del Catastro. Las alturas, del láser del IGN o de las fotos, según lo que dice cada programa. Los colores van a ojo. Las tiendas son inventadas.

## Fotos y textos que se miraron
No hay ninguna foto en el proyecto, ni en los modelos ni en las texturas.

- **Wikimedia Commons**: fotos de Antoni Picornell, DivulgacionCCNN, Mateu Mulet, A. Mobo, Bphilvio, Elgaard, Sethaphopes, Rictor Norton y David Allen, RafelJuan, Maria Gelabert y Joan Gené, para este mapa y el de Vilafranca.
- **La iglesia:** [guía de mallorca.com](https://www.mallorca.com/ca/guia/lugares-de-interes/sant-joan-baptista-6) y [Accés Mallorca](https://accesmallorca.com/attractions/sant-joan-baptista-sant-joan/).

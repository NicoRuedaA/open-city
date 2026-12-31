# Manacor: de dónde sale y cómo se rehace

`ciudades/manacor` es el término municipal de Manacor, en Mallorca, a tamaño real y con sus cuestas. No tiene nada dibujado a mano: sale de los datos oficiales, con un modelo propio de la iglesia dels Dolors.

```bash
python3 tools/ciudades/municipio/rehaz.py manacor --hilos 5
cargo comprobar manacor
```

| Archivo | Qué es |
| :--- | :--- |
| [`../municipio`](../municipio/LEEME.md) | Los programas que hacen el municipio, comunes a todas las ciudades, con sus fuentes |
| `datos.toml` | Los números de Manacor: código del Catastro, recuadro, centro y casco antiguo |
| `dolors.py` | Modela la iglesia dels Dolors (con texturas propias CC0 en `models/tex/`) y escribe `scenery/d0_0.toml` con las plazas del Rector Rubí, de Weyler y de sa Bassa |
| `zonas/dolors-planta.json` | La planta de la iglesia, del Catastro |
| `zonas/manacor-dolors.json` | La zona que mide [`reconstructor`](../../../reconstructor/LEEME.md) |

A mano solo van `city.toml`, `streets/d0_0.toml`, `crowd/d0_0.toml` y `territorio/municipio.toml`.

## Cómo se colocan los datos
- Coordenadas ETRS89 / UTM 31N (EPSG:25831), sin girar: **el norte del juego es el norte de verdad**.
- El centro de la iglesia (39,56859 N 3,21069 E) cae en el punto (128, 128) del juego. Porto Cristo queda a unos 11 km al este.
- El casco antiguo de `datos.toml` es donde al menos la mitad de las casas son de 1930 o antes. Se calculó con los años del Catastro.

## La iglesia dels Dolors
Referencia catastral 8201001ED1880S. Hecha con la skill [edificio-real](../../../skills/edificio-real/SKILL.md). Para volver a medirla:

```bash
cd reconstructor && npm ci
npm run dossier -- ../tools/ciudades/manacor/zonas/manacor-dolors.json
npm run alturas -- data/dossiers/manacor-dolors --mds
```

| Parte | Cuánto | De dónde |
| :--- | :--- | :--- |
| Planta | 2.461 m² | Medido (Catastro) |
| Cumbrera de la nave y del crucero | 26–27 m | Medido (láser del IGN, cada 2,5 m) |
| Cimborrio, de ocho lados | 37 m de alto y unos 14 de ancho | Medido (láser) |
| Capillas de los lados | 9–13 m | Medido (láser) |
| Vicaría, al sur / cuerpo bajo, al oeste | 11–12 m / 7–8 m | Medido (láser) |
| Campanario | 75 m | **Sin medir.** El láser no coge una torre tan fina. Sale de sus proporciones con el cimborrio en una foto lejana, y coincide con lo que dicen las guías de viaje |
| Ventanas, contrafuertes, rosetón con vidriera, fachada sin acabar, arquería ciega, banda almohadillada, puertas con tachuelas, gárgolas y pisos del campanario | | Visto en fotos; el tamaño, a ojo |
| Escalinata de entrada y zócalo enterrado | Desnivel de 0,55 m en la fachada | Medido (MDT del IGN) |
| Texturas (`mares`, `teja`, `veta`) | | Copia de `assets/materials/propios/` (CC0 del proyecto) |
| Colores y mobiliario de las tres plazas | | Visto en fotos y ortofoto PNOA; colocación ajustada a las plantas del Catastro |

Las fotos solo se miraron; no hay ninguna en el proyecto. Son de Wikimedia Commons, CC BY-SA 4.0, de Enric y de Bel Miquel Cazorla: «Nostra Senyora dels Dolors (Manacor)», números 045, 046, 049 a 053, 059, 064, 069, 075, 077 y 109, «Nostra SEnyora dels Dolors (Manacor)», y las vistas de la misma serie de Enric de las plazas de Weyler (044, 074), de sa Bassa (041), del Claustre de Sant Vicenç Ferrer (005, 018) y de la Torre dels Enagistes (124), junto con otras fotos de Wikimedia Commons de las calles del centro (Carrer Nou, Carrer dels Gerrers, sa Bassa) y la ortofoto PNOA del IGN (CC BY 4.0).

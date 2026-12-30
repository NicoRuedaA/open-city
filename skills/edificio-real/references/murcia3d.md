# Qué hay en murcia3d y cómo aprovecharlo

[murcia3d](https://github.com/mazarzycki/murcia3d), de mazarzycki, es un juego de navegador con la Murcia real. Sus edificios no son archivos: los dibuja su programa al abrirse. Esto resume, con nuestras palabras, lo que nos sirve de su [architecture.md](https://github.com/mazarzycki/murcia3d/blob/dc3630f/architecture.md), leído el 2026-12-30 en la versión `dc3630f`. Lo demás de ese documento trata de su motor, que no es el nuestro.

**Permiso:** su autor nos deja usar sus edificios en Open City. El repositorio no trae licencia, así que no copies sus textos ni nada para otro uso. Lo que venga de OpenStreetMap (calles, comercios, árboles, arriates) no se trae.

## Versión y medidas

- Lo que hay en el juego salió de la versión `8fda0c2`.
- Mide en metros desde lon −1,1285, lat 37,9838, con x al este y z al sur. Para pasar al juego: `x + 434`, `z + 120`.
- Nuestro mapa va de x 0 a 512 y de z −256 a 256.
- Sus altos por defecto son plantas × 3,1 m + 1 m. Los corregidos a mano se hicieron mirando fotos, no con láser: vuelve a medirlos.

## Cómo describe una casa

Cada casa real es una ficha de la lista `HOUSES`. Si modelas una desde cero, reúne los mismos datos:

| Dato | Qué es |
| :--- | :--- |
| Sitio | Un punto dentro de la planta del Catastro |
| Alto | El de verdad, si no cuadra con las plantas |
| Fachadas | Cada una, sus esquinas de izquierda a derecha y qué hay entre ellas: bajo, pisos, miradores, cornisa, esquinas de piedra |
| Laterales | Color de los muros que dan a patios y vecinos |
| Tejado y sueltos | Lo que asoma o va aparte: torres, cúpulas, marquesinas |

Las molduras se hacen pasando un perfil a lo largo del muro; columnas y balaustres, girando un perfil. Cada pieza se mide en tres números: metros a lo largo de la fachada, alto y cuánto sobresale.

La Catedral lleva dos modelos: el cuerpo, siempre visible, y el detalle (estatuas, balaustres, rejas), solo de cerca. En el nuestro son `cuerpo catedral` y `fino catedral`.

## Dónde está cada sitio

En su carpeta `game/src/`:

| Sitio | Archivo | ¿En nuestro mapa? |
| :--- | :--- | :--- |
| Catedral por fuera | `cathedral.ts` | Sí. Alturas corregidas en `tools/ciudades/murcia/catedral.py` |
| Belluga y alrededores | `oldtown.ts`, `squares.ts` | Sí |
| Ayuntamiento y Palacio Episcopal | `consistorial.ts` | Sí |
| Glorieta, río y embarcadero | `glorieta.ts`, `river.ts`, `quay.ts` | Sí |
| Gran Vía | `granvia.ts` | Sí, menos las puntas |
| Plaza de las Flores, San Pedro | `flores.ts`, `flowersquare.ts`, `sanpedro.ts` | Sí |
| Santa Catalina, Museo Ramón Gaya | `catalina.ts`, `catalinasquare.ts` | Sí |
| Casino | `casino.ts` | Sí |
| Santo Domingo, Romea | `domingo.ts` | En parte: el borde los corta |
| **Calle Trapería, 22 casas reales** | `traperia.ts`, `lanterns.ts` | **Cae dentro, pero no las tenemos**: son posteriores a `8fda0c2`. Hoy hay casas de relleno |
| San Juan de Dios | `sanjuan.ts` | Sí |
| Almudí | `veronicas.ts`, `carvings.ts` | Sí. El mercado y la iglesia de Verónicas, no |
| San Esteban y su excavación | `sanesteban.ts`, `dig.ts` | No |
| Santa Clara, Santa Eulalia, Santa Ana, El Carmen | `clara.ts`, `eulalia.ts`, `learning.ts`, `carmen.ts` | No |
| Alfonso X y Plaza Circular | `alfonso.ts`, `avenue.ts`, `circular.ts`, `redonda.ts` | No |
| Bellas Artes, Cárcel Vieja, Floridablanca | `mubam.ts`, `prison.ts`, `floridablanca.ts` | No |
| Plaza de toros, La Condomina, Nueva Condomina | `bullring.ts`, `stadium.ts`, `arena.ts` | No |
| Castillo y Cristo de Monteagudo | `castle.ts`, `hill.ts` | No |

De dónde sale cada dato de esos sitios está en su `FACTS.md`.

## Traerlo

Los pasos exactos están en `tools/ciudades/murcia/LEEME.md`, apartado «Rehacer la ciudad». Antes:

1. Compara su versión nueva con `8fda0c2` y mira qué cambia en lo que ya usamos: se rehacen los modelos enteros, no una sola casa.
2. Después de `levanta.py` hay que pasar `catedral.py`, o la Catedral vuelve a las alturas de antes.
3. Apunta la versión nueva en ese `LEEME.md`, aquí y en `docs/aprendizaje/murcia.md`.

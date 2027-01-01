# El Burgo de Osma: de dónde sale cada cosa

La ciudad se reparte como **ODbL-1.0**. Lo de otras personas conserva su licencia:

| Qué | De dónde | Licencia |
| :--- | :--- | :--- |
| Calles, caminos y árboles | © colaboradores de OpenStreetMap | ODbL 1.0 |
| Plantas y alturas de los edificios | Dirección General del Catastro | Reutilizable, citando la fuente |
| Relieve | MDT del Instituto Geográfico Nacional (scne.es) | CC BY 4.0 |
| Suelos, marcas viales, copas y color del campo | Ortofoto PNOA máxima actualidad, IGN (scne.es) | CC BY 4.0 |
| Revocos, piedra, suelos, cortezas, hojas e interiores de tienda | Poly Haven y ambientCG | CC0 |
| Casas, monumentos, mobiliario y rótulos | El juego web de Javier Abad, hechos por código; los nombres de las tiendas son inventados | con la ciudad |

## Fachadas con foto
Fotos de Wikimedia Commons, enderezadas, retocadas y con relieve añadido:

| Dónde se usa | Foto | Autoría | Licencia |
| :--- | :--- | :--- | :--- |
| Puerta de San Miguel | [006802 - Burgo de Osma-Ciudad de Osma (8079342350).jpg](https://commons.wikimedia.org/wiki/File:006802_-_Burgo_de_Osma-Ciudad_de_Osma_(8079342350).jpg) | M.Peinado | [CC BY 2.0](https://creativecommons.org/licenses/by/2.0/) |
| Hospital de San Agustín | [Hospital de San Agustín, El Burgo de Osma. Fachada principal.jpg](https://commons.wikimedia.org/wiki/File:Hospital_de_San_Agust%C3%ADn%2C_El_Burgo_de_Osma._Fachada_principal.jpg) | José Luis Filpo Cabana | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| Figuras de la portada | [El Burgo de Osma - Catedral, Portada sur 2.jpg](https://commons.wikimedia.org/wiki/File:El_Burgo_de_Osma_-_Catedral%2C_Portada_sur_2.jpg) | Zarateman | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) |
| Figuras de la portada | [El Burgo de Osma - Catedral, Portada sur 3.jpg](https://commons.wikimedia.org/wiki/File:El_Burgo_de_Osma_-_Catedral%2C_Portada_sur_3.jpg) | Zarateman | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) |
| Portada sur de la Catedral | [El Burgo de Osma - Catedral, Portada sur 5.jpg](https://commons.wikimedia.org/wiki/File:El_Burgo_de_Osma_-_Catedral%2C_Portada_sur_5.jpg) | Zarateman | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) |
| Torre de la Catedral | [El Burgo de Osma - Catedral, exterior 02.jpg](https://commons.wikimedia.org/wiki/File:El_Burgo_de_Osma_-_Catedral%2C_exterior_02.jpg) | Zarateman | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) |
| Exterior de la Catedral | [El Burgo de Osma - Catedral, exterior 04.jpg](https://commons.wikimedia.org/wiki/File:El_Burgo_de_Osma_-_Catedral%2C_exterior_04.jpg) | Zarateman | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) |
| Exterior de la Catedral | [El Burgo de Osma - Catedral, exterior 05.jpg](https://commons.wikimedia.org/wiki/File:El_Burgo_de_Osma_-_Catedral%2C_exterior_05.jpg) | Zarateman | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) |
| Crucero de la Catedral | [El Burgo de Osma - Catedral, exterior 11.jpg](https://commons.wikimedia.org/wiki/File:El_Burgo_de_Osma_-_Catedral%2C_exterior_11.jpg) | Zarateman | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) |
| Iglesia de Santa Cristina de Osma | [El Burgo de Osma - Iglesia de Santa Cristina de Osma 2.jpg](https://commons.wikimedia.org/wiki/File:El_Burgo_de_Osma_-_Iglesia_de_Santa_Cristina_de_Osma_2.jpg) | Zarateman | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) |
| Iglesia de Santa Cristina de Osma | [El Burgo de Osma - Iglesia de Santa Cristina de Osma 3.jpg](https://commons.wikimedia.org/wiki/File:El_Burgo_de_Osma_-_Iglesia_de_Santa_Cristina_de_Osma_3.jpg) | Zarateman | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) |

## Fachadas redibujadas
Las demás portadas de monumentos son dibujo propio, hecho por programa, con medidas tomadas mirando fotos CC BY-SA. Esas fotos no están en la ciudad. La lista, con sus autores, en [FACHADAS_REDIBUJADAS.md](FACHADAS_REDIBUJADAS.md).

## Qué está medido y qué es supuesto
- **Medido:** plantas y alturas (Catastro), relieve, calles, suelos y copas de los árboles. 1.231 casas se cotejaron una a una mirando fotos de su fachada; esas fotos no están aquí.
- **Supuesto:** las traseras y medianeras, el reparto de ventanas de las casas sin foto, los sentidos únicos (puestos por el ancho de la calle, no por la señalización), el color de la luz del castillo y el horario de los focos deportivos.
- **Inventado:** los nombres de las tiendas y los encargos.

## Cómo se rehace
La escriben programas que parten del juego web del que sale. Esos programas dependen de sus datos, que no están en este repositorio, así que aquí la ciudad se cambia a mano: `streets/`, `scenery/` y `crowd/` son texto normal, y los modelos, `.glb`. Los `.glb` de `models/` van comprimidos con zstd: `tools/ciudades/comprime.py <ciudad> --abre` los deja como estaban para abrirlos en Blender.

Los programas que pintan sus materiales y las distancias a las que se ve cada pieza son del juego: `assets/materials/pintados` y `data/detalle.toml`. En `materiales/` están las texturas y los números de cada material.

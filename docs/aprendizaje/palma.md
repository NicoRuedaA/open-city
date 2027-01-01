# Open City Palma: historial del proyecto y guía para rehacer otra ciudad

Fecha: 29/12/2026

## Índice
1. [Objeto, alcance y fuentes](#1-objeto-alcance-y-fuentes)
2. [Estado actual de Palma](#2-estado-actual-de-palma)
3. [Cronología](#3-cronología)
4. [Datos de partida y licencias](#4-datos-de-partida-y-licencias)
5. [Proceso de generación](#5-proceso-de-generación)
6. [Lo modificado](#6-lo-modificado)
7. [Lo descartado](#7-lo-descartado)
8. [Errores y solución](#8-errores-y-solución)
9. [Guía para rehacer otra ciudad](#9-guía-para-rehacer-otra-ciudad)
10. [Pendientes y puntos por confirmar](#10-pendientes-y-puntos-por-confirmar)
11. [Referencias](#11-referencias)

## 1. Objeto, alcance y fuentes

Este documento recoge cómo se generó Palma en Open City entre el 18 y el 29 de diciembre de 2026, qué se cambió, qué se descartó y por qué. Sirve de referencia a quien rehaga su ciudad, para que parta de lo ya aprendido y devuelva sus mejoras.

**Qué es Open City.** Un juego de mundo abierto en Rust y Bevy 0.20.1, con física Avian 0.8.0. Se entra en edificios y se pueden derribar. «Palma» fue hasta el 28/12 la Plaça d'Espanya y su entorno; desde el 29/12 es el término municipal en la isla de Mallorca, con la plaza dibujada a mano en el centro.

**Fuentes leídas**

| Fuente | Periodo | Contenido |
| --- | --- | --- |
| Git del proyecto, 174 commits | 18–28/12 | Cronología y motivos de cada cambio |
| Carpeta `docs/` | 18–27/12 | Decisiones, fases, licencias y mediciones |
| Claude en casa, perfil principal: 15 sesiones | 22–28/12 | Peticiones, pruebas y descartes; incluye Murcia, Santander y coches |
| Claude en el portátil, perfil `claude-angel`: 1 sesión con contenido | 21–22/12 | Destrucción, fluidez y búsqueda de referencias |
| Gemini (Antigravity) en casa: 6 conversaciones, 4 con trabajo del juego | 21–26/12 | Revisión de un vídeo y texturas de coches |

**Límites de la reconstrucción**

- No hay conversaciones guardadas del 18 al 21/12 en ningún perfil encontrado. Ese tramo sale de git y de `docs/`.
- Los perfiles `cuenta1` y `cuenta2` de Claude no contienen sesiones de Open City.
- Las cifras son las que se anotaron en su día; no se han vuelto a medir para este documento.

## 2. Estado actual de Palma

Palma es una carpeta de datos, `ciudades/palma`, con dos partes: lo dibujado a mano y el municipio, que escribe un programa con datos oficiales.

> **El municipio se ha probado en marcha** el 29/12 en Linux, con una RTX 4060, con pruebas automáticas y capturas. Pasan las pruebas de todo el proyecto. Con calidad alta pasa de 60 fps en cuatro de los siete sitios medidos al ir deprisa; los otros tres solo lo consiguen con calidad media (apartado 10).

### 2.1 El municipio

| Elemento | Cantidad |
| --- | --- |
| Teselas de 256 × 256 m | 3.560, de ellas 320 de Cabrera |
| Edificios del Catastro | 56.444. En 44.768 se puede entrar; en las naves, las ruinas, los de más de 60 m de lado y los que tienen la ladera dentro, no |
| Tramos de calle con tráfico, nudos y semáforos | 10.335, 7.672 y 293 |
| Puentes y túneles | 104 tableros con 264 pilas, y 2 túneles |
| Edificios con dibujo propio | Catedral, Llotja, Bellver, Almudaina, terminal del aeropuerto, Son Moix y naves del puerto |
| Árboles, donde los mide el IGN | 854.498 |
| Piezas de mobiliario y coches aparcados | 105.900; 2.809 son faroles de pared |
| Recorridos de peatones | 2.761, con 882 km; 79 en el casco, a menos de 300 m de (640, 760) |
| Relieve | Un punto cada 2 m, del nivel del mar a la sierra. Las calles con tráfico se separan del relieve del IGN 1,4 cm de media y 3,8 m como mucho, sin contar puentes ni túneles; antes del 1/1, 15,6 cm y 8,7 m |

**Qué no es fiel**

- El municipio va girado 41,5° para encajar con la plaza: el norte del juego es el noreste real.
- Fachadas, interiores, mobiliario, semáforos y sentidos únicos no vienen en los datos: se ponen con reglas.
- Los lugares con dibujo propio se reconocen, pero no son una copia: la planta es la del Catastro y lo demás se dibujó mirando la foto aérea. No se entra en ellos ni se rompen.
- Cabrera está unos 45 km más cerca que en la realidad. Se llega en barco, desde el Moll Vell.

### 2.2 Lo dibujado a mano

Son dos cuadrados de 256 × 256 m: la plaza y un barrio inventado en cuadrícula al oeste. Al jugar con el municipio, el barrio desaparece y su sitio lo ocupa lo de verdad; sigue en el repositorio para las pruebas y las mediciones, que se hacen con `OC_SIN_MUNICIPIO=1`.

| Elemento | Cantidad | Dónde está |
| --- | --- | --- |
| Casas en las que se entra | 62 parcelas: 48 en el barrio y 14 en la plaza | `parcels/` |
| Calles dibujadas en la plaza | 5, con 9 nudos y 4 paradas de autobús | `streets/d1_0.toml` |
| Piezas colocadas en la plaza | 242 en 29 grupos | `scenery/d1_0.toml` |
| Árboles y palmeras | 81: 46 ficus, 18 plátanos y 17 palmeras | `scenery/d1_0.toml` |
| Paseos de peatones | 7 | `crowd/d1_0.toml` |
| Coches circulando | 34 en la plaza y 30 en el barrio | `city.toml` |

**Qué se reconoce de la plaza real:** monumento a Jaume I, les Avingudes, Parc de ses Estacions, Estación Intermodal, estación y tren de Sóller, Hostal Términus, edificio curvo y torre de cristal.

**Qué no es fiel en la plaza**

- La planta está comprimida: el entorno real mide unos 420 × 330 m y el cuadrado, 256 × 256 m.
- Las posiciones siguen la vista aérea, no coordenadas exactas.
- El suelo solo es plano sin el municipio. Con él, la plaza lleva su relieve real, con 3,3 m entre el punto más bajo y el más alto.
- Los interiores son inventados y las fachadas sin foto libre llevan un estilo de Palma, no una copia.

**Palma está en el repositorio desde el 28/12.** Para empezar otra ciudad, la plantilla es `ciudades/ejemplo`.

## 3. Cronología

La plaza tuvo tres versiones en un solo día antes de reconocerse; el realismo llegó después, en cinco fases con visto bueno. Las fechas son las de git, en hora local.

| Día | Qué se hizo | Qué cambió de rumbo |
| --- | --- | --- |
| 18/12 | Motor base: edificio piloto, personaje, carga por distancia, generador de casas, barrio de 48 parcelas, peatones, tráfico y policía | Se excluye OpenStreetMap por licencia |
| 19/12 | Primera manzana desde el Catastro, importador v2 y 20 parcelas. Plaza, tráfico, autobús, tren de Sóller y primeros modelos de Meshy | La plaza en cruz era inventada y no se reconocía. Se rehízo girada 45° y, después, con el norte arriba según la vista aérea |
| 20/12 | Destrucción, habitaciones amuebladas, 17 materiales propios, armas, sonido y estatuas | La plaza se corrige comparando el juego con la foto desde el mismo punto de vista |
| 21–22/12 | Derribo rehecho en 8 fases | Se mide antes de arreglar y no se acepta perder calidad visual |
| 22/12 | Plan de plaza realista y sus fases 0 a 4: monumento, calles, jardín, fachadas, mobiliario y luz | Se descartan las capturas de Google y se pasa a fuentes abiertas |
| 23/12 | Dos revisiones de vídeo, materiales por código, escaparates, conducción y radio | Pabellones y estación, que eran macizos, pasan a romperse |
| 24/12 | Vecinos y policías propios, protagonista, minimapa, marcas de bala, luz de tarde y reflejos | El minimapa se obtiene midiendo el propio juego |
| 25/12 | Persecuciones, dinero, encargos, noche y lluvia | — |
| 26/12 | Niveles de calidad, guardado, menús y ajustes | Los daños de la plaza se perdían al cargar; corregido |
| 27/12 | Separación entre juego y ciudades, coches por carpetas, atracos, minijuego y modo turista | Palma deja de ser código y sale del repositorio |
| 27–28/12 | Murcia, Santander y 86 vehículos más, cada uno en su copia de trabajo | Se admiten datos de OpenStreetMap en Santander |
| 28–29/12 | Término municipal completo, con su relieve, en la rama `palma-municipio` | Se pasa de dibujar cuadrados a generar teselas con datos oficiales |
| 29/12 | Se juega y se mide el municipio; puentes, túneles, lugares reconocibles y Cabrera | Lo que falla al jugar se arregla en el generador, no a mano |
| 1/1 | El municipio, vuelto a dibujar con los programas mejorados en Manacor, Algaida y Montuïri | En el casco, la gente solo tenía 6 recorridos y no había faroles de pared |

**Las cinco fases de la plaza (22/12)**

| Fase | Contenido | Efecto medido en la fluidez |
| --- | --- | --- |
| 0. Muestra | Monumento de 51 piedras, losas, cielo y una fachada | 231 → 217 fps |
| 1. Calles | Asfalto, líneas, 5 isletas, 7 pasos y aceras | Sin cambio apreciable |
| 2. Jardín | Setos, flores, árboles y palmeras | −5 % |
| 3. Fachadas | Tres estilos, cinco colores y bajos comerciales | −9 % en 4K |
| 4. Mobiliario y luz | Bancos, papeleras, sol más intenso y sombras más cálidas | 67–81 fps en el segundo más lento del derribo |

Cada fase siguió el mismo ciclo: capturas desde el punto de vista de las fotos, lista de diferencias, mejora de esa zona, comparación con fps y visto bueno. Una fase, un commit.

## 4. Datos de partida y licencias

La regla que más condiciona una ciudad es la licencia de sus datos: el proyecto solo publica contenido CC0-1.0 o CC-BY-4.0. Por eso no se importa ningún mapa web. Se importan datos del Catastro y el juego construye los edificios.

| Fuente | Uso en Palma | Licencia | ¿Entra? |
| --- | --- | --- | --- |
| Catastro INSPIRE (BU) | Huella, plantas, uso y año de los edificios | Reutilizable citando a la D. G. del Catastro | Sí |
| Ortofoto PNOA (IGN) | Guía para carriles, isletas y arbolado | CC BY 4.0 | Solo como referencia |
| Catastro INSPIRE por municipio (BU, CP y AD, código 07040) | Edificios, parcelas y direcciones del municipio | Reutilizable citando a la D. G. del Catastro | Sí |
| MDT02 y MDSnV2,5 (IGN) | Altura del suelo, de la vegetación y de los edificios singulares | CC BY 4.0 | Sí |
| IGR de transportes, SIOSE de Alta Resolución, hidrografía y costa (IGN) | Calles, tipo de suelo, mar, aeropuerto y puerto | CC BY 4.0 | Sí |
| Fotos de Wikimedia Commons | Comparar formas, proporciones y colores | CC0, CC BY y CC BY-SA | Solo mirar |
| Vista aérea y capturas aportadas el 19/12 | Orientar la plaza y comparar, sin copiar texturas | Origen no anotado | Solo mirar |
| Poly Haven | Texturas, cielo, hojas y muebles | CC0 | Sí |
| Quaternius | Armas, cocina y baño | CC0 | Sí |
| Microsoft Rocketbox | Esqueleto y animaciones de personas | MIT | Sí |
| Modelos hechos con Meshy (plan Pro) | Autobús, tren, taxi, marquesina, banco, farola, reloj y estatuas | Permiso comercial; no son CC0 | Sí, declarados aparte |
| OpenStreetMap | Nada | ODbL: obliga a compartir igual | No en Palma |
| Google Maps y Street View | Nada en el juego. Las 38 capturas del 22/12 se apartaron sin usarlas | Sus normas prohíben capturar Street View y calcar sus imágenes | No |

**Servicio del Catastro usado:** `https://ovc.catastro.meh.es/INSPIRE/wfsBU.aspx` (WFS 2.0, EPSG:4326). Las plantas vienen en `BuildingPart`; en `Building`, el campo de plantas llega vacío.

**Qué no da el Catastro:** distribución interior, aspecto de fachada, carriles, arbolado ni mobiliario. En Palma, los interiores son inventados y lo demás se dibujó a mano.

> ⚠️ Desde el 28/12 se admite OpenStreetMap en las ciudades que se publiquen enteras con licencia ODbL-1.0 y citen a sus colaboradores. [Santander](santander.md) es la primera. La norma está en [CIUDADES.md](../CIUDADES.md), apartado 11.

## 5. Proceso de generación

El Catastro dice dónde están los edificios y cuánto miden; el generador del juego levanta fachada, interior, choques y piezas rompibles. Lo demás se dibuja sobre referencias y se corrige comparando capturas con fotos.

```mermaid
flowchart TB
  A["<b>Catastro INSPIRE</b><br/>Huella, plantas, uso y año"]
  B["<b>Foto aérea y fotos</b><br/>Solo para mirar y medir"]
  C["<b>Modelos y texturas</b><br/>Poly Haven, Blender, Meshy"]
  subgraph CARPETA["Carpeta ciudades/tu_ciudad"]
    D["<b>parcels/ y districts/</b><br/>Casas con interior, hechas por el generador"]
    E["<b>streets/ scenery/ crowd/</b><br/>Calles, piezas y paseos, dibujados sobre la referencia"]
    F["<b>models/ y signs/</b><br/>Monumentos, piezas únicas y rótulos propios"]
  end
  G["<b>1. Comprobar</b><br/>city_tools validate dice qué falla y en qué archivo"]
  H["<b>2. Recorrer y romper</b><br/>A pie, en coche y a tiros; medir la fluidez"]
  I["<b>3. Comparar con la foto</b><br/>Misma cámara, captura y foto lado a lado"]
  A --> D
  B --> E
  C --> F
  D --> G
  G --> H --> I
  I -->|corregir y repetir| F
```

*Los datos reales entran en una carpeta y el juego construye la ciudad.*

**Pasos seguidos en Palma**

1. **Acotar.** Se empezó por una manzana, la del Hostal Términus, antes de abordar la plaza (19/12).
2. **Importar edificios.** `city_tools import` baja las huellas del Catastro, simplifica el polígono y escribe un `manifest.toml` por parcela, con un informe de lo descartado.
3. **Encajarlos.** Cada parcela ocupa 16, 32 o 64 m en una rejilla de 16 m. Las manzanas de 70–140 m no caben, así que se partieron por edificios y se agruparon por frentes.
4. **Trazar el suelo.** Calzadas, aceras, pasos, isletas y vías se dibujaron con la aérea como guía. Líneas de detención, flechas y paradas salen de los mismos datos que usan los coches.
5. **Colocar piezas.** Pocas piezas buenas repetidas con giro y tamaño variados según su posición, siempre igual en cada arranque.
6. **Vestir fachadas.** Tres estilos (`palma`, `balcones`, `moderna`) y cinco colores. El detalle completo va solo en los lados que se ven de cerca.
7. **Tratar aparte lo reconocible.** Monumento, estación de Sóller, Términus, edificio curvo y torre tienen diseño propio.
8. **Darle vida.** Tráfico, autobús con paradas, tren, peatones en rutas cerradas, tiendas y encargos.
9. **Comprobar.** Validador, pruebas automáticas, recorridos a pie, derribos y medición de fluidez.

**Orden de importación**

```bash
cargo run -p city_tools -- import --bbox <lon,lat,lon,lat> --district 1 --seed <n> --out ciudades/<ciudad>/parcels/
```

Con `--facing`, `--front-offset`, `--size` y `--ref` se fijan la orientación, la acera delantera, el tamaño y los edificios concretos. Se genera una parcela por ejecución.

### 5.1 El municipio

Lo escriben los programas de [`tools/ciudades/municipio`](../../tools/ciudades/municipio/LEEME.md), con los números de [`palma/datos.toml`](../../tools/ciudades/palma/datos.toml), donde está cada paso con sus órdenes. Con los mismos datos sale siempre lo mismo.

1. **Bajar los datos** del Catastro y del IGN: 2,7 GB.
2. **Pasarlos a las medidas del juego.** Se giran 41,5° y se mueven para que la Plaça d'Espanya caiga donde ya estaba. La diferencia con la plaza dibujada, de hasta 22 m, se reparte en los 220 m de alrededor.
3. **Hacer el relieve** con el método de Santander: calles llanas de acera a acera, a la altura que les da el IGN, y cada casa a una sola cota. La altura 0 del juego es la del IGN, el nivel medio del mar en Alicante.
4. **Deducir el ancho de cada calle** del hueco que dejan las parcelas del Catastro, y repartirlo en aceras, aparcamiento y carriles.
5. **Separar los cruces a distinto nivel** con la altura de cada calle que da el IGN: tableros, pilas y túneles.
6. **Dar volumen a los edificios** con las plantas del Catastro. En 336 edificios grandes que miden bastante más, como la Catedral, se usa la altura medida por el IGN.
7. **Escribir las teselas**, que el juego pone y quita según se mueve quien juega. Las casas de alrededor se construyen al acercarse, con el mismo generador que las de la plaza.

## 6. Lo modificado

Cambiaron tres cosas: el trazado, los edificios y la forma de guardar la ciudad. Cada fila indica qué había, qué quedó y el motivo anotado.

**Trazado y suelo**

| Antes | Después | Motivo |
| --- | --- | --- |
| Plaza en cruz, con calles rectas inventadas | Plano con el norte arriba, según la vista aérea | No se reconocía el sitio |
| Calle en el borde este | Eliminada | Atravesaba cuatro edificios |
| Avenida de 22 m y cubierta de la Intermodal de 60 m | 17 m y 44 m | La calle del parque quedaba tapada |
| Marcas viales pintadas aparte del tráfico | Marcas y carriles salen de los mismos datos | Los coches paraban sobre los pasos: de 14.192 casos a 6 en una simulación y a 1.200–1.350 en otras |
| Línea central amarilla y sin isletas | Líneas blancas, cinco isletas, flechas y carril bus | Es lo que muestra la ortofoto |
| Jardín abierto al norte | Cerrado hacia la avenida y abierto al sur | Estaba al revés que en las fotos |

**Edificios y piezas**

| Antes | Después | Motivo |
| --- | --- | --- |
| Escaparates falsos delante de los edificios | Tiendas en los bajos del propio edificio | Tapaban la fachada y no caían con ella |
| Ventanas simples iguales | Tres estilos y cinco colores, con relieve solo en los lados visibles | Parecido con Palma sin pasar el límite de triángulos |
| Pabellones, estación y rellenos macizos | Construidos por piezas, con habitaciones detrás | No se rompían o dejaban un muro liso |
| Pedestal del monumento con cajas inclinadas | 51 piedras que se apoyan unas en otras | Parecido y derrumbe por partes |
| Setos de tubos y bolas | Volumen oscuro con láminas de hoja, que se ocultan a más de 65 m | Parecían bloques de hormigón |
| Cielo de un color y luz de mediodía | Cielo fotográfico y luz de tarde | La plaza se veía plana |

**Juego y organización**

| Antes | Después | Motivo |
| --- | --- | --- |
| Peatones MakeHuman | Rocketbox y, después, 27 vecinos y 4 policías de un generador propio | Aspecto y variedad |
| Coches hechos con cajas | Modelos con carrocería, lunas y ruedas | Era el contraste más fuerte con los edificios |
| Plaza escrita en unas 6.300 líneas de código | Carpeta `ciudades/palma` con textos y modelos | Que otras personas hagan su ciudad sin programar |
| Suelo físico infinito | Losa de 60 m de grosor | Derribar bajaba de 60 fps; después, 74–80 fps |
| Lista fija de 10 coches | Una carpeta por coche, con ficha y grupos | Añadir coches sin tocar el juego |

El paso de código a carpeta se hizo con un inventario previo de 8.909 piezas. Al compararlo después, faltaban 20 caminos del parque, que se recuperaron. Cambiaron la posición de los charcos, las manchas del suelo y 2 m del horizonte; se dio por aceptable.

## 7. Lo descartado

Las fuentes se descartaron casi siempre por su licencia; las soluciones técnicas, por límites del motor, pérdida de calidad o falta de mejora. Conviene leer esta lista antes de repetir un camino ya probado.

**Fuentes y materiales**

| Descartado | Motivo | En su lugar |
| --- | --- | --- |
| OpenStreetMap en Palma | Su licencia ODbL obliga a compartir igual y no encaja con CC0 y CC-BY | Catastro y trazado a mano |
| Capturas de Google Maps y Street View | Las condiciones se leyeron después de capturar y no lo permiten | Ortofoto del IGN y Wikimedia Commons |
| Ortofoto como textura del suelo, y como guía junto al monumento | Decisión de no copiar imágenes; además, la foto mostraba la plaza en obras | Materiales propios y fotos de Commons |
| Texturas de fachada sacadas de fotos ajenas | Ninguna textura sale de fotos de terceros | Módulos de fachada generados |
| Mixamo | Exige cuenta de Adobe | Animaciones de Rocketbox y propias |
| Copiar código de proyectos sin licencia | Sin licencia no hay permiso | Se estudian las ideas, no el código |
| Marcas reales en rótulos y ropa | Norma del proyecto | Oficios genéricos y prendas sin marca |
| Coches y ropa de origen comercial o sin aclarar | No se pueden repartir | Se quedan fuera de git, con licencia `privado` |

**Para el municipio**

| Descartado | Motivo | En su lugar |
| --- | --- | --- |
| Una carpeta `parcels/` por casa | Serían 44.877 carpetas | Teselas, y la casa se construye al acercarse |
| Estirar la plaza hasta su tamaño real | Está hecha a mano y ajustada con fotos | Repartir la diferencia alrededor |
| Usar las alturas del IGN tal como llegan | El servicio las da redondeadas al metro y el suelo saldría a escalones | La superficie más suave que, redondeada, da lo mismo |

**Soluciones probadas y retiradas**

| Descartado | Motivo |
| --- | --- |
| Importar manzanas enteras como una parcela | Miden 70–140 m y el máximo es 64 m |
| Parcela `d1_0_m05_14` como fachada de muestra | Ya usaba 24.932 de 25.000 triángulos |
| Texturas dentro del modelo de la casa | El validador solo admite KTX2 |
| Reducir las sombras de 4 a 2 niveles | Ganaba fluidez a costa de calidad visible |
| Bajar la resolución interna | Bevy 0.20 no la amplía después |
| Barniz brillante en los coches | Quedaban como un espejo |
| Recorrer solo los choques que cambian y dar menos pasos de física | Sin mejora medida |
| Chorros de agua en la fuente | No aparecen en ninguna foto consultada |
| Un repositorio por ciudad | Cada cambio de formato rompería las ciudades de los demás; queda aplazado |
| Multijugador | Coste alto y obliga a rehacer partes; queda aplazado |

## 8. Errores y solución

Todos estos fallos ocurrieron en Palma y tienen causa conocida. Están ordenados por el momento en que aparecen al hacer una ciudad.

**Al construir la ciudad**

| Síntoma | Causa | Solución |
| --- | --- | --- |
| Suelo casi negro | La cara superior estaba al revés | Corregir la orientación de la malla |
| Las texturas se ven lisas | A la malla le faltaban los datos del relieve (tangentes) | Generarlas al crear la pieza |
| Texturas de Meshy deformadas, como camuflaje | La coordenada vertical venía invertida | Voltearla; el validador ya lo detecta |
| Árboles en la calzada | Se colocaban sin mirar las calles | Una comprobación impide plantar en calzada |
| La partida empieza dentro de un edificio | Punto de inicio sin comprobar | El validador avisa |
| Rellenos que pisan casas visitables | Relleno y casa ocupaban el mismo sitio | Separarlos; el validador avisa si una casa se mete en otra cosa |
| Se ve la calle desde una planta baja | Faltaba la cara superior del suelo interior | Corregido en el generador |
| Varias farmacias seguidas | El rótulo se elegía siempre igual | Elegirlo según la posición |

**Al circular y derribar**

| Síntoma | Causa | Solución |
| --- | --- | --- |
| Coches parados sobre los pasos | La cola no dejaba libre el cruce | Regla para no entrar si no hay salida |
| La gente atraviesa setos al huir | No detectaba obstáculos bajos | Detectar a la altura de las piernas |
| Suelos y muebles flotando tras un derribo | Bastaba tocar un borde para sostenerse | Regla de equilibrio; lo que no apoya, cae |
| Tirón de 98 ms en la primera explosión | El humo se preparaba en ese instante | Prepararlo al arrancar: 40 ms |
| Daños de la plaza perdidos al cargar | Se guardaban en el archivo de otra zona | Un archivo por zona |

**Al medir y trabajar**

| Síntoma | Causa | Solución |
| --- | --- | --- |
| Fluidez falsa de 14–24 fps | Otros programas usaban la gráfica | Medir con el equipo libre y repetir |
| Medición «antes» no válida | La versión antigua omitía un edificio | Misma escena en las dos versiones |
| El juego no abre: memoria gráfica llena | Otra grabación ocupaba unos 6,3 de 8 GB | Mirar la memoria libre antes de abrir |
| Archivos dañados al compilar | Disco en formato exFAT | Compilar en un disco btrfs |
| `CREDITS.md` pierde textos escritos a mano | `city_tools credits` lo reescribe entero | Recuperarlos de git y revisar antes de guardar |
| Una copia de trabajo sale sin Palma ni coches | Git no copia lo que está en `.gitignore` | Copiarlo aparte |
| Un arma atravesaba el cuerpo y se dio por buena | Se revisó solo con fotos | Medir en centímetros, además de mirar |

**Al generar el municipio**

| Síntoma | Causa | Solución |
| --- | --- | --- |
| La Catedral salía con una sola planta | Es lo que consta en el Catastro | Usar la altura medida por el IGN cuando supera con claridad la de las plantas |
| El bosque de Bellver salía como patio | Está dentro de una parcela urbana | En parcelas grandes con poca edificación manda el tipo de suelo del IGN |
| Las dársenas del puerto salían como tierra | El tipo de suelo del IGN las incluye en el puerto | Donde la altura es la del mar, agua |
| 9.633 casas compartían identificador con otra y no se habrían podido abrir | El juego distingue las casas por su cuadro de 16 m, y en el casco caben hasta cinco en uno | Numerar las que se repiten; `validate` lo comprueba |
| Volver a dibujarlo se pasaba 7 minutos colocando el mobiliario | Cada pieza se comparaba con todas las casas del término | Preparar antes las superficies (`shapely.prepare`): 3 segundos |
| Al volver a dibujarlo, 37 km de fachada perdían las puertas y las tiendas | Una regla hecha para pueblos en cuesta da por «pared de atrás» la que mira a una calle 0,8 m más baja, y una manzana de ciudad da a cuatro calles | En una ciudad (sin `village`), solo si el piso queda a más de 3 m de esa acera (`UNA_PLANTA`) |
| Bultos en la acera al pie de las casas; en La Rambla, de 0,75 m | El suelo de la casa va a la altura de la calle de su puerta, y por las demás calles asomaba fuera | Detrás de cada pared, el suelo sigue a la calle de esa pared (`frentes`, en `casas.puertas`). Los de más de 0,3 m bajan de 3 km, en el mapa de diciembre, a 0,8 |
| Un edificio de once plantas subido a un talud de 20 m en el Passeig Marítim | La puerta iba siempre en la calle de arriba, y el Catastro no dice desde cuál cuenta las plantas | Con más de 3 m entre las dos, va en la que case con la cubierta medida por el IGN (`desde_abajo`): 112 casas pasan a la de abajo |
| 25 casas en el aire en las cuestas más fuertes | El muro de debajo del piso medía 8 m fijos | Llega hasta el suelo (`footing`, en `shells.rs`). Vale para todas las ciudades |
| Coches por una calle que sube un 45 % (Carrer Carme Guardia) | El relieve sigue ahora al del IGN, que la da así; en diciembre estaba rebajada al 20 %, y el suelo de al lado, unos 7 m más bajo que el del IGN | Las calles de barrio que suben más de un 30 % en 20 m no llevan tráfico (`SIN_COCHES`, en `genera.py`): son 4, con 256 m |
| Gente que atraviesa tapias al dar la vuelta a la manzana | El recorrido solo evitaba las casas, y un patio con tapia puede llegar hasta el bordillo | Rodea también las parcelas (`paseos`, en `superficies.py`). Quedan 170 choques; eran 2.779 en el mapa de diciembre, y 4.096 al poner más recorridos |
| Tapias en mitad de la calzada: 7,3 km | La calle se dibuja con el ancho que da el IGN, y a veces se mete en la parcela del Catastro | La tapia se echa atrás, a 0,45 m del bordillo (`muros`, en `tesela.py`) |
| Coches que atraviesan el pretil de un puente, en 20 sitios | Todo el borde del tablero llevaba pretil, menos su entrada, también donde sale otra calle | Sin pretil donde sale una calle y fuera está el suelo a la misma altura (`tableros`, en `puentes.py`). Quedan 5, donde fuera falta el suelo |
| Suelo de la calle dentro de 1.380 casas en las que se entra | La casa tiene un solo piso, y la acera de una calle en cuesta sube más que él | El piso sube hasta 35 cm (`ESCALON`). Quedan 567 con más de 5 cm |
| El equipo se quedaba casi sin memoria | Con ocho procesos, el programa llega a ocupar 15 GB | Usar `--hilos 4` |
| El suelo no casaba con el puente en 147 de 233 entradas, hasta 4 m | Se comprobaba antes del último alisado del terreno | Fijar el suelo en cada entrada y medir sobre el relieve final |
| La calzada de un viaducto desaparecía bajo tierra | Triángulos de punta a punta del puente, que cortaban la curva | Triángulos cortos, y bajar la tierra que asoma |
| Una glorieta se hundía 7 m | La calle de al lado bajaba para pasar por un puente que no era el suyo | Cada calle solo se rebaja en sus propios cruces |
| Junto a Cabrera no había mar | La lámina de agua medía 15 km desde la plaza | Alargarla hasta donde alcanza la vista |
| Los muelles salían como tierra con árboles | Los barcos y las grúas tienen altura en el modelo de vegetación | Hormigón, y sin árboles, en las zonas de puerto del IGN |
| Tirones de más de 100 ms al moverse | Las casas de cerca entraban enteras en un fotograma | Meterlas por partes |
| El juego se cierra al arrancar | Otro programa ocupaba 4 de los 8 GB de la gráfica | Cerrar lo demás: el municipio necesita de 5 a 6 GB |

## 9. Guía para rehacer otra ciudad

Una ciudad nueva es una copia de `ciudades/ejemplo` que se cambia poco a poco: un cambio, una prueba. La guía completa, campo por campo, es [`docs/CIUDADES.md`](../CIUDADES.md); aquí está el orden y lo que Palma enseñó en cada paso.

### 9.1 Pasos

| Paso | Qué hacer | Se sigue cuando… |
| --- | --- | --- |
| 1. Copiar | Duplicar `ciudades/ejemplo` con un nombre en minúsculas, sin espacios ni acentos, y rellenar `city.toml` | La copia se abre |
| 2. Acotar | Elegir un cuadrado de 256 × 256 m con un lugar reconocible | Se sabe qué queda dentro y qué será fondo |
| 3. Reunir referencias | Catastro, ortofoto y fotos con licencia. Leer las condiciones **antes** de descargar | Cada fuente está anotada con su licencia |
| 4. Probar una manzana | Importar una sola y mirarla en el juego | Se reconoce y cumple los límites. Si no, se para ahí |
| 5. Completar casas | Una carpeta por parcela y su línea en `districts/` | El validador no da errores |
| 6. Trazar calles | Nudos, calles y manzanas, con el norte arriba | Ninguna calle cruza un edificio y los coches llegan a todos los carriles |
| 7. Colocar piezas | Árboles, bancos, farolas y edificios de relleno | No hay nada en la calzada y se puede pasar |
| 8. Hacer lo único | Monumentos y edificios singulares en `.glb`, con sus cajas de choque (`solid`) | Se reconoce el sitio en una captura |
| 9. Dar vida | Paseos de peatones, tiendas, encargos y, si hay, tren | Los paseos cruzan por los pasos |
| 10. Comparar | Captura y foto con el mismo encuadre; anotar diferencias y corregir | La lista de diferencias está cerrada o aceptada |
| 11. Medir | Fluidez con el equipo libre, antes y después | Se cumple el mínimo fijado |
| 12. Enviar | Validador, vuelta a pie y en coche, autoría y licencias | La lista de envío de `docs/CIUDADES.md` está completa |

**Mínimo de fluidez usado en Palma:** 60 fps en el segundo más lento y ningún fotograma de más de 33 ms, a 1920 × 1080 en una RTX 4060.

### 9.2 Medidas y límites

- Todo va en metros, como `[x, z]`: x crece hacia el este y z hacia el **sur**.
- El distrito `[1, 0]` va de x 256 a 512 y de z 0 a 256. Las casas se colocan en cuadros de 16 m.
- La acera está a 0,15 m. Lo que no es manzana es calzada.
- Entre dos nudos deben quedar al menos 8 m de carril, descontando `stop_before`.

| Parcela | Triángulos de cerca / medio / lejos | Triángulos de choque | Piezas rompibles |
| --- | --- | --- | --- |
| 16 × 16 m | 6.250 / 1.875 / 375 | 625 | 64 |
| 32 × 32 m | 25.000 / 7.500 / 1.500 | 2.500 | 512 |
| 64 × 64 m | 100.000 / 30.000 / 6.000 | 10.000 | 1.280 |

**Lo que el juego aún no hace en la rama principal:** más de un distrito en cuadrícula, avenidas con mediana de norte a sur, encargos nuevos, ni gente o ropa distinta por ciudad.

### 9.3 Órdenes

```bash
# Abrir la ciudad
OC_CIUDAD=mi_ciudad cargo run --release -p city_app

# Comprobarla; con --all enseña también lo que está bien
cargo run -p city_tools -- validate mi_ciudad

# Empezar en otro punto (x,z)
OC_START="330,150" OC_CIUDAD=mi_ciudad cargo run --release -p city_app

# Captura con encuadre fijo: posición de la cámara ; punto al que mira
OC_CIUDAD=mi_ciudad OC_HIDE_HUD=1 OC_CAM="x,y,z;tx,ty,tz" OC_SCREENSHOT=captura.png cargo run --release -p city_app
```

### 9.4 Tres ciudades, tres caminos

Murcia y Santander parten de proyectos ajenos; Palma, del Catastro y de dibujo a mano. Cada una tiene su documento: [Murcia](murcia.md), traída de un juego ajeno, y [Santander](santander.md), hecha con los datos de un mapa. Los datos son del 28/12.

| | Palma | Murcia | Santander |
| --- | --- | --- | --- |
| Origen | Catastro e IGN; la plaza, a mano | `murcia3d` y `murcia-3d`, con calles trazadas sobre la foto del PNOA | `vuela-santander-mapas`, con datos de OpenStreetMap |
| Zona jugable | El término municipal: 3.560 cuadrados | 4 cuadrados a tamaño real | 3 cuadrados a tamaño real y el muelle |
| Casas en las que se entra | 62 a mano y 44.768 generadas (probadas unas pocas) | 9 | 66 |
| Relieve | Cuestas reales, del mar a la sierra, con puentes y 2 túneles | Cuestas reales, casi llano, con el río más bajo | Cuestas reales y un túnel |
| Cómo se rehace | Un programa; la plaza, a mano | Programas y retoques a mano | Un programa genera casi todo |
| Licencia | CC-BY-4.0 | CC-BY-4.0 | ODbL-1.0 |

**Lo que aportan a las demás**

- **Murcia:** agrupar materiales bajó la extracción de 64 s a 7 s (de 730 a 43 materiales). También añade puertas a salas interiores, ríos, banderas y luces de noche.
- **Murcia:** un reinicio borró un programa guardado en la carpeta temporal. Los programas que generan la ciudad van en `tools/ciudades/<ciudad>/`.
- **Santander:** la ciudad se regenera en alrededor de un minuto y sale siempre igual, así que nada generado se edita a mano.
- **Santander:** las calles con tráfico se limitan al 14 % de pendiente para poder conducir.

### 9.5 Qué anotar para aprender unos de otros

Se propone que cada ciudad tenga un documento con este mismo índice y, como mínimo, esta ficha:

| Campo | Qué escribir |
| --- | --- |
| Zona y tamaño | Cuadrados usados y qué se ha comprimido u omitido |
| Fuentes | Enlace, versión, licencia y texto de atribución |
| Cambios | Antes, después y motivo |
| Descartes | Qué se probó, por qué no sirvió y qué se usó |
| Errores | Síntoma, causa y solución |
| Mediciones | Equipo, resolución, escena, y fps antes y después |
| Cambios del juego | Qué hizo falta tocar fuera de la carpeta de la ciudad |
| Para reutilizar | Piezas, programas o modelos que sirven a otras ciudades |

## 10. Pendientes y puntos por confirmar

La plaza y el municipio se juegan. El municipio lo han recorrido pruebas automáticas; falta que lo juegue una persona. Quedan defectos anotados y decisiones que corresponden a quien dirige el proyecto.

**Pendiente en el municipio**

- **`OC_PRUEBA=cuestas` falla en «tráfico».** En la calle que elige sola, (−1782, 4185), algún coche se separa del suelo hasta 0,31 m; el límite es 0,15. Con el mapa de diciembre, en esa misma calle se separa 0,15. Lo que ha cambiado ahí es la cuesta: el mapa sigue ahora el relieve del IGN y sube un 30 %, y antes un 16.
- **32 calles con tráfico suben más de un 20 %**, el máximo que admite el juego (`MAX_STREET_SLOPE`); en diciembre eran 2. Otras 4 pasan del 30 % y no llevan tráfico. Dar más peso a `CUESTA_MAX`, en `relieve.py`, debería bajarlas; no se ha probado, y las alejaría del IGN.
- **Para comparar dos mapas con `cuestas`** hay que darle la misma calle, con `OC_PRUEBA_CASOS=x,z,x,z`: sola elige la más empinada con tráfico, y no es la misma en los dos. En Carme Guardia (`-66,3926,-85,3932`) el tráfico falla igual con ambos, en (44, 3781): de −0,45 a +0,40 antes y de −0,43 a +0,31 ahora.
- **En Carme Guardia la policía puede no llegar.** Desde que no lleva tráfico, la patrulla se queda a 20 m o a 51, y en 2 de 3 pasadas ningún agente se bajó en 45 s; en la otra tardó 44. Con tráfico llegaba en 15. Las otras tres calles sin tráfico no se han probado.
- **Fluidez con calidad alta, en marcha.** A 1920 × 1080, en una RTX 4060 y a 20 m/s, tres de los siete sitios no llegan a 60 fps en el segundo más lento. Ningún fotograma pasa de 33 ms. Se midió en una pantalla invisible, que obliga al procesador y a la gráfica a esperarse; en un monitor no se ha medido.

  | Sitio | Quieto, alta | En marcha, alta | En marcha, media |
  | --- | --- | --- | --- |
  | Plaza | 61 fps | **57 fps** | 65 fps |
  | Bellver | 62 fps | **56 fps** | 63 fps |
  | Catedral | 63 fps | **52 fps** | 62 fps |
  | Aeropuerto | 106 fps | 114 fps | sin medir |
  | Platja de Palma | 85 fps | 76 fps | sin medir |
  | Son Moix | 79 fps | 88 fps | sin medir |
  | Puerto | 83 fps | 76 fps | sin medir |

  El 1/1, sin esperar a la pantalla (`OC_NO_VSYNC=1`) y con calidad alta, el mapa nuevo va como el de diciembre: 87 fps en la Plaça d'Espanya (antes, 86), 87 en la Catedral (86) y 111 en el Carrer dels Hostals (109). En el Carrer Ample de la Mercè no llega a 60 con ninguno de los dos: 56 y 53 en dos pasadas, y antes 48 y 43.

- El juego ocupa entre 5 y 6 GB de memoria de la gráfica. Si otro programa ocupa el resto, se cierra.
- En la pista más empinada de Cabrera, cerca de (5712, 17236), un coche del tráfico llegó a quedar a 17 cm del suelo; el límite de la prueba es 15.
- Jugarlo a mano, con teclado y pantalla. Hasta ahora lo han recorrido pruebas automáticas, sin ventana.
- Entrar y romper más casas. De las 44.768 se han probado unas pocas.
- Dentro de 567 casas en las que se entra asoma más de 5 cm de suelo de la calle; en 37, más de un metro. Son calles muy empinadas: haría falta que una casa pudiera tener el piso a dos alturas.
- Dos cruces de calle con el metro, en (−40, −1189) y (−260, −1421), siguen a nivel: el metro va bajo tierra y no se dibuja.
- En cinco sitios un coche atraviesa el pretil de un puente, porque fuera no hay suelo a su altura: (−2184, −1962), (1924, −1017), (1933, −1020), (583, −1377) y (580, −1375).
- La gente todavía atraviesa tapias en 170 sitios, sobre todo paredes de piedra seca al borde del campo.
- Junto a las entradas de puente quedan escalones en el borde de fuera, entre la barandilla y la ladera: 40 pasan de 0,3 m, y el mayor, en (−307, −1490), llega a 1,5. Por donde van los coches, ninguno pasa de 0,11 m.
- Las calles estrechas de fuera del casco salen de losas y sin coches, como las del casco, aunque el IGN las da por asfaltadas: 2.271 tramos y 247,7 km, casi todos con menos de 7 m entre parcelas. Desde el 1/1 también las de dos barrios que antes contaban como campo (Rosas, Azucenas y Geranios, y Cas Castellà): 22 tramos y 3,3 km menos de tráfico. La regla está en `reparte`, de `calles.py`.
- Los paseantes van siempre a la altura de la acera: donde su camino pisa la calzada, quedan 15 cm en alto.

**Pendiente en Palma**

- La torre oscura se cruza con un edificio de pisos (anotado el 23/12).
- Un edificio de la acera norte sobresale unos 30 cm sobre el bordillo.
- Faltan fotos propias de las fachadas: de frente, en día nublado y una por fachada.
- Las tiendas de los bajos son un efecto visual: no se entra en ellas.
- Las calles del barrio en cuadrícula tienen menos detalle que la plaza.
- El guardado no conserva farolas y bancos rotos, tráfico ni encargo a medias.
- Con calidad alta, el 1 % de fotogramas más lentos tarda 19,8 ms o más; el objetivo es 16,7 ms.

**Por confirmar**

1. ¿Qué se hace con los coches y la música de origen comercial antes de publicar? No están en git, pero sí en el equipo de desarrollo.
2. ¿Vale que el municipio vaya girado 41,5° para conservar la plaza dibujada a mano?
3. ¿Se quita del repositorio el barrio inventado en cuadrícula, o se queda para pruebas y mediciones?
4. ¿Se guarda por escrito el permiso del autor de `murcia3d`? Consta que lo hay, pero su proyecto no tenía licencia publicada.
5. ¿Se rebajan al 20 % las 32 calles con tráfico que lo pasan? Dejarían de seguir el relieve del IGN, y hay que volver a dibujar Palma.
6. ¿Pasan a asfalto las calles estrechas de fuera del casco, que ahora son de losas? El IGN las da por asfaltadas: son 2.271 tramos y 247,7 km. Hay que cambiar `reparte`, en `calles.py`, y volver a dibujar Palma.

## 11. Referencias

Cada dato de este documento sale de una de estas fuentes. En los documentos del proyecto está el detalle que aquí se resume.

**Documentos del proyecto (`docs/`)**

| Tema | Archivo |
| --- | --- |
| Hacer una ciudad, paso a paso | [`CIUDADES.md`](../CIUDADES.md) |
| Importar edificios reales | [`PLAN_IMPORTAR_MAPA.md`](../PLAN_IMPORTAR_MAPA.md) |
| Licencias de cada fuente | [`FUENTES_Y_LICENCIAS.md`](../FUENTES_Y_LICENCIAS.md), [`RECURSOS_REUTILIZABLES.md`](../RECURSOS_REUTILIZABLES.md) y [`CREDITS.md`](../../CREDITS.md) (en la raíz) |
| Plaza realista | [`PLAN_PLAZA_REALISTA.md`](../PLAN_PLAZA_REALISTA.md) y [`PLAZA_FASE0.md`](../PLAZA_FASE0.md) a [`PLAZA_FASE4.md`](../PLAZA_FASE4.md) |
| Repetir piezas con variación | [`KIT_MODULAR.md`](../KIT_MODULAR.md) |
| Límites por parcela | [`04_PIPELINE_ARTE_Y_PARCELAS.md`](../04_PIPELINE_ARTE_Y_PARCELAS.md) y [`crates/city_tools/budgets.toml`](../../crates/city_tools/budgets.toml) |
| Fluidez y aspecto | [`TIRONES.md`](../TIRONES.md) y [`ASPECTO.md`](../ASPECTO.md) |
| Revisiones de vídeo | [`REVISION_VIDEO.md`](../REVISION_VIDEO.md) y [`REVISION_VIDEO_23.md`](../REVISION_VIDEO_23.md) |
| Coches y conducción | [`COCHES.md`](../COCHES.md) y [`CONDUCCION.md`](../CONDUCCION.md) |
| Decisiones numeradas | [`DECISIONES_FASE1.md`](../DECISIONES_FASE1.md) (2.43 ciudades, 2.44 coches) |
| Instalar el entorno | [`ENTORNO_DESARROLLO.md`](../ENTORNO_DESARROLLO.md) |

**Datos y materiales**

- Catastro INSPIRE, servicio de edificios: `https://ovc.catastro.meh.es/INSPIRE/wfsBU.aspx`
- Catastro INSPIRE por municipio (ATOM): [edificios](https://www.catastro.hacienda.gob.es/INSPIRE/buildings/ES.SDGC.BU.atom.xml), [parcelas](https://www.catastro.hacienda.gob.es/INSPIRE/CadastralParcels/ES.SDGC.CP.atom.xml) y [direcciones](https://www.catastro.hacienda.gob.es/INSPIRE/addresses/ES.SDGC.AD.atom.xml)
- IGN: alturas del suelo (`https://servicios.idee.es/wcs-inspire/mdt`), alturas de vegetación y edificios (`https://wcs-mds.idee.es/mds`) y objetos geográficos (`https://api-features.idee.es`)
- [Ortofoto PNOA, Instituto Geográfico Nacional](https://www.ign.es/wms-inspire/pnoa-ma)
- [Wikimedia Commons](https://commons.wikimedia.org/)
- [Poly Haven, licencia](https://polyhaven.com/license)
- [murcia3d](https://github.com/mazarzycki/murcia3d), [murcia-3d](https://github.com/Fedeparg/murcia-3d) y [vuela-santander-mapas](https://github.com/diegoctal/vuela-santander-mapas)

**Licencias y condiciones de uso**

- [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/legalcode) y [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/legalcode)
- [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/) y [atribución de OpenStreetMap](https://www.openstreetmap.org/copyright)
- [Normas de Google para mapas y Street View](https://about.google/brand-resource-center/products-and-services/geo-guidelines/), consultadas el 22/12/2026
- [Condiciones de Google Maps](https://www.google.com/help/terms_maps/), versión del 27/01/2026

**Legislación relacionada**

- [Ley 37/2007](https://www.boe.es/buscar/act.php?id=BOE-A-2007-19814), sobre reutilización de la información del sector público
- [Ley 14/2010](https://www.boe.es/buscar/act.php?id=BOE-A-2010-10707), sobre infraestructuras y servicios de información geográfica, que transpone la Directiva 2007/2/CE (INSPIRE)
- [Real Decreto 1071/2007](https://www.boe.es/buscar/act.php?id=BOE-A-2007-15822), sistema geodésico de referencia oficial en España
- Norma 8.2-IC, Marcas viales, de la Instrucción de Carreteras: medidas de las marcas de la calzada
- [Real Decreto Legislativo 1/1996](https://www.boe.es/buscar/act.php?id=BOE-A-1996-8930), texto refundido de la Ley de Propiedad Intelectual

Las leyes se citan como marco; este documento no contiene una valoración jurídica. No se aplicaron normas UNE ni ASME: los derrumbes son una simulación de juego, no un cálculo de estructuras.

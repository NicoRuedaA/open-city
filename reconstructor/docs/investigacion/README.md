# Preparar una zona antes de modelar

Empieza con un recorrido corto. En Calle Ancha seguimos la acera, identificamos dos miradores y llegamos al bajo de Óptica Americana. En la Catedral subimos desde la plaza hasta el umbral. Esta diferencia determina qué medir, dónde poner las cámaras y qué prueba repetir al final.

![La Catedral y el acceso como piezas separadas](../casos/catedral-portada.webp)

## Reúne las fuentes

Desde la raíz, tras [instalar Node y uv](../../README.md#instalar), ejecuta una consulta por zona. El [programa](../../tools/zones/dossier.py) reutiliza cada descarga por URL. Los servicios externos pueden cambiar su cobertura o limitar peticiones. El radio admitido va de 10 a 200 m.

```bash
npm run dossier -- examples/catedral/zona.json --fotos 2
npm run dossier -- examples/calle-ancha/zona.json --fotos 2
npm run dossier -- examples/calle-ancha/zona.json --fotos 2 --offline
```

Para otro sitio copia [zona.json](../../examples/calle-ancha/zona.json) en `data/`. Cambia `id`, `title`, `lat`, `lon`, `radius` y `epsg`. El centro es el pivote de la pieza. Usa un identificador nuevo por revisión para conservar los resultados. Puedes omitir `ref` si buscas una finca, y `axis` si no estudias una calle. Quita los modelos y vistas de ejemplo hasta preparar los tuyos. En España peninsular y Baleares comprueba si corresponde EPSG 25829, 25830 o 25831.

| En `data/dossiers/<id>/` | Para qué sirve |
| --- | --- |
| `manifest.json` | Guarda la petición, las rutas de caché, la fecha de descarga UTC, los errores y los recuentos. La fecha del vuelo o la foto se comprueba aparte. |
| `planta.png` y `planta.webp` | Catastro sobre PNOA-MA. La referencia elegida se marca en amarillo. |
| `partes.json` y `lidar.json` | Polígonos completos para el lote y, cuando hay coincidencia de referencia, ficha individual con patios. |
| `frentes.json` | Frentes candidatos por lado del eje y negocios próximos según OSM. Sin eje la lista queda vacía. |
| `camaras.json` | Posiciones disponibles en Panoramax, separadas al menos 8 m en la selección. Abre sus enlaces y comprueba la orientación. |
| `fotos.json` | Candidatas de Commons con autor y licencia. Con `--fotos 2` descarga como máximo dos JPEG etiquetados CC0 o CC BY. Revisa siempre autor, variante de licencia, fecha y contenido. |

El programa consulta hasta 50 resultados de Commons y 100 de Panoramax. Una búsqueda puede devolver fotos de hidrantes o de un acto temporal. Abre los archivos antes de usarlos. Si falta una fuente, revisa `errors`: el proceso indica fallo aunque haya podido completar otras capas. Sin Catastro se conservan las consultas y se interrumpe el cálculo de huellas. Guarda todo el dossier en privado. [Fuentes y condiciones](../casos/README.md).

## Mide el barrio por lotes

```bash
npm run alturas -- data/dossiers/calle-ancha --plan
npm run alturas -- data/dossiers/calle-ancha --cache data/lidar/laz
```

La segunda orden necesita los [LAZ completos del plan](../lidar/README.md#2-consigue-los-laz). También admite `--indice data/enlaces.json` o `--cnig`. Para medir **solo Casa Cabot** usa `npm run lidar -- data/dossiers/calle-ancha/lidar.json --cache data/lidar/laz`. La muestra de Feria no cubre estas dos zonas.

El [barrido](../../tools/zones/alturas.py) recorta la nube una vez y usa un índice espacial para buscar vecinos. Para cada parte mide clase 6 medio metro hacia el interior y suelo de clase 2 en una banda de 1 a 6 m. Conserva los patios. Solo procesa las partes que caben enteras con ese margen en el 97 % central del ancho de la zona. La medición individual usa una base común para todo el edificio. En el lote cada parte usa su propio suelo próximo.

| Prueba del 29 de diciembre de 2026 | Partes sobre rasante | Completas con margen | Con percentiles | Marcadas para revisar |
| --- | ---: | ---: | ---: | ---: |
| Calle Ancha, radio de 95 m | 438 | 235 | 116 | 132 |
| Catedral, radio de 80 m | 253 | 98 | 45 | 77 |

Las dos últimas columnas se solapan. En `alturas.json` se marca una parte si tiene menos de 20 puntos de suelo o cubierta, o si el suelo entre p10 y p95 varía más de 0,50 m. En este último caso puede haber percentiles y aviso a la vez. No apliques esas alturas a ciegas. [Lee el perfil del edificio](../lidar/README.md#3-lee-la-nube) y decide qué representa cada grupo de puntos.

### Sin descargar LAZ

Si el CNIG responde 403 o solo necesitas una primera altura, usa `--mds`. Descarga del [servicio WCS del IGN](https://wcs-mds.idee.es/mds?service=WCS&request=GetCapabilities) un recorte del modelo de superficies de edificios, con una altura sobre el suelo cada 2,5 m. No hacen falta navegador, cuenta ni teselas, y sirve para los husos 29, 30 y 31.

```bash
npm run alturas -- data/dossiers/calle-ancha --mds
npm run alturas -- examples/feria/lidar/puerta.json --mds
```

La primera orden mide las partes del dossier. La segunda mide una [ficha con cuerpos propios](../../examples/feria/lidar/puerta.json), útil cuando Catastro da un monumento entero como una sola parte. El resultado queda en `data/dossiers/<id>/alturas-mds.json`, junto a `alturas.json`, para contrastar las dos medidas.

| Contraste en la Feria | LiDAR 2025, p50 / p95 | `--mds`, p50 / p95 |
| --- | ---: | ---: |
| Pabellón sur | 9,07 / 9,93 m | 9,00 / 9,75 m |
| Cuerpo central | 12,97 / 17,31 m | 14,00 / 17,00 m |

En las ocho partes catastrales del recinto que se miden con ambos, la diferencia típica entre medianas es de 0,38 m y ninguna llega a 1,5 m. Son pocas y de un mismo conjunto: comprueba otra zona antes de generalizar.

- **Procede del primer vuelo LiDAR.** Un edificio posterior falta o conserva la altura del anterior. Compara con la ortofoto.
- **Solo cuentan celdas enteras dentro de la huella.** Las piezas pequeñas o estrechas quedan pendientes: en Calle Ancha se miden 53 de 235 partes. Con menos de seis celdas no hay percentiles.
- Una torre fina pierde la punta. Usa los LAZ para aleros, cumbreras y remates.
- Se marca para revisar una parte con más de una cuarta parte de la huella sin cubierta, o con cubiertas a más de 3,1 m entre p20 y p80.

Atribución: *Obra derivada de MDSnE2,5 CC-BY 4.0 [scne.es](https://www.scne.es/)*.

## Deja una investigación que otro pueda retomar

Anota por afirmación la pieza, la fuente, la fecha y una de cuatro etiquetas. **[V]** es una medida comprobada, **[O]** una observación visual, **[E]** una estimación y **[NV]** una incógnita. Un proyecto municipal explica la intención de la obra. Contrástalo con una foto posterior, alinea el plano con tres puntos fijos y mide el error en un cuarto. Conserva las discrepancias en la [entrega del agente](../agentes/README.md).

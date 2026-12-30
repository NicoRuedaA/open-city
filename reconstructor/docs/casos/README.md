# Casos de Albacete · fuentes y transformaciones

| Caso | Qué contiene | Qué comprobar |
| --- | --- | --- |
| [Puerta de Hierros](../feria/README.md) | Fotografías, receta Blender, dos distritos de Open City, puntos LiDAR | Los cinco pasos y la separación del frontón |
| [Catedral](../../examples/catedral/README.md) | Templo y escalinata a dos niveles de detalle, foto y cuatro cámaras | Desnivel, punto de vista y silueta lejana |
| [Casa Cabot](../../examples/calle-ancha/README.md) | Una fachada completa, dos GLB y cuatro vistas de estudio | Miradores, comercios y medianera |

## Imágenes y modelos

- [Catedral de San Juan de Albacete](https://commons.wikimedia.org/wiki/File:Catedral_de_San_Juan_de_Albacete.jpg), Hetemacaba, [CC0](https://creativecommons.org/publicdomain/zero/1.0/). Se incluye la miniatura JPEG de Wikimedia de 1280 px de ancho. El encuadre del render es aproximado.
- Renders de Rubén Moyano bajo [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), hechos en Blender 5.3.1, Cycles CPU, ocho muestras y cielo de estudio. [Receta](../../tools/zones/render.py). Los sufijos `-lod1` identifican la malla lejana, vista a propósito desde la misma cámara. Las dos fichas enlazadas arriba detallan las licencias y referencias de cada GLB.
- Las láminas `*-planta.webp` son composiciones del [generador de dossiers](../../tools/zones/dossier.py), con la planta seleccionada sobre ortofoto y, en Calle Ancha, clasificación de frentes. Elaboradas el 29 de diciembre de 2026. Atribuye a Rubén Moyano y conserva las menciones de las fuentes indicadas a continuación. El material de Feria tiene sus [créditos propios](../feria/README.md).

## Fuentes geográficas

- Dirección General del Catastro. Geometrías INSPIRE BU de los edificios, transformadas para el estudio. [Servicio y documentación WFS](https://www.catastro.hacienda.gob.es/webinspire/documentos/inspire-bu-WFS.pdf) y [licencia](https://www.catastro.hacienda.gob.es/webinspire/documentos/Licencia.pdf). Los originales GML permanecen en la copia privada.
- Obra derivada de PNOA-MA © Instituto Geográfico Nacional y de LiDAR-PNOA-cob3 2022–2025 CC-BY 4.0 [scne.es](https://www.scne.es/). [Ortofoto del IGN](https://www.ign.es/wms-inspire/pnoa-ma?SERVICE=WMS&REQUEST=GetCapabilities) y [nube del CNIG](../lidar/README.md#fuentes-y-licencia).
- [© colaboradores de OpenStreetMap](https://www.openstreetmap.org/copyright), ODbL. Eje de trabajo adaptado del trazado y candidatos de comercios consultados mediante [Overpass](https://overpass-api.de/). La presencia de una marca en el modelo histórico no acredita que el local siga abierto.
- [Panoramax](https://panoramax.fr/) y [Wikimedia Commons](https://commons.wikimedia.org/) aportan referencias de consulta. Verifica cada ficha antes de publicar material. El archivo de calle, la cartografía municipal privada y las fichas descargadas de cada dossier quedan excluidos del repositorio.

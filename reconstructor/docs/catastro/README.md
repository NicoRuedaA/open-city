# De las parcelas al frente de una calle

![Eje turquesa, tramos candidatos naranjas y contorno de Casa Cabot](../casos/calle-ancha-planta.webp)

[Plano de trabajo de Calle Ancha](../casos/README.md). La línea discontinua sigue la dirección del paseo. La finca amarilla incluye la fachada y la parte que se interna en la manzana.

## Encuentra el edificio correcto

1. Ejecuta `npm run dossier -- examples/calle-ancha/zona.json`. En el [WFS de edificios](https://www.catastro.hacienda.gob.es/webinspire/documentos/inspire-bu-WFS.pdf) pedimos `BU.BUILDINGPART` dentro del rectángulo UTM. Comprueba el huso de cada superficie. Conserva el identificador de parte y todos los anillos interiores.
2. Dibuja las partes sobre la ortofoto. Revisa dos esquinas y un tercer punto alejado. Un alero puede sobresalir de la parcela. Un patio puede tener un cuerpo construido debajo. En el juego tiene que quedar representado cada volumen que retires del edificio genérico.
3. Para seleccionar una finca copia el identificador anterior a `_part` en `ref`. Cuando Catastro devuelve varios polígonos, la ficha LiDAR conserva el índice al final. Los campos `outer` y `holes` distinguen el contorno y los patios. Un patio queda fuera del muestreo de cubierta.
4. Si el tramo continúa fuera del plano, crea un segundo dossier con solape y reconcilia referencias antes de modelar. Comprueba por separado la finca vecina y los elementos compartidos.

## Detecta los frentes candidatos

En [zona.json](../../examples/calle-ancha/zona.json), `axis` es una polilínea en metros relativos al centro, X al este y Z al sur. Recorre las dos aceras en el mismo sentido. Si inviertes el eje se intercambian izquierda y derecha. En Blender el punto en planta es (X, −Z).

El [selector](../../tools/zones/dossier.py) une las partes de una referencia para eliminar divisiones internas. Prueba las aristas exteriores de al menos 1 m. Proyecta el punto medio sobre el eje, descarta sus extremos y acepta distancias de hasta 11 m con valor absoluto del producto escalar de las direcciones unitarias mayor que 0,8. Así elimina muchos testeros. En una calle curva añade vértices al eje y examina manualmente las esquinas.

En `frentes.json`, `s` mide desde el inicio del eje hasta el primer punto medio aceptado. `meters` suma las aristas aceptadas y `edges` permite dibujarlas de nuevo. Un patio abierto, una segunda línea de fachadas o un chaflán pueden confundir la selección. Los negocios a 4 m o menos pasan al [inventario de verificación](../comercios/README.md). Contrasta distancia, portal y fotografía.

## Qué haría el agente

> Localiza 9369014WJ9196G en Calle Ancha. Dibuja su frente, comprueba los 16,32 m candidatos y explica dónde termina la finca. Conserva la esquina curva vecina y entrega las aristas, los locales dudosos y las tomas que faltan.

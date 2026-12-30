# Construir de fuera hacia dentro

![El detalle de Casa Cabot muestra el canto de las ménsulas, pilastras, vidrio y forja](../casos/calle-ancha-mirador.webp)

El [estudio de Casa Cabot](../../examples/calle-ancha/README.md) permite comprobar qué elementos hacen falta para reconocer una fachada a diez metros. Empieza por los huecos grandes. Espera a que los volúmenes encajen antes de modelar las volutas.

## Primera ronda · planta, apoyo y silueta

- Define el pivote en metros. Las fichas de zona usan X este, Y arriba y Z sur. El [renderizador](../../tools/zones/render.py) convierte (X,Y,Z) en (X,−Z,Y) y aplica el giro en radianes alrededor de la vertical. Unifica el origen de las piezas que se tocan.
- Divide la [huella completa](../catastro/README.md) por niveles. Dibuja por separado patio abierto, cubierta de local y terraza. Para faldones irregulares conserva las aristas de cumbreras, limatesas y huecos al triangular. Comprueba las normales desde arriba y desde el patio.
- [Mide aleros y remates](../lidar/README.md). En una plaza inclinada marca la cota de cada esquina y de cada rellano. En la Catedral las piezas tienen el mismo cero vertical aunque sus pivotes caen en zonas con distinta rasante.
- Guarda frontal, oblicua, detalle de llegada y vista alta. Congela esta versión, las medidas y las cámaras.

## Segunda ronda · relieve y paso libre

Abre [puerta.py](../../examples/feria/puerta.py) y sigue `pabellon()`. El contorno sube por la jamba, recorre 24 tramos del arco y baja por el otro lado. Se extruye en profundidad. Las dovelas se añaden después y el paso sigue vacío. El generador comprueba cada abertura a tres alturas y tres posiciones laterales.

Para molduras y placas, separa las superficies físicamente. En Albacete usamos cantos de 2–3 cm cuando la pieza lo permite. Revisa el perfil del balcón, el vuelo del mirador, los marcos retranqueados y la sombra de las persianas. Si una pieza aparece y desaparece al andar, comprueba caras coplanares y cruces con la pared. En el suelo inclina los bordes con el relieve y prueba la pisada.

```bash
blender -b --factory-startup --python-exit-code 1 -P tools/zones/render.py -- examples/calle-ancha/zona.json mirador
blender -b --factory-startup --python-exit-code 1 -P tools/zones/render.py -- examples/catedral/zona.json escalera
```

El primer ejercicio permite inspeccionar los balcones. El segundo muestra un apoyo con varios desniveles. Los dos cargan GLB existentes. Para editar la geometría importa los GLB en Blender y guarda una copia de trabajo en `data/`. Para construir desde código empieza con la [receta de Feria](../../README.md#modelar-en-blender).

**Entrega.** Deja una hoja con el detalle que fallaba, la corrección y una vista de control desde el otro lado. Revisa el GLB exportado, su [versión lejana](../optimizacion/README.md) y el [paso físico](../validacion/README.md).

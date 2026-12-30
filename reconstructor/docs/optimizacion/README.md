# Qué conservar cuando el edificio se aleja

| Cerca · LOD0 | Lejos · LOD1 |
| --- | --- |
| ![Casa Cabot con forja y balcones](../casos/calle-ancha-conjunto.webp) | ![Miradores simplificados](../casos/calle-ancha-conjunto-lod1.webp) |
| ![Catedral y escalera](../casos/catedral-conjunto.webp) | ![Catedral sin varios remates y con huecos en la base](../casos/catedral-conjunto-lod1.webp) |

Son renders de los [GLB de Albacete](../casos/README.md) desde cámaras idénticas. La vista cercana exagera a propósito lo que desaparece al cambiar de malla.

```bash
npm run auditar -- examples/calle-ancha/zona.json
npm run auditar -- examples/catedral/zona.json
npm run comparar -- docs/casos/catedral-conjunto.webp docs/casos/catedral-conjunto-lod1.webp
```

| Pieza | Triángulos LOD0 → LOD1 | Materiales | Diferencia entre centros de caja |
| --- | ---: | ---: | ---: |
| Casa Cabot | 11 981 → 2 200 | 14 → 12 | 0,050 m |
| Catedral | 48 422 → 8 483 | 6 → 6 | 0,699 m |
| Escalinata | 13 593 → 2 140 | 3 → 3 | 0,048 m |

La Catedral conserva la base de caja con 2 mm de diferencia, pero el centro cambia casi 70 cm. Faltan pináculos y se abre un hueco bajo la capilla izquierda en el estudio aislado. **Es un caso de revisión pendiente.** Comprueba qué tapa el terreno a la distancia real de cambio antes de recolocar el pivote. Mover el templo entero para igualar dos cajas puede separar la escalera.

## Orden de trabajo

1. Conserva apoyos, silueta, huecos transitables y volumen de cubierta. Simplifica barrotes, relieves y piezas muy finas. Exporta ambas versiones desde el mismo origen y revisa sus límites.
2. Cuenta materiales, primitivas y texturas además de triángulos. En Cabot hay catorce materiales en la versión próxima. Agrupa superficies compatibles y comprueba UV y colores antes y después. Para mobiliario repetido reutiliza una misma malla. La Feria tiene 19 colocaciones de 13 archivos.
3. Prueba la compresión y el formato de imagen en el importador de destino. Estos GLB didácticos llevan geometría descomprimida e imágenes PNG para abrirlos en Blender. Su tamaño no representa el coste del paquete optimizado de Albacete.
4. Repite una llegada y una retirada por la misma calle. Fija resolución, hora, clima y perfil. Registra llamadas, triángulos y tiempo de fotograma en el motor y repite en frío. El número de materiales del fichero no determina por sí solo las llamadas de una escena.

Para reproducir el control lejano ejecuta lo siguiente y revisa el resultado en `data/estudio/`.

```bash
blender -b --factory-startup --python-exit-code 1 -P tools/zones/render.py -- examples/catedral/zona.json conjunto --lod1
```

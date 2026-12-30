# Color, sombra y relieve

| Foto del alero | Modelo de estudio |
| --- | --- |
| ![Ladrillo y piedra con luz real](../feria/foto-detalle.webp) | ![Interpretación de ladrillo, arco y cornisa](../feria/modelo-detalle.webp) |

[Fotografía de Hetemacaba, CC0 y créditos del modelo](../feria/README.md). La cámara del render está estimada. El color de un píxel incluye iluminación, exposición y procesado de la imagen.

## Muestra la pared iluminada y la pared en sombra

```bash
npm run comparar -- docs/feria/foto-detalle.webp docs/feria/modelo-detalle.webp
```

Abre el HTML y pulsa en el centro de un paño. El pie muestra el color hexadecimal de ambas imágenes, calculado con la mediana por canal de una ventana de 5 × 5 píxeles. La posición es proporcional al encuadre. Comprueba que cae sobre el mismo material en ambas tomas. Evita bordes, reflejos, cristales y blancos saturados.

- Repite en tres zonas iluminadas, dos en sombra y un material neutro cercano. Anota la dispersión y guarda la toma original. En una calle estrecha la muestra más frecuente puede ser la sombra de la finca de enfrente.
- Usa el resultado como estimación de partida en sRGB. Ajusta la iluminación de la escena con el material neutro antes de retocar el color base. Contrasta otra hora o una segunda fachada del mismo material. Para el tejado comprueba la ortofoto y una vista oblicua.
- En Blender trata base de color como sRGB y normales y rugosidad como datos. Prueba la escala de la textura sobre un metro de fachada. Reserva la geometría para vuelos, siluetas y elementos que arrojen sombra. Mantén en el mapa de normales el poro y las juntas pequeñas.
- Reutiliza materiales y tintes de vértice donde el visor los soporte. Prueba la lectura del vidrio con el fondo real de la escena y mide el coste de sus transparencias. Contrasta el [modelo cercano y lejano](../optimizacion/README.md).

**Encargo de control.** Entrega una tabla de muestras con coordenadas, color, zona iluminada o sombreada y decisión. Repite desde la esquina y explica cualquier cambio de paleta entre rondas.

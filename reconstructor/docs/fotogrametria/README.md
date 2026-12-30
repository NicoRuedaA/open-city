# Ajustar una cámara a una fachada

Trabajamos con proyección de cámaras y medidas independientes. Una fotografía con perspectiva no determina por sí sola el fondo de un edificio. Para una reconstrucción multivista harían falta posiciones distintas y detalles comunes. El flujo de este repositorio permite comprobar manualmente el encuadre y la geometría.

| Referencia de Hetemacaba, CC0 | Cámara de trabajo |
| --- | --- |
| ![Campanario y rosetón entre ramas](../casos/catedral.jpg) | ![Misma fachada en Blender, con posición aproximada](../casos/catedral-foto.webp) |

[Fotografía y créditos](../casos/README.md). El modelo de la Catedral simplifica la talla y el rosetón. Las ramas de primer plano no sirven para registrar la fachada.

## Estima la toma

1. [Guarda una cámara](../../README.md#guardar-una-cámara) con altura del ojo, posición, rumbo, inclinación, campo vertical y tamaño del visor. Varias orientaciones desde la misma panorámica cuentan como una posición. Para estimar profundidad busca una segunda posición con paralaje.
2. Marca una vertical de la torre, el centro del rosetón y la línea superior de la puerta. Reserva otro punto como control. Mantén la forma medida de la fachada mientras corriges la cámara.
3. Sitúa el ojo en planta. Corrige el rumbo para centrar la portada y la inclinación para incluir la torre. Ajusta la distancia con la separación aparente entre farol y portada. Finalmente ajusta la óptica. Si toda la torre encaja salvo el remate, contrasta su altura en otra toma.
4. En la [vista foto](../../examples/catedral/zona.json) se ensayó un ojo en (−36,9, 1,9, −28) m y un campo vertical de 65°. La altura se refiere al origen local de la escena. La foto original carece de una cámara calibrada en este ejercicio. Clasifica el encuadre como estimado.

## Repite y superpón

```bash
npm run comparar -- docs/casos/catedral.jpg docs/casos/catedral-foto.webp
```

Abre el HTML impreso en la terminal. Mueve la cortina y selecciona **Opacidad de A** al 50 %. Fíjate en el borde oblicuo de la cornisa y en el farol derecho. El comparador conserva ambas imágenes dentro del HTML y escribe sus dimensiones y huellas SHA-256 en un JSON contiguo. Para tomas privadas protege también estos dos archivos.

Con dos fichas del capturador añade `--camaras data/antes.json data/despues.json`. Se cotejan latitud, longitud, rumbo circular, inclinación, altura, campo visual, eje y resolución de cada imagen. La coincidencia de las fichas no comprueba por sí sola la óptica aplicada por un motor. Una pareja sin fichas se marca como pendiente de verificación. Si las proporciones difieren, repite el render con el encuadre correcto.

### Varias vistas a la vez

Pasa dos carpetas para revisar una tanda completa. Se emparejan las imágenes con el mismo nombre, aunque cambie la extensión, y se reúnen en una página con una cortina por vista. Con `--fotos` aparece debajo la fotografía que se llame igual. Las que falten en una carpeta se listan al final.

```bash
npm run comparar -- data/antes data/despues --fotos data/fotos
```

La página lleva copias reducidas a 1600 px. Para medir color o registrar huellas SHA-256 compara la pareja por separado.

**Encargo de control.** Repite la oblicua de [Feria](../feria/README.md), identifica un elemento oculto por el mástil y comprueba la separación desde dentro del recinto. Registra el punto de vista desde el que cambia la conclusión.

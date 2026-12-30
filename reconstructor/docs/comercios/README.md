# Dos locales y tres candidatos

![En el GLB de Cabot, Singularu y Óptica Americana ocupan dos huecos contiguos](../casos/calle-ancha-locales.webp)

El [dossier de Calle Ancha](../../examples/calle-ancha/README.md) devuelve tres candidatos cerca de la fachada. En el modelo histórico de Cabot hay dos rótulos. Mompó se asignó a la esquina contigua. Esta es una revisión de la reconstrucción de Albacete, no un directorio comercial actualizado.

| Candidato OSM | Distancia al frente de Cabot en esta consulta | Decisión en el modelo |
| --- | ---: | --- |
| Singularu | 1,17 m | Hueco junto a la óptica |
| Óptica Americana | 1,17 m | Último hueco de la derecha |
| Mompó | 1,40 m | Revisar la esquina 9369013WJ9196G y evitar duplicarlo en Cabot |

## Del inventario al escaparate

1. Ejecuta `npm run dossier -- examples/calle-ancha/zona.json` y busca 9369014WJ9196G en `frentes.json`. Ordena los huecos mirando desde la acera opuesta. Confirma la calle y el portal y comprueba el local que da la vuelta a la esquina.
2. Guarda en privado una frontal y otra toma desde un punto distinto. Anota fecha, persiana, rótulo, banderola, vinilos, marco, retranqueo y vuelo del toldo. Una mudanza o una persiana bajada pueden explicar una discrepancia.
3. Localiza el original de la marca en la web del negocio, su dossier de prensa o la institución. Comprueba qué variante lleva esa sucursal y registra la procedencia y el permiso antes de publicar. Si falta autorización, deja la referencia en privado y marca el rótulo pendiente. Los textos del ejemplo son interpretaciones históricas.
4. Asigna cada pieza a un único responsable. Comprueba si el rótulo ya forma parte del edificio antes de añadir otro. Separa instalaciones temporales de las permanentes. En [La Verónica, de Cerro57](https://commons.wikimedia.org/wiki/File:La_Ver%C3%B3nica_%28Albacete._2025%29.jpg) el paso procesional tapa parte de los bajos.
5. Comprueba el atlas completo, margen entre recortes y UV dentro de la textura. Repite la oblicua, el acercamiento a 10 m y el cambio de detalle. Revisa si las letras atraviesan la cornisa o pierden contraste en sombra.

Copia [COMERCIOS.md](COMERCIOS.md) al dossier privado. Para practicar, renderiza el bajo con esta orden y marca en la ficha qué queda sin comprobar desde la calle.

```bash
blender -b --factory-startup --python-exit-code 1 -P tools/zones/render.py -- examples/calle-ancha/zona.json locales
```

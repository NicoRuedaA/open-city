# Aceptar una calle después de recorrerla

![Dos escaleras y un rellano en el modelo de la Catedral](../casos/catedral-escalera.webp)

Un peldaño puede estar bien dibujado y detener al personaje. Separa la inspección de la malla, la de los colisionadores y el recorrido real.

## Comprueba primero los archivos

```bash
npm run auditar -- examples/feria/city.toml
npm run auditar -- examples/catedral/zona.json
node --test tests/feria.test.mjs tests/zonas.test.mjs
```

El [auditor](../../tools/zones/audit.mjs) guarda en `data/auditoria/` las cajas mundiales, triángulos, primitivas, materiales y peso de los archivos únicos. Acepta una [ficha de zona](../../examples/catedral/zona.json) o los grupos de modelos de los distritos planos de Feria. Lee las cotas declaradas en los accesores GLB, aplica la jerarquía, el giro y la escala. No calcula la intersección exacta de triángulos ni simula el motor.

- `warnings` marca diferencias superiores a 25 cm entre centros de caja o 10 cm en la base de los dos niveles. Con un campo numérico `ground` en la colocación, compara la base con esa cota global y avisa por encima de 10 cm en valor absoluto. Un faldón enterrado a propósito necesita interpretación.
- `overlaps` lista índices y tamaños de intersecciones de cajas de más de 5 cm en los tres ejes. Una escalera junto al templo puede compartir caja por diseño. En Feria hay 42 pares candidatos. Revisa las piezas antes de retirar una fachada.
- Un GLB ausente o ilegible detiene la ejecución. Los avisos geométricos quedan en el informe. Para relieve real mide las esquinas en el mapa, especialmente al cruzar el borde del distrito.

## Un remate que cambia la altura libre

La [R6 de la Puerta de Hierros](../../README.md#modelar-en-blender) conserva los cinco pasos. Al probar los 4,20 m de altura del ejercicio en el paso estrecho norte, dos rayos a 4,19 m tocaban los remates de los extremos. La primera intersección al muestrear cada centímetro apareció a 4,13 m. El [dintel de colisión](../../examples/feria/scenery/d0_0.toml) comienza ahora a 4,12 m. La malla conserva su perfil. Esta es una comprobación del modelo y no una medición de gálibo de la puerta real.

## Comprueba el paso y su control negativo

1. En [Feria](../../README.md#modelar-en-blender) comprueba los 45 rayos que atraviesan la malla y las cajas de los cinco huecos en [la prueba](../../tests/feria.test.mjs). El dintel debe seguir bloqueando. Una abertura libre en Blender no garantiza el paso en el juego.
2. Cruza de ida y vuelta por el centro, luego a 15 y 30 cm a cada lado cuando quepa. Repite andando y corriendo. Prueba que las jambas sigan bloqueando. Si hay un salto, acota el primer punto donde cambia el apoyo y registra el obstáculo.
3. En una plaza elevada revisa el arranque, ambos descansos y el último peldaño. En patios distingue vacío, terraza y cubierta. Repite la carga después de salir del barrio y regresar.
4. Guarda la toma previa, la primera revisión y la final desde la misma cámara. Incluye versión, hora, perfil, captura real y resultado de la prueba negativa. Si solo tienes un render, deja el recorrido pendiente.

## Fallos que se repiten

| Síntoma | Investigación |
| --- | --- |
| La frontal cae dentro de la finca opuesta | Conserva la toma fallida, registra el obstáculo y añade una oblicua libre a distancia similar. |
| Desaparece una fachada | Revisa la finca sustituida, las partes traseras, el edificio genérico y vecinos que cargan más tarde. |
| Se lee un rótulo dos veces | Busca la pieza en el edificio y en el grupo de mobiliario. Revisa la finca de al lado. |
| Cambia el perfil de una torre | [Superpón los dos niveles](../optimizacion/README.md) antes de corregir el pivote. |
| Una señal flota en una cuesta | Verifica el soporte real de cada esquina y las caras del terreno que atraviesa la base. |

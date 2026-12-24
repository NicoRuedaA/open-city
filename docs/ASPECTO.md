# Aspecto de la imagen

Luz, cielo y efectos de cámara están en `crates/city_app/src/look.rs`. El modelo es el vídeo que pasó
Nico el 2026-12-24 (de colores planos a acabado de gran producción).

| Qué | Cómo | Apagar para comparar |
| :--- | :--- | :--- |
| Luz de tarde | Sol a 24° del suroeste y cielo `table_mountain_1_puresky`, estirado para que su sol coincida | — |
| Contraste | Curva suave en el revelado, no el ajuste `contrast` del motor (deja manchas) | — |
| Sombras finas | `ContactShadows` | `OC_CONTACTO=0` |
| Desenfoque de movimiento | `MotionBlur`, poco a pie y más conduciendo | `OC_DESENFOQUE=0` |
| Reflejos | `ScreenSpaceReflections` con nuestro cálculo (`reflections.wesl`) | `OC_REFLEJOS=0` |

## Reglas

- Los reflejos solo ven lo que se pinta en el paso diferido. Un material propio nuevo necesita también
  `deferred_fragment_shader`, como `water.wesl`; si no, sale blanco.
- Solo se refleja lo que está en pantalla. Lo que queda fuera se rellena con el cielo.
- Si se mueve el sol (`TO_SUN`), hay que cambiar `SUN` en `tools/materials/import_polyhaven.py` y
  ejecutar `import_polyhaven.py cielo`.
- Al subir de versión de Bevy hay que rehacer `reflections.wesl` a partir de su `ssr.wesl`.

## Coste

Tiempo de la gráfica por fotograma (RTX 4060, 1920 × 1080), con `OC_PERF=1 OC_PERF_GPU=1`:

| Vista | Total | Reflejos | Desenfoque |
| :--- | :--- | :--- | :--- |
| Explanada, sin los efectos nuevos | 6,3 ms | — | — |
| Explanada | 7,1 ms | 1,4 ms | 0,3 ms |
| Estanque | 7,2 ms | 1,4 ms | 0,3 ms |
| Conduciendo | 5,3 ms | 0,7 ms | 0,3 ms |

La primera versión (dos rayos y 24 pasos en todo) costaba 4,2 ms en la explanada. Ahora los suelos llevan un
rayo y la búsqueda, 14 pasos. El total de fotograma no se ha medido en una ventana normal.

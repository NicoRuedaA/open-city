# Plan: Plaça d'Espanya más realista, transitable y destruible

Fecha: 2026-12-22. Estado: **fase 0 hecha y aprobada** ([resultado](PLAZA_FASE0.md)); **fase 1 hecha y aprobada** ([resultado](PLAZA_FASE1.md)); **fase 2 hecha y aprobada** ([resultado](PLAZA_FASE2.md)); **fases 3 y 4 hechas**, a la espera del visto bueno ([fachadas](PLAZA_FASE3.md), [mobiliario y luz](PLAZA_FASE4.md)).

## Índice

1. Objetivo
2. Qué se puede esperar
3. Fuentes permitidas
4. Reglas para todo lo nuevo
5. Fase 0: prueba pequeña
6. Fases siguientes
7. Medición y aceptación
8. Pendiente de Nico
9. Referencias

## 1. Objetivo

Acercar la plaza al aspecto real sin perder la base del juego: se puede recorrer y se puede
destruir.

## 2. Qué se puede esperar

- El fotorrealismo no está garantizado. El objetivo es que se vea más realista que ahora.
- La mejora viene de los materiales, la luz y el detalle de los modelos.
- De lejos y a media distancia es donde más puede acercarse a una foto. De cerca se notará que
  es un juego, sobre todo en fachadas, personas y coches.
- Las fachadas de las que no haya foto tendrán un estilo creíble de Palma, no una copia exacta.

## 3. Fuentes permitidas

| Fuente | Para qué | Licencia |
| :--- | :--- | :--- |
| Ortofoto PNOA (IGN) | Árboles, carriles, isletas, pabellones y cubierta del Intermodal | CC BY 4.0 |
| Catastro INSPIRE | Huellas y plantas (ya en uso) | Con atribución |
| Wikimedia Commons (8 fotos elegidas) | Monumento, setos, pavimento, papelera y fachadas; solo referencia visual | CC0, CC BY y CC BY-SA, según la foto |
| Poly Haven | Texturas y vegetación | CC0 |
| Fotos propias de Nico | Fachadas; también como textura, sin personas, matrículas ni marcas | Propia |

La ortofoto muestra la plaza en obras: no sirve de guía para el suelo junto al monumento.

**No se usan:**

- **Google Maps y Street View.** Sus normas prohíben capturar Street View y crear datos a partir
  de sus imágenes.
- **OpenStreetMap.** Excluido en [FUENTES_Y_LICENCIAS.md](FUENTES_Y_LICENCIAS.md).

## 4. Reglas para todo lo nuevo

- **Transitable:** colisión ajustada a la forma, sin cerrar pasos ni invadir la calzada.
- **Destruible:** usa el sistema actual de rotura (`Breakable` y el grafo de apoyos).
- **Sin copiar:** ninguna textura sale de fotos de terceros.
- **Atribución:** cada fuente nueva se anota en `FUENTES_Y_LICENCIAS.md` antes de usarla.

## 5. Fase 0: prueba pequeña

El monumento a Jaume I, su suelo y una fachada, terminados al máximo nivel.

1. Sacar en el juego vistas parecidas a las de las fotos libres.
2. Hacer la lista de diferencias.
3. Mejorar materiales, luz y modelos solo en esa zona.
4. Presentar el antes y el después con los fps medidos.

Con ese resultado, Nico decide si se extiende a toda la plaza.

## 6. Fases siguientes

Solo si se aprueba la fase 0.

1. **Suelo y trazado:** carriles, isletas, pasos y losas.
2. **Monumento y jardín:** roca, inscripción, fuente, setos y palmeras.
3. **Fachadas:** miradores, balcones, persianas, cornisas y bajos comerciales.
4. **Mobiliario y luz:** farolas, marquesinas, papeleras y materiales.

Una fase, un commit y el visto bueno de Nico antes de seguir.

## 7. Medición y aceptación

Referencia: RTX 4060, 1920x1080, commit `f022bca`, con el equipo libre.

| Medida | Valor de partida |
| :--- | --: |
| Plaza intacta | 226 fps |
| Derribo, media | 79 fps |
| Derribo, segundo más lento | 61 fps |
| Peor fotograma del derribo | 28 ms |

Cada fase se acepta si:

- el derribo se mantiene en 60 fps o más en su segundo más lento, sin fotogramas de más de 33 ms;
- `cargo check` termina sin errores y no hay más tests fallidos que los 11 conocidos;
- lo nuevo se puede recorrer y romper, comprobado en el juego.

Antes de la fase 0 hay que medir la rama `peatones` con el equipo libre: su rendimiento está
sin confirmar.

## 8. Pendiente de Nico

- [x] Aprobar la fase 0.
- [x] Aprobar la fase 1.
- [x] Aprobar la fase 2.
- [ ] Aprobar la fase 3.
- [ ] Aprobar la fase 4.
- [ ] Fotos propias de las fachadas: de frente, con el día nublado y una por fachada.

## 9. Referencias

- Condiciones de Google Maps (27-01-2026): <https://www.google.com/help/terms_maps/>
- Geo Guidelines de Google (consultadas el 22-12-2026):
  <https://about.google/brand-resource-center/products-and-services/geo-guidelines/>
- PNOA, Instituto Geográfico Nacional: <https://www.ign.es/wms-inspire/pnoa-ma>
- Wikimedia Commons: <https://commons.wikimedia.org/>
- Mediciones: [TIRONES.md](TIRONES.md). Plan anterior: [PLAN_IMPORTAR_MAPA.md](PLAN_IMPORTAR_MAPA.md).

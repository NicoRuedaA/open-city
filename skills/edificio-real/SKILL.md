---
name: edificio-real
description: "Trigger: edificio real, monumento, plaza, fachada, catedral, medir alturas, murcia3d, reconstructor. Copia o corrige en el juego un sitio que existe."
license: MIT OR Apache-2.0
metadata:
  author: "NicoRuedaA"
  version: "1.0"
---

# Hacer un edificio real

## Cuándo se usa

Al añadir o corregir un edificio, una plaza o un monumento que existe. Para casas de relleno o inventadas basta con `docs/CIUDADES.md`.

## Normas

- Mide antes de modelar. Separa siempre **medido**, **visto en foto** y **a ojo**.
- Google Street View solo para mirar: ni publicar sus imágenes ni sacar de ellas modelos o texturas.
- OpenStreetMap no entra en Murcia ni en Palma: obligaría a cambiar su licencia.
- El cambio queda en un programa de `tools/ciudades/<ciudad>/`, no solo en el `.glb`.
- No toques lo que no has podido medir. El láser del IGN no sirve para torres, cruces ni remates finos.
- Rótulos y tiendas inventados. Ninguna marca real.

## Qué camino seguir

| Caso | Haz |
| :--- | :--- |
| Ya está en el juego, con mal alto o forma | Un programa que corrija su modelo. Ejemplo: `tools/ciudades/murcia/catedral.py` |
| Es de Murcia y no está | Mira primero si lo tiene murcia3d: [references/murcia3d.md](references/murcia3d.md) |
| No lo tiene nadie | Modélalo en Blender, con `reconstructor/METODO.md` |
| Hay que poder entrar | Además, `rooms.toml` (`docs/CIUDADES.md`, apartado 9) |

## Pasos

1. **Lee el cuaderno del mapa**, `docs/aprendizaje/<ciudad>.md`.
2. **Mide**, desde `reconstructor/` (órdenes en su `LEEME.md`): `dossier` para la planta y las fotos libres; `alturas … --mds` para los altos. Si el Catastro da el monumento como una sola pieza, dibuja sus trozos y mide cada uno.
3. **Compara con lo que hay** en el juego, trozo a trozo, en una tabla. Mira también las celdas de una en una: donde se juntan dos cuerpos, la media engaña.
4. **Confirma la forma** con una foto de licencia abierta. Que algo no se vea no significa que falte: búscalo antes en el modelo.
5. **Saca el «antes»** con `tools/comparar/comparar.py`. Añade a `vistas.json` una cámara desde la calle y otra desde arriba.
6. **Haz el volumen**, y después los detalles. En metros, con x al este y z al **sur**. Nombra los materiales como en `docs/ASPECTO.md` (`piedra`, `teja`…) para que se desgasten, y acaba en `@150m` lo que solo se ve de cerca.
7. **Colócalo** en `scenery/`, con sus cajas `solid`, y quita el relleno que ocupaba el sitio.
8. **Rehaz la luz** de la ciudad (`OC_HORNEAR=1`, en `docs/ASPECTO.md`).
9. **Revisa** con [references/revisar.md](references/revisar.md), y vuelve a medir el resultado.

## Qué se entrega

- El programa, el modelo y la ciudad actualizada, con `validate` sin errores.
- La tabla: real, antes y ahora.
- Imágenes de antes y después, desde las mismas cámaras.
- Fuentes nuevas en `docs/FUENTES_Y_LICENCIAS.md` y pasos en el `LEEME.md` de la ciudad.
- Lo aprendido, en `docs/aprendizaje/<ciudad>.md`, si le sirve a otro (`AGENTS.md`).
- Qué va a ojo y qué no se ha probado.

## Referencias

- [references/murcia3d.md](references/murcia3d.md): qué tiene murcia3d y cómo traerlo.
- [references/revisar.md](references/revisar.md): los fallos que más se repiten.
- `reconstructor/LEEME.md`, `docs/CIUDADES.md`, `docs/aprendizaje/murcia.md`

# Biblioteca de movimientos

901 movimientos para personas en 3D, a 60 fotogramas por segundo y con un mismo esqueleto de 54 huesos.

| Categoría | Movimientos |
|---|---:|
| Calle | 282 |
| Armas | 133 |
| Gestos | 116 |
| Acción | 112 |
| Oficios | 67 |
| Generales | 61 |
| Cotidianos | 56 |
| Especiales | 30 |
| UIP | 26 |
| Vehículos | 18 |

## Qué hay

- **`Motores/`**: un GLB por categoría, con todas sus animaciones y una figura de muestra. Es lo más cómodo para Blender o para un motor de juego.
- **`Paquetes/`**: los mismos movimientos comprimidos, en dos variantes, hombre (`h`) y mujer (`m`). Se leen con `lector.mjs`, en Node.
- **`Movimientos.csv`**: la lista completa, para buscar por nombre, título, categoría o duración.
- **`indice.json`**: la ficha de cada movimiento, con bucle, velocidad, objetos, parejas y transiciones.

## Usar los GLB

Importa los que necesites, deja visible una sola figura y reutiliza su esqueleto para los demás. Las medidas van en metros, con +Y arriba y +Z delante. `Bip01 Pelvis` ya lleva el desplazamiento: no sumes otra vez la velocidad.

| Bip01 | Unreal | Unity y Godot |
|---|---|---|
| Pelvis | pelvis | Hips |
| Spine, Spine1, Spine2 | spine_01, spine_02, spine_03 | Spine, Chest, UpperChest |
| Neck, Head | neck_01, head | Neck, Head |
| Clavicle, UpperArm, Forearm, Hand | clavicle, upperarm, lowerarm, hand | Shoulder, UpperArm, LowerArm, Hand |
| Thigh, Calf, Foot, Toe0 | thigh, calf, foot, ball | UpperLeg, LowerLeg, Foot, Toes |
| Finger0 a Finger4 | thumb, index, middle, ring, pinky | Thumb, Index, Middle, Ring, Little |

`R` y `L` son derecha e izquierda.

## Leer los paquetes

```js
import {readFile} from 'node:fs/promises'
import {paquete} from './Paquetes/lector.mjs'
const gestos = paquete(await readFile('Paquetes/gestos.npc'))
console.log(gestos.nombres)
const m = gestos.movimiento(gestos.nombres[0], 'm')
console.log(m.segundos, m.giros.length)
```

`node Paquetes/pruebas.mjs` comprueba que se leen todos.

## Límites

- Los GLB se abren en Blender, pero no se han probado en Unreal, Unity ni Godot.
- No incluye los objetos (armas, herramientas, sillas, vehículos). Los movimientos en pareja traen a cada persona por separado: `indice.json` dice con quién va cada una.
- Quedan fallos por corregir: pulgares que apoyan poco en algunos agarres, pliegues en la muñeca y cruces con escudos y mangas, según el cuerpo.

## Licencia

Creative Commons Atribución 4.0 (CC BY 4.0). Puedes usar los movimientos, modificarlos y venderlos, también en juegos comerciales, si citas al autor:

> Personas 3D, por Cdevida (https://github.com/Cdevida/personas-3D), CC BY 4.0

Las capturas de otros autores conservan su licencia. Están en `CREDITOS.md`, que tiene que acompañar a la Biblioteca.

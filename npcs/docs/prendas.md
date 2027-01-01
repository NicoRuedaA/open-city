# Prendas y complementos hechos fuera

El generador puede vestir a la gente con modelos hechos en otro programa
(Meshy, por ejemplo): chaquetas, zapatos, bolsos, mochilas… Cada prenda es una
carpeta con dos archivos, y para añadir una no hace falta programar:

```
garments/tailored-blazer/
    garment.toml    la ficha: qué es, dónde va, quién la lleva
    garment.glb     el modelo ligero, que hace un guion a partir del original
```

`garments/` va con el proyecto. `garments-local/` es igual, pero git no la
guarda: ahí va todo lo que lleve marcas o logotipos de verdad.

## Añadir una prenda

1. Crea la carpeta con su `garment.toml`. Lo mínimo:

   ```toml
   name = "Leather handbag"
   kind = "hand"

   [model]
   file = "Meshy_AI_Leather_Handbag_3D"   # como empieza el nombre del zip o del FBX
   height = 0.36                          # alto de verdad, en metros
   ```

2. Convierte el modelo (hace falta Blender). El original no se toca:

   ```sh
   blender -b --factory-startup --disable-autoexec --python-exit-code 1 \
       -P tools/import_garment.py -- garments/leather-handbag ~/Downloads/modelos
   ```

3. Míralo puesto. Solo lo llevan las personas a las que les va:

   ```sh
   cargo run --release -p face-app -- batch --town yes --body yes --clothes street \
       --presentation feminine --age 25-60 --count 4 --output fotos \
       --wear leather-handbag,tailored-blazer
   ```

4. También se eligen en el editor (`cargo run --release -p face-app`): «Whole
   body», ropa «Street», y sale una lista por cada sitio.

5. Si algo no queda bien, cambia la ficha y repite. Las pruebas
   (`cargo test --release -p closet`) comprueban todas las prendas de `garments/`.

## La ficha

`kind` dice dónde va, y con eso cómo se coloca:

| `kind` | Qué es | Cómo se mueve |
|---|---|---|
| `top` | Camiseta; quita la que llevaba | Se dobla con el cuerpo |
| `bottom` | Pantalón; quita el que llevaba | Se dobla con el cuerpo |
| `dress` | Vestido; quita las dos cosas | Se dobla, y la falda cuelga de la cadera |
| `jacket` | Chaqueta, abrigo o chaleco, encima de lo demás | Se dobla con el cuerpo |
| `shoes` | Zapatos, el par | Cada uno con su pie |
| `hand` | Bolso o bolsa en la mano izquierda | De una pieza, colgado de la mano |
| `back` | Mochila | De una pieza, con correas a medida |
| `waist` | Riñonera | De una pieza, con cinturón a medida |
| `belt` | Cinturón con lo que cuelgue de él | Se ciñe a la cintura; lo que cuelga no se deforma |
| `head` | Gorra | Va donde el generador pondría la suya, que ya aplasta el pelo |

Dos prendas del mismo sitio no van juntas. Lo que queda debajo se ajusta, y lo
que nadie puede ver se quita.

- `brand`: la marca, si la tiene. Es solo una nota: lo que la tenga va en
  `garments-local/`.
- `[wearer]`: `sex` (`feminine`, `masculine` o `any`) y `ages = [25, 60]`. Los
  menores no llevan ninguna, diga lo que diga la ficha. Con `trade = "police"`
  es de un uniforme: solo la lleva quien tiene ese oficio, que no lleva otras.
- `uniform = "guardia-civil"`, también en `[wearer]`: el nombre del uniforme, el
  mismo en todas sus prendas. Con él se piden juntas (`--wear guardia-civil`), y
  quien use a la persona sabe cómo va vestida. Minúsculas y guiones. Se inventa
  aquí: para uno nuevo no hay que avisar a nadie.
- `[with]`: con qué va. `tops` y `bottoms` son listas de la ropa del generador
  (`t-shirt`, `shirt`, `sweatshirt`…; `jeans`, `chinos`, `skirt`…). Si la persona
  lleva otra cosa, se le pone la primera de la lista.

### Ajustes: `[fit]`

Casi nunca hacen falta. Las distancias van en metros.

| Clave | Para qué |
|---|---|
| `lift`, `ahead` | Subirla o adelantarla |
| `wide`, `deep` | Ensancharla o darle más fondo (1 es como viene) |
| `room` | Hueco hasta la piel; en los zapatos, lo que son más largos que el pie |
| `sleeve` | Hasta dónde llega la manga por el brazo (la muñeca está en 0.49) |
| `cuff` | Centro del puño izquierdo en el modelo, `[hacia el lado, altura]`, si las mangas cuelgan rectas |
| `waist`, `hem` | Altura de la cintura y del bajo de un pantalón |
| `tuck` | Altura a la que una camiseta se mete por dentro del pantalón |
| `heel` | Altura del tacón: el pie se inclina de verdad |
| `strap` | Un sitio del modelo, `[lado, altura, delante]`, con el color de las correas |

### Conversión: `[model]`

| Clave | Para qué |
|---|---|
| `height`, `width` o `depth` | Tamaño de verdad (una de las tres) |
| `turn` | Giro en grados, si no mira hacia delante o no está de pie |
| `triangles`, `texture` | Peso del modelo ligero y lado de su dibujo |
| `hidden` | Se quitan los forros que se ven menos que esto (0 a 1) |
| `voxel` | Si se rompe al aligerarlo: una sola piel por encima de todo, con esta finura |
| `reach` | Hasta dónde se busca el dibujo del original |
| `colors` | Solo se dejan estos colores; lo demás (un escudo) toma el de alrededor |
| `pair` | El modelo es un solo zapato: se hace el otro |
| `[[model.remove]]` | Quitar trozos: por caja (`from`, `to`; `"-"` es sin límite) y por color (`color` o `not_color`, con `near`) |
| `[[model.split]]` | Separar las mangas del cuerpo cuando son una pieza: línea de la axila (`from`) hacia abajo (`to`) |

`garments/` tiene ejemplos de todo: el bolso es lo más simple, la chaqueta
deportiva usa `split` y `colors`, y el vestido flamenco sale de quitarle la
mujer a un modelo entero.

## Sacar la ropa de una persona ya hecha

Si el original es un `.glb` con alguien vestido, la ficha dice de qué materiales
es la prenda, y el guion se queda solo con eso:

```toml
[model]
file = "Policia_Bruno_LOD0"
take = [{ material = ["pique", "canale"] }, { material = "pino", to = ["-", 1.72, "-"] }]
painted = [{ material = "bordado", from = ["-", 1.3, "-"], to = ["-", 1.72, "-"] }]
```

- `take`: lo que se coge, por material (`material`) o por objeto (`node`), y si
  hace falta por caja (`from`, `to`), con las medidas de la persona.
- `painted`: letreros, bordados y costuras. Pasan al dibujo y no gastan triángulos.
- La ropa recuerda cuánto sigue cada punto al brazo: no hacen falta `split` ni
  adivinar dónde empieza la manga.

`guardia-civil-*` es el ejemplo: un uniforme entero, de siete prendas.

## Lo que aún no va bien

- Al correr o poner los brazos en jarras, a algunos cuerpos les asoma la piel
  por detrás de la manga del polo de la Guardia Civil.

- El abrigo de lana (`wool-coat`) se abre por la espalda, junto a las mangas:
  en su modelo son una sola pieza muy arrugada.
- La melena larga y suelta atraviesa la espalda de las chaquetas.
- En la postura de andar, la pierna de atrás asoma por el vestido flamenco.

## Por dentro

`crates/closet` lee las carpetas y `BodyGenerator::wearing` viste con ellas. Cada
prenda se coloca una vez sobre el cuerpo medio, y de ahí cada punto sigue a la
piel que tiene al lado: así pasa a cualquier talla y postura
(`crates/body-core/src/garment.rs`; zapatos, mochilas y riñoneras, en
`garment/hung.rs`). La figura las trae en `Figure::worn`, y
`Renderer::load_wearing` las pinta con sus dibujos.

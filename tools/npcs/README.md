# Fábrica de personas

Convierte a las personas que inventa
[face-generator-rust](https://github.com/NicoRuedaA/face-generator-rust) en
modelos que el juego puede mover y dibujar: el protagonista, los vecinos y los
policías de `assets/npcs`.

El generador tarda segundos en hacer una persona y otro tanto en dibujarla, así
que no va dentro del juego. Se fabrican antes, una vez, y el juego solo abre
los archivos que quedan.

## Uso

```sh
tools/npcs/fabrica.sh                                 # todas (unos 2 minutos)
tools/npcs/fabrica.sh --only Vecino_03,Policia_01     # solo esas, si ya estaban en la lista
tools/npcs/fabrica.sh --civilians 27 --police 4       # cuántas (sin contar los de Meshy)
cargo run -p city_tools -- validate                   # comprobación 8
cargo build --release -p city_app                     # el juego lee la lista al compilar
```

Hace falta tarjeta gráfica con Vulkan, acceso al repositorio del generador y
KTX-Software (lo baja `city_tools rocketbox`; si no, `OC_KTX_BIN`). La misma
lista de semillas da las mismas personas. Con `OC_NPCS_PNG=1` deja además las
texturas en PNG en `.cache/npcs/tmp`, para mirarlas.

Para ver a la gente en el juego en lo que no es pasear (agacharse, correr, caer,
apuntar), `OC_PRUEBA=gestos OC_PRUEBA_CASOS=Vecino_03,Vecino_20` deja fotos en
`logs/gestos-*.png`.

El protagonista lo decide `hero` en `src/main.rs`: edad, estatura, peso, cara,
pelo y ropa. `tools/npcs/fabrica.sh --only Protagonista` lo rehace solo a él, y
`OC_PRUEBA=protagonista` deja fotos suyas con cada arma en
`logs/protagonista-*.png`. Con `OC_PRUEBA_CASOS=corre,anda` hace solo esas
posturas y una tira de seis fotos seguidas de cada una, para juzgar el movimiento.

### Ropa y complementos hechos fuera

`ropa.json` dice qué vecinos llevan prendas que no hace el generador, sino que
vienen de un modelo (de Meshy, por ejemplo): `"Vecino_01": ["tailored-blazer",
"leather-handbag"]`. Los nombres son las carpetas de `garments/` del generador, y
su guía `docs/prendas.md` cuenta cómo añadir más. Después de cambiarlo,
`fabrica.sh --only` con esos vecinos. Solo para adultos sin uniforme; una prueba
mira que a cada uno le vaya lo suyo. No pesan más: entran en los mismos límites.

Las prendas con marcas de verdad (`garments-local/`) no pueden acabar en `assets/`:
la fábrica solo las encuentra si se le da otra carpeta y otra lista, con `--out` y
`--ropa`.

Las fotos engañan: para saber si un arma atraviesa el cuerpo, después de esa
prueba `blender -b -P tools/npcs/choques.py` dice cuántos centímetros entra cada
una en cada parte. Los 2 o 3 cm del antebrazo derecho son la muñeca que la agarra.

Para cambiar quién sale por la calle, `census` en `src/main.rs`: semillas, edades y
oficios. **Solo adultos**, con una excepción decidida por Nico: el chaval del
combate de aura (`kid`, oficio `"show"`), que solo sale ahí y recibe daño como los
demás ([decisión 2.40](../../docs/DECISIONES_FASE1.md)). El número de vecinos no puede ser múltiplo de `CIVILIAN_STEP` (11,
en `city_app::rocketbox`), y hay una prueba que lo mira.

## Cómo se hace una persona

1. El generador da cara, cuerpo vestido, pelo, gafas y sombrero, de pie y con
   los brazos caídos (`BodyGenerator::rigged`).
2. Se quita lo que no se ve: piel bajo la ropa, pantalón bajo la camisa,
   interior de la boca, pelo bajo la gorra.
3. `malla.rs` baja los triángulos a tres niveles de detalle y reparte cada
   nivel en su textura.
4. El propio generador pinta esas texturas con su color y su relieve
   (`Renderer::bake`). Encima van las cejas, la barba y el pelo
   corto; el pelo largo es un casco pintado más tiras sueltas (`pelo.rs`).
5. `esqueleto.rs` le pone el esqueleto de Rocketbox a su medida y le copia sus
   animaciones: `walk`, `idle_breathe` y `stroll`, que vienen en el modelo, y
   `run` y `crouch`, de `animaciones.json`. El protagonista lleva ahí una carrera
   más rápida (`run_fast`), porque va a 5 m/s. La velocidad al andar y al correr se
   ajusta al largo de sus piernas y cada clip se baja hasta que las suelas tocan
   el suelo. A quien es más ancho que el modelo de origen se le separan los
   brazos lo justo para que no atraviesen la ropa (`clear_arms`), y faldas,
   delantales y bajos de camisa llevan dos huesos propios, delante y detrás de
   las piernas (`add_drapes`).
6. Salen `lod{0,1,2}.glb` y texturas KTX2/BC7, como las de Rocketbox, y
   `manifiesto.json`, de donde el juego saca quién hay, a qué velocidad anda y
   corre y cuánta barriga tiene (`belly_m`), para que las armas no se le hundan.

## Límites

- Triángulos: 15000 / 5000 / 2500 por nivel. Memoria de texturas: ~6,6 MB por
  persona y 216 MB entre todas.
- La cara no gesticula ni parpadea: el generador sabe hacerlo, pero aquí se
  fabrica con expresión neutra (el chaval, con media sonrisa).
- El chaval lleva la ropa a la mitad de textura (4,3 MB en total) y Aqua Paws el
  color a 1536 puntos (5,4 MB): así caben los dos en los 216 MB.
- La tela suelta acompaña a las piernas; no la mueve el viento ni la caída.

## Más animaciones

`animaciones.py` baja de la biblioteca original de Microsoft Rocketbox (MIT) las
que se le digan en `CLIPS` y las deja en `animaciones.json`. Son del mismo
esqueleto, así que sirven sin adaptar nada. Hay 471, para hombre y mujer. Hace
falta Blender:

    blender -b -P tools/npcs/animaciones.py

Después, `fabrica.sh` se las pone a todos; para que se vean hay que mezclarlas en
`drive_animation` (`city_app::rocketbox`).

### Bailes del combate de aura

`aura.py` hace los siete bailes de los dos que combaten en la plaza
(`city_app::aura`) y los deja en `aura.json`. No salen de ninguna biblioteca: cada
postura se da por el sitio de manos, cadera y pies.

    blender -b --factory-startup --python-exit-code 1 -P tools/npcs/aura.py

Después hay que ponérselos a los dos: `fabrica.sh --only Chaval_67` y `mixamo.py`
con `--baile tools/npcs/aura.json`, uno detrás de otro, porque los dos escriben en
`manifiesto.json`.

## Personajes de Meshy

`mixamo.py` mete entre los vecinos un personaje que no sale del generador: un
modelo de Meshy descargado como FBX **con animación de Mixamo** (da igual cuál),
que es la versión que trae esqueleto. Hace falta Blender:

```sh
blender -b --factory-startup --disable-autoexec --python-exit-code 1 \
    -P tools/npcs/mixamo.py -- Aqua_Paws <modelo.fbx> --limpia tools/npcs/aqua_paws.json \
    --baile tools/npcs/aura.json
```

Las texturas van al lado del FBX con su mismo nombre, como las da Meshy (`.png`,
`_normal.png`, `_roughness.png`). Le pone el esqueleto y las animaciones del
juego, le hace huesos a la cola si la tiene, separa brazos y piernas para que no
se atraviesen, baja los triángulos y lo apunta en `manifiesto.json` detrás de los
vecinos. `fabrica.sh` lo respeta al rehacer a los demás.

`--limpia` es opcional: manchas de la textura que hay que tapar, con la altura
(m) entre la que están, el color que sobra y cuánto tiene que parecerse. La de
`aqua_paws.json` quita un trozo azul de la espinilla.

El FBX no está en el repositorio. Vale la misma regla que para el resto: **solo
personajes adultos**, y nada de marcas conocidas.

## Pendiente

- [ ] **Una carpeta `npcs/` con todo lo de las personas**, como `coches/` con los coches (decidido el 2026-12-28; se
  empieza al acabar con los coches). Dentro irá el generador, que hoy está en su propio repositorio
  (`face-generator-rust`), con lo que haga falta para fabricarlas.
- [ ] **Todo el movimiento de las personas, también ahí.** Las posturas y animaciones de conducir, llevar armas, dar
  puñetazos y demás se harán y se cambiarán desde el generador.
  Hoy están en el código del juego: `seat.rs` (al volante y encima de un patinete), `weapon.rs` (brazos y armas) y
  `fists.rs` (puñetazos), en `crates/city_app/src`. A tener en cuenta:
  - El volante y los pedales están en un sitio distinto en cada coche (`[conductor]` y `[montado]` de su ficha).
  - Al juego le han de llegar datos, como ahora las animaciones, y no código: esta herramienta es GPL-2.0.

## Versión del generador

`generador.txt` es la versión exacta. Todo lo que el generador necesita está ya
en su repositorio: no se le añade nada aquí, y las mejoras se hacen allí. Para
subir de versión: cambia `generador.txt`, borra `.cache/npcs/face-generator-rust`
y vuelve a lanzar `fabrica.sh`. Con `OC_GENERADOR=<carpeta>` se clona de una copia
local.

El generador es GPL-2.0, y por eso esta herramienta también lo es y tiene su
propio espacio de Cargo: el juego no enlaza ni una cosa ni la otra. Las
atribuciones de lo que contienen los modelos están en
[`assets/npcs/CREDITS.md`](../../assets/npcs/CREDITS.md).

# La gente de Open City

Todo lo que hace a la gente de Open City está en `npcs/`. La carpeta es [npc-generator](../README.md), el **generador**, que inventa personas (cara, cuerpo, pelo y ropa). Dentro va la **fábrica** (`npcs/fabrica/`), que las convierte en modelos que el juego puede mover y dibujar: el protagonista, los vecinos y los policías.

Hacer una persona tarda segundos, así que no se hace dentro del juego. Se fabrican antes, una vez, y el juego solo abre los archivos que quedan en `assets/npcs`.

| Carpeta | Qué hay |
| :--- | :--- |
| `npcs/` | El generador, con su editor, sus prendas y su guía ([README](../README.md), en inglés) |
| `npcs/abrir.sh` | Abre el editor de personas |
| `npcs/fabrica.sh` | Fabrica la gente del juego |
| `npcs/fabrica/` | El conversor a modelos del juego, quién lleva qué ropa, las animaciones y los bailes |
| `assets/npcs/` | La gente ya hecha, que es lo que lee el juego |

## Ver y editar personas

```sh
npcs/abrir.sh                                  # editor, galería y equipos
npcs/abrir.sh batch --town yes --body yes      # fotos de gente de un pueblo
npcs/abrir.sh export --town yes --count 3      # modelos con esqueleto y movimientos, para otros programas
```

La primera vez tarda varios minutos en prepararse. El editor sirve para probar caras, cuerpos y ropa: lo que se cambia en él no llega solo al juego, y los modelos de `export` tampoco son los del juego, que los hace la fábrica. Quién sale en el juego se decide en `fabrica/src/main.rs`.

## Lo que open-city exige

Las condiciones están en [AGENTS.md](../../AGENTS.md#la-gente-condiciones-que-no-se-negocian). Mientras se cumplan, a
open-city le da igual cómo esté hecha la gente, con qué versión del generador y con cuánto detalle.

## Fabricar la gente del juego

```sh
npcs/fabrica.sh                                 # todas (unos 2 minutos)
npcs/fabrica.sh --only Vecino_03,Policia_01     # solo esas, si ya estaban en la lista
npcs/fabrica.sh --civilians 27 --police 4       # cuántas (sin contar los de Meshy)
cargo run -p city_tools -- validate                   # comprobación 8
```

Hace falta tarjeta gráfica con Vulkan y KTX-Software (lo baja `city_tools rocketbox`; si no, `OC_KTX_BIN`). La misma
lista de semillas da las mismas personas, mientras no cambie el generador. Con `OC_NPCS_PNG=1` deja además las
texturas en PNG en `.cache/npcs/tmp`, para mirarlas.

Para ver a la gente en el juego en lo que no es pasear (agacharse, correr, caer,
apuntar), `OC_PRUEBA=gestos OC_PRUEBA_CASOS=Vecino_03,Vecino_20` deja fotos en
`logs/gestos-*.png`.

El protagonista lo decide `hero` en `fabrica/src/main.rs`: edad, estatura, peso, cara,
pelo y ropa. `npcs/fabrica.sh --only Protagonista` lo rehace solo a él, y
`OC_PRUEBA=protagonista` deja fotos suyas con cada arma en
`logs/protagonista-*.png`. Con `OC_PRUEBA_CASOS=corre,anda` hace solo esas
posturas y una tira de seis fotos seguidas de cada una, para juzgar el movimiento.

### Ropa y complementos hechos fuera

`fabrica/ropa.json` dice qué vecinos llevan prendas que no hace el generador, sino que
vienen de un modelo (de Meshy, por ejemplo): `"Vecino_01": ["tailored-blazer",
"leather-handbag"]`. Los nombres son las carpetas de `npcs/garments/`, y
la guía `npcs/docs/prendas.md` cuenta cómo añadir más. Después de cambiarlo,
`fabrica.sh --only` con esos vecinos. Solo para adultos sin uniforme; una prueba
mira que a cada uno le vaya lo suyo. No pesan más: entran en los mismos límites.

Las prendas con marcas de verdad (`npcs/garments-local/`, que no va en git) no pueden acabar en `assets/`:
la fábrica solo las encuentra si se le da otra carpeta y otra lista, con `--out` y
`--ropa`.

Las fotos engañan: para saber si un arma atraviesa el cuerpo, después de esa
prueba `blender -b -P npcs/fabrica/choques.py` dice cuántos centímetros entra cada
una en cada parte. Los 2 o 3 cm del antebrazo derecho son la muñeca que la agarra.

Para cambiar quién sale por la calle, `census` en `fabrica/src/main.rs`: semillas, edades y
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
   corre, cuánta barriga tiene (`belly_m`), para que las armas no se le hundan, y
   qué uniforme lleva (`uniform`). Ese nombre se pone aquí; el juego no tiene lista.

## Límites

- Triángulos: 15000 / 5000 / 2500 por nivel. Memoria de texturas: ~6,6 MB por
  persona y 216 MB entre todas, sin contar a quien está en reserva (`"reserve": true`).
- La cara sabe hacer 16 gestos (`cara.rs`), solo en el modelo de cerca, pero el
  juego aún no los usa ([cuándo](../../docs/PERSONAS_3D.md#pendiente-cuándo-usarlos)). `--caras si`
  se los pone a los modelos ya hechos sin rehacerlos. Aqua Paws no los tiene.
- El chaval lleva la ropa a la mitad de textura (4,3 MB en total) y Aqua Paws el
  color a 1536 puntos (5,4 MB): así caben los dos en los 216 MB.
- La tela suelta acompaña a las piernas; no la mueve el viento ni la caída.

## Más animaciones

`animaciones.py` baja de la biblioteca original de Microsoft Rocketbox (MIT) las
que se le digan en `CLIPS` y las deja en `animaciones.json`. Son del mismo
esqueleto, así que sirven sin adaptar nada. Hay 471, para hombre y mujer. Hace
falta Blender:

    blender -b -P npcs/fabrica/animaciones.py

Después, `fabrica.sh` se las pone a todos; para que se vean hay que mezclarlas en
`drive_animation` (`city_app::rocketbox`).

### Bailes del combate de aura

`aura.py` hace los siete bailes de los dos que combaten en la plaza
(`city_app::aura`) y los deja en `aura.json`. No salen de ninguna biblioteca: cada
postura se da por el sitio de manos, cadera y pies.

    blender -b --factory-startup --python-exit-code 1 -P npcs/fabrica/aura.py

Después hay que ponérselos a los dos: `fabrica.sh --only Chaval_67` y `mixamo.py`
con `--baile npcs/fabrica/aura.json`, uno detrás de otro, porque los dos escriben en
`manifiesto.json`.

## Personas 3D, de Cdevida

`personas.rs` trae las 30 personas de [Personas 3D](https://github.com/Cdevida/personas-3D) y las deja en reserva, al
final de `manifiesto.json`. Qué les cambia y de dónde bajar los originales:
[PERSONAS_3D.md](../../docs/PERSONAS_3D.md).

```sh
npcs/fabrica.sh --personas .cache/personas-3D
```

## Personajes de Meshy

`mixamo.py` mete entre los vecinos un personaje que no sale del generador: un
modelo de Meshy descargado como FBX **con animación de Mixamo** (da igual cuál),
que es la versión que trae esqueleto. Hace falta Blender:

```sh
blender -b --factory-startup --disable-autoexec --python-exit-code 1 \
    -P npcs/fabrica/mixamo.py -- Aqua_Paws <modelo.fbx> --limpia npcs/fabrica/aqua_paws.json \
    --baile npcs/fabrica/aura.json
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

- [ ] **Todo el movimiento de las personas, también aquí.** Las posturas y animaciones de conducir, llevar armas, dar
  puñetazos y demás se harán y se cambiarán desde el generador.
  Hoy están en el código del juego: `seat.rs` (al volante y encima de un patinete), `weapon.rs` (brazos y armas) y
  `fists.rs` (puñetazos), en `crates/city_app/src`. A tener en cuenta:
  - El volante y los pedales están en un sitio distinto en cada coche (`[conductor]` y `[montado]` de su ficha).
  - Al juego le han de llegar datos, como ahora las animaciones, y no código: esta herramienta es GPL-2.0.

## El generador y su repositorio

`npcs/` es una copia de [npc-generator](https://github.com/NicoRuedaA/npc-generator), más `fabrica/`, `fabrica.sh`, `abrir.sh` y `.gitattributes`, que solo están aquí. Los cambios del generador se hacen allí, y `tools/sincronizar.sh` los trae: el commit que crea dice de qué versión son. Al cambiar algo del generador, `cargo test` dentro de `npcs/` pasa sus pruebas (hace falta tarjeta gráfica) y `cargo test` dentro de `npcs/fabrica/`, las de la fábrica.

La gente que hay ahora en `assets/npcs` se fabricó con la versión anterior (`bb758e1`). Al volver a fabricarla cambia de aspecto.

## Licencia

**Todo lo de `npcs/` es GPL-2.0** ([LICENSE](../LICENSE)), al contrario que el resto del proyecto. Por eso el generador y la fábrica tienen cada uno su propio espacio de Cargo y el juego no enlaza ninguno: solo lee los archivos que dejan escritos. **Ningún programa de `crates/` ni de `coches/` puede usar código de aquí.** Lo único que se lee es `fabrica/aura.json`, en una prueba de `city_app` que comprueba cuánto dura cada baile.

Lo que lleva dentro el generador tiene sus propias atribuciones, en los créditos de [su guía](../README.md#credits). Las de la gente ya hecha están en [`assets/npcs/CREDITS.md`](../../assets/npcs/CREDITS.md).

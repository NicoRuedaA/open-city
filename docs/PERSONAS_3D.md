# Personas, movimientos y gestos de «Personas 3D»

De [Personas 3D](https://github.com/Cdevida/personas-3D), de Cdevida ([@NecesitaTu](https://x.com/NecesitaTu) en X), CC BY 4.0, el juego tiene 30 personas y 901 movimientos. Además, toda la gente mueve la cara.

**Está todo dentro y funciona, pero nada lo usa todavía.** Las 30 personas están en reserva: no salen por la calle ni ocupan memoria hasta que alguien las pide. Cuándo usar cada cosa está en [Pendiente](#pendiente-cuándo-usarlos).

| Qué | Dónde | ¿Modificado? |
| :--- | :--- | :--- |
| 901 movimientos | `assets/movimientos/` | **No.** Son los archivos originales |
| 30 personas | `assets/npcs/` (`"source": "personas-3D"` en `manifiesto.json`) | **Sí**, todas |
| Gestos de la cara de las 30 | Dentro de cada modelo de cerca | Los del original, menos uno que no es de la cara (`corr_espalda`) |
| Gestos de la cara de los demás | `assets/npcs/*/lod0.glb` | No son de Cdevida: los calcula nuestro generador (`npcs/fabrica/src/cara.rs`), con los mismos nombres |

## Probarlos

Desde el campo de pruebas, con un guion:

```bash
GP_GUION="ir tiro; mira 90 -7; pon UIP_Asier 4 -1; pon Vecina_Maribel 4 1; haz UIP_Asier cotidiano/andar; gesto Vecina_Maribel sonrisa 1; espera 2; foto /tmp/gente.png; salir" cargo gameplay
```

- `pon <persona> <metros delante> <metros al lado>` pone a cualquiera de `assets/npcs`.
- `haz <persona> <paquete/movimiento>` lo mueve; `nada` lo deja como estaba.
- `gesto <persona> <gesto> <0 a 1>` le mueve la cara.

Los movimientos se buscan en `assets/movimientos/indice.json`: título, si se repite, objetos que lleva y con quién va si es de dos. El paquete se escribe sin tildes (`accion`, `vehiculos`), como su archivo.

| Paquete | Movimientos |
| :--- | ---: |
| `calle` | 282 |
| `armas` | 133 |
| `gestos` | 116 |
| `accion` | 112 |
| `oficios` | 67 |
| `generales` | 61 |
| `cotidiano` | 56 |
| `especiales` | 30 |
| `uip` | 26 |
| `vehiculos` | 18 |

Los 16 gestos: `parpadeo`, `entornar`, `ojos_abiertos`, `mira_izq`, `mira_der`, `mira_arriba`, `mira_abajo`, `abrir`, `sonrisa`, `labios_o`, `labios_anchos`, `labio_alto`, `labio_bajo`, `cejas_altas`, `cejas_bajas` y `disgusto`. Se pueden mezclar. Izquierda y derecha son las de la persona.

En el código (`gameplay/protagonista/src/moves.rs`), sobre `RocketboxAvatar`:

```rust
avatar.action = Some(Action::looping("gestos/suplicar")); // `once` si no se repite; `None` para dejarlo
avatar.face.set(Gesture::Smile, 0.8);
```

Cada una lleva el nombre de su uniforme en `uniform`: `guardia-civil`, `uip`, `geo`, `militar` o `sanitario`. Una ciudad puede pedir los de policía en su ficha ([`[police]`](CIUDADES.md#la-policía-de-la-ciudad-police)), y entonces salen aunque estén en reserva.

Para que una persona salga siempre en el juego, se le quita `"reserve": true` en `assets/npcs/manifiesto.json`. Entra sola en su grupo: `"trade": "police"` con la policía; los demás, con los vecinos. Un militar o un sanitario pasearía como un vecino más mientras no tenga su propio sitio. Cada persona que se active suma 6,6 MB de memoria de la tarjeta gráfica, y el límite es de 216 MB entre todas: hoy casi no queda hueco, así que habrá que subirlo o quitar a alguien.

## Qué se ha modificado en las 30 personas

Los originales no caben tal cual: cada uno lleva entre 15 y 52 materiales, y el juego dibuja a mucha gente a la vez. Se parte de su modelo ligero (`_LOD2.glb`) con las imágenes del siguiente (`_LOD1.glb`), que son las mismas con más detalle.

| | Original | En el juego |
| :--- | :--- | :--- |
| Forma de cerca | Modelo ligero | La misma, triángulo a triángulo. Solo se quita la lente transparente del ojo, que no se veía |
| Materiales | De 15 a 52 | Cabeza, cuerpo, pelo y cristal. Los colores y el relieve se pasan a esas texturas |
| Modelos de lejos | Los suyos, más pesados | Dos nuevos, de hasta 5.000 y 2.500 triángulos, sin gestos |
| Esqueleto | 54 huesos | Los mismos, puestos como los de nuestra gente para que valgan sus animaciones |
| Animaciones | Las suyas, dentro | Las del juego: andar, pasear, estar quieto, correr y agacharse. Las demás, en `assets/movimientos` |
| Casco, gafas, radio, funda… | Piezas sueltas que se quitan | Fijas. El escudo sí va aparte (`escudo`) y se puede esconder |
| Lo que no llevan puesto | Guardado a tamaño cero | Quitado (el casco de Pilar, por ejemplo) |

Con `*`, los peinados que su autor dice que va a mejorar: conviene volver a mirar si hay versión nueva.

| Persona | Edad | Original (v2.0) | Huella del `_LOD2.glb` | Triángulos de cerca | De lejos |
| :--- | ---: | :--- | :--- | ---: | ---: |
| `Ciudadana_Miriam` | 55 | Ciudadanos.zip | `822de848ea15e270` | 12.206 → 12.090 | 4.892 y 2.433 |
| `Militar_Pilar` | 26 | Servicios.zip | `76e52d08864d3c90` | 14.855 → 13.963 | 4.898 y 2.437 |
| `Policia_Bruno` | 46 | Servicios.zip | `115bc983f525a4e7` | 14.848 → 14.732 | 4.887 y 2.418 |
| `UIP_Asier` | 31 | UIP.zip | `750067dca74b4d1d` | 14.997 → 14.876 | 4.894 y 2.426 |
| `Ciudadana_Sofia` * | 23 | Ciudadanos.zip | `4e1f094efb27f006` | 11.904 → 11.787 | 4.893 y 2.437 |
| `Ciudadano_Alan` * | 38 | Ciudadanos.zip | `674589b9ea182ad5` | 12.886 → 12.768 | 4.883 y 2.422 |
| `Ciudadano_Manuel` * | 27 | Ciudadanos.zip | `7a8a763f686a639d` | 10.907 → 10.787 | 4.896 y 2.438 |
| `GEO_Beltran` * | 46 | GEO.zip | `17bf862a789073f4` | 14.326 → 14.212 | 4.891 y 2.411 |
| `GEO_Cosme` | 37 | GEO.zip | `89862c124353ae87` | 13.092 → 12.976 | 4.890 y 2.438 |
| `GEO_Dafne` * | 39 | GEO.zip | `7f49f29c272738a9` | 14.264 → 14.154 | 4.885 y 2.410 |
| `GEO_Mireya` | 31 | GEO.zip | `d232e3dfbac75542` | 13.561 → 13.449 | 4.891 y 2.131 |
| `Militar_Iago` | 51 | Servicios.zip | `fe3359a305e95f66` | 14.416 → 13.524 | 4.895 y 2.430 |
| `Policia_Vera` | 43 | Servicios.zip | `b5bdad9aece1c0ab` | 14.059 → 13.948 | 4.882 y 2.439 |
| `Sanitaria_Marisa` | 44 | Servicios.zip | `65c2e72bf8a0ba03` | 12.897 → 12.781 | 4.893 y 2.426 |
| `Sanitario_Emilio` | 27 | Servicios.zip | `3719ddef4b9ec062` | 13.741 → 13.627 | 4.897 y 2.436 |
| `UIP_Almudena` | 33 | UIP.zip | `dd1b27f65ed69db4` | 14.983 → 14.873 | 4.886 y 2.430 |
| `UIP_Alvaro` | 47 | UIP.zip | `b7b0a07bd30ed3fd` | 14.838 → 14.724 | 4.894 y 2.128 |
| `UIP_Araceli` * | 41 | UIP.zip | `f1a53ea351e08603` | 14.987 → 14.876 | 4.865 y 2.435 |
| `UIP_Begona` | 45 | UIP.zip | `653a2a546f103310` | 14.988 → 14.872 | 4.890 y 2.439 |
| `UIP_Covadonga` | 37 | UIP.zip | `00c8a2964b57196d` | 14.324 → 14.210 | 4.880 y 2.434 |
| `UIP_Fabian` * | 39 | UIP.zip | `547a126a49f2e1e2` | 14.977 → 14.859 | 4.895 y 2.430 |
| `UIP_Genaro` | 35 | UIP.zip | `f8adaccce985510d` | 14.202 → 14.088 | 4.895 y 2.435 |
| `UIP_Maialen` | 29 | UIP.zip | `2d5cf476cce97b92` | 14.889 → 14.777 | 4.885 y 2.439 |
| `UIP_Sebastian` | 43 | UIP.zip | `08540598b2a20233` | 14.996 → 14.880 | 4.896 y 2.431 |
| `Vecina_Aminata` | 24 | Vecinos.zip | `bb0c9470a0314db9` | 12.418 → 12.297 | 4.886 y 2.410 |
| `Vecina_Maribel` * | 29 | Vecinos.zip | `85e5cee751997f04` | 9.354 → 9.240 | 4.865 y 2.434 |
| `Vecina_Soukaina` | 24 | Vecinos.zip | `d0f0654d3d1210df` | 11.318 → 11.202 | 4.874 y 2.412 |
| `Vecino_Romulo` * | 52 | Vecinos.zip | `a9b698cdbb011fb1` | 10.278 → 10.161 | 4.897 y 2.435 |
| `Vecino_Yeray` | 21 | Vecinos.zip | `30495077b44b95b4` | 13.540 → 13.425 | 4.847 y 2.397 |
| `Vecino_Yunes` | 23 | Vecinos.zip | `050c8307ca50e05b` | 10.040 → 9.926 | 4.876 y 2.436 |

La huella son las 16 primeras cifras de su SHA-256. El archivo original se llama como la persona, terminado en `_LOD2.glb`.

## Volver al original

Los originales no están en git: pesan 1,8 GB. Se bajan de [la versión v2.0](https://github.com/Cdevida/personas-3D/releases/tag/v2.0) y se descomprimen en `.cache/personas-3D/`, que git no sube. Cada persona trae allí cuatro modelos: `LOD0`, `LOD1`, `LOD2` y `cine`, el más detallado.

| Archivo | SHA-256 |
| :--- | :--- |
| Ciudadanos.zip | `bf8549509aa93e2ad89382b7ebc8da392a4c3abb7563c8aa74109e35053872ee` |
| GEO.zip | `475ed4271658b54276d02fa712dcbdcd6fb8a1bd0da7dcefdff0b42baa47cc7f` |
| Servicios.zip | `221b9e92c3b462a9ab5b7279b5f00e8e69fb53ef7d6b192e2198b503843c7abe` |
| UIP.zip | `4369189ac0c11f8afa4a04efc669d11286d7a5e5bdad1448aeb527cc0f85dc10` |
| Vecinos.zip | `c55504bf4295e90300c33aaa7a12d36648cef14bc652fdf069a7392b2f66f93b` |
| Biblioteca-de-movimientos.zip ([v2.1](https://github.com/Cdevida/personas-3D/releases/tag/v2.1)) | `be79e487e816f9c7a420ce6192a0beb478eb4533d57d7a15a7cbbff6931c4fab` |

Para rehacerlas, todas (minuto y medio) o unas pocas:

```bash
npcs/fabrica.sh --personas .cache/personas-3D
npcs/fabrica.sh --personas .cache/personas-3D --only UIP_Asier,Vecina_Maribel
```

Para cambiar algo de ellas, se cambia el programa (`npcs/fabrica/src/personas.rs`), no el resultado. De la biblioteca de movimientos se copiaron los diez `.npc`, el índice, la licencia y los créditos. No están los `.glb` de muestra ni `Movimientos.csv`, de los que habla su `LEEME.md`.

## Pendiente: cuándo usarlos

**Movimientos**

- [ ] Vecinos: hablar, esperar, mirar el móvil, sentarse, señalar, toser…
- [ ] Policía y UIP: dar el alto, hablar por radio, cachear, esposar, porra y escudo
- [ ] Miedo y rendición: suplicar, manos arriba, huir
- [ ] Oficios: obras, limpieza, reparto, camareros, sanitarios
- [ ] Armas, golpes y conducción: elegir entre estos y los que ya hace el juego por su cuenta
- [ ] Los de dos personas: colocar a las dos a la vez
- [ ] Los que llevan un objeto: poner el objeto en la mano (el índice dice cuál)

**Gestos de la cara**

- [ ] Parpadear de vez en cuando
- [ ] Mirar a quien pasa o a quien habla
- [ ] Mover la boca al hablar
- [ ] Poner cara de miedo, enfado, alegría o dolor

**Personas**

- [ ] Decidir quién sale, dónde y cuándo: UIP y GEO según lo buscado que esté el protagonista, sanitarios con las ambulancias, militares en sus sitios, vecinos por la calle
- [ ] Hacer hueco en la memoria de la tarjeta gráfica para las que se activen: hoy se usan 215,2 MB de 216, y cada una suma 6,6 ([hoja de ruta](06_HOJA_DE_RUTA.md#10-pendiente-memoria-de-la-gente))

**Límites que habrá que resolver al usarlos**

- [ ] Los movimientos no saben si alguien tiene barriga, bolso o mochila: puede atravesarse algún brazo
- [ ] Las dos manos no siempre encajan con el objeto
- [ ] La pistola de la funda no se puede sacar, ni quitar el casco
- [ ] Aqua Paws no mueve la cara
- [ ] Solo se han mirado en pantalla unos pocos movimientos: repasar los demás

**Por traer**

- [ ] Las personas que su autor publica como sin terminar (`Sin-terminar.zip`)
- [ ] Los nueve peinados marcados con `*`, cuando los mejore

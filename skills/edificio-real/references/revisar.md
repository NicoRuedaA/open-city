# Qué revisar antes de darlo por bueno

Reúne los fallos que ya nos han pasado y los que más avisan los jugadores de murcia3d.

## Andando por la calle

- [ ] Ninguna pared se atraviesa, y ninguna para donde no se ve nada. Lo que sobresale de la planta (columnas, pórticos) también choca.
- [ ] No se anda por el aire ni se hunden los pies. Los muros llegan al suelo en cuesta, sin rendija.
- [ ] No falta ninguna escalera, y se suben todas.
- [ ] Nada estorba en medio del paso: bancos, farolas, árboles. Ningún toldo tapa un rótulo.
- [ ] Las puertas dan a sitio libre.

## Mirando el modelo

- [ ] No hay dos fachadas en el mismo sitio: el relleno que había se ha quitado.
- [ ] Una pieza nueva no asoma por delante de otra. Mira la fachada principal **y** la trasera, desde arriba.
- [ ] Al estirar o bajar una parte no se ha deformado la de al lado.
- [ ] Entre dos casas de distinto alto no queda hueco.
- [ ] La piedra no sale blanca, y de noche ninguna ventana ni estanque deslumbra.
- [ ] Desde lejos no se ve flotando nada que debería estar escondido.

## Con los datos

- [ ] El modelo, medido otra vez con la misma rejilla, cuadra: hasta 1,5 m en tejados anchos. Si no, di por qué.
- [ ] El programa, repetido desde el modelo de partida, da el mismo archivo.
- [ ] `cargo run -p city_tools -- validate <ciudad>` acaba sin errores, recién compilado.
- [ ] `cargo test --workspace` pasa. En Murcia, `murcia_andando` y las demás de `tools/ciudades/murcia/LEEME.md`.
- [ ] El juego no va más lento en ese sitio: `tools/comparar/comparar.py mide`.

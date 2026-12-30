# Los números del motor

Aquí se cambia cómo carga y cómo se ve el juego, sin tocar código. Se abre el fichero con cualquier editor de
texto, se cambia el número, se guarda y se vuelve a abrir el juego. No hace falta compilar.

| Fichero | Qué decide |
| :--- | :--- |
| [`carga.toml`](carga.toml) | Qué partes del mapa están puestas alrededor de quien juega |
| [`detalle.toml`](detalle.toml) | Con cuánto detalle se dibuja cada cosa según lo lejos que esté |
| [`edificios.toml`](edificios.toml) | Cuándo se puede entrar en un edificio |

Son tres sistemas independientes: cambiar uno no cambia los otros. Valen para todas las ciudades, y ninguna
ciudad los puede cambiar.

- Todas las distancias van en **metros**. Lo demás dice su unidad en el nombre.
- Lo que va detrás de `#` son notas: el juego no las lee.
- `{ poner = 30, quitar = 34 }`: aparece a 30 m y no se va hasta los 34. Ese margen evita que parpadee si se está
  justo en el límite, así que `quitar` no puede ser menor que `poner`.
- Si un fichero tiene un error, el juego se abre igual con los valores de serie y dice en la consola qué fichero
  y qué línea hay que mirar.

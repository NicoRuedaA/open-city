# Palma: de dónde sale su término municipal y cómo se rehace

`ciudades/palma/territorio` es el término municipal de Palma en la isla de Mallorca, a tamaño real y con sus cuestas. Rodea a la Plaça d'Espanya, que sigue dibujada a mano en `ciudades/palma`.

```bash
python3 tools/ciudades/municipio/rehaz.py palma --hilos 6
cargo comprobar palma
```

Cómo se hace, las fuentes y sus condiciones: [`tools/ciudades/municipio`](../municipio/LEEME.md). Sus números están en `datos.toml`. Aquí va solo lo que Palma tiene de particular.

Los datos son del 28 y el 29-12-2026 y ocupan 2,7 GB. Escribir la ciudad tarda unos 10 minutos en un M1 Pro y unos 13 en un PC de 12 hilos con `--hilos 6`.

## Cómo se colocan los datos
- Los datos están en ETRS89 / UTM 31N (EPSG:25831), que en España es el sistema oficial (Real Decreto 1071/2007).
- La plaza que ya existía mira a 41,5° del norte. El municipio entero va girado lo mismo, así que **el norte del juego es el noreste real**. Girar no estira nada.
- La plaza está dibujada algo más pequeña que la real. La diferencia, de hasta 22 m, se reparte en los primeros 220 m alrededor. Más allá, todo está a su tamaño.
- El juego va por teselas de 256 × 256 m: 3.560 en total, 320 de ellas de Cabrera.
- **Cabrera está más cerca.** Entre Palma y el archipiélago hay unos 45 km de mar. En el juego se quitan (`[far_island]`, en `datos.toml`): la isla queda al sur de la bahía, con su tamaño, su forma y su orientación. Se llega en barco, desde el Moll Vell.

## Lo que sale
| Qué | Cuánto |
| :--- | :--- |
| Edificios | 56.444, con sus cuerpos, plantas, uso y año. En 44.877 se entra |
| Edificios que toman la altura medida por el IGN | 336 |
| Cruces con semáforo, puestos por regla | 282 |
| Tramos de calle elevados | 144, en 104 tableros. Dos cruces con el metro se dejan como están: va bajo tierra |
| Túneles | Dos, los de la Ma-1 en Son Vida, de 189 y 206 m |
| Lugares con dibujo propio | Catedral, Llotja, Bellver, Almudaina, terminal del aeropuerto, Son Moix y naves del puerto |

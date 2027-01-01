# Open City Vilafranca de Bonany: una casa sin fotos y un polideportivo desde el aire

Fecha: 31/12/2026

Se hizo a la vez que [Sant Joan](sant_joan.md), con los mismos programas. Lo que vale para las dos está en aquel cuaderno; aquí, solo lo de Vilafranca.

Las órdenes para rehacerla están en [`tools/ciudades/vilafranca_de_bonany/LEEME.md`](../../tools/ciudades/vilafranca_de_bonany/LEEME.md).

## 1. Resultado y fuentes

| Qué | Cuánto |
| :--- | :--- |
| Cuadrados de 256 m | 424 |
| Edificios que se levantan | 2.497, y aparte los que llevan modelo propio |
| Calles | 882 tramos |
| Árboles | 99.620 |
| Modelos propios | 8 |

Catastro e IGN, sin nada de OpenStreetMap.

## 2. Lo que se aprendió
- **La iglesia se midió con dos fotos**, una de la fachada y otra de la cúpula, cuadradas con la planta del Catastro.
- **Sin fotos libres de una casa, se puede hacer el bulto.** De Sant Martí son reales la planta, los altos, los tejados y los patios. Las fachadas salen de casas parecidas de la comarca, y así consta en su ficha.
- **Un polideportivo sale entero de la foto aérea**: campo, pistas, cubiertas y parque. El alto de las naves, del láser. Una foto girada en los ejes del campo da todas las medidas de una vez.
- **La piscina municipal ya la da el Catastro.** No hay que modelarla.
- **Lo que no está en ningún dato, por sus coordenadas publicadas**: así se situó el Pou de Viguet (39,56417 N, 3,08908 E).

## 3. Lo descartado
- **El ayuntamiento y la capilla de la cúpula bulbosa.** Del primero no hay fotos libres; de la segunda, no se supo dónde está.
- **Marcas y letreros reales.** El edificio de la plaza y el polideportivo van sin ellos.

## 4. Errores y solución

| Qué pasó | Por qué | Solución |
| :--- | :--- | :--- |
| Las casas de Sant Martí, enterradas por un lado y volando por otro | Se modelaron con todo el suelo a la misma altura | Cada cuerpo, a la altura de su suelo; la casa de los señores, 1,6 m más arriba |
| El tejado de una caseta, suelto por un lado | Las alturas de los dos aleros iban al revés | Se cambiaron de orden |
| La rendija bajo el bordillo de Sant Martí | Está en el [cuaderno de Sant Joan](sant_joan.md#5-errores-y-solución) | — |

## 5. Pendiente
- **Jugarlo a mano.** Lo han recorrido pruebas automáticas.
- Fotos de cerca de Sant Martí, para cambiar sus fachadas por las suyas.
- En los monumentos no se entra. En las casas, sí.
- **Sin rehacer con los arreglos del 1-1-2027** para casas en cuesta ([cuaderno de Palma](palma.md), apartado 8). En 201 de las 2.414 casas en las que se entra asoma más de 5 cm de suelo de la calle.

**Fluidez.** Sin ventana, en una RTX 4060, el segundo más lento de cada sitio, de día:

| Sitio | A 20 m/s | Parado, mirando alrededor |
| :--- | :--- | :--- |
| Plaça Major | 71 | 81 |
| Carretera, a levante | 78 | 87 |
| Iglesia | 79 | 87 |
| Plaza de las palmeras | 84 | 89 |
| Polideportivo y cementerio | 84 | 89 |
| Molí Nou | 91 | 90 |
| Casas de Sant Martí | 118 | 112 |
| Pou de Viguet | 122 | 107 |
| Campo | 126 | 136 |

Ningún fotograma pasó de 33 ms ni faltó suelo.

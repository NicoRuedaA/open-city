# Pendientes

Lo que car-editor todavía no hace y los vehículos que faltan por traer.

## Límites

- [ ] **Open City no enseña los conjuntos enteros.** Los remolques, las partes que se doblan y las cadenas de las orugas solo se ven aquí. El juego no lee `conjunto.json` ni las carpetas `remolque1/`, `remolque2/`…: enseñaría el camión sin su remolque y las orugas vacías. Por eso esos vehículos llevan `frecuencia = 0` y no salen por sus calles. Arreglarlo es cambiar el juego.
- [ ] **«Abrir en Blender» y «Rehacer» cambian solo la parte que lleva el motor.** Los remolques tienen su `.blend` en `modelos/<coche>/2_aligerado/`, pero el programa aún no los rehace.
- [ ] **Falta probar los 117 grandes en todo el circuito.** Todos se han conducido en llano: arrancan, giran y van marcha atrás. Los badenes, las cuestas y el muro, solo unos pocos.

## Vehículos

De [Vehículos 3D de España](https://github.com/Cdevida/vehiculos-3D-espa-a), por Cdevida (CC BY 4.0), aquí está todo lo que rueda o se arrastra por el suelo. Quedan fuera 99 que necesitan otra manera de moverse: 46 barcos, 39 aviones y helicópteros, y 14 trenes, metros y tranvías. Son para otro módulo, y la lista está en [open-city](https://github.com/NicoRuedaA/open-city/blob/main/docs/MODELOS_PENDIENTES.md).

### Revisados y sin actualizar

El autor retocó siete turismos después de que los trajéramos: `citroen_xsara`, `ford_focus`, `opel_astra`, `peugeot_206`, `renault_megane`, `seat_ibiza` y `volkswagen_golf`. Solo cambian la rueda de repuesto, dentro del maletero, y el tubo de escape por debajo. Convertidos y comparados el 2026-12-31, no se nota ninguna diferencia, así que siguen como estaban.

### Repetidos: no hace falta traerlos

En tres colecciones de obra viene otra vez un camión que ya está aquí: OC06 es CM19, OV09 es CM11 y OV13 es CM20.

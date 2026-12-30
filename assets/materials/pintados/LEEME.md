# Materiales pintados

Programas de la tarjeta gráfica que pintan una superficie sin necesitar una foto de cada fachada: el revoco, las ventanas con su interior, las persianas y las luces de noche salen de unos números que lleva el modelo.

| Fichero | Qué es |
| :--- | :--- |
| `<nombre>_v.wesl` y `<nombre>_f.wesl` | Las dos mitades de cada programa |
| `programas.toml` | Lo que el juego necesita saber de cada uno: qué datos lee del modelo, si se ve por las dos caras, si da sombra y qué cambia con la hora y la lluvia |

Los usa cualquier ciudad que los pida en su `materiales/materiales.toml` ([guía](../../../docs/CIUDADES.md), apartado 9). El código que los pone está en `crates/city_render/src/painted.rs`.

**De dónde salen:** de Pucela, el juego web de Javier Abad, traducidos por un programa. Llegaron con `ciudades/burgo_de_osma`. Su autor los deja aquí con licencia Apache 2.0 (confirmado el 2026-12-30).

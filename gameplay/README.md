# Gameplay y su campo de pruebas

Aquí está todo lo que hace el protagonista: andar, saltar, agacharse, apuntar, disparar, pegar, subir al coche, hacerse daño, y cómo se siente en la cámara, el sonido y el mando. Trae un **campo de pruebas** para probarlo sin abrir una ciudad.

El juego y el campo de pruebas usan el mismo código. Lo que cambias aquí cambia en los dos.

## Abrirlo

```bash
cargo gameplay
```

La primera vez tarda varios minutos en prepararse. Después abre en segundos.

## Qué hay

Un kilómetro de lado con líneas cada 1, 10 y 100 metros. Es una copia del escenario de car-editor (rampas, muro, badenes…) y cada uno cambia el suyo por su cuenta. Este tiene además:

| Sitio | Para qué |
| :--- | :--- |
| Centro | Se empieza aquí, con un coche al lado |
| Tiro | Cuatro blancos, a 10, 25, 50 y 100 m. El panel dice a cuántos centímetros del centro has dado |
| Gente | Personas quietas, paseando y corriendo, y un agente. El panel dice dónde has dado y cuánta vida les queda. No huyen ni se defienden |
| Escaleras | Dos, una normal y otra empinada, con cuesta de bajada |
| Saltos | Bloques de 0,3 a 6 m |
| Muros para cubrirse | Dos de medio cuerpo y uno entero, con alguien detrás |
| Cosas que se rompen | Banco, papelera, bolardo, macetero, silla, mueble, piedra y cristal |

## Teclas

Las del juego, y además:

| Tecla | Qué hace |
| :--- | :--- |
| Av Pág y Re Pág | Ir al sitio siguiente o al anterior |
| Retroceso | Todo como al principio: gente, coche, cosas rotas, vida y balas |
| F1 | Esconder el panel y los rótulos |
| F2 | Ver las cajas de choque |

Se llevan todas las armas desde el principio.

## Qué hay en cada carpeta

| Carpeta | Qué lleva |
| :--- | :--- |
| `protagonista/` | Moverse, cámara, armas, golpes, explosiones, coche, vida, sonido y cuerpos |
| `sensaciones/` | Los cálculos de sacudidas, parones, cámara lenta y vibración ([cómo funcionan](docs/FEEL.md)) |
| `mira/` | La forma de la mira y cuánto se abre ([cómo funciona](docs/MIRA.md)) |
| `movimientos/` | Lee los 901 movimientos de `assets/movimientos` y los ajusta al cuerpo de cada persona ([cuáles y cómo se usan](../docs/PERSONAS_3D.md)) |
| `src/` | El programa del campo de pruebas |
| `escenario/` | Su suelo, en el formato de las ciudades |
| `docs/` | Sensaciones y mira en detalle, y [las dos juntas](docs/FEEL_Y_MIRA.md) |

**Qué no va aquí:** cómo se conduce un coche (`coches/conduccion`), ni la policía, el tráfico, la gente que vive en la ciudad, las misiones, las tiendas o los menús (`crates/city_app`).

## Para quien programa

- `protagonista/` no conoce el juego. Lo que necesita saber lo mira en sus propios tipos, y el juego los rellena: `game.rs` (pausa, menús, tiendas), `cars.rs` (tráfico), `persons.rs` (gente) y `crime.rs` (delitos).
- Un guion maneja el campo de pruebas sin manos y sin abrir ventana. Las órdenes están en `src/script.rs`:
  ```bash
  GP_GUION="ir tiro; tecla Digit2 0.1; aprieta der; espera 1; apunta blanco 25; tecla izq 0.05; espera 0.3; estado; foto /tmp/tiro.png; salir" cargo gameplay
  ```
- Los 901 movimientos y los gestos de la cara se piden desde `RocketboxAvatar` (`moves.rs`); `movimientos/` lee sus archivos. Cómo se usan y qué falta: [PERSONAS_3D.md](../docs/PERSONAS_3D.md).
- Las variables del protagonista (`OC_FEEL=0`, `OC_SACUDIDA=0`, `OC_MUTE=1`…) valen también aquí: [ENTORNO_DESARROLLO.md](../docs/ENTORNO_DESARROLLO.md#8-partidas-ajustes-y-variables).

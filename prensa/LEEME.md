# Prensa

Los periódicos que se leen en los quioscos de la ciudad. Hay un archivo por periódico, que dice cómo se llama y de dónde se descarga, y a su lado van su logotipo y, si quiere, una careta. **Las noticias no se guardan aquí**, el juego las pide al abrirlo.

## Leerlo en el juego

Acércate al mostrador de un quiosco (en la partida normal, la **P** del minimapa) y pulsa **E**. Es gratis, también en el modo turista.

| Tecla | Qué hace |
| :--- | :--- |
| Izquierda y derecha | Pasar de noticia |
| **E** | Abrir la noticia en el navegador |
| **Esc** | Dejarlo |

Si hay más de un periódico, primero se elige cuál.

## Añadir un periódico

1. Copia `daily-changelog.toml` con otro nombre, por ejemplo `mi-periodico.toml`.
2. Cambia los datos y pon tu logotipo en esta misma carpeta.
3. Compruébalo: `cargo run -p city_tools -- validate prensa --all`. Mira que el archivo esté bien escrito y que las imágenes sirvan, sin descargar nada.
4. Abre el juego y léelo en un quiosco.

| Dato | Qué es |
| :--- | :--- |
| `format` | Siempre `1` |
| `name` | El nombre, de 24 letras como mucho |
| `about` | De qué va, en una línea de 60 letras como mucho. Se puede quitar |
| `authors` | Quién lo hace |
| `feed` | De dónde se descargan las noticias |
| `logo` | El archivo del logotipo. Sale en la cabecera del periódico y en el quiosco: sobre el toldo, si es de los tres primeros, y en los ejemplares del mostrador |
| `color` | El fondo del logotipo: uno como `"#c41b19"`, o un color de los de los coches ([COCHES.md](../docs/COCHES.md)) |
| `mask` | El archivo de la careta que lleva quien vende. Se puede quitar; si varios periódicos tienen, sale la del primero |

| Imagen | Cómo tiene que ser |
| :--- | :--- |
| Logotipo | WebP o JPEG, de 600 a 2400 px de ancho, y entre 2 y 8 veces más ancho que alto |
| Careta | WebP con el fondo transparente, cuadrada, de 256 a 1024 px. Una cara de frente, con los ojos en el centro de la imagen. La cara ocupa algo menos de un tercio del ancho; alrededor va el pelo |

Cada una pesa 300 KB como mucho. No valen en PNG: en este repositorio los PNG van por Git LFS, y GitHub no deja subirlos desde un fork.

El periódico, el logotipo y la careta tienen que ser tuyos, o tener permiso de quien los hizo. Al subirlos, los cedes para usarlos y distribuirlos con el juego. Nada de caras de otras personas ni de marcas ajenas. Apúntalo también en el apartado «Prensa» de [CREDITS.md](../CREDITS.md).

## Qué tiene que publicar el periódico

Un [JSON Feed](https://www.jsonfeed.org), con la noticia más importante la primera. De cada una se usa:

| Campo | Para qué | Si falta |
| :--- | :--- | :--- |
| `title` | Titular | Sale solo el texto |
| `content_text` o `summary` | Texto, sin formato. Caben 800 letras; lo demás se corta | Sale solo el titular |
| `image` | Foto, en JPEG, PNG o WebP | Sale la cara de quien firma |
| `authors`: `name` y `avatar` | Quién la cuenta y su cara | Sale sin firma |
| `tags` | Hasta 4 etiquetas; la primera va en negro | No sale ninguna |
| `external_url` o `url` | Lo que se abre con la **E** | La E no hace nada |

## Internet y privacidad

- El juego solo se conecta cuando alguien abre un periódico, y solo a las direcciones de ese periódico: la del archivo y las de las fotos que traiga. Quien lo publica ve la IP de quien lee, como en cualquier página web. No se manda nada más.
- Solo se admiten direcciones `https`. Cada descarga tiene un tope de 12 segundos y de tamaño: 2 MB las noticias y 6 MB cada foto.
- No se guarda nada en el disco. Si un periódico retira una noticia, deja de salir en el juego la próxima vez que se descargue. Vale 10 minutos; después, al abrirlo, se pide otra vez.
- Sin conexión, el quiosco dice que hoy no ha llegado, y se puede volver a pedir.

## Poner un quiosco en una ciudad

Es un puesto con `press = true` en su `city.toml` ([CIUDADES.md](../docs/CIUDADES.md)):

```toml
[[store]]
name = "Quiosco"
at = [358.0, 211.0]
towards = [353.0, 216.0]
press = true
```

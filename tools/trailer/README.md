# Tráiler

Todo se graba dentro del juego, fotograma a fotograma, en horizontal (1920×1080) y en vertical
(1080×1920), a 60 por segundo. No se abre ninguna ventana en el escritorio.

```sh
cargo build --release --locked -p city_app
tools/trailer/rueda.py --salida <carpeta> --sonidos          # graba los planos (unos 5 min)
tools/trailer/revisa.py <carpeta>                            # antes de montar: tiene que decir «bien» en todo
tools/trailer/monta.py <carpeta> --letra Anton-Regular.ttf   # monta trailer-horizontal y trailer-vertical
```

| Fichero | Qué hace |
| :--- | :--- |
| `planos.json` | Los planos: desde qué segundo, cuánto duran, por dónde va la cámara (`camara` y, si cambia, `vertical`) y con qué ajustes arranca el juego |
| `rueda.py` | Arranca el juego en una pantalla invisible y graba cada plano. Necesita `weston` y `ffmpeg` |
| `revisa.py` | Repasa cada fotograma en que el protagonista anda: avisa si mueve las piernas sin avanzar, si avanza sin moverlas, si resbala, si lleva postura de salto o si algo lo tapa |
| `monta.py` | Corta al compás, pone el título, los efectos y la música. Necesita `uv` y `ffmpeg` |

El modo de grabación está en `crates/city_app/src/film.rs` (`OC_RODAJE`).

El coche del tráiler es el BMW M3 GTR de Cdevida (`coches/listos/bmw_m3_gtr`), con licencia CC BY 4.0: al publicar el
vídeo hay que citar al autor. El plano `pizza` usa todavía el Aspire de reparto, que **es de un juego comercial**, no está
en git y no tiene sustituto. Las patrullas de ese juego también salen si están en el ordenador donde se graba. Para una
versión sin ningún modelo de `coches/listos/`, graba con `rueda.py --coches-propios`.

Las persecuciones salen distintas en cada toma. Si se vuelven a grabar, hay que mirar el vídeo y elegir
otra vez qué tramo entra (`CUTS`, en `monta.py`).

El visor del lanzamisiles también se pone al montar (`SCOPE` y `sight`): el plano solo coloca la cámara a la
altura de los ojos y la hace seguir al misil. Si se mueve el disparo (`dispara`), hay que mover `SHOT_S` y `SCOPE`.

## Cámara

Cada encuadre dice en qué segundo se llega (`t`), dónde está la cámara (`ojo`), adónde mira (`mira`),
el ángulo vertical (`fov`, grados) y cómo se llega: `suave`, `igual` (velocidad constante), `latigo`
o `corte`. Con `en` se pega a algo: `jugador`, `coche` (el que se conduce) o `a:<nombre>`.

Con `mira_en` se apunta a algo distinto de lo que lleva la cámara: fija en la acera y mirando al `coche`, por
ejemplo. `estela` va por donde pasó el protagonista hace un momento: le sigue por pasillos y escaleras.

`dispara` es el segundo del vídeo en que el protagonista dispara, adonde diga `OC_WEAPON_DEMO`. El cohete se
llama `a:proyectil`: así lo sigue la cámara.

`ritmo` pone cámara lenta: `[[2, 0.3], [4, 1]]` va al 30 % entre los segundos 2 y 4.

## Actores

| Campo | Qué hace |
| :--- | :--- |
| `coche` | Dónde espera el que se conduce (`en`), hacia dónde mira (`rumbo`, grados desde el norte) y a qué velocidad sale (`kmh`). Con `OC_DRIVE_DEMO=1` |
| `volante` | Filas de `[segundo, gas, giro, freno de mano, nitro]` |
| `protagonista` | Dónde espera, por los pies |
| `camina` | Filas de `[segundo, x, z, corre]`: adónde va desde ese segundo |
| `misiles` | Filas de `[segundo, desde, hasta]` |
| `despeja` | Filas de `[x, z, x, z]`: zonas de las que se retiran los restos sueltos y el tráfico justo antes de grabar |
| `arrollado` | Filas de `[x, z, x, z, vx, vz]`: zonas por las que ya ha pasado un coche a esa velocidad (m/s) al empezar: lunas rotas y sillas por los suelos |
| `recto` | `true`: el coche vuelve solo a la línea de la que salió, aunque lo embistan |
| `policia` | `estrellas` y `coches`, filas de `[metros a la derecha, metros detrás, km/h]`: patrullas que ya le van pisando los talones al empezar. Después se mueven solas, como en el juego. Con `vertical` se colocan de otra forma en ese formato |

`OC_AURA=impasible` es solo para rodar: los del combate de aura no se asustan, y ni a ellos ni al corro
les pasa nada. Con `OC_AURA=voladores` el primer estallido manda a los dos por los aires,
dando vueltas y hacia la cámara. En una partida normal reciben daño como cualquiera (decisión 2.40).

En `final`, `OC_MISILES` derriba la estatua antes de empezar a grabar: en el plano anterior ya ha caído. `despeja` limpia la calzada,
porque el coche volcaba al pisar sus trozos.

En `persecucion`, `OC_FAROS` rebaja la luz de los faros (1 = la del juego): vistos de cerca queman la imagen.
`horno_cae` empieza con el escaparate ya roto (`arrollado`), porque en `horno` lo acaba de atravesar el coche.

En `pinchos`, `OC_CONTROL` pone el control policial y escribe en el registro dónde quedan los pinchos. La cámara
lenta empieza justo antes de que los pise: primero se ve la patrulla cruzada y, al reventar las ruedas, el primer plano.

## Música

La de `monta.py` está compuesta ahí mismo. Con `--cancion <audio>` se usa otra: `--cancion-tramos` dice
en qué segundo del vídeo entra cada trozo y desde qué segundo de la canción (`0:1.6,8:54.9`), y suena
de principio a fin. Ningún estallido la para ni la tapa: `squeeze` rebaja los golpes y la música cede 2 dB como mucho.
En los planos de `HUSH` solo se calla lo que retumbaba del plano anterior, hasta su primera explosión. Con `--sin-musica` quedan solo los efectos. Los cortes van
a 160 pulsos por minuto (`BEAT`): otra canción con otro ritmo obliga a cambiar `BEAT` y `CUTS`.

**Una canción ajena necesita permiso** y no se guarda en el repositorio, ni tampoco los vídeos. La letra de los rótulos es Anton (OFL), de Google Fonts.

Con `--logo <png>` el título escrito se cambia por una imagen de fondo transparente. Sirve para
probar logos sin guardarlos en el repositorio.

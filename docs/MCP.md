# Servidor MCP

Open City puede abrir un servidor [MCP](https://modelcontextprotocol.io/) en tu PC. Con él, un agente de IA (Claude Code, OpenCode u otro) mira la partida que tienes abierta y actúa en ella: te dice dónde estás, te lleva a otro sitio, pone lluvia, saca un coche, empieza un encargo o hace una captura.

Sirve para probar una ciudad sin recorrerla a mano, preparar una escena para una foto, repetir un fallo o jugar acompañado.

Viene apagado. Solo se puede usar desde el mismo PC y hace falta una clave.

## Encenderlo

1. En el juego, abre **Ajustes → Servidor MCP**. Está en la pantalla de inicio y en la pausa.
2. Pon **Servidor encendido** en «Sí». La primera vez se crea la clave, que aquí se llama *token*. Arriba tiene que decir `Servidor MCP: Activo en http://127.0.0.1:38473/mcp`.
3. Elige **Qué puede hacer el agente**. De serie, solo mirar.
4. Pulsa **Copiar token** y pégalo en la configuración del agente.

| Opción | Qué hace |
| :--- | :--- |
| Servidor encendido | Abre o cierra el puerto en el momento |
| Puerto | 38473 de serie; de 1024 a 65535. Flechas, de uno en uno; con Mayús, de cien en cien |
| Qué puede hacer el agente | El [nivel](#niveles). Cambia al momento, sin volver a conectar |
| Copiar token | Lo deja en el portapapeles. En pantalla nunca se enseña |
| Regenerar token | Crea otro. El de antes deja de valer al instante |

Si dice `Error (puerto ocupado)`, otro programa usa ese puerto: cambia de número. El juego sigue igual.

Para llegar directo a esta pantalla: `OC_PANTALLA=mcp`.

## Conectar un agente

Guarda el token en una variable de entorno, para no escribirlo en ningún archivo del proyecto. En los ejemplos se llama `OPEN_CITY_MCP`.

**Claude Code**

```bash
claude mcp add --transport http open-city http://127.0.0.1:38473/mcp --header "Authorization: Bearer <token>"
```

O en el `.mcp.json` del proyecto, que sí sabe leer la variable:

```json
{
  "mcpServers": {
    "open-city": {
      "type": "http",
      "url": "http://127.0.0.1:38473/mcp",
      "headers": { "Authorization": "Bearer ${OPEN_CITY_MCP}" }
    }
  }
}
```

**OpenCode**, en `opencode.jsonc`:

```jsonc
{
  "$schema": "https://opencode.ai/config.json",
  "mcp": {
    "servers": {
      "open-city": {
        "type": "remote",
        "url": "http://127.0.0.1:38473/mcp",
        "oauth": false,
        "headers": { "Authorization": "Bearer {env:OPEN_CITY_MCP}" }
      }
    }
  }
}
```

Es la forma de OpenCode 2. En la 1, `open-city` va directamente dentro de `mcp`, sin `servers`.

Cualquier otro agente vale si habla MCP por *Streamable HTTP* y deja poner una cabecera.

## Niveles

Cada nivel incluye los de antes. El agente solo ve las herramientas del suyo.

| Nivel | Para qué |
| :--- | :--- |
| **Lectura** | Mirar. No cambia nada de la partida; solo puede guardar capturas |
| **Jugador** | Además, cambiar a quien juega: sitio, vida, dinero, armas y estrellas |
| **Mundo** | Además, cambiar la ciudad: vehículos, hora, lluvia, policía, gente, encargos y partida guardada |
| **Administrador** | Además, explosiones, daño y ritmo del juego |

## Herramientas

Un parámetro con `?` se puede dejar fuera. Las posiciones van en metros: `x` hacia el este, `z` hacia el sur, `y` hacia arriba. Los ángulos van en grados: rumbo 0 es el norte y 90, el este; la inclinación positiva mira hacia arriba.

### Lectura

| Herramienta | Parámetros | Qué da |
| :--- | :--- | :--- |
| `get_state` | | Ciudad, modo, posición, rumbo, vehículo, radio, vida, arma, dinero, hora, tiempo, estrellas, encargo y distrito |
| `find_entities` | `category?`, `x?`, `z?`, `radius?`, `limit?`, `offset?` | Lo que hay cerca, de más a menos cercano. Categorías: `all`, `vehicle`, `pedestrian`, `police`, `parcel`, `job`, `door`, `shop` |
| `get_vehicle` | `id?` | Un vehículo con detalle: también sus colores y mejoras. Sin `id`, el que se conduce |
| `get_weapons` | | Armas, balas y cuál va en la mano |
| `get_wanted` | | Estrellas, si te ven, y agentes y patrullas que hay |
| `get_mission` | | El encargo en marcha |
| `list_jobs` | | Los encargos de la ciudad y dónde se dan |
| `list_vehicle_models` | `class?`, `limit?`, `offset?` | Modelos de vehículo instalados y sus colores |
| `get_weather` | | Lluvia, nubes, suelo mojado, noche y hora |
| `get_diagnostics` | | Fotogramas por segundo, entidades, distritos y edificios cargados |
| `get_settings` | | Los ajustes, sin el token |
| `get_save_info` | | Si hay partida guardada y qué lleva |
| `get_capabilities` | | Versión, nivel, herramientas de cada nivel, unidades y límites |
| `list_cities` | | Ciudades instaladas y cuál está abierta |
| `take_screenshot` | `include_image?` | Captura en `capturas`, junto a las partidas. Puede devolver también la imagen |

### Jugador

| Herramienta | Parámetros | Qué hace |
| :--- | :--- | :--- |
| `teleport_player` | `x`, `z`, `y?`, `yaw?`, `pitch?` | Lleva a quien juega a otro punto y dice dónde ha quedado. Conduciendo, va también el coche |
| `set_player_health` | `hp?`, `armor?` | Vida de 1 a 100 y chaleco de 0 a 100 |
| `set_money` | `mode` (`set` o `add`), `amount` | Deja el dinero en esa cantidad, o la suma |
| `set_wanted_level` | `level` | Estrellas, de 0 a 5 |
| `give_weapon` | `weapon`, `ammo?`, `reserve?`, `equip?` | Da un arma: `launcher`, `rifle`, `pistol` o `sniper` |
| `respawn_player` | | Vuelve a empezar, como al morir |
| `set_quality` | `quality` | Calidad de la imagen: `baja`, `media` o `alta` |
| `set_camera` | `yaw?`, `pitch?`, `mode?` | Orienta la cámara o la suelta (`third_person` o `free`) |
| `set_radio` | `station?` o `next_song?` | Pone una emisora en la radio del coche, la apaga (`off`) o pasa de canción. Solo conduciendo |

### Mundo

| Herramienta | Parámetros | Qué hace |
| :--- | :--- | :--- |
| `spawn_vehicle` | `x`, `z`, `y?`, `yaw?`, `model?`, `color?` | Pone un vehículo aparcado y da su `id`. Hasta 20 a la vez |
| `teleport_vehicle` | `id`, `x`, `z`, `y?`, `yaw?` | Lo lleva a otro sitio |
| `enter_vehicle` | `id?` | Sube a quien juega. Sin `id`, al más cercano a menos de 30 m |
| `exit_vehicle` | | Lo baja |
| `despawn_vehicle` | `id` | Quita un vehículo aparcado |
| `set_vehicle_damage` | `id?`, `health?` o `repair?` | Le pone una salud, de 0 a 1, o lo deja como nuevo |
| `set_vehicle_color` | `id?`, `color` | Lo pinta de otro de los colores de su modelo |
| `tune_vehicle` | `id?`, `engine?`, `tyres?`, `armour?`, `nitro?` | Monta las mejoras del taller, de 0 a 3, sin ir ni pagar |
| `set_vehicle_velocity` | `id?`, `speed_kmh` | Lo pone a esa velocidad hacia donde mira, de -60 a 300. Con 0 se para en seco |
| `set_clock` | `hour`, `minute?` | Cambia la hora |
| `set_weather` | `rain`, `now?` | Lluvia o seco, de golpe o poco a poco |
| `save_game` | | Guarda, encima de la partida que hubiera |
| `load_game` | | Carga la partida guardada |
| `clear_police` | | Quita las estrellas y retira a la policía |
| `dispatch_police` | `x?`, `z?`, `level?` | Manda a la policía a un punto |
| `spawn_pedestrian` | `x`, `z`, `count?` | Saca gente que pasea alrededor de un punto. Hasta 40 a la vez |
| `start_job` | `job` (`delivery`, `race` o `survive`) | Empieza un encargo |
| `cancel_job` | | Lo deja, sin cobrar |
| `show_notice` | `text` | Enseña un aviso en pantalla |

### Administrador

| Herramienta | Parámetros | Qué hace |
| :--- | :--- | :--- |
| `set_time_scale` | `scale` | Ritmo del juego, de 0,1 a 4 |
| `explode_at` | `x`, `z`, `y?`, `safe_player?` | Una explosión como la de un misil. Cuenta como un delito. De serie, no donde alcance a quien juega |
| `damage_player` | `amount` | Hace daño a quien juega |

### Qué contestan

Todas contestan un texto con JSON. Si ha ido bien:

```json
{ "ok": true, "data": { "money": 800, "before": 1000 }, "message": "Ahora hay $800" }
```

Si no, `isError` es `true` y el texto dice por qué:

```json
{ "ok": false, "error": { "code": "E_OUT_OF_BOUNDS", "message": "Ese punto cae fuera del mapa" } }
```

| Código | Significa |
| :--- | :--- |
| `E_NO_GAME` | Está la pantalla de inicio |
| `E_PAUSED` | Eso lo hace la simulación y el juego está en pausa |
| `E_INVALID_PARAMS` | Falta un parámetro o tiene un valor que no vale |
| `E_OUT_OF_BOUNDS` | Fuera del mapa, bajo tierra o demasiado alto |
| `E_NOT_LOADED` | Ese sitio aún no está cargado: hay que acercar antes a quien juega |
| `E_NOT_FOUND` | Eso ya no existe. Los `id` valen mientras exista la cosa |
| `E_PERMISSION` | El nivel elegido no llega |
| `E_CONFLICT` | Choca con lo que pasa ahora: no cabe, ya hay un encargo… |
| `E_UNSUPPORTED` | No se puede con eso, o no lo hay en esta ciudad |
| `E_TIMEOUT` | El juego no ha contestado a tiempo |
| `E_INTERNAL` | Algo ha fallado por dentro |

Lo que se pide se comprueba entero antes de tocar nada: si da error, no ha cambiado nada. La excepción es un `E_TIMEOUT` que diga que la orden «ha empezado»; entonces hay que mirar el estado antes de repetirla.

En pausa se puede mirar y cambiar lo sencillo: vida, dinero, armas, hora, coches aparcados. Lo que necesita que el juego corra (encargos, policía, subir a un coche, explosiones) da `E_PAUSED`.

## Probarlo sin un agente

Con `curl`, en Bash. En PowerShell es `curl.exe`, y las comillas de dentro cambian.

```bash
URL=http://127.0.0.1:38473/mcp
curl -s $URL -H "Authorization: Bearer $OPEN_CITY_MCP" -H "Content-Type: application/json" \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"set_clock","arguments":{"hour":21}}}'
```

El juego contesta esto, y en pantalla se hace de noche:

```json
{"id":1,"jsonrpc":"2.0","result":{"content":[{"text":"{\"data\":{\"hour\":21,\"minute\":0,\"text\":\"21:00\"},\"message\":\"Son las 21:00\",\"ok\":true}","type":"text"}],"isError":false}}
```

Sin el token, o con otro, la respuesta es un `401` y no pasa nada.

Las pruebas automáticas: `cargo test -p city_app mcp` (protocolo, red, cola y ajustes) y `cargo test -p city_app --test distritos an_agent` (las herramientas en una partida de verdad, sin ventana).

## Seguridad

- **Apagado de serie.** Sin encenderlo no hay ningún puerto abierto.
- **Solo este PC.** Escucha en `127.0.0.1`, no en la red. Comprueba además `Host` y `Origin`: una web abierta en el navegador no puede hacerse pasar por ti.
- **Token** de 256 bits, del generador seguro del sistema. Solo se admite en la cabecera, se compara sin dar pistas por el tiempo que tarda y no sale en pantalla, en el registro ni en `get_settings`.
- **Niveles.** El agente no puede subirse el suyo: solo se cambia en los ajustes.
- **Lista cerrada.** Solo se puede pedir lo de las tablas. No hay forma de ejecutar programas ni de leer o escribir archivos, salvo las capturas y la partida.
- **Límites.** Mensajes de 64 KB, 20 peticiones por segundo, 8 conexiones a la vez y 5 segundos para mandar cada una.
- **Registro.** Anota qué herramienta se ha pedido, con qué nivel y cómo ha ido. Nunca los parámetros ni el token.

El token se guarda en `ajustes.json`, en la carpeta de tu usuario, sin cifrar. Otro programa que ya pueda leer tus archivos también podría leerlo; cifrarlo con una clave guardada al lado no cambiaría nada. Si crees que alguien lo tiene, regenéralo.

Un agente se puede equivocar, y lo que lee de fuera puede engañarlo. Dale el nivel más bajo que le sirva, y guarda la partida antes de darle **Mundo** o **Administrador**.

## Cómo está hecho

El código está en `crates/city_app/src/mcp/`:

| Archivo | Qué hace |
| :--- | :--- |
| `server.rs` | HTTP en sus propios hilos: puerto, token, límites |
| `protocol.rs` | Los mensajes de MCP |
| `commands.rs` | La cola entre esos hilos y el juego |
| `tools.rs`, `tools/` | La tabla de herramientas y lo que hace cada una |
| `schema.rs` | Los parámetros: de aquí salen el esquema que ve el agente y la comprobación |

- **Nunca frena el juego.** Los hilos de la red no tocan la partida: dejan la petición en una cola de 32 y esperan. El juego las atiende al principio de cada fotograma, en orden y también en pausa. Si en 5 segundos (8 en las lentas) no la ha empezado, la petición se retira y no se hace.
- **Sin sesiones ni flujos.** Hay una sola dirección, `POST /mcp`, y cada petición lleva su respuesta en JSON. MCP permite contestar así en vez de con SSE. No se manda `Mcp-Session-Id`, y `GET` da 405, porque el servidor nunca tiene nada que decir por su cuenta.
- **Versiones de MCP**: 2025-11-25 y 2025-06-18. A quien pide otra en la cabecera se le contesta un 400; los agentes de la 2026-07-28 prueban entonces con las de antes.
- **Las reglas son las del juego.** Subir a un coche usa lo mismo que la tecla F; una explosión es la del lanzamisiles; un encargo pide lo mismo que en su sitio.

Para añadir una herramienta basta con una fila en la tabla de su nivel y su función. Los permisos, el esquema y las comprobaciones salen de la fila. Apúntala también aquí: hay una prueba que lo mira.

### Límites conocidos

- La lluvia es sí o no. El juego no tiene lluvia a medias.
- `find_entities` no busca objetos por el suelo, porque el juego no los tiene.
- Los coches del tráfico y de la policía no se pueden mover ni quitar: los lleva su simulación. Para usar uno del tráfico, `enter_vehicle`.
- `despawn_vehicle` nunca quita el coche que se conduce ni el de un encargo en marcha.
- Los vehículos y la gente se sacan donde la ciudad está cargada, cerca de quien juega.
- `set_time_scale` dura hasta que se usa la cámara lenta del coche.
- La gente que se saca es la de la calle, al azar: no se elige quién.
- Un vehículo aparcado lleva el freno puesto: con `set_vehicle_velocity` avanza unos metros y se para. El que se conduce sigue.
- Bajar la salud del coche que se conduce cuenta como un choque: también hace daño a quien va dentro.
- Cada modelo tiene sus colores, y muchos solo traen uno. Si no trae el que se pide, lo dice y no hace nada.

## Próximas herramientas

No están hechas y no salen en la lista que ve el agente.

| Herramienta | Por qué espera |
| :--- | :--- |
| `select_city` | Cambiar de ciudad cierra el juego y lo vuelve a abrir: hay que diseñar cómo se vuelve a conectar el agente |
| `new_game`, `open_screen`, `close_menu` | Hace falta separar del menú lo que hace cada opción |
| `walk_to` | Falta buscar camino para quien juega. Hoy solo lo hay para peatones, y solo en los edificios por parcelas |
| `fire_weapon`, `shoot_at` | El disparo sale de la mira y de la cámara. Hay que poder apuntar sin moverlas |
| `damage_structure_at` | `explode_at` ya cubre lo principal |
| `interact`, `open_door`, `get_shop_offers`, `buy_shop_item` | La tecla E hace cosas distintas según dónde estés, y cada una vive en su sistema |
| `set_tourist_mode` | Solo se elige al empezar |
| `start_minigame`, `stop_minigame` | Cada minijuego se lleva la cámara y el teclado a su manera |

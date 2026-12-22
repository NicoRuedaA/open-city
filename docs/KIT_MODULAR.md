# Kit modular de la Plaça d'Espanya

## Qué es

La idea Karasukami —construir una escena reconocible repitiendo un
kit pequeño de piezas bien hechas en vez de modelar cada rincón—,
aplicada a la plaza con piezas **propias CC0** del proyecto. El kit
viste la plaza; no la genera: la planta sigue calcada de la aérea de
Nico y las huellas de los edificios siguen siendo Catastro INSPIRE
(CC BY 4.0, ver `CREDITS.md`). Sin geometría OpenStreetMap y sin
generar la ciudad con IA: cada pieza es código procedural de
`crates/city_render/src/plaza.rs` (sección «Kit modular») o un modelo
ya existente del proyecto, instanciado muchas veces con giro y escala
leves deterministas para que no se lean como clones alineados.

## Piezas del kit

| Pieza | Función | Instancias en la plaza |
| :--- | :--- | :--- |
| Macetero negro grande con ruedas y arbusto (variante con buganvilla) | `garden::planter` | Fila en la explanada sur y este del anillo |
| Módulo de buganvilla magenta sobre seto | `Builder::blossom` | Anillo del monumento y maceteros |
| Bola de topiaria recortada | `garden::topiary` | Entre los setos del monumento y en la mediana |
| Parterre de flores rojas con gramíneas | `garden::monument_garden` | Arco este exterior del anillo |
| Marquesina de setas (modelo de Nico) con rótulo, plano, horario y carteles | `marquesina` / `furniture::shelter_signs` | Paradas de les Avingudes |
| Mástil de 11 m con parejas de focos y banderolas | `furniture::kit_mast_lamp` | Junto al monumento y en la explanada |
| Farola y banco (modelos Meshy de Nico, plan Pro) | `lamp_cluster` / `bench` | Paseo del parque, aceras y frentes |
| Caseta blanca con cubierta de teja | `kit_caseta` | Noroeste de la avenida, entre el arbolado |
| Paño de fachada (tres estilos, cinco colores) | `Builder::facade` | Bloques de relleno, edificio curvo y torre |
| Escaparate con marco y puerta | `shopfront` | Pabellones, Intermodal y torre |
| Terraza: mesa, sillas de aluminio y sombrilla | `furniture::terrace` | Frente sur, pabellones, Términus, edificio curvo y quiosco |
| Papelera negra y bolardo de fundición | `furniture::litter_bin` / `bollard` | Aceras, paseo y pasos de peatones |
| Quiosco de xurros | `furniture::kiosk` | Sureste de la banda peatonal |
| Seto de hojas por tramos rompibles | `garden::hedge_line` | Anillo del monumento, parque y aceras |
| Ficus y palmera CC0 con LOD hi/lo | `ficus` / `palm` | Pantalla de arbolado y grupos de palmeras |

Las piezas procedurales comparten malla y material
(`Builder::kit_piece`, caché por clave): Bevy las instancia
automáticamente, así que repetir una pieza cuesta una entidad, no
geometría nueva. Cada pieza deja su colisionador simple, como el
resto de props de la plaza.

## Cómo se aplica sin perder fidelidad

1. **La planta manda.** Las piezas se colocan sobre la planta real
   (aérea + Catastro); el kit nunca mueve una huella ni inventa una
   manzana. Si una pieza no cabe en el sitio real, no se pone.
2. **Referencia por punto de vista.** Cada tanda se itera contra
   fotos concretas con cámara fija y captura de ventana oculta
   (`OC_SCREENSHOT` + `OC_CAM` + `OC_HIDE_HUD=1`), comparando foto y
   captura lado a lado antes de darla por buena.
3. **Variación determinista.** Giro y escala salen de la posición
   (`veg_yaw`), no de azar: la misma plaza en cada arranque y en
   cada captura de comparación.
4. **Licencias limpias.** Procedural propio CC0 (texturas de
   `tools/materials/generate_hero.py`, manifiesto en
   `assets/materials/hero/manifiesto.json`); los modelos Meshy de
   Nico van declarados en `assets/meshy/` y no son CC0; la
   vegetación CC0 lleva su manifiesto en `assets/vegetation/`.

## Añadir una pieza

Definirla una vez como función `kit_*` en `plaza.rs` usando
`kit_piece` con claves estables, colocar sus instancias donde la
referencia las pida, añadirla a la tabla de arriba y verificarla en
captura de cerca en al menos un punto de vista.

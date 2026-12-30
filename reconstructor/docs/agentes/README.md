# Repartir una calle entre agentes

El coordinador elige el tramo y el caso de aceptación. Congela la escena previa, el código, los modelos y las cámaras que la reproducen. Guarda una copia independiente de los ficheros que vayan a regenerarse. Para cada encargo copia [la plantilla](ENCARGO.md) en la carpeta privada del trabajo. Conserva los avances si se interrumpe una sesión.

## Ejercicio de reparto en Calle Ancha

| Responsable | Propiedad exclusiva | Entrega que permite continuar |
| --- | --- | --- |
| Investigación | `data/dossiers/calle-ancha/` | Planta, partes, frente, cámaras, puntos por cuerpo y fechas |
| Arquitectura | `data/equipo/cabot/` | Modelo próximo y lejano, pivote, huecos, apoyos y dos rondas de vistas |
| Locales | `data/equipo/bajos/` | [Inventario](../comercios/COMERCIOS.md), fuentes y lista de elementos ya incluidos en el edificio |
| Revisión | `data/equipo/control/` | Comparación con el antes y fallos reproducibles desde la calle |
| Coordinación | Escena compartida y registro de cambios | Integra una vez por referencia y repite el itinerario completo |

El equipo de investigación termina primero el dossier. Entrega una copia fija al resto. Los programas escriben bajo `data/` por identificador. Para trabajar simultáneamente usa copias separadas del repositorio o asigna una sola persona a cada salida. La persona responsable de los bajos no vuelve a colocar los rótulos que ya dibuja el GLB. Identifica también el mobiliario genérico que sigue activo.

## Encargos listos para copiar

**Investigación**

> Lee AGENTS.md. Ejecuta el dossier de Calle Ancha con dos fotos y revisa los errores. Ubica 9369014WJ9196G en la ortofoto. Contrasta los candidatos de comercio con la finca de la esquina. Calcula el plan LiDAR individual y el del lote. Entrega las fuentes y deja pendientes las alturas que no puedas medir.

**Arquitectura**

> Abre el caso de la Catedral. Renderiza conjunto, foto y escalera. Compara los dos niveles de detalle desde conjunto. Conserva el pivote, anota el desnivel y localiza dónde cambia la silueta. No edites los modelos incluidos. Trabaja sobre una copia e indica qué decisión necesita comprobarse con terreno.

**Revisión independiente**

> Ejecuta la receta de la Puerta de Hierros desde frontal y oblicua. Verifica los 45 rayos, comprueba los cinco dinteles con las pruebas y busca un defecto visible a diez metros. Repite con una variante en tu carpeta. Distingue la comprobación en Blender del recorrido en Open City.

## Cierre

Cada entrega incluye un [informe](ENTREGA.md). La segunda ronda debe responder a un defecto concreto de la primera. El coordinador comprueba que la corrección mantiene el control vecino, los materiales y las colisiones. Publica únicamente los archivos autorizados y deja el resto con su procedencia en la copia privada.

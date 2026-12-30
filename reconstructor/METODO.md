# De una manzana al juego

[Ejemplo ilustrado de la Puerta de Hierros](README.md#modelar-en-blender) · [Diez cámaras y sus fuentes](docs/feria/README.md) · [Prueba en Open City](README.md#probar-en-open-city)

En Albacete empezamos con una plaza, un edificio reconocible y las calles por las que se llega. Para una primera prueba elige un tramo que puedas recorrer a pie en un minuto. El objetivo es entrar por una calle, reconocer la esquina y llegar al portal sin atravesar una pared.

**Para elegir el ejercicio**, usa [Feria](README.md#modelar-en-blender) si quieres construir una pieza desde cero, [Catedral](examples/catedral/README.md) para una plaza elevada o [Calle Ancha](examples/calle-ancha/README.md) para un tramo comercial. Los tres casos proceden del trabajo de Albacete.

**Prueba el método sin salir del visor.** Ejecuta [npm run visor](docs/lidar/README.md#explorar-el-recinto-en-3d). Localiza la puerta en planta, activa **Alzado** y superpón los retornos a la R6. Señala las pendientes que se pueden medir desde el aire. Después mira la [foto interior](docs/feria/foto-interior.webp) y cuenta cuántos pasos habrías dejado abiertos solo con los datos del vuelo.

## 1. Fija el mapa antes de abrir Blender

Dibuja el perímetro de trabajo y marca tres puntos fáciles de identificar en planta, por ejemplo dos esquinas y un paso de peatones. Anota la proyección, el origen, los ejes y la unidad. En [Open City](https://github.com/NicoRuedaA/open-city/blob/main/docs/CIUDADES.md) cada distrito mide 256 × 256 m. X crece al este, Z al sur e Y hacia arriba.

En España usamos huellas de Catastro, ortofoto PNOA para comprobar la planta, MDT para el suelo y LiDAR para contrastar alturas. Comprueba fecha, licencia y atribución de cada fuente. Antes de medir un alero, compara suelo y nube en varios puntos despejados para detectar diferencias de cota. Separa el cuerpo principal, áticos y torreones.

[Prepara el dossier](docs/investigacion/README.md) y comprueba [qué partes dan a la calle](docs/catastro/README.md). Si hay varias personas o agentes, reserva una carpeta por pieza, anota las referencias que quedan fuera y [acuerda una prueba común](docs/agentes/README.md). Congela los modelos y la escena de partida antes de reemplazarlos.

## 2. Guarda tres cámaras de referencia

| Vista | Qué comprobar | Qué suele engañar |
| --- | --- | --- |
| Frontal desde la acera opuesta | Portales, número de huecos y línea de cornisa | Árboles y vehículos que tapan la planta baja |
| Oblicua desde la esquina | Fondo de balcones, retranqueos y continuidad de medianeras | Confundir dos fincas con una sola |
| Llegada a unos diez metros | Escalones, bordillo, accesos y escala del mobiliario | Una foto lejana oculta desniveles pequeños |

[Guarda cada toma](README.md#guardar-una-cámara) con `limpia` o `interfaz` si necesitas la imagen, o con `vista` si solo necesitas la cámara. Comprueba dónde terminó el visor. Al buscar una parroquia puedes acabar en la parada de taxis de enfrente. Conserva el punto de observación y el objeto observado por separado. Si falta un detalle, cambia de acera o déjalo pendiente.

Para cada toma apunta zona, identificador de ficha, fecha de la fuente, autor, licencia y detalle visible. Para las comparaciones de imágenes usa fotos propias o autorizadas. Una tabla de trabajo puede empezar así.

| Elemento | Evidencia | Acción |
| --- | --- | --- |
| Huella | Medida en cartografía | Comprobar la esquina con la ortofoto |
| Seis balcones | Observados en foto propia | Revisar el vuelo en la oblicua |
| Altura del ojo | Estimada en 2,5 m | Repetir si se dispone de una medida |
| Patio trasero | Sin verificar | Buscar otra fuente antes de detallarlo |

[Ajusta la perspectiva](docs/fotogrametria/README.md) con varios puntos fijos y reserva otro para comprobar el error. Dos giros desde la misma panorámica siguen siendo un solo punto de vista. Revisa las fechas de las obras y de los locales antes de combinar tomas de años distintos.

## 3. Mide el suelo y separa las cubiertas

Delimita cada cuerpo sobre la planta. Usa el pivote del objeto para [localizar las teselas y descargar los LAZ](docs/lidar/README.md#2-consigue-los-laz). Reúne las que crucen la huella y su entorno antes de medir. Prueba con la Puerta de Hierros mediante `npm run lidar -- --muestra`.

![La planta delimita tres cuerpos. El alzado separa los dos niveles del central y las copas cercanas](docs/lidar/perfil.webp)

*Obra derivada de LiDAR-PNOA-cob3 2022-2025 CC-BY 4.0 [scne.es](https://www.scne.es/). [Cómo leer las dos vistas](docs/lidar/README.md#3-lee-la-nube).*

Anota la mediana del suelo local y comprueba la pendiente en varios apoyos. Contrasta los puntos de edificio con la huella, la ortofoto y la oblicua. En la puerta, el percentil 95 del cuerpo central da 17,31 m porque incluye el frontón. El tejado del ejercicio llega a 14,45 m. Lleva a Blender cada pieza por separado y deja como estimación lo que no puedas distinguir.

Para varias manzanas usa [la medición por lotes](docs/investigacion/README.md#mide-el-barrio-por-lotes) y abre de forma individual las partes que tienen poco suelo, pocos retornos o pendientes fuertes.

## 4. Construye primero el volumen

Guarda la versión anterior y las cámaras. Levanta la huella, alinea la base con el terreno y revisa altura y cubierta desde las tres vistas. [Superpón la nube en una copia de Blender](docs/lidar/README.md#4-contrasta-la-malla-en-blender) y revisa también el perfil lateral. Añade después huecos, balcones, bajos, pavimento, árboles y mobiliario. Si sustituyes un edificio de relleno, comprueba que no queden dos fachadas ni dos colisiones en la misma parcela.

En Open City empieza con la carpeta de ejemplo y revisa `city.toml`, `streets/`, `scenery/` y `models/`. Sigue la [guía de ciudades](https://github.com/NicoRuedaA/open-city/blob/main/docs/CIUDADES.md) para el formato y los créditos. Desde la raíz del juego valida tu carpeta con `cargo run -p city_tools -- validate mi_ciudad`.

Trabaja en [dos rondas de arquitectura](docs/arquitectura/README.md). Cuando la silueta encaje, [asigna cada local a su portal](docs/comercios/README.md) y [separa color y sombra](docs/materiales/README.md). Repite los detalles a diez metros y revisa la parte trasera desde arriba.

## 5. Repite la toma y recorre la calle

Vuelve a exportar [la misma ficha](README.md#probar-con-murcia) antes y después del cambio. Conserva ambas imágenes del juego con la versión del modelo. Mantén resolución, hora y condiciones comparables.

Si dispones de una foto con permiso de uso, superpón el render al 50 % sin estirar la imagen. Si toda la escena se desplaza, revisa posición y rumbo. Si el centro coincide y los extremos divergen, comprueba campo de visión y aspecto. Si solo falla una cornisa en varias tomas, vuelve a medir esa pieza.

Termina andando en ambos sentidos. Prueba el primer escalón, la puerta y la esquina. Repite a distancia para ver los cambios de detalle. Deja anotado qué se midió, qué se estimó y qué queda pendiente para quien continúe la calle.

## 6. Cierra el tramo y elige el siguiente

[Audita las cajas y el cambio de detalle](docs/optimizacion/README.md). [Prueba el paso y un obstáculo vecino](docs/validacion/README.md). Conserva una toma donde se vea el defecto inicial y otra que demuestre la corrección. Entrega el [registro de revisión](docs/agentes/ENTREGA.md) con los límites de la prueba.

Continúa desde el último portal comprobado. Elige la finca contigua que cierre un hueco visible y tenga plantas, medidas y fotografías suficientes. Revisa la medianera común, la continuidad de la acera y los elementos ya colocados antes de abrir una nueva zona.

# Conducción arcade

Estado a 2026-12-23. Código: `coches/conduccion/`, que comparten el juego y [car-editor](../coches/README.md): `vehicle` (fuerzas), `vehicle::handling` (reglas puras) y `tuning` (ajustes de cada coche);
`city_app::boost` (cámara lenta, barras, llamas, estelas y bordes borrosos) y `city_app::crash` (choques con el tráfico).
Solo afecta a los coches que conduce el jugador; el tráfico y la policía siguen su propio modelo (`city_sim::traffic`).

## De dónde salen los valores

De la documentación de conducción de Nico (`nfsmw-research/documentacion-2026-12-23`, capítulos 1 a 5 y 7), que describe
el comportamiento de un juego comercial de 2005. Nico autorizó el 2026-12-23 usar ese material porque el proyecto no es
comercial. El código es propio: no se ha copiado código ni la ficha de ningún coche concreto, y no hay nombres ni marcas.

El 2026-12-28 Nico decidió conservar estos valores y quitar del README la norma que prohibía material derivado de
propiedades intelectuales comerciales. Los valores tomados de ahí están marcados con «doc» en `handling.rs`.

## Qué hace

| Regla | Comportamiento |
| :--- | :--- |
| Derrape | Empieza a más de 48 km/h con freno de mano o pasados 12° de deslizamiento. Sube en 0,13 s y baja en 0,5 s. Lo sostienen gas y volante |
| Agarre trasero | Derrapando baja hasta el 34 %; el contravolante lo baja más, así que alarga el derrape |
| Esquinas | Frenar y girar a más de 30-40 km/h cruza el coche como el freno de mano. Una ayuda tira de él hacia dentro de la curva (0,7 g con gas, 2,2 g frenando o con freno de mano) y al soltar el volante deja de girar |
| Mordida | Al soltar el freno y dar gas, la marcha se dobla hacia donde apunta el morro sin perder velocidad: tarda menos de 1 s con gas y la mitad con nitro. Girando se mantiene cruzado, pero dobla |
| Freno de mano mantenido | Cruzado y con el volante suelto, frena de verdad: de 120 km/h a casi parado en 3,5 s |
| Freno del giro | Derrapando, algo invisible frena el giro: apenas a 15°, mucho desde 30° |
| Dirección | 40° parado, 24° a 50 km/h, 14° a 100, 5,4° a 200. Frenar o mantener el giro lo amplía; con contravolante llega hasta el ángulo del derrape |
| Ruedas | Un solo presupuesto de agarre para empujar, frenar y girar |
| Marchas | Cinco, automáticas. No sube en el aire ni patinando; bajar es cuatro veces más rápido |
| Aire | La resistencia se duplica al soltar el gas; la presión contra el suelo crece con la velocidad |
| Saltos | Cae antes, no da volteretas, se alinea con el suelo y no se balancea al aterrizar |
| Choques | Dirección floja 1 s; contra un muro no rebota ni se da la vuelta; con gas y volante se despega solo |
| Choque con el tráfico | El otro coche sale empujado y girando, sin despegar del suelo, y frena en unos 10-25 m. Quien embiste conserva unos dos tercios de la velocidad; menos de frente o con un utilitario. El autobús sí lo para |
| Nitro (Mayús) | Empuja desde el chasis, así que se nota también girando y en marchas largas. Pide gas y 16 km/h; al soltarlo espera 1 s. Recarga en marcha a cualquier velocidad: de 40 s despacio a 15 s muy rápido |
| Cámara lenta (C) | El mundo va al 35 %; el coche gira más y al instante y se pega al suelo. Se llena en 2 s de derrape a más de 56 km/h y 30°. Cada vez hay que volver a pulsar C |
| Salida perfecta | Parado, Espacio y W; al soltar Espacio con la barra del motor en verde, 4,5 s de empuje máximo o hasta 97 km/h |

## Dos formas de conducir (tecla G)

La de siempre es la **de ciudad**. Con **G**, al volante, se pasa a la **clásica** (`HandlingStyle::Classic`), que sigue la
documentación y, donde esta y el realismo chocan, manda parecerse al juego de referencia. Al arrancar vuelve la de ciudad; `OC_CONDUCCION=clasica` arranca con la otra.

| | De ciudad | Clásica |
| :--- | :--- | :--- |
| Esquinas | Una ayuda tira hacia dentro | Solo giran las ruedas: a 50 km/h y sin gas, unos 11-13 m |
| Entrar en derrape | Freno de mano, o frenar y girar | Freno de mano más de medio segundo |
| Derrape con gas | Muerde y se endereza | Con contravolante dura varios segundos; al soltar el volante se endereza en unos 2 s y sale lanzado |
| Velocidad en el derrape | La guarda la mordida | Con gas se perdona el 85 % de lo que frenan las ruedas cruzadas (`Drift::glide`, propio): el deportivo entra a 110, baja a unos 83 y sale por encima de 110 km/h |
| Trompo | Lo evitan la sujeción del ángulo y las ruedas que se giran solas | Lo frenan `VehicleSpec::turn_in` y la misma sujeción del ángulo |
| Nitro | Empuja desde el chasis | Multiplica el motor y lo que aguantan las ruedas al empujar |
| Recarga del nitro | 40 a 15 s, y 5 s derrapando | 50 s a 80 km/h y 30 s desde 161; por debajo de 80, nada |
| Coche golpeado | 30 % de su peso | 40 % de su peso, resbala más y sale apartado (propio): el deportivo pasa de 117 a unos 82 km/h, como en el vídeo de referencia |
| Tu coche al chocar con otro | Puede inclinarse | Ni levanta el morro ni se sube encima, y apenas gira |
| Dirección tras un choque | Queda el 20 % | 79 % a 50 km/h, 58 % a 100, 20 % desde 190; se recupera en 0,7 s |
| Cámara lenta | 1 g contra el suelo y 40 % más de agarre delante | 2 g y 75 % |
| Soltar el gas | Gira un 40 % más | Un 72 % más hasta 128 km/h, y menos después |
| Teclado | El giro crece poco a poco | Solo limita lo que tardan las ruedas |
| Rueda que patina | Solo pierde agarre con el freno de mano | Agarra un 12 % menos |

No incluye lo que la documentación da a cada coche: suspensión, frenos, marchas, turbo ni control de tracción. La suspensión y los frenos se pueden ajustar coche a coche ([abajo](#ajustes-de-cada-coche)).

## Coches

| Coche | Cómo se reconoce | Peso | Agarre | Tracción | Punta | 0-100 km/h |
| :--- | :--- | ---: | ---: | :--- | ---: | ---: |
| Utilitario | Pequeño | 1.100 kg | 1,55 | delantera | 185 km/h | 6,9 s |
| Berlina | Tres volúmenes | 1.550 kg | 1,65 | trasera | 205 km/h | 5,8 s |
| Todoterreno | Alto | 2.000 kg | 1,4 | total | 175 km/h | 6,9 s |
| Taxi | Taxi | 1.600 kg | 1,5 | trasera | 185 km/h | 6,8 s |
| Deportivo | Rojo o naranja, no todoterreno | 1.400 kg | 1,85 | trasera | 250 km/h | 4,2 s |

El deportivo lleva el nitro máximo (×2 durante 5 s); el resto, el básico (×1,83 durante 3,3 s); el autobús, ninguno.
Los tiempos son los medidos en `every_street_car_drifts_and_has_its_own_pace`.

### Ajustes de cada coche

Un coche puede apartarse de los de su clase con un archivo `conduccion.toml` en su carpeta. Solo lleva lo que cambia.
Lo escribe [car-editor](../coches/README.md), el banco de pruebas de coches, y también vale a mano:

```toml
agarre = 2.1
masa_kg = 1800
suspension_largo = 0.45
```

| Ajuste | Qué es | De | A |
| :--- | :--- | ---: | ---: |
| `empuje` | Aceleración máxima en primera (m/s²) | 1 | 25 |
| `traccion_trasera` | 0, delantera; 0,5, total; 1, trasera | 0 | 1 |
| `nitro_fuerza`, `nitro_segundos` | Por cuánto multiplica el empuje y lo que dura | 1 y 0 | 4 y 12 |
| `freno`, `freno_motor` | Frenada máxima y al soltar el gas (m/s²) | 2 y 0 | 30 y 5 |
| `agarre` | Veces su peso que aguantan las ruedas de lado | 0,3 | 3,5 |
| `respuesta_giro` | Cuánto del giro llega al coche, en la conducción clásica | 0,05 | 1 |
| `carga_aire` | Lo que aprieta el aire a 200 km/h, en veces su peso | 0 | 3 |
| `masa_kg`, `centro_masas` | Peso, y altura del centro de masas desde el centro de la caja (m) | 40 y −1,8 | 40.000 y 0,8 |
| `suspension_largo`, `suspension_hundida` | Lo que se estira y lo que baja en reposo (m) | 0,12 y 0,02 | 0,9 y 0,4 |
| `amortiguacion`, `estabilizadora` | Lo que tarda en dejar de botar y lo que une las ruedas de cada eje | 0,05 y 0 | 1,5 y 2 |
| `batalla`, `via`, `radio_rueda` | Distancia entre ejes, ancho entre ruedas y radio (m) | 0,4, 0,2 y 0,08 | 12, 3 y 1,2 |
| `caja_ancho`, `caja_alto`, `caja_largo` | Caja con la que choca (m) | 0,2, 0,2 y 0,4 | 4, 5 y 20 |

- La velocidad punta va en la ficha (`punta_kmh`).
- Se leen al abrir el juego. Las mejoras del taller se suman a lo que ponga aquí.
- Las patrullas no los usan: conducen según las estrellas.
- Lo que esté mal escrito se salta y se avisa en la consola; `validate coches --all` también lo dice.
- Los nombres y los límites están en `coches/ficha/src/tuning.rs`, y lo que hace cada uno, en `coches/conduccion/src/tuning.rs`.

En los coches cuya ficha dice dónde va el asiento se ve al protagonista al volante (`city_app/src/seat.rs`): caderas en el asiento,
pies en los pedales y manos en el aro, con las medidas de cada modelo. En los demás coches, el autobús y el tren las
lunas son opacas y se oculta, como antes. Los coches del tráfico siguen sin nadie dentro.

## Radio

Se enciende al subir a un coche y se apaga al bajar. **Q** pasa a la siguiente emisora; tras la última, apagada. **X** pasa a la siguiente
canción; esa emisora sigue ya desde ahí. Mientras
nadie elige, cada coche trae la suya: deportivo, Nit FM (electrónica); todoterreno, Ferro Rock; utilitario, Ràdio Terrat
(lofi); el resto, Passeig Funk. La que se elige con Q se conserva al cambiar de coche.

- Las emisoras emiten según la hora del ordenador, se escuchen o no: al sintonizar, la canción va ya empezada.
- **Mi música:** lo que se ponga en `assets/radio/mia/`. Esta sí sigue por donde se dejó.
- Son 22 canciones de dominio público (CC0) de OpenGameArt; autores y enlaces, en `assets/radio/CREDITOS.md`. Las baja y
  prepara `tools/radio/importa.py`.
- Con cámara lenta la música también se frena; en pausa se para; en un coche destrozado se calla. Código, en `radio.rs`.
- `OC_RADIO=nit|ferro|terrat|passeig|mia|no` elige la primera.

## Modelos de prueba

A petición de Nico (2026-12-23) se probaron diez coches remasterizados de `MW-Coches-Blender`. El 2026-12-30 el BMW M3
GTR, el Skyline y el Aspire se cambiaron por los de Cdevida (`bmw_m3_gtr`, `nissan_skyline_r34` y `ford_aspire`). Quedan
el Aspire de reparto de pizzas, que no tiene sustituto, y las seis patrullas con la librea de la Policía Nacional (sedán Z,
SUV ligero, SUV Guías Caninos, GTO y Corvette con puente azul / G.O.E.S.), a la espera de clasificar las nuevas
([hoja de ruta](06_HOJA_DE_RUTA.md), apartado 7). Desde el 2026-12-27 no están escritos en el juego: cada uno es una
carpeta con su ficha, y cualquiera puede añadir más ([COCHES.md](COCHES.md)).

- **Esos siete no están en git** (ficha con licencia `privado`): son material de un juego comercial y no se reparten con el proyecto. Donde
  falten salen los coches de siempre. Para generarlos:
  `OC_KTX_BIN=<KTX-Software>/bin blender -b --factory-startup --python coches/tools/convierte.py -- <Remasterizados> coches/listos`
- Tres niveles de detalle (hasta 18 m, hasta 55 m y más lejos) y las texturas de cada coche reunidas en una
  (`coches/tools/convierte.py`, `car_models.rs`).
- La chapa se hunde y se arruga donde pega el golpe (`dents.rs`), y vuelve a la de fábrica cuando el coche regresa al tráfico.
- `OC_SIN_MODELOS=1` los quita, para comparar; `OC_DEMO_CAR=<carpeta>` elige el de `OC_DRIVE_DEMO`;
  `OC_POLICIA_MODELO=<carpeta>` fija el modelo policial.

## Decisiones propias

- **Sujeción del ángulo:** pasados 38° el coche tira hacia la trayectoria. Sin ello, con teclado, acababa a 60-70°.
- **Ruedas que buscan la trayectoria:** derrapando giran solas el 55 % del ángulo, para no exigir contravolante continuo.
- **Puntas recortadas:** el mapa actual mide 512 m de largo. El autobús conserva su peso y su tope de 60 km/h.
- **Referencia de sensaciones:** el vídeo que eligió Nico (`youtube.com/watch?v=ZdP1qP8nfII`), rebajado a los coches y
  calles de aquí. De ahí salen los choques, las esquinas, la cámara baja, los bordes borrosos y las estelas.
- **El coche tiene que «agarrarse»:** petición de Nico (vídeo del 2026-12-23 18-43). Cruzado seguía recto hasta la fachada:
  el todoterreno tardaba 1,2 s en morder y avanzaba 56 m; ahora, 0,6 s y 25 m (`Motion::bite`). A cambio, el derrape ya
  no se sostiene solo con gas: hay que seguir girando.
- **Coches golpeados:** pesan un tercio, pero agarran casi lo normal, mientras están sueltos (`crash.rs`); al subirse uno
  recuperan lo suyo. Tras 12 s parados y fuera de la vista vuelven a circular. Por debajo de 9 km/h de diferencia es un
  roce y no salen de su ruta; una patrulla aguanta hasta 29 km/h.
- **Recargas:** el nitro también se llena derrapando (5 s) y la cámara lenta desde 100 km/h (y no 161): aquí hay pocas rectas.
- **Una carga de cámara lenta dura 5 s;** la documentación no da ese dato.
- **Mobiliario:** el coche se lleva por delante setos, sillas, papeleras, bancos, bolardos, farolas y marquesinas a partir
  de una velocidad por objeto (`PropKind::ram_ms`) y pierde velocidad según su peso. Árboles, estatuas y muros lo paran.
- **Daños:** cuenta la velocidad que se pierde en el golpe, no la que se llevaba. Rozar un muro apenas daña.
  De frente a 100 km/h, algo más de un cuarto. Los choques no bajan el coche del 20 %, y ahí aún da el 85 % del motor:
  destrozarlo pide balas, fuego o explosiones.
  El conductor pierde en cada choque la mitad de vida que antes (como mucho 25).
- **Presentación:** cámara baja que mira hacia donde va el coche al derrapar y se abre con la velocidad; con el nitro el
  coche se adelanta, deja estelas rojas y echa dos chorros por el escape, azules en la boca y naranjas en la punta; los bordes se emborronan desde 80 km/h o con nitro (`speed_blur.wesl`); humo en
  las ruedas traseras; chispas en los golpes; el motor suena según vueltas y marchas. En pantalla sale el nombre del
  coche; en cámara lenta, solo su barra. Un aterrizaje duro (caída de más de 3,5 m/s) añade desenfoque radial (0 a 0,30
  según la dureza, 0,3 s) con `Sacudida` y Feel activos.

## Persecuciones

Petición de Nico del 2026-12-23, hecha el 2026-12-24 (`pursuit.rs`, `roadblock.rs`; decisión 2.39).

- **Patrullas:** cuando huyes en coche dejan el tráfico y pasan a ser coches físicos. Llegan a 150 km/h con una
  estrella y a 238 con cinco (`patrol_spec`). Con una estrella solo te siguen; desde dos embisten por detrás, te
  cogen por los lados y se cruzan delante.
- **Luces:** solo azules, como la señal V-1 de vehículo prioritario (Reglamento General de Vehículos, anexo XI).
  Cada patrulla lleva un foco sin sombras (`BeaconGlow`) que salta de un lado a otro con el destello y tiñe la calle y
  los coches de al lado.
- **Fuera de combate:** destrozada, volcada o ardiendo, la patrulla se queda donde está. Un toque lateral en su parte
  trasera la hace perder el control 1,7 s.
- **Controles:** desde tres estrellas cortan la calle con una patrulla cruzada y una banda de pinchos. Al pisarlos, la
  rueda revienta: fogonazo, polvo, jirones de goma y chispas de la llanta. Con las ruedas pinchadas no se pasa de 80 km/h
  hasta arreglarlas en el taller o cambiar de coche.
- **Barra «te atrapan / escapas»:** la parte verde se llena mientras no te ve nadie (12 s con una estrella, 28 s con
  cinco). Llena, la alerta queda a 0 y, si te habían visto, se cobra.

## Dinero y encargos

- **Taller** (T en el minimapa, en coche) y **armería** (A, a pie), en `shop.rs`. Las mejoras de motor, ruedas, blindaje
  y nitro son del coche: si se pierde, se van con él.
- Se empieza solo con la pistola y 48 balas de reserva; `OC_ARMAS=1` las da todas.
- **Encargos** (1, 2 y 3 en el minimapa), en `missions.rs`: reparto, contrarreloj y aguantar dos minutos con cinco
  estrellas. `OC_ENCARGO=1|2|3` empieza uno.

## Pendiente

- Todoterrenos policiales pesados que vienen de frente, cuenta atrás de refuerzos y estructuras que se tiran encima de
  los perseguidores (vistos en el vídeo de referencia).

## Pruebas

`cargo test -p car_driving` (reglas y ajustes) y `cargo test -p city_app --test f1_vehicle` (coche completo).
`cargo test -p city_app --test f1_choque -- --nocapture` escribe a cuánto queda cada coche tras chocar;
`… --test f1_vehicle tuning -- --nocapture`, lo que cambia un coche ajustado;
`… --test f1_vehicle street_corners -- --nocapture`, lo que ocupa cada esquina; con `classic`, las medidas de la clásica.
`OC_TRACE=1 cargo test -p city_app --test f1_vehicle a_drift -- --nocapture` escribe velocidad, marcha y ángulo paso a paso.
`cargo test -p city_app --test f3_persecucion -- --nocapture` escribe la velocidad y la distancia de las patrullas.

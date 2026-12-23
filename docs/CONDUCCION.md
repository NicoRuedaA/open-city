# Conducción arcade

Estado a 2026-12-23. Código: `city_physics::vehicle` (fuerzas) y `city_physics::vehicle::handling` (reglas puras).
Solo afecta a los coches que conduce el jugador; el tráfico y la policía siguen su propio modelo (`city_sim::traffic`).

## De dónde salen los valores

De la documentación de conducción de Nico (`nfsmw-research/documentacion-2026-12-23`, capítulos 1 a 5 y 7), que describe
el comportamiento de un juego comercial de 2005. Nico autorizó el 2026-12-23 usar ese material porque el proyecto no es
comercial. El código es propio: no se ha copiado código ni fichas de coches, y no hay nombres ni marcas.

**Pendiente antes de publicar el repositorio:** el README prohíbe material derivado de propiedades intelectuales
comerciales. Hay que decidir si se cambia esa regla o se sustituyen los valores marcados con «doc» en `handling.rs`.

## Qué hace

| Regla | Comportamiento |
| :--- | :--- |
| Derrape | Empieza a más de 48 km/h con freno de mano o pasados 12° de deslizamiento. Sube en 0,13 s y baja en 0,5 s. Lo sostiene el gas |
| Agarre trasero | Derrapando baja hasta el 34 %; el contravolante lo baja más, así que alarga el derrape |
| Freno del giro | Derrapando, algo invisible frena el giro: apenas a 15°, mucho desde 30° |
| Dirección | 40° parado, 24° a 50 km/h, 14° a 100, 5,4° a 200. Frenar o mantener el giro lo amplía; con contravolante llega hasta el ángulo del derrape |
| Ruedas | Un solo presupuesto de agarre para empujar, frenar y girar |
| Marchas | Cinco, automáticas. No sube en el aire ni patinando; bajar es cuatro veces más rápido |
| Aire | La resistencia se duplica al soltar el gas; la presión contra el suelo crece con la velocidad |
| Saltos | Cae antes, no da volteretas, se alinea con el suelo y no se balancea al aterrizar |
| Choques | Dirección floja 1 s; contra un muro no rebota ni se da la vuelta; con gas y volante se despega solo |

## Decisiones propias

- **Sujeción del ángulo:** pasados 38° el coche tira hacia la trayectoria. Sin ello, con teclado, acababa a 60-70°.
- **Ruedas que buscan la trayectoria:** derrapando giran solas el 55 % del ángulo, para no exigir contravolante continuo.
- **Velocidad máxima de 200 km/h:** el mapa actual mide 512 m de largo.
- **Coche:** 1.200 kg y agarre 1,6, como un compacto de serie. El autobús conserva su peso, agarra la mitad y tiene tope de 60 km/h.
- **Mobiliario:** el coche se lleva por delante setos, sillas, papeleras, bancos, bolardos, farolas y marquesinas a partir
  de una velocidad por objeto (`PropKind::ram_ms`) y pierde velocidad según su peso. Árboles, estatuas y muros lo paran.
- **Daños:** cuenta la velocidad que se pierde en el golpe, no la que se llevaba. Rozar un muro apenas daña.
  El conductor pierde en cada choque la mitad de vida que antes (como mucho 25).
- **Presentación:** la cámara mira hacia donde va el coche al derrapar y se abre con la velocidad; humo en las ruedas
  traseras; el sonido del motor sigue las vueltas y las marchas; la marcha se ve junto a la velocidad.

## Pendiente

- **Modo persecución de la policía** (petición de Nico, 2026-12-23). Hoy las patrullas no pasan de 60 km/h y es muy fácil
  escapar. Falta que persigan de verdad: más velocidad, cortar el paso, embestir y rendirse si las pierdes.
- Que un toque lateral por detrás haga perder el control a una patrulla.
- Mejoras de piezas y turbo.

## Pruebas

`cargo test -p city_physics --lib handling` (reglas) y `cargo test -p city_app --test f1_vehicle` (coche completo).
`OC_TRACE=1 cargo test -p city_app --test f1_vehicle a_drift -- --nocapture` escribe velocidad, marcha y ángulo paso a paso.

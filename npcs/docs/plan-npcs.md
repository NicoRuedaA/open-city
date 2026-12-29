# Plan: vecinos de una ciudad española (NPC)

Fecha: 23-12-2026. Rama: `feat/npcs`. Punto de partida: `fd1e01c`.

## Índice

1. Objeto y alcance
2. Decisiones del usuario
3. Reglas
4. Estado de partida
5. Pasos
6. Criterios de aceptación
7. Datos adoptados
8. Supuestos propios, sin fuente
9. Seguimiento y medidas
10. Referencias

## 1. Objeto y alcance

Que el generador cree la población de un juego de mundo abierto hecho con Bevy y
ambientado en España, y no solo futbolistas: niños, adultos y mayores, con el
peso, los orígenes, la ropa y los oficios de la población general.

Fuera de alcance, para más adelante: personaje 3D ligero con esqueleto,
animaciones, caché y exportación a GLB.

## 2. Decisiones del usuario (23-12-2026)

1. El juego usa Bevy y está ambientado en España.
2. Hay niños, y reciben daño como los demás personajes. El generador no los
   excluye; solo ofrece el dato de si un personaje es menor.
3. Primero la generación y la variedad; el adulto ligero, después.

## 3. Reglas

1. Los códigos guardados (`SF1` a `SF7`) se siguen leyendo. `SF1` y `SF2` no
   cambian ni un píxel.
2. Los jugadores nuevos (`Profile::new`) siguen saliendo como hasta ahora.
3. Los menores van siempre vestidos, sin barba, calvicie ni tatuajes.
4. Uniformes propios: sin escudos, textos ni emblemas de cuerpos o empresas
   reales.
5. Solo entran datos con licencia compatible (CC0, CC-BY, trabajo propio) o
   material ya aceptado en planes anteriores.

## 4. Estado de partida

| Aspecto | Situación en `fd1e01c` |
|---|---|
| Edad | De 16 a 60 años |
| Peso | De futbolista: IMC medio 23,3 (h) y 21,6 (m) |
| Tono de piel | 8 tonos por igual |
| Canas | Solo dependen de la edad |
| Ropa | Equipación o calle; ningún oficio |
| Cuerpo infantil | No existe |

## 5. Pasos

| Paso | Contenido |
|---|---|
| 1. Edición `SF8` | `Profile::citizen`, de 6 a 85 años. Con opciones, como la ropa de calle, el código empieza por `SF7` y lleva dentro un 8, igual que ya hacían los jugadores |
| 2. Cara infantil | Forma de 10 años de MakeHuman (CC0) llevada a la cabeza del generador y graduada por edad con las medidas de Snyder (1977) |
| 3. Cuerpo infantil | Formas de niño, niña y sus versiones con sobrepeso, ajustadas numéricamente a los modelos aportados; estatura e IMC de la OMS |
| 4. Piel y pelo por edad | Menores sin arrugas, poros marcados ni sombra de barba. Mayores de 60 con más arrugas, manchas y calvicie. Canas distintas en cada persona |
| 5. Población | Edad, sexo y origen según el INE; IMC de adultos según el INE |
| 6. Oficios | Policía, enfermería, emergencias, obra, hostelería, reparto, limpieza viaria, taller, cocina y vigilancia; casco, chaleco y delantal |
| 7. Uso | `batch`, editor y `bevy_face` |
| 8. Cierre | Pruebas, README, imágenes y licencias |

## 6. Criterios de aceptación

| Criterio | Límite |
|---|---|
| Pruebas, `clippy` y `fmt` | Todo correcto |
| `SF1` y `SF2` | 0 píxeles distintos en 150 imágenes |
| Jugadores nuevos | El mismo código que en `fd1e01c` para la misma semilla |
| Cara a los 10 años, frente a la adulta | Sellion–mentón y anchura de cabeza a menos del 3 % de Snyder |
| Estatura media por edad | A menos de 1 cm de la OMS |
| IMC medio de adultos | A menos de 0,7 kg/m² del INE en cada sexo |
| Tela dentro del cuerpo, de pie | 0,05 % de los puntos o menos, también en niños |
| Tiempo por personaje | 1,10 × el de un jugador, como máximo |
| Aumento de datos | 5 MB, como máximo |

## 7. Datos adoptados

1. **Estatura de 6 a 19 años:** medianas y desviaciones de la OMS [1].
2. **IMC de 6 a 17 años:** mediana, +1 DE y +2 DE de la OMS [2]. En España, de 6
   a 9 años, el 20,2 % tiene sobrepeso y el 15,9 % obesidad [3].
3. **IMC de adultos:** reparto en cuatro tramos por sexo y edad, encuesta de
   2023 [4]. De ese reparto se obtiene, para cada grupo, una distribución
   logarítmico-normal que cumple los porcentajes de menos de 25 y de menos de 30.
4. **Cabeza y cara de 2 a 19 años:** Snyder et al. [5].

   | Medida (cm) | 6 años | 10 años | 14 años | 17,5–19 |
   |---|---|---|---|---|
   | Anchura de la cabeza | 13,9 | 14,4 | 14,8 | 15,2 |
   | Sellion–mentón | 8,9 | 9,8 | 10,8 | 11,4 |
   | Anchura de la cara | 11,6 | 12,2 | 13,0 | 13,6 |
   | Mentón–coronilla | 18,4 | 19,5 | 20,6 | 21,4 |
   | Boca | 3,7 | 4,0 | 4,4 | 4,7 |
   | Nariz | 3,5 | 4,1 | 4,7 | 5,0 |

5. **Población a 1-1-2026** por edad, sexo y país de nacimiento: INE [6].
6. **Canas:** entre 45 y 65 años las tiene el 74 %, con una intensidad media del
   27 %; con 50 años, entre el 6 % y el 23 % tiene al menos la mitad del pelo
   gris; los hombres más que las mujeres, y menos en orígenes africano y
   asiático [7].
7. **Calvicie de coronilla o completa en hombres:** 31 % de 40 a 55 años y 53 %
   de 65 a 69 [8].
8. **Tatuajes:** 12 % de los europeos y 30 % de 16 a 34 años [9].
9. **Fototipos en España:** I 7,2 %, II 44,1 %, III 36,9 % [10].

10. **Estatura de adultos por década de nacimiento**, de 1940 a 2000: NCD-RisC,
    España [12].
11. **Hombros y cuello de los niños** respecto a la cabeza: Snyder et al. [5].

## 8. Supuestos propios, sin fuente

1. El reparto de los 8 tonos de piel dentro de cada origen. Para los nacidos en
   España se parte de los fototipos [10]; para el resto no he encontrado datos
   por país.
2. La proporción de vecinos con uniforme y qué prendas lleva cada edad.
3. La forma de la cara de 6 a 9 años prolonga el cambio medido entre 25 y 10.
4. Los colores de ojos y pelo de las pieles más claras según el origen.
5. La proporción de gafas, pendientes, gorros y cortes de pelo por edad.
6. Cuánto se marcan arrugas, flacidez y manchas a partir de los 60 años, y la
   evolución de las canas después de los 65.

## 9. Seguimiento y medidas

Los ocho pasos están hechos, en la rama `feat/npcs`.

### 9.1 Criterios

| Criterio | Límite | Resultado |
|---|---|---|
| Pruebas | Todas correctas | 71 correctas, 0 fallos |
| `clippy` y `fmt` | Sin avisos | Sin avisos |
| `SF1` y `SF2` | 0 píxeles distintos | 0 en 150 retratos y en 50 cuerpos enteros |
| Códigos de jugadores nuevos | Iguales que en `fd1e01c` | 400 de 400 iguales |
| Anchura de cabeza a los 10 años | 3 % de Snyder | 0,950 frente a 0,951 |
| Sellion–mentón a los 10 años | 3 % de Snyder | 0,876 frente a 0,877 |
| Estatura | 1 cm | 0,3 cm menos en adultos y menos de 0,1 cm en menores |
| IMC medio, 30 a 70 años | 0,7 kg/m² | 26,6 frente a 26,5 (h); 25,0 frente a 25,3 (m) |
| Tela dentro del cuerpo | 0,05 % | 0,010 % en niños, mayores y uniformes |
| Tiempo de 12 cuerpos de 400 px | 1,10 × | 5,2 s frente a 4,9 s (1,06 ×) |
| Aumento de datos | 5 MB | 0,6 MB |

La estatura y el IMC se miden sobre la malla, no sobre el código: el volumen del
cuerpo, a 1 000 kg/m³, entre el cuadrado de la estatura.

### 9.2 Otras medidas de la cara infantil

Proporción respecto a la adulta; entre paréntesis, Snyder [5].

| Medida | 6 años | 10 años | 14 años |
|---|---|---|---|
| Anchura de la cabeza | 0,919 (0,921) | 0,950 (0,951) | 0,976 (0,977) |
| Sellion–mentón | 0,795 (0,794) | 0,876 (0,877) | 0,951 (0,952) |
| Anchura de la cara | 0,886 (0,866) | 0,932 (0,904) | 0,968 (0,960) |
| Boca | 0,752 (0,80) | 0,853 (0,86) | 0,945 (0,94) |
| Nariz | 0,779 (0,72) | 0,867 (0,83) | 0,949 (0,95) |
| Cuello | 0,736 (0,751) | 0,822 (0,815) | 0,913 (0,914) |

### 9.3 Canas

Simulación de 12 000 personas con los valores del programa.

| Dato | Fuente [7] | Resultado |
|---|---|---|
| Con canas, de 45 a 65 años | 74 % | 74,3 % |
| Intensidad media de quienes las tienen | 27 % | 30,1 % |
| Al menos la mitad, a los 50 años | 6–23 % | 5,9 % |

### 9.4 Límites conocidos

1. Los retratos solo muestran del uniforme el color y el gorro o casco; el resto
   se ve en el cuerpo entero.
2. A los 6 años la nariz es algo más larga y la boca más estrecha que las
   medidas de Snyder.
3. No hay menores de 6 años: no hay modelo de cuerpo de referencia por debajo de
   9 años, y entre 6 y 8 la forma se prolonga.
4. Los controles nuevos del editor no se han probado con el ratón.

## 10. Referencias

1. OMS, *Height-for-age 5–19 years*:
   <https://www.who.int/tools/growth-reference-data-for-5to19-years/indicators/height-for-age>
2. OMS, *BMI-for-age 5–19 years*:
   <https://www.who.int/tools/growth-reference-data-for-5to19-years/indicators/bmi-for-age>
3. AESAN, *Estudio ALADINO 2023*:
   <https://www.aesan.gob.es/AECOSAN/web/nutricion/detalle/aladino_2023.htm>
4. INE, *Encuesta de Salud de España 2023*, IMC de la población adulta por sexo y
   edad: <https://www.ine.es/jaxi/Tabla.htm?tpx=72762>
5. Snyder et al. (1977), *Anthropometry of Infants, Children, and Youths to Age
   18 for Product Safety Design*, UM-HSRI-77-17:
   <https://math.nist.gov/~SRessler/anthrokids/child77lnk.pdf>
6. INE, *Estadística Continua de Población*, tabla 56937:
   <https://www.ine.es/jaxiT3/Tabla.htm?t=56937>
7. Panhard, Lozano y Loussouarn (2012), *Br J Dermatol* 167(4):865-873,
   doi:10.1111/j.1365-2133.2012.11095.x
8. Severi et al. (2003), *Br J Dermatol* 149(6):1207-1213,
   doi:10.1111/j.1365-2133.2003.05565.x
9. Piccinini et al. (2016), *Safety of tattoos and permanent make-up*, JRC,
   EUR 27947: <https://publications.jrc.ec.europa.eu/repository/handle/JRC96808>
10. Estudio en 1 474 adultos de España, PMC9137353:
    <https://pmc.ncbi.nlm.nih.gov/articles/PMC9137353/>
11. MakeHuman / MPFB2, formas con licencia CC0 1.0, copia de
    <https://github.com/naver/anny>, commit `8f35dc2`.
12. NCD Risk Factor Collaboration (2016), *eLife* 5:e13410, estatura media a los
    18 años por país y año de nacimiento: <https://www.ncdrisc.org/data-downloads-height.html>

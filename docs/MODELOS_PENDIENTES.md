# Modelos pendientes de traer

Lo que falta por integrar de [Vehículos 3D de España](https://github.com/Cdevida/vehiculos-3D-espa-a), de Cdevida ([@NecesitaTu](https://x.com/NecesitaTu) en X). Licencia CC BY 4.0: hay que citarle ([créditos](../coches/docs/CREDITOS.md)). Lo que rueda ya está todo en `coches/`. Al integrar algo, se marca aquí.

Los originales, sin modificar, están en un repositorio por bloque. Se adaptarán allí, como los coches en car-editor.

| Bloque | Cuántos | Repositorio | Qué le falta al juego |
| :--- | ---: | :--- | :--- |
| [1. Contenedores, señales, carteles y semáforos](#1-contenedores-señales-carteles-y-semáforos) | 70 contenedores y 4.672 piezas | [street-editor](https://github.com/NicoRuedaA/street-editor) | Nada nuevo para moverlos: colocarlos en las calles |
| [2. Barcos](#2-barcos) | 46 | [boat-editor](https://github.com/NicoRuedaA/boat-editor) | Flotar, navegar y timón |
| [3. Aviones y helicópteros](#3-aviones-y-helicópteros) | 39 | [fly-editor](https://github.com/NicoRuedaA/fly-editor) | Volar, despegar y aterrizar |
| [4. Trenes, metro y tranvías](#4-trenes-metro-y-tranvías) | 14 | [track-editor](https://github.com/NicoRuedaA/track-editor) | Circular por vías |

De «Personas 3D», del mismo autor, ya están dentro las personas, los movimientos y los gestos de la cara, pero falta decidir cuándo se usan: [PERSONAS_3D.md](PERSONAS_3D.md#pendiente-cuándo-usarlos).

## 1. Contenedores, señales, carteles y semáforos

No son vehículos: van en las calles de las ciudades, no en `coches/`.

### Contenedores (70)

[Camiones-y-camionetas-46-parte2](https://github.com/Cdevida/vehiculos-3D-espa-a/releases/download/v1.0/Camiones-y-camionetas-46-parte2-camionetas-y-contenedores.zip) (770 MB), carpeta `Contenedores`.

- [ ] De carga trasera, de 120, 240, 360, 800 y 1.100 litros (25)
- [ ] De carga lateral, de 2.200, 2.400 y 3.200 litros (15)
- [ ] Iglús de vidrio, papel y envases (6)
- [ ] Soterrados (5)
- [ ] Semisoterrados (5)
- [ ] Especiales: ropa, aceite, pilas, aparatos eléctricos, bombillas, farmacia, café, tapones y punto limpio (9)
- [ ] Cubas de poda, obra y voluminosos (3)
- [ ] Papeleras, urbana y canina (2)

### Señales, carteles y semáforos (4.672 archivos)

[Senales-Espana.zip](https://github.com/Cdevida/vehiculos-3D-espa-a/releases/download/v1.0/Senales-Espana.zip) (632 MB). El índice es `Indice.csv`. Cada archivo lleva sus tres niveles de detalle, y una misma señal sale varias veces, en distintos tamaños y lenguas.

**Señales**

- [ ] Del catálogo de 2025: peligro, prioridad, prohibición, obligación, indicación, carriles y servicios (2.396). Hoy el juego no tiene la de dirección prohibida ([CIUDADES.md](CIUDADES.md))
- [ ] Antiguas, que aún se ven por la calle (408)
- [ ] De obra, balizas y protecciones (497)

**Carteles**

- [ ] De carretera: pórticos, banderolas, salidas, direcciones, hitos y urbanos (808)
- [ ] De pueblos y límites de provincia y comunidad, con un programa que pone el nombre (456)
- [ ] Placas de calle de A Coruña, Barcelona, Bilbao, Madrid, Pamplona, Sevilla, Valencia y Zaragoza (60)

**Semáforos**

- [ ] De coches y de peatones, soportes, cruce completo y paso a nivel (47)

Antes de meterlos hay que anotar también lo que llevan de otros: dibujos del BOE, nombres del INE, la letra CCRIGE (SIL OFL 1.1) y distancias medidas con OpenStreetMap (ODbL).

## 2. Barcos

### Barcos civiles (30)

[Barcos-civiles-30.zip](https://github.com/Cdevida/vehiculos-3D-espa-a/releases/download/v1.0/Barcos-civiles-30.zip)

- [ ] Guillemot («Aguja»)
- [ ] Prospector 16 («Junco»)
- [ ] Sea Doo Spark 2up 2022 («Chispa 03»)
- [ ] Zodiac Medline 5 8 («Caleta»)
- [ ] Beneteau Flyer 6 SPACEdeck («Sargo»)
- [ ] Salvamar serie de 21 50 m («Vigía»)
- [ ] Damen Stan Pilot 1905 («Bocana»)
- [ ] Beneteau Swift Trawler 48 («Poniente»)
- [ ] Riva Rivamare («Nácar»)
- [ ] Lagoon 46 («Dos Aguas»)
- [ ] Eco Aqua («Isla Chica»)
- [ ] Viking Torgil («Ribera»)
- [ ] Beneteau Oceanis 40 1 («Tramontana»)
- [ ] Damen Multi Cat 2712 («Noray»)
- [ ] Volcan de Taidia («Salto de Mar»)
- [ ] Esperanza del Mar («Buen Abrigo»)
- [ ] B O Sarmiento de Gamboa («Sonda»)
- [ ] Damen ASD Tug 2811 («Empuje»)
- [ ] Gulliver («Pórtico»)
- [ ] Argos Cies («Banco Sur»)
- [ ] Tamara («Bonito»)
- [ ] Salamanca («Costa Norte»)
- [ ] Isaac Newton («Hilo de Mar»)
- [ ] Allure of the Seas («Mirador»)
- [ ] Sakura Leader («Dársena Este»)
- [ ] Sestao Knutsen («Bahía de Acero»)
- [ ] Maersk Mc Kinney Moller («Meridiano»)
- [ ] Cristobal Colon («Arenal»)
- [ ] Monte Udala («Punta Larga»)
- [ ] Vale Brasil («Gran Fondo»)

### Barcos militares (16)

Uno es un submarino, el Isaac Peral.

[Embarcaciones-militares-16.zip](https://github.com/Cdevida/vehiculos-3D-espa-a/releases/download/v1.0/Embarcaciones-militares-16.zip)

- [ ] Duarry Brio 520
- [ ] LCM 1E
- [ ] Isla Pinto P 84
- [ ] Serviola P 71
- [ ] Meteoro P 41
- [ ] Segura M 31
- [ ] Santa Maria F 81
- [ ] Alvaro de Bazan F 101
- [ ] Isaac Peral S 81
- [ ] Galicia L 51
- [ ] Juan Carlos I L 61
- [ ] Cantabria A 15
- [ ] Ysabel A 06
- [ ] La Grana A 53
- [ ] Hesperides A 33
- [ ] Juan Sebastian de Elcano A 71

## 3. Aviones y helicópteros

### Aviones de combate (20)

[Aviones-de-combate-20.zip](https://github.com/Cdevida/vehiculos-3D-espa-a/releases/download/v1.0/Aviones-de-combate-20.zip)

- [ ] Eurofighter Typhoon
- [ ] McDonnell Douglas EF 18A Hornet
- [ ] McDonnell Douglas AV 8B Harrier II Plus
- [ ] Hispano Aviacion HA 220 Super Saeta
- [ ] Dassault Mirage F1CE
- [ ] Northrop F 5M
- [ ] CASA C 101CC
- [ ] Hawker Siddeley AV 8S Matador
- [ ] Hispano Aviacion HA 1112 M1L Buchon
- [ ] North American F 86F Sabre
- [ ] Lockheed F 104G Starfighter
- [ ] McDonnell Douglas F 4C Phantom II
- [ ] Dassault Mirage IIIEE
- [ ] Supermarine Spitfire LF Mk IXe
- [ ] North American P 51D Mustang
- [ ] Mikoyan Gurevich MiG 15bis
- [ ] Grumman F 14A Tomcat
- [ ] Lockheed Martin F 16C Fighting Falcon
- [ ] Fairchild Republic A 10C Thunderbolt II
- [ ] Dassault Rafale C

### Helicópteros y avionetas (14)

[Helicopteros-y-avionetas-14.zip](https://github.com/Cdevida/vehiculos-3D-espa-a/releases/download/v1.0/Helicopteros-y-avionetas-14.zip)

- [ ] Eurocopter EC120 B Colibri
- [ ] Airbus H135
- [ ] Eurocopter AS355 NP
- [ ] Leonardo AW139
- [ ] Airbus H145 D2
- [ ] Bell 412 EP
- [ ] NHIndustries NH90 TTH
- [ ] Robinson R44 Raven II
- [ ] Boeing CH 47F Chinook
- [ ] Canadair CL 415
- [ ] Air Tractor AT 802F
- [ ] Cessna 172S Skyhawk
- [ ] Piper PA 28 161 Warrior III
- [ ] Tecnam P92 Echo MkII

### Aviones comerciales (5)

El zip trae además cuatro escaleras de embarque.

[Aviones-comerciales-5.zip](https://github.com/Cdevida/vehiculos-3D-espa-a/releases/download/v1.0/Aviones-comerciales-5.zip)

- [ ] ATR 72-600
- [ ] Airbus A320neo
- [ ] Boeing 737-800
- [ ] Airbus A350-900
- [ ] El quinto (AV05), una cabina con butacas anchas pensada para juegos

## 4. Trenes, metro y tranvías

[Trenes-metro-y-tranvias-14.zip](https://github.com/Cdevida/vehiculos-3D-espa-a/releases/download/v1.0/Trenes-metro-y-tranvias-14.zip)

- [ ] Alsthom S100
- [ ] Talgo S102
- [ ] Siemens Velaro E
- [ ] CAF S446
- [ ] CAF Civia 463
- [ ] CAF S599
- [ ] Krauss Maffei 352 Talgo III
- [ ] ALCO 321 JPD1
- [ ] Bombardier 253 MC
- [ ] CAF 8000 Metro Madrid
- [ ] CAF 5000 Metro Barcelona
- [ ] CAF Urbos 3 Zaragoza
- [ ] Alstom Citadis 302
- [ ] Can Girona Tramvia Blau 5

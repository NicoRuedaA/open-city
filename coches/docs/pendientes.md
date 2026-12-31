# Pendientes

Lo que car-editor todavía no hace y los vehículos que faltan por traer.

## Límites

- [ ] **Open City no enseña los conjuntos enteros.** Los remolques, las partes que se doblan y las cadenas de las orugas solo se ven aquí. El juego no lee `conjunto.json` ni las carpetas `remolque1/`, `remolque2/`…: enseñaría el camión sin su remolque y las orugas vacías. Por eso esos vehículos llevan `frecuencia = 0` y no salen por sus calles. Arreglarlo es cambiar el juego.
- [ ] **«Abrir en Blender» y «Rehacer» cambian solo la parte que lleva el motor.** Los remolques tienen su `.blend` en `modelos/<coche>/2_aligerado/`, pero el programa aún no los rehace.
- [ ] **Falta probar los 117 grandes en todo el circuito.** Todos se han conducido en llano: arrancan, giran y van marcha atrás. Los badenes, las cuestas y el muro, solo unos pocos.

## Vehículos: lo que vuela, navega o va por vía (99)

car-editor lleva vehículos que ruedan o se arrastran por el suelo. De [Vehículos 3D de España](https://github.com/Cdevida/vehiculos-3D-espa-a), por Cdevida (CC BY 4.0), quedan fuera estos 99, que necesitan otra manera de moverse: volar, flotar o seguir unos raíles. Son para otro módulo; aquí solo están apuntados.

| Colección | Cuántos | Qué le haría falta |
| :--- | ---: | :--- |
| Aviones comerciales | 5 | Volar y despegar |
| Aviones de combate | 20 | Volar y despegar |
| Helicópteros y avionetas | 14 | Volar, y quedarse quieto en el aire |
| Barcos civiles | 30 | Agua, flotar y timón |
| Embarcaciones militares | 16 | Agua, flotar y timón; una es un submarino |
| Trenes, metro y tranvías | 14 | Vías |

### Aviones comerciales (5)

[Aviones-comerciales-5.zip](https://github.com/Cdevida/vehiculos-3D-espa-a/releases/download/v1.0/Aviones-comerciales-5.zip)

- [ ] ATR 72-600
- [ ] Airbus A320neo
- [ ] Boeing 737-800
- [ ] Airbus A350-900
- [ ] El quinto (AV05), una cabina con butacas anchas pensada para juegos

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

### Embarcaciones militares (16)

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

### Trenes, metro y tranvías (14)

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

### Revisados y sin actualizar

El autor retocó siete turismos después de que los trajéramos: `citroen_xsara`, `ford_focus`, `opel_astra`, `peugeot_206`, `renault_megane`, `seat_ibiza` y `volkswagen_golf`. Solo cambian la rueda de repuesto, dentro del maletero, y el tubo de escape por debajo. Convertidos y comparados el 2026-12-31, no se nota ninguna diferencia, así que siguen como estaban.

### Repetidos: no hace falta traerlos

En tres colecciones de obra viene otra vez un camión que ya está aquí: OC06 es CM19, OV09 es CM11 y OV13 es CM20.

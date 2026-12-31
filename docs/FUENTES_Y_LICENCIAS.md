# Fuentes de datos externos y licencias (fase 0 del plan de importación)

Estado a 2026-12-30. Este documento fija qué datos externos pueden entrar en Open City y con
qué atribución. Lo genera la fase 0 de [PLAN_IMPORTAR_MAPA.md](PLAN_IMPORTAR_MAPA.md).

## Qué entra y qué no

| Fuente | Qué se usa | Licencia / condiciones | Entra |
| :--- | :--- | :--- | :--- |
| Catastro INSPIRE BU (D. G. del Catastro) | Huella de edificios y partes (`Building`/`BuildingPart`), plantas sobre rasante, uso, año | Datos no protegidos reutilizables con atribución a la Dirección General del Catastro; metadatos CC BY 4.0 | **Sí** |
| Ortofoto IGN/PNOA | Solo referencia visual: importador y trazado de calles de la plaza (isletas, pasos y marcas; ver [PLAZA_FASE1.md](PLAZA_FASE1.md)) y de las calles, suelos, río y árboles de Murcia | CC BY 4.0 con atribución al IGN | Referencia; no se distribuye |
| murcia3d, de mazarzycki (NubeCode) | Edificios, Catedral por fuera y por dentro, casa, fuentes de la Glorieta, embarcadero y barcas de `ciudades/murcia`, sacados con `tools/ciudades/murcia`. Plantas del Catastro; nada de sus calles, comercios, árboles ni arriates, que salen de OpenStreetMap | Permiso de su autor para usarlo en Open City, confirmado por Nico el 2026-12-27; el 2026-12-28 confirma que ya lo tiene. El repositorio no trae licencia | **Sí** |
| murcia-3d, de Fedeparg | Iglesias de San Bartolomé y San Lorenzo de `ciudades/murcia`, exportadas a `.glb` por su autor y entregadas el 2026-12-28. Nada de su carpeta `app/data`, que lleva OpenStreetMap y alturas de uso no comercial | Unlicense (código y modelos propios) | **Sí**, sin `app/data` |
| Catastro INSPIRE BU, CP y AD, municipios 07040, 07033, 07004, 07038, 07049 y 07065 (D. G. del Catastro) | Edificios, parcelas y direcciones de todo el término de Palma (`ciudades/palma/territorio`), bajados el 2026-12-28, y de Manacor, Algaida y Montuïri (`ciudades/manacor/territorio`, `ciudades/algaida/territorio`, `ciudades/montuiri/territorio`), el 2026-12-30, y de Sant Joan y Vilafranca de Bonany (`ciudades/sant_joan/territorio`, `ciudades/vilafranca_de_bonany/territorio`), el 2026-12-31; las plantas de los modelos de `ciudades/algaida`, `ciudades/montuiri`, `ciudades/sant_joan` y `ciudades/vilafranca_de_bonany` | Datos no protegidos reutilizables con atribución a la Dirección General del Catastro | **Sí** |
| IGR de transportes, SIOSE de Alta Resolución, hidrografía y costa (IGN) | Calles, vías de tren, aeropuerto, puerto, ocupación del suelo y línea de costa de Palma, Manacor, Algaida, Montuïri, Sant Joan y Vilafranca de Bonany, de `api-features.idee.es` | CC BY 4.0: «Obra derivada de IGR-RT y SIOSE AR CC-BY 4.0 scne.es» | **Sí** |
| MDT02 y MDSnV2,5 (IGN) | Altura del suelo y de la vegetación de Palma, Manacor, Algaida, Montuïri, Sant Joan y Vilafranca de Bonany, de los servicios WCS del IGN | CC BY 4.0: «Obra derivada de MDT02 y MDSnV2,5 CC-BY 4.0 scne.es» | **Sí** |
| MDT200 (IGN) | Relieve de toda Mallorca que se ve alrededor de Algaida, Montuïri, Sant Joan y Vilafranca de Bonany (`ciudades/*/territorio/horizonte.zst`), del servicio WCS del IGN, bajado el 2026-12-30 | CC BY 4.0: «Obra derivada de MDT200 CC-BY 4.0 scne.es» | **Sí** |
| CartoCiudad (IGN) | Nombres de las calles de Murcia | CC BY 4.0 con atribución al IGN | **Sí** |
| murcia-calle-a-calle, de antroc | Nada hasta que comparta su material | Pendiente | **No** |
| OpenStreetMap | Mapas de las ciudades que lo digan en su `city.toml` | ODbL 1.0: hay que citar a sus colaboradores y compartir igual los datos derivados. La ciudad que lo usa se publica entera como `ODbL-1.0`, aparte del código y de las demás ciudades | **Sí**, desde el 2026-12-28 (decisión de Nico) |
| Visor de altitudes del Gobierno de Cantabria (servicio MDT, vuelo de 2018-19) | Solo para comprobar a ojo alturas puestas a mano: la escalinata de la Catedral y las rampas del túnel de Santander. No se ha copiado ningún dato | Sus descargas llevan una licencia de uso no comercial (Decreto 87/2013), que no vale para el proyecto | **No** se incorpora nada |
| Vuela Santander (diegoctal/vuela-santander-mapas, versión `63bdc05`) | Mapa, relieve y monumentos de `ciudades/santander` | Datos ODbL; relieve y modelos CC BY 4.0, con la atribución de `ciudades/santander/LEEME.md`. No cubre logotipos, esculturas ni arquitectura de terceros | **Sí** |
| MDT05, MDT25 y PNOA (IGN) | Relieve de `ciudades/santander`: el general, a través de Vuela Santander; el de la Catedral, un recorte del MDT05 bajado del IGN. La ortofoto PNOA, solo para medir la glorieta, el Paseo de Pereda, los muros de la Catedral y las rampas del túnel | CC BY 4.0: «Obra derivada de MDT05, MDT25 y PNOA CC-BY 4.0 scne.es» | **Sí** |
| Pucela, de javierabad01 | `ciudades/burgo_de_osma`: casas, monumentos, mobiliario y texturas propias; y los sombreadores de `assets/materials/pintados`. Sobre datos de OpenStreetMap, del Catastro, del MDT y de la ortofoto PNOA del IGN | La ciudad, ODbL 1.0; lo del IGN, CC BY 4.0 scne.es. Los sombreadores venían dentro de la ciudad: falta que su autor confirme la licencia con la que se quedan en el motor | **Sí** |
| Sensaciones y mira, de Nicopara | `gameplay/sensaciones`, `gameplay/mira` y sus sombreadores en `city_render`. Parte está pasada de un proyecto en Godot (`FloatSpring.cs`, `FeelFeedback.cs`, `arch_feel_postfx.gdshader`…) | MIT o Apache 2.0, como el resto del código: su autor firma cada commit (DCO 1.1). Falta que diga de qué proyecto viene lo pasado de Godot | **Sí** |
| Wikimedia Commons, para El Burgo de Osma | Fotos de la Catedral, Santa Cristina, el Hospital de San Agustín y la Puerta de San Miguel, retocadas. Las CC BY-SA solo se miraron para medir (`ciudades/burgo_de_osma/FACHADAS_REDIBUJADAS.md`) | CC0 (Zarateman), CC BY 4.0 (José Luis Filpo Cabana) y CC BY 2.0 (M.Peinado); atribución en `ciudades/burgo_de_osma/LEEME.md` | **Sí**, salvo las CC BY-SA |
| MDSnE 2,5 m (IGN), del servicio `wcs-mds.idee.es` | Alto de las casas de `ciudades/santander` (`tools/ciudades/santander/alturas.json`) de `ciudades/murcia`, Catedral incluida (`tools/ciudades/murcia/catedral.py`), y de los edificios grandes de Palma y de Manacor, con la iglesia dels Dolors (`tools/ciudades/manacor/dolors.py`), y de los modelos de `tools/ciudades/algaida`, `montuiri`, `sant_joan` y `vilafranca_de_bonany`, medido con láser | CC BY 4.0: «Obra derivada de MDSnE2,5 CC-BY 4.0 scne.es» | **Sí** |
| Foto [«La cathedrale de murcie - panoramio (5)»](https://commons.wikimedia.org/wiki/File:La_cathedrale_de_murcie_-_panoramio_(5).jpg), de chisloup | Solo para mirar la forma del tambor de la Catedral de Murcia. No se ha copiado nada de ella | CC BY 3.0 | Referencia; no se distribuye |
| Wikimedia Commons (fotos de la iglesia dels Dolors, plazas, calles y torres de Manacor) | Solo se miran para comparar forma, proporciones, mobiliario y color. Lista en `tools/ciudades/manacor/LEEME.md` | CC BY-SA 4.0 / CC BY (según la foto) | Referencia; no se distribuye |
| Wikimedia Commons (fotos de los monumentos de Algaida, Randa y Cura) | Solo se miran para comparar forma, proporciones y color. Lista en `tools/ciudades/algaida/LEEME.md` | CC0, CC BY y CC BY-SA, según la foto | Referencia; no se distribuye |
| Wikimedia Commons, el Ajuntament de Montuïri, ARCA y Ultima Hora (fotos de los monumentos de Montuïri) | Solo se miran para comparar y para medir proporciones. Lista en `tools/ciudades/montuiri/LEEME.md` | CC BY, CC BY-SA o dominio público las de Commons; las demás, con derechos reservados | Referencia; no se distribuye |
| Wikimedia Commons, mallorca.com y Accés Mallorca (fotos de los monumentos de Sant Joan y Vilafranca de Bonany) | Solo se miran para comparar y para medir proporciones. Lista en `tools/ciudades/sant_joan/LEEME.md` | Licencias libres, según la foto, las de Commons; las demás, con derechos reservados | Referencia; no se distribuye |
| Foto aérea PNOA (IGN), del servicio `pnoa-ma` | Guía para situar plazas, árboles y suelos de `ciudades/algaida`, `ciudades/montuiri`, `ciudades/sant_joan` y `ciudades/vilafranca_de_bonany`. En las tres últimas, además, su color decide de qué es el suelo de cada finca y dónde hay bosque (`tools/ciudades/municipio/campos.py`). La foto no se guarda en el proyecto | CC BY 4.0: «Obra derivada de PNOA CC-BY 4.0 scne.es» | **Sí**, lo derivado; la foto, no |
| MDT05 (IGN) | Altura del suelo de `ciudades/murcia` (`relief.toml`), del servicio WCS del IGN | CC BY 4.0: «Obra derivada de MDT05 CC-BY 4.0 scne.es» | **Sí** |
| Modelos Meshy de Nico (bus, tren, taxi, marquesina, banco, farola, reloj, estatua) | Props y vehículos | Generados por Nico con Meshy, plan Pro con permiso comercial confirmado por él el 2026-12-19; no son CC0 | **Sí** |
| Aqua Paws, personaje de Nico hecho con Meshy | Un vecino más y uno de los dos del combate de aura (`assets/npcs/Aqua_Paws/`), convertido con `npcs/fabrica/mixamo.py` | Mismo plan Pro que los modelos Meshy de arriba; no es CC0. Esqueleto y animaciones de Microsoft Rocketbox (MIT) | **Sí** |
| Ropa y complementos de Nico hechos con Meshy | Los llevan algunos vecinos (`npcs/fabrica/ropa.json`), dentro de sus modelos de `assets/npcs/` | Mismo plan Pro que los modelos Meshy de arriba; no son CC0. Los que llevan marcas de verdad no están en el repositorio | **Sí** |
| Personas de npc-generator, el generador de Nico | Vecinos y policías (`assets/npcs/`), fabricados con `npcs/fabrica`; el generador y la fábrica (GPL-2.0) están en `npcs/` y el juego no los enlaza | Contienen material CC BY 2.0/3.0/4.0, Apache-2.0 y CC0: atribución obligatoria, en `assets/npcs/CREDITS.md` | **Sí** |
| [Personas 3D](https://github.com/Cdevida/personas-3D), de Cdevida: 30 personas (v2.0) | En `assets/npcs/`, en reserva, modificadas con `npcs/fabrica` (`src/personas.rs`). Qué cambia y de qué archivo sale cada una: [PERSONAS_3D.md](PERSONAS_3D.md) | CC BY 4.0: «Personas 3D, por Cdevida (https://github.com/Cdevida/personas-3D), CC BY 4.0», indicando los cambios. Partes de MakeHuman, CC0 | **Sí** |
| [Personas 3D](https://github.com/Cdevida/personas-3D), de Cdevida: 901 movimientos (v2.1) | `assets/movimientos/`, sin modificar | CC BY 4.0, con la misma cita. Lleva capturas de Microsoft Rocketbox (MIT) y de Carnegie Mellon University (uso libre): `assets/movimientos/CREDITOS.md` va siempre con ellos | **Sí** |
| Material del generador de personas (`npcs/`) | Modelos de cabeza y cuerpo, piel, iris, gafas, sombreros, telas, lugares y prendas con los que inventa a la gente | CC BY 2.0/3.0/4.0, Apache-2.0 y CC0, y modelos de Nico hechos con Meshy: atribución obligatoria, en los créditos de `npcs/README.md` y en los archivos `LICENSE-*` de sus datos | **Sí** |
| Texturas y cielo de Poly Haven | Piedra, losas, revoco, asfalto, acera y cielo de la Plaça d'Espanya (`assets/materials/polyhaven/`; lista, autores y huellas SHA-256 en su `manifiesto.json`) | CC0; no exige atribución, se registra igualmente | **Sí** |
| Cálculo de reflejos de Bevy | `crates/city_render/src/reflections.wesl`, versión modificada de `ssr.wesl` de bevy_pbr 0.20.1 | MIT o Apache-2.0 | **Sí** |
| Hojas, flores y cortezas de Poly Haven | Setos, ficus, plátanos, palmeras y tierra del jardín de la Plaça d'Espanya (`assets/vegetation/tex/`; lista, autores y huellas SHA-256 en `assets/vegetation/manifiesto-hojas.json`) | CC0; no exige atribución, se registra igualmente | **Sí** |
| Wikimedia Commons (fotos de la plaza) | Solo se miran para comparar forma, proporciones y color; no se copia ni se distribuye ninguna. Lista en [PLAZA_FASE0.md](PLAZA_FASE0.md) | CC0, CC BY y CC BY-SA, según la foto | Referencia; no se distribuye |
| Tipos de letra Noto Serif y Noto Sans | Dibujan las letras de metal del monumento (`letras_*.ktx2`) el «BUS» de la calzada (`bus_albedo.ktx2`) y los rótulos de tiendas y estaciones (`rotulo_*.ktx2`, nombres genéricos sin marcas) y los planos, horarios y carteles inventados de la parada; el archivo de la fuente no se distribuye | SIL OFL 1.1 | **Sí** |
| Tipos de letra Besley y Sofia Sans Extra Condensed | Textos y titulares de los periódicos (`assets/fonts/`), recortados al alfabeto latino; licencias en `OFL-Besley.txt` y `OFL-SofiaSans.txt` | SIL OFL 1.1 | **Sí** |
| Noticias y fotos de los periódicos de `prensa/` | Se descargan al leerlos y no se guardan | De quien las publica | No se distribuyen |
| Logotipos y caretas de los periódicos de `prensa/` | La cabecera del periódico y el quiosco | De quien hace cada uno, que los cede para usarlos y distribuirlos con el juego; no son CC0. Lista en [CREDITS.md](../CREDITS.md) | **Sí** |
| Fachadas, interiores y geometría generados | Todo lo demás | CC0 (procgen propio, `city_procgen`) | Sí |

## Atribución

- Cada parcela importada declara en su `manifest.toml` la procedencia catastral, la referencia
  de cada volumen y la licencia `CC-BY-4.0`, con la D. G. del Catastro entre los autores.
- `cargo run -p city_tools -- credits` genera en `CREDITS.md` la sección «Datos externos»
  con la atribución al Catastro, la de OpenStreetMap y la procedencia Meshy.
- La pantalla de créditos del juego deberá incluir «Datos de edificios: Dirección General
  del Catastro» cuando exista; hoy la atribución vive en `CREDITS.md` y en los manifiestos.

## Cómo se importa (y qué no se copia)

`city_tools import` descarga el WFS INSPIRE BU del bbox pedido (con caché local en
`.cache/catastro/`, el servicio no está para volcados), se queda con los volúmenes
(`BuildingPart`) con plantas sobre rasante y escribe una parcela `Imported`: solo
`manifest.toml` con polígono simplificado, plantas, uso, año, semilla y procedencia.
La geometría jugable (fachada, LODs, colisión, interior, DAG) la genera `city_procgen`,
igual que en una parcela procedural. No se importa geometría de ningún mapa web.

Servicio usado: `https://ovc.catastro.meh.es/INSPIRE/wfsBU.aspx` (WFS 2.0, `bu:Building` y
`bu:BuildingPart`, EPSG:4326). Las plantas vienen en `BuildingPart`; en `Building` el campo
`numberOfFloorsAboveGround` viene sin poblar.

## Pendientes

- [x] Confirmar la licencia Meshy (Nico): plan Pro con permiso comercial, confirmado el 2026-12-19; modelos en `assets/meshy/`.
- [ ] Pantalla de créditos en el juego con la atribución al Catastro.

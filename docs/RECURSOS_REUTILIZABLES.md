# Recursos reutilizables gratuitos (consulta 2026-12-18)

## Índice
1. Regla de licencias del proyecto
2. Personajes y animación
3. Generadores de edificios (Blender)
4. Librerías de assets
5. Crates de Bevy 0.20
6. Plugins de Claude Code
7. Decisiones pendientes

## 1. Regla de licencias del proyecto
- **Assets en el repositorio:** CC0-1.0 o CC-BY-4.0 (README). Los archivos originales tienen que poder redistribuirse.
- **Código enlazado en el juego:** compatible con `MIT OR Apache-2.0`, es decir, sin GPL.
- **Herramientas externas** (complementos de Blender): pueden ser GPL. La geometría que generan es propiedad del usuario según la FAQ de blender.org: «The output of Blender, in the form of .blend files, is considered program output, and the sole copyright of the user».

## 2. Personajes y animación
| Recurso | Licencia | ¿Al repositorio? | Contenido |
| :--- | :--- | :--- | :--- |
| Adobe Mixamo | Propietaria; uso gratuito en juegos | **No**: prohíbe distribuir los archivos originales de personajes y animaciones | Personajes y animaciones |
| Quaternius Universal Base Characters | CC0-1.0 | Sí | 6 cuerpos base con rig humanoide, unos 13.000 triángulos; la parte gratuita es parcial |
| Quaternius Universal Animation Library | CC0-1.0 | Sí | Más de 120 animaciones; la parte gratuita es parcial |
| Mesh2Motion (assets) | CC0-1.0 (archivo LICENSE); aplicación MIT | Sí | Rigs, animaciones y mocap; alternativa abierta a Mixamo |
| Kenney Animated Characters | CC0-1.0 | Sí | 10 personajes de estilo low-poly |
| MakeHuman / MPFB2 | Assets base CC0; código GPL/AGPL | Sí (solo los assets base) | Generador paramétrico de humanos en Blender |
| CMU Motion Capture | Uso libre, reventa prohibida | Pendiente de decidir (no es CC0 ni CC-BY) | Miles de capturas de movimiento |
| Rokoko Studio Live (retargeting) | LGPL-3.0 | Es una herramienta, no va al repositorio | Retargeting en Blender |
| Expy-Kit (retargeting) | GPL | Es una herramienta, no va al repositorio | Conversión y retargeting de rigs |

## 3. Generadores de edificios (Blender)
| Herramienta | Licencia | Blender 5.3 | Interiores | Un objeto por elemento |
| :--- | :--- | :--- | :--- | :--- |
| Bonsai (IfcOpenShell, BIM) | GPL-3.0-or-later | Sí (mínimo 5.1.0) | Sí: espacios IfcSpace | **Sí**: muro, losa, pilar, puerta, ventana, escalera |
| Building Tools (ranjian0) | MIT | No declarado (pide 3.3 / 4.0) | No | No (una sola malla) |
| Archimesh | GPL-2.0-or-later | Sí (mínimo 4.2) | Habitaciones | Puertas y ventanas sí |
| wojtryb/Procedural-Building-Generator | MIT | No (Blender 2.82; habría que portarlo) | Sí: distribución de habitaciones | Sin verificar |
| Blosm / BlenderGIS / OSM2World | GPL / GPL / MIT | — | No | — · los datos de OSM son **ODbL**, que no es CC0 ni CC-BY |
| Buildify | Sin SPDX; gratuito | Sin verificar (2022, Blender 3.2) | No | No |
| Archipack (gratuito) / SceneCity | GPL / propietaria | No / de pago | — | — |

## 4. Librerías de assets
| Fuente | Licencia | ¿Al repositorio? | Uso |
| :--- | :--- | :--- | :--- |
| Poly Haven | CC0 | Sí (descarga manual o API oficial; los ToS prohíben el scraping) | HDRI, texturas, modelos |
| ambientCG | CC0 | Sí | Materiales PBR |
| Kenney | CC0 | Sí | City Kit, Car Kit (low-poly) |
| Quaternius | CC0 **o** QAL, según el kit | Solo los kits CC0. La QAL prohíbe redistribuir los assets como tales | Vehículos, props |
| Sketchfab | Por modelo | Solo CC0 o CC-BY-4.0 | Modelos sueltos |
| Freesound | Por sonido | Solo CC0 o CC-BY. Prohibidos CC-BY-NC y Sampling+ | Audio urbano |
| Sonniss GDC Bundle | Licencia propia | **No**: prohíbe distribuir los sonidos como tales | — |
| Blender Studio | CC-BY-4.0 «unless otherwise noted» | Sí, comprobando cada asset | Personajes, rigs, materiales |
| OpenGameArt | Mezcla | Solo CC0 / CC-BY. Excluidos GPL y CC-BY-SA | Variado |
| ShareTextures | «CC0» con restricciones | **No recomendado** | — |
| Smithsonian Open Access | CC0 solo en los marcados | Sí, los marcados | Objetos de museo |

## 5. Crates de Bevy 0.20 (crates.io, 2026-12-18)
Todos tienen licencia `MIT OR Apache-2.0`, salvo bevy_egui (MIT).

| Crate | Versión | Aporta |
| :--- | :--- | :--- |
| bevy_skein | 0.7.0 | Componentes de Bevy definidos en Blender (glTF extras) |
| bevy-inspector-egui / bevy_egui | 0.38.0 / 0.43.2 | Inspector y herramientas de depuración |
| bevy_enhanced_input / leafwing-input-manager | 0.27.2 / 0.22.0 | Entrada por acciones |
| bevy_hanabi | 0.20.0 | Partículas en GPU |
| bevy_seedling / bevy_kira_audio | 0.9.0 / 0.27.1 | Audio espacial |
| bevy_mod_outline | 0.14.0 | Contorno de objetos interactivos |
| bevy_asset_loader / bevy_common_assets | 0.28.1 / 0.18.0 | Carga de assets |
| bevy_framepace | 0.23.1 | Limitador de FPS |
| bevy_panorbit_camera | 0.36.0 | Cámara de depuración |
| vleue_navigator / bevy_rerecast / bevy_landmass | 0.17.0 / 0.6.1 / 0.13.0 | NavMesh (candidatos de la Fase 1) |
| big_space | 0.14.0-rc.0 | Origen flotante (solo versión RC para 0.20) |

Sin soporte para Bevy 0.20: blenvy, bevy_gltf_components, iyes_perf_ui, bevy_atmosphere, bevy_third_person_camera, bevy_dolly, oxidized_navigation. Tampoco existe ningún crate de vehículos para Avian 0.8, así que el vehículo será desarrollo propio (documento 02 §4).

## 6. Plugins de Claude Code (catálogo oficial, 316 plugins)
No hay ningún plugin específico de Bevy, Rust para juegos ni Blender. Instalado: `rust-analyzer-lsp`.

| Plugin | Aporta |
| :--- | :--- |
| context7 | Consulta documentación actualizada de librerías (servicio externo de Upstash) |
| sonatype-guide | Análisis de vulnerabilidades de dependencias |
| security-guidance | Revisión de seguridad del código generado |
| github | MCP oficial de GitHub (`gh` ya cubre el uso actual) |

## 7. Decisiones aprobadas (usuario, 2026-12-18)
| # | Decisión |
| :--- | :--- |
| 7.1 | Mixamo descartado para el repositorio. |
| 7.2 | Personajes: Quaternius (parte gratuita, CC0) + Mesh2Motion (CC0) + MPFB2 (assets base CC0). |
| 7.3 | Bonsai (BIM) solo como prueba sobre el edificio piloto: medir la conversión al contrato `.glb` (documento 04 §5) y los triángulos antes de adoptarlo. |
| 7.4 | Excluida la geometría derivada de OpenStreetMap (ODbL). **Cambiada el 2026-12-28**: se admite en ciudades publicadas enteras como `ODbL-1.0` ([FUENTES_Y_LICENCIAS.md](FUENTES_Y_LICENCIAS.md)). |
| 7.5 | Licencias de assets admitidas: solo CC0-1.0 y CC-BY-4.0 (README). |
| 7.6 | No se instala `context7`: se verifica en crates.io y docs.rs. |

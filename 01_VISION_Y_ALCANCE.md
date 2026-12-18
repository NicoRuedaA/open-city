# 01. Visión y Alcance Técnico

## 1. Objetivo del Producto
Juego de mundo abierto urbano de estilo sandbox (*Open City*) en el que **todo edificio es transitable en su interior y destruible estructuralmente**.

## 2. Pilares Fundamentales
1. **Realismo visual y sistémico:** Iluminación PBR coherente, proporciones arquitectónicas reales (`1 unidad = 1 metro`), físicas creíbles de vehículos y tráfico, y colapso estructural según el modelo de apoyos de la sección 4.
2. **Interiores visitables sin tiempos de carga:** Transición fluida desde la calle hacia cualquier edificio mediante streaming por chunks y oclusión interior en dos etapas (volúmenes AABB por habitación/planta en la Etapa 1 y recorte geométrico fino por portales en la Etapa 2). El criterio medible (60 FPS en la plataforma de referencia: RTX 3060, 6 núcleos, 16 GB, 1080p) se fija en el documento 06 §6.1.
3. **Destrucción con rendimiento controlado:** No se simulan millones de partículas en tiempo real. Se combina un grafo dirigido acíclico (DAG) de apoyos con estados de daño, desactivación sincronizada de colisionadores, presupuesto de colapsos por *tick* y fragmentos que entran en reposo (`sleep`).
4. **Cobertura universal:** Los edificios manuales y los procedurales cumplen el mismo contrato de datos, de modo que todos son visitables y destruibles.
5. **Arquitectura abierta a múltiples perfiles:**
   - Programadores Rust (ECS, física, red, render).
   - Artistas 3D (Blender -> glTF 2.0).
   - Diseñadores de niveles y misiones (archivos declarativos TOML).
   - Contribuidores de QA, documentación y validación.

## 3. Decisiones de Diseño Clave (Por qué Rust + Bevy)
- **ECS nativo y paralelizable:** Adecuado para simular peatones, vehículos, estados de parcelas y deltas de destrucción de forma simultánea.
- **Control de memoria y datos:** Permite estructuras *Data-Oriented* (SoA) y persistencia por eventos (`Event Sourcing`).
- **Ecosistema open source:** Sin dependencias de licencias propietarias ni motores cerrados.
- **Compromiso técnico asumido:** Bevy no incluye sistemas equivalentes a Nanite/Lumen. El proyecto lo compensa con **3 niveles de LOD (`LOD0`/`LOD1`/`LOD2`)**, **Interior Mapping** para distancias lejanas, **oclusión progresiva por habitaciones y portales** y **validación automática en CI**.

## 4. Límites del Modelo de Destrucción
- La integridad se modela como **grafo dirigido acíclico de apoyos verticales**. El arriostramiento lateral entre muros (contactos horizontales que forman ciclos) **no está modelado** en esta versión.
- Es un **modelo topológico** (qué nodo apoya en cuál). No calcula cargas, esfuerzos ni redistribución, y no equivale a un cálculo estructural (UNE-EN 1990 y siguientes).
- La destrucción opera sobre los nodos estructurales definidos en cada parcela; no existe fractura arbitraria de geometría.
- Los límites numéricos (triángulos, tamaños de archivo, rendimiento objetivo) se definen en `crates/city_tools/budgets.toml` y en el documento 06.

## 5. Límites del Modelo Urbano
- Ciudad en rejilla ortogonal de módulos de 16 m con viales de 16 m (documento 03 §1).
- Terreno: rejilla de cotas por distrito. En las fases 1 y 2 todas las cotas valen `0.0` (terreno plano); el modelo de datos admite pendientes desde el inicio (documento 03 §1.4).

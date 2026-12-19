# Peatones Rocketbox (Microsoft, MIT)

Avatares realistas de la biblioteca **Microsoft Rocketbox**
(<https://github.com/microsoft/Microsoft-Rocketbox>), licencia MIT
(Copyright © 2020 Microsoft; texto íntegro en
[LICENSE-ROCKETBOX.md](LICENSE-ROCKETBOX.md), procedencia de la conversión
glTF usada en [CREDITS.md](CREDITS.md)). Fase 1: 12 identidades caminando
en la Plaça d'Espanya (10 adultos + `Police_Male_05/06`), conviviendo con
los peatones MakeHuman del distrito 0 hasta el OK de Nico a las capturas.
`Police_Female_01` no entra: trae ametralladora, escopeta y casco (y 30 MB de texturas). De los 115, las profesiones con equipo superan el presupuesto de textura por identidad y `Military_Male_01/03` el de triángulos LOD0: la selección residente definitiva queda para la fase 2.

## Archivos por identidad

- `<Id>/lod0.glb` (7,1–9,2k triángulos), `lod1.glb` (~45 %), `lod2.glb`
  (~16 %): GLB limpio para Bevy 0.20, sin extensiones requeridas, con los
  clips compartidos `walk`, `idle_breathe` y `stroll` reasignados al
  esqueleto por nombre de hueso.
- `<Id>/tex/*.ktx2`: mapas de color/normal/roughness (y alfa de pelo) a
  1024² en KTX2/BC7 con supercompresión zstd, compartidos por los tres
  LOD. Residente GPU ≈ 9,8 MB por identidad; máximo 24 identidades
  residentes (≈ 216 MB a 7 mapas).
- `manifiesto.json`: hashes de la fuente, presupuestos y métricas por
  identidad (triángulos por LOD, bytes de textura en disco y GPU).

## Regenerar

```sh
cargo run -p city_tools -- rocketbox            # las 12 de la plaza
cargo run -p city_tools -- rocketbox --all      # los 115 a .cache/ (no al repo)
cargo run -p city_tools -- validate             # comprobación 8: presupuestos y GLB limpio
```

La fuente es la conversión glTF nivel «mid» (115 avatares) más las
animaciones compartidas: `mid.zip`/`anim.zip` verificados por SHA-256
fijado en `crates/city_tools/src/rocketbox.rs`. Sin fuente local se puede
descargar con `--mid-url/--anim-url` (el hash debe coincidir). El pipeline
(`tools/rocketbox/import.mjs`: gltf-transform + meshoptimizer + sharp, y
`toktx`/`ktx` de KTX-Software 4.4.2) descomprime meshopt, des-cuantiza a
f32, retira los morphs faciales sparse que Bevy rechaza (la multitud va
sin expresión facial; héroes en fase posterior), pasa el pelo de BLEND a
MASK y convierte WebP → UASTC → BC7 en KTX2.

## En el juego

`crates/city_app/src/rocketbox.rs`: anillo peatonal del monumento, clip
`walk` a la velocidad real de cada esqueleto (female 1,214 m/s, male
1,012 m/s) con tinte leve y escala de huesos por instancia, LOD por
distancia a cámara (LOD0 < 18 m, LOD1 < 45 m). `OC_ROCKETBOX=0` lo apaga;
`OC_ROCKETBOX_BENCH=40|100` mide la multitud en la plaza a 1080p.

# Marcador

Dibujos de `assets/ui`, todos propios. Las armas salen de los modelos CC0 de `assets/quaternius`.

```sh
# Mapa: medir la ciudad con el juego y pintarla (repetir si cambian calles o edificios).
OC_PRUEBA=mapa OC_HIDE_HUD=1 OC_MUTE=1 ./target/release/open-city
uv run --with numpy --with pillow --with scipy python tools/ui/mapa.py logs/mapa.bin ciudades/palma/mapa.png

# Cifras, iconos y armas.
mkdir -p /tmp/armas && blender -b --python tools/ui/armas.py -- assets/quaternius /tmp/armas
uv run --with numpy --with pillow --with scipy python tools/ui/dibuja.py /tmp/armas assets/ui
```

La letra de los GTA (Pricedown) no se usa: su licencia gratuita no permite meterla en un juego.

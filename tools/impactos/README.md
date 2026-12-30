# Marcas de bala

`genera.py` dibuja por fórmula (nada descargado) las dos láminas de
`assets/materials/impactos/`: color y relieve. Una fila por superficie —piedra,
asfalto, metal, madera, cristal, tierra y tela— y cuatro variantes por fila.

```sh
uv run --with numpy --with pillow --with scipy python tools/impactos/genera.py assets/materials/impactos
```

Con `--png` deja también los PNG, para verlas. Necesita KTX-Software, igual que
`npcs/fabrica` (`OC_KTX_BIN`).

El juego elige la fila en `gameplay/protagonista/src/bullet_marks.rs` y amolda el
dibujo a la pieza en `crates/city_render/src/decal.rs`. Para verlo todo de una
vez: `OC_PRUEBA=impactos`, que deja las fotos en `logs/`.

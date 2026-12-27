## Índice
1. Descripción
2. Tipo de cambio
3. Comprobaciones automáticas
4. Revisión humana de contenido (parcelas y assets)
5. Cambios de contrato

## 1. Descripción
<!-- Qué cambia y por qué. Enlace al Issue o a la reserva de parcela (p. ej. d0_0_m01_01). -->

## 2. Tipo de cambio
- [ ] Código
- [ ] Ciudad (`ciudades/<ciudad>/`, docs/CIUDADES.md)
- [ ] Parcela / assets
- [ ] Documentación
- [ ] Cambio de contrato (requiere RFC; ver punto 5)

## 3. Comprobaciones automáticas
- [ ] `cargo test --workspace` pasa en local.
- [ ] `cargo run -p city_tools -- validate` termina sin errores (documento 05 §2).
- [ ] Cada commit lleva la firma `Signed-off-by` (*Developer Certificate of Origin* 1.1, `git commit -s`; documento 05 §6).

## 4. Revisión humana de contenido (parcelas y assets)
El CI solo valida los campos declarados en `manifest.toml`. Esta lista la revisa un mantenedor (documento 05 §2, «Alcance de la verificación de licencias»).
- [ ] La licencia declarada es `CC0-1.0` o `CC-BY-4.0`, y coincide con la de la fuente.
- [ ] La procedencia identifica el origen de cada modelo, textura y sonido (URL o «original»).
- [ ] El contenido no reproduce marcas, logotipos, edificios protegidos por derechos ni elementos de juegos comerciales.
- [ ] Ningún archivo procede de servicios cuyos términos prohíben redistribuir el archivo original (p. ej. Mixamo; docs/RECURSOS_REUTILIZABLES.md).
- [ ] `CREDITS.md` regenerado con `cargo run -p city_tools -- credits` si cambian autores o licencias.

## 5. Cambios de contrato
Formatos de los documentos 03 y 04 (estructuras serializadas, nomenclatura glTF, `ParcelId`, `structural_hash`): requieren un RFC aprobado en `docs/rfcs/` (documento 05 §6).
- [ ] No aplica.
- [ ] RFC: `docs/rfcs/NNNN-titulo.md` (aprobado el AAAA-MM-DD).

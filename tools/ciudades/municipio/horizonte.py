"""Lo que rodea el municipio y se ve desde él: la costa y las montañas de la isla o la comarca, cada 256 m.

    python -I horizonte.py CIUDAD CARPETA_DATOS CIUDAD_DESTINO

Baja de una vez las alturas del IGN de 200 m del recuadro `horizon` de `datos.toml` y escribe `territorio/horizonte.zst`,
con el mismo formato que `lejos.zst`. Sin `horizon` no hace nada. De qué es el suelo ahí no sale de ningún dato: se elige
por la altura y la cuesta, que con la calima de esas distancias es lo único que se distingue.
"""
import sys
from pathlib import Path

import numpy as np
import tifffile
import zstandard
from pyproj import Transformer
from scipy.ndimage import map_coordinates

sys.path.insert(0, str(Path(__file__).parent))
import descarga  # noqa: E402
import marco  # noqa: E402
import superficies as sup  # noqa: E402
import tesela  # noqa: E402

PASO = 256
# El fondo del mar, bajo el agua: la orilla queda como un corte limpio.
FONDO = -6.0


def main():
    caja = marco.DATOS.get("horizon")
    if not caja:
        return
    datos, destino = Path(sys.argv[2]), Path(sys.argv[3]) / "territorio"
    lon0, lat0, lon1, lat1 = caja
    fichero = datos / "horizonte.tif"
    if not fichero.exists():
        q = f"&subset=Lat({lat0},{lat1})&subset=Long({lon0},{lon1})"
        descarga.guarda(fichero, f"https://servicios.idee.es/wcs-inspire/mdt?{descarga.WCS}&coverageId=Elevacion4258_200{q}")
    with tifffile.TiffFile(fichero) as t:
        a = t.pages[0].asarray().astype(np.float32)
        ex, ey, _ = t.pages[0].tags["ModelPixelScaleTag"].value
        oeste, norte = t.pages[0].tags["ModelTiepointTag"].value[3:5]
    # Una rejilla que cae en las esquinas de las teselas, para que case con el relieve del municipio.
    borde = np.linspace(0, 1, 9)
    lon = np.concatenate([lon0 + (lon1 - lon0) * borde, lon0 + (lon1 - lon0) * borde, np.full(9, lon0), np.full(9, lon1)])
    lat = np.concatenate([np.full(9, lat0), np.full(9, lat1), lat0 + (lat1 - lat0) * borde, lat0 + (lat1 - lat0) * borde])
    p = marco.recto(np.stack(Transformer.from_crs(4326, marco.EPSG, always_xy=True).transform(lon, lat), -1))
    (x0, z0), (x1, z1) = np.floor(p.min(0) / PASO).astype(int) * PASO, np.ceil(p.max(0) / PASO).astype(int) * PASO
    x, z = np.arange(x0, x1 + 1, PASO), np.arange(z0, z1 + 1, PASO)
    real = marco.al_real(np.stack(np.meshgrid(x, z), -1).astype(float))
    glon, glat = Transformer.from_crs(marco.EPSG, 4326, always_xy=True).transform(real[..., 0], real[..., 1])
    h = map_coordinates(a, [(norte - glat) / ey - 0.5, (glon - oeste) / ex - 0.5], order=1, mode="constant", cval=0.0)
    mar = h < 0.5
    h = np.where(mar, FONDO, h)
    gz, gx = np.gradient(np.where(mar, 0.0, h), PASO)
    cuesta = np.hypot(gx, gz)
    clase = np.where(cuesta > 0.55, sup.ROCA, np.where((cuesta > 0.16) | (h > 420), sup.BOSQUE, sup.LABRADO)).astype(np.uint8)
    if marco.CAMPOS:
        # La labor de fuera, a manchas como la de dentro.
        otros = np.random.default_rng(7).choice([sup.LABRADO, sup.LABRADO, sup.RASTROJO, sup.RASTROJO, sup.TIERRA_CLARA], clase.shape).astype(np.uint8)
        clase = np.where(clase == sup.LABRADO, otros, clase)
    clase[mar] = sup.AGUA
    (destino / "horizonte.zst").write_bytes(zstandard.ZstdCompressor(level=17).compress(tesela.rejilla(x[0], z[0], PASO, h, clase)))
    print(f"horizonte: {len(x)} x {len(z)} puntos, de tierra {int((~mar).sum())}, cumbre de {h.max():.0f} m")


if __name__ == "__main__":
    main()

"""Baja los datos oficiales de un municipio: Catastro (edificios, parcelas y direcciones) e IGN (calles, trenes,
usos del suelo, costa, aeropuerto, puerto, alturas y vegetación). No baja nada que ya esté en la carpeta.

    python -I descarga.py CIUDAD CARPETA

Fuentes y condiciones: LEEME.md. La foto aérea del IGN solo se baja si la ciudad pide `field_colours`, y solo para
medir de qué color es cada finca: ninguna foto entra en el juego.
"""
import json
import sys
import time
import urllib.parse
import urllib.request
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from pyproj import Transformer

sys.path.insert(0, str(Path(__file__).parent))
import marco  # noqa: E402

AGENTE = {"User-Agent": "Mozilla/5.0 (compatible; descarga-datos-abiertos)"}
CATASTRO = "https://www.catastro.hacienda.gob.es/INSPIRE"
CODIGO = marco.DATOS["cadastre"]
ZIPS = {
    clase: f"{CATASTRO}/{serie}/{CODIGO[:2]}/{urllib.parse.quote(CODIGO + '-' + marco.DATOS['cadastre_name'])}/A.ES.SDGC.{clase}.{CODIGO}.zip"
    for clase, serie in (("BU", "Buildings"), ("CP", "CadastralParcels"), ("AD", "Addresses"))
}
API = "https://api-features.idee.es/collections"
ADMIN = "https://api-features.ign.es/collections"
CAJAS = marco.ZONAS
WCS = "service=WCS&version=2.0.1&request=GetCoverage&format=image/tiff"
HUSO30 = Transformer.from_crs(4326, 25830, always_xy=True)
CAPAS = [
    "roadlink", "railwaylink", "railwaystationarea", "landcoverunit", "landwaterboundary",
    "shorelineconstruction", "standingwater", "watercourselink", "watercourse", "runwayarea", "taxiwayarea", "apronarea",
    "aerodromearea", "portarea", "crossing", "wetland", "roadservicearea",
]


def pide(url, intentos=6, espera=180):
    for i in range(intentos):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=AGENTE), timeout=espera) as r:
                return r.read()
        except Exception as e:  # el servicio del IGN corta a ratos
            fallo = e
            time.sleep(4 * (i + 1))
    raise SystemExit(f"no se pudo bajar {url}: {fallo}")


def zips(dest):
    for clave, url in ZIPS.items():
        carpeta = dest / Path(url).stem
        if carpeta.is_dir() and any(carpeta.iterdir()):
            continue
        carpeta.mkdir(parents=True, exist_ok=True)
        fichero = dest / Path(url).name
        if not fichero.exists():
            fichero.write_bytes(pide(url, espera=900))
        with zipfile.ZipFile(fichero) as z:
            z.extractall(carpeta)
        print(clave, "listo", flush=True)


def cuadros(caja, paso):
    lon0, lat0, lon1, lat1 = caja
    for i in range(round((lon1 - lon0) / paso)):
        for j in range(round((lat1 - lat0) / paso)):
            a, b = round(lon0 + i * paso, 4), round(lat0 + j * paso, 4)
            yield i, j, (a, b, round(a + paso, 4), round(b + paso, 4))


PAGINA = 1000


def cuadro(nombre, c):
    """Lo que hay de una capa en un cuadro, y cuánto se queda sin bajar."""
    salida, inicio = {}, 0
    while True:
        q = urllib.parse.urlencode({"f": "json", "bbox": ",".join(map(str, c)), "limit": PAGINA, "offset": inicio})
        d = json.loads(pide(f"{API}/{nombre}/items?{q}", espera=60))
        antes = len(salida)
        salida.update((f["id"], f) for f in d["features"])
        inicio += len(d["features"])
        if len(d["features"]) < PAGINA or inicio >= (d.get("numberMatched") or 0):
            return salida, 0
        if len(salida) == antes:  # repite la misma página
            return salida, (d.get("numberMatched") or 0) - inicio


def capa(dest, hilos, nombre, zona, caja):
    """Una capa entera, por cuadros de 0,03 grados: con cajas grandes el servicio falla."""
    fichero = dest / f"{nombre}_{zona}.geojson"
    if fichero.exists():
        return
    salida, falta = {}, 0
    # La cobertura del suelo va parcela a parcela: cuadros más pequeños.
    trozos = [c for _, _, c in cuadros(caja, 0.01 if nombre == "landcoverunit" else 0.03)]
    for d, sobra in hilos.map(lambda c: cuadro(nombre, c), trozos):
        salida.update(d)
        falta += sobra
    fichero.write_text(json.dumps({"type": "FeatureCollection", "features": list(salida.values())}))
    print(nombre, zona, len(salida), f"(sin bajar: {falta})" if falta else "", flush=True)


def limite(dest):
    """Término municipal: lo da el servicio de unidades administrativas del IGN."""
    fichero = dest / "termino.geojson"
    if fichero.exists():
        return
    q = urllib.parse.urlencode({"f": "json", "nationalcode": marco.DATOS["national_code"], "limit": 5})
    d = json.loads(pide(f"{ADMIN}/administrativeunit/items?{q}"))
    fichero.write_text(json.dumps(d))
    print("término", len(d["features"]), flush=True)


def raster(carpeta, zona, i, j, c):
    """Un trozo de alturas (MDT de 2 m) y otros dos de altura de vegetación y de edificios (2,5 m), con los
    bordes pisándose."""
    m = 0.0002
    a, b, a1, b1 = c[0] - m, c[1] - m, c[2] + m, c[3] + m
    f = carpeta / f"mdt_{zona}_{i:02}_{j:02}.tif"
    if not f.exists():
        q = f"&subset=Lat({b:.4f},{b1:.4f})&subset=Long({a:.4f},{a1:.4f})"
        guarda(f, f"https://servicios.idee.es/wcs-inspire/mdt?{WCS}&coverageId=Elevacion4258_2{q}")
    for clase, capa_ in (("veg", "mdsn_v025"), ("edi", "mdsn_e025")):
        f = carpeta / f"{clase}_{zona}_{i:02}_{j:02}.tif"
        if not f.exists():
            xs, ys = HUSO30.transform([a, a1, a, a1], [b, b, b1, b1])
            q = f"&subset=x({min(xs):.1f},{max(xs):.1f})&subset=y({min(ys):.1f},{max(ys):.1f})"
            guarda(f, f"https://wcs-mds.idee.es/mds?{WCS}&coverageId={capa_}{q}")


def guarda(fichero, url):
    datos = pide(url)
    if datos[:2] not in (b"II", b"MM"):
        print("no es una imagen:", fichero.name, datos[:300], flush=True)
        return
    parcial = fichero.with_suffix(".parte")
    parcial.write_bytes(datos)
    parcial.rename(fichero)


def rasters(dest, hilos):
    carpeta = dest / "raster"
    carpeta.mkdir(exist_ok=True)
    trabajos = [(carpeta, zona, i, j, c) for zona, caja in CAJAS.items() for i, j, c in cuadros(caja, 0.02)]
    list(hilos.map(lambda t: raster(*t), trabajos))
    print("alturas, vegetación y edificios:", len(list(carpeta.glob("*.tif"))), "de", 3 * len(trabajos), flush=True)


FOTO_M, FOTO_PX = 4096, 2048


def foto(dest, hilos):
    """La foto aérea del IGN (PNOA), a 2 m por punto y en cuadros de 4 km alineados con las coordenadas oficiales."""
    carpeta = dest / "foto"
    carpeta.mkdir(exist_ok=True)
    x0, z0, x1, z1 = (v * 256.0 for v in marco.TESELAS)
    borde = np.linspace(0, 1, 33)[:, None]
    esquinas = np.array([[x0, z0], [x1, z0], [x1, z1], [x0, z1], [x0, z0]])
    real = marco.al_real(np.concatenate([a + (b - a) * borde for a, b in zip(esquinas[:-1], esquinas[1:])]))
    (e0, n0), (e1, n1) = np.floor(real.min(0) / FOTO_M).astype(int), np.floor(real.max(0) / FOTO_M).astype(int)

    def cuadro_(c):
        e, n = c[0] * FOTO_M, c[1] * FOTO_M
        f = carpeta / f"{e}_{n}.jpg"
        if f.exists():
            return
        q = urllib.parse.urlencode({
            "SERVICE": "WMS", "VERSION": "1.3.0", "REQUEST": "GetMap", "LAYERS": "OI.OrthoimageCoverage", "STYLES": "", "CRS": f"EPSG:{marco.EPSG}",
            "BBOX": f"{e},{n},{e + FOTO_M},{n + FOTO_M}", "WIDTH": FOTO_PX, "HEIGHT": FOTO_PX, "FORMAT": "image/jpeg",
        })
        datos = pide(f"https://www.ign.es/wms-inspire/pnoa-ma?{q}")
        if datos[:2] != b"\xff\xd8":
            raise SystemExit(f"no es una foto: {datos[:300]}")
        f.write_bytes(datos)

    todos = [(i, j) for i in range(e0, e1 + 1) for j in range(n0, n1 + 1)]
    list(hilos.map(cuadro_, todos))
    print("foto aérea:", len(todos), "cuadros", flush=True)


def main():
    dest = Path(sys.argv[2])
    dest.mkdir(parents=True, exist_ok=True)
    zips(dest)
    limite(dest)
    with ThreadPoolExecutor(4) as hilos:
        for zona, caja in CAJAS.items():
            for nombre in CAPAS:
                capa(dest, hilos, nombre, zona, caja)
        rasters(dest, hilos)
        if marco.CAMPOS:
            foto(dest, hilos)


if __name__ == "__main__":
    main()

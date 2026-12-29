"""Baja los datos oficiales de Palma: Catastro (edificios, parcelas y direcciones) e IGN (calles, trenes,
usos del suelo, costa, aeropuerto, puerto, alturas y vegetación). No baja nada que ya esté en la carpeta.

    python -I descarga.py CARPETA

Fuentes y condiciones: LEEME.md. No se descarga ninguna foto.
"""
import json
import sys
import time
import urllib.parse
import urllib.request
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from pyproj import Transformer

AGENTE = {"User-Agent": "Mozilla/5.0 (compatible; descarga-datos-abiertos)"}
CATASTRO = "https://www.catastro.hacienda.gob.es/INSPIRE"
ZIPS = {
    "BU": f"{CATASTRO}/Buildings/07/07040-PALMA/A.ES.SDGC.BU.07040.zip",
    "CP": f"{CATASTRO}/CadastralParcels/07/07040-PALMA/A.ES.SDGC.CP.07040.zip",
    "AD": f"{CATASTRO}/Addresses/07/07040-PALMA/A.ES.SDGC.AD.07040.zip",
}
API = "https://api-features.idee.es/collections"
ADMIN = "https://api-features.ign.es/collections"
# lon y lat de la isla que ocupa el término, y de Cabrera.
CAJAS = {"palma": (2.50, 39.44, 2.89, 39.70), "cabrera": (2.89, 39.10, 3.00, 39.23)}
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


def capa(dest, nombre, zona, caja):
    """Una capa entera, por cuadros de 0,03 grados: con cajas grandes el servicio falla."""
    fichero = dest / f"{nombre}_{zona}.geojson"
    if fichero.exists():
        return
    salida, falta = {}, 0
    # La cobertura del suelo va parcela a parcela: cuadros más pequeños.
    for _, _, c in cuadros(caja, 0.01 if nombre == "landcoverunit" else 0.03):
        inicio = 0
        while True:
            q = urllib.parse.urlencode({"f": "json", "bbox": ",".join(map(str, c)), "limit": PAGINA, "offset": inicio})
            d = json.loads(pide(f"{API}/{nombre}/items?{q}"))
            antes = len(salida)
            salida.update((f["id"], f) for f in d["features"])
            inicio += len(d["features"])
            if len(d["features"]) < PAGINA or inicio >= (d.get("numberMatched") or 0):
                break
            if len(salida) == antes:  # repite la misma página
                falta += (d.get("numberMatched") or 0) - inicio
                break
    fichero.write_text(json.dumps({"type": "FeatureCollection", "features": list(salida.values())}))
    print(nombre, zona, len(salida), f"(sin bajar: {falta})" if falta else "", flush=True)


def limite(dest):
    """Término municipal: lo da el servicio de unidades administrativas del IGN."""
    fichero = dest / "termino.geojson"
    if fichero.exists():
        return
    q = urllib.parse.urlencode({"f": "json", "nationalcode": "34040707040", "limit": 5})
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


def main():
    dest = Path(sys.argv[1])
    dest.mkdir(parents=True, exist_ok=True)
    zips(dest)
    limite(dest)
    with ThreadPoolExecutor(4) as hilos:
        list(hilos.map(lambda t: capa(dest, *t), [(n, z, c) for z, c in CAJAS.items() for n in CAPAS]))
        rasters(dest, hilos)


if __name__ == "__main__":
    main()

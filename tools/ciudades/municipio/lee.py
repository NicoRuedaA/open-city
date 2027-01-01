"""Lee los GML del Catastro y las capas del IGN y los deja, ya en coordenadas del juego, en un fichero
de trabajo rápido de abrir.

    python -I lee.py CIUDAD CARPETA_DATOS SALIDA.pickle
"""
import json
import pickle
import sys
from pathlib import Path

import numpy as np
import shapely
from lxml import etree
from pyproj import Transformer

sys.path.insert(0, str(Path(__file__).parent))
import marco  # noqa: E402

UTM = Transformer.from_crs(4326, marco.EPSG, always_xy=True)


CODIGO = marco.DATOS["cadastre"]


def sufijo(e):
    return etree.QName(e).localname


def objetos(fichero, *nombres):
    """Cada objeto del fichero, sin cargarlo entero."""
    for _, e in etree.iterparse(str(fichero), events=("end",), resolve_entities=False, no_network=True, huge_tree=True):
        if isinstance(e.tag, str) and sufijo(e) in nombres and sufijo(e.getparent()) in ("featureMember", "member"):
            yield e
            padre = e.getparent()
            e.clear()
            while padre.getprevious() is not None:
                del padre.getparent()[0]


def primero(e, nombre):
    for x in e.iter("{*}" + nombre):
        if x.text and x.text.strip():
            return x.text.strip()
    return None


def anillo(e):
    pos = next(e.iter("{*}posList"), None)
    v = np.array(pos.text.split(), float).reshape(-1, 2)
    return marco.al_juego(v)


def poligono(e):
    """Los trozos (con sus patios) de la geometría de un objeto, en una sola pieza."""
    trozos = []
    for cara in list(e.iter("{*}PolygonPatch")) + list(e.iter("{*}Polygon")):
        fuera = next(cara.iter("{*}exterior"), None)
        if fuera is None:
            continue
        a = anillo(fuera)
        if len(a) < 4:
            continue
        p = shapely.Polygon(a, [r for r in (anillo(i) for i in cara.iter("{*}interior")) if len(r) >= 4])
        trozos.append(p if p.is_valid else shapely.make_valid(p))
    return shapely.union_all(trozos) if trozos else None


def catastro(datos):
    bu = datos / f"A.ES.SDGC.BU.{CODIGO}"
    casas = {}
    for e in objetos(bu / f"A.ES.SDGC.BU.{CODIGO}.building.gml", "Building"):
        ref = primero(e, "localId")
        uso = next((x.text for x in e.iter("{*}currentUse") if x.text), "") or ""
        ini = primero(e, "beginning")
        estado = next((x.text for x in e.iter("{*}conditionOfConstruction") if x.text), "") or ""
        g = poligono(e)
        if g is not None and not g.is_empty:
            casas[ref] = {"uso": uso.split("_")[-1], "ano": int(ini[:4]) if ini and ini[:4].isdigit() else 0, "estado": estado,
                          "viviendas": int(primero(e, "numberOfDwellings") or 0), "g": g}
    print("edificios", len(casas), flush=True)
    partes = []
    for e in objetos(bu / f"A.ES.SDGC.BU.{CODIGO}.buildingpart.gml", "BuildingPart"):
        ref = primero(e, "localId")
        g = poligono(e)
        if g is not None and not g.is_empty:
            partes.append((ref.split("_")[0], int(primero(e, "numberOfFloorsAboveGround") or 0), g))
    print("partes", len(partes), flush=True)
    piscinas = []
    for e in objetos(bu / f"A.ES.SDGC.BU.{CODIGO}.otherconstruction.gml", "OtherConstruction"):
        g = poligono(e)
        if g is not None and not g.is_empty:
            piscinas.append(((primero(e, "constructionNature") or ""), g))
    print("piscinas", len(piscinas), flush=True)
    parcelas = []
    for e in objetos(datos / f"A.ES.SDGC.CP.{CODIGO}/A.ES.SDGC.CP.{CODIGO}.cadastralparcel.gml", "CadastralParcel"):
        g = poligono(e)
        if g is not None and not g.is_empty:
            parcelas.append((primero(e, "localId") or primero(e, "nationalCadastralReference"), g))
    print("parcelas", len(parcelas), flush=True)
    portales, vias = [], {}
    clave = "{http://www.w3.org/1999/xlink}href"
    for e in objetos(datos / f"A.ES.SDGC.AD.{CODIGO}/A.ES.SDGC.AD.{CODIGO}.gml", "Address", "ThoroughfareName"):
        if sufijo(e) == "ThoroughfareName":
            vias[next(v for k, v in e.attrib.items() if k.endswith("}id")).split(".TN.")[-1]] = primero(e, "text")
            continue
        pos = primero(e, "pos")
        via = next((c.get(clave) for c in e.iter("{*}component") if ".TN." in (c.get(clave) or "")), "")
        numero = [x.text for x in e.iter("{*}designator") if x.text and x.text.strip()]
        if pos:
            portales.append((np.array(pos.split(), float), via.split(".TN.")[-1], numero[0].strip() if numero else "", primero(e, "localId").split(".")[-1]))
    xy = marco.al_juego(np.array([p[0] for p in portales]))
    portales = [(q, *p[1:]) for q, p in zip(xy, portales)]
    print("portales", len(portales), "vías", len(vias), flush=True)
    return {"casas": casas, "partes": partes, "piscinas": piscinas, "parcelas": parcelas, "portales": portales, "vias": vias}


def geometria(g):
    s = shapely.from_geojson(json.dumps(g))
    return shapely.transform(s, lambda a: marco.al_juego(np.c_[UTM.transform(a[:, 0], a[:, 1])]))


def ign(datos):
    salida = {}
    for f, zona in sorted((f, z) for z in marco.ZONAS for f in datos.glob(f"*_{z}.geojson")):
        clase = f.stem.removesuffix(f"_{zona}")
        lista = salida.setdefault(clase, [])
        for o in json.loads(f.read_text())["features"]:
            if not o.get("geometry"):
                continue
            g = geometria(o["geometry"])
            # Lo que hay al sur del término caería encima de la isla lejana, que va corrida hasta allí.
            if zona == next(iter(marco.ZONAS)) and not g.is_empty and g.bounds[3] > marco.CORTE:
                g = shapely.clip_by_rect(g if g.is_valid else shapely.make_valid(g), -1e6, -1e6, 1e6, marco.CORTE)
            if not g.is_empty:
                lista.append((o["id"], o["properties"], g))
    t = json.loads((datos / "termino.geojson").read_text())["features"][0]
    salida["termino"] = geometria(t["geometry"])
    return salida


def main():
    datos, destino = Path(sys.argv[2]), Path(sys.argv[3])
    todo = catastro(datos) | {"ign": ign(datos)}
    with destino.open("wb") as f:
        pickle.dump(todo, f, protocol=5)
    print("escrito", destino, destino.stat().st_size // 1_000_000, "MB")


if __name__ == "__main__":
    main()

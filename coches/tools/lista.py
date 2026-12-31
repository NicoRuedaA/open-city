#!/usr/bin/env python3
"""Escribe docs/vehiculos.md, la lista de todos los vehículos, con lo que dice la ficha de cada uno.

    python3 tools/lista.py               la escribe
    python3 tools/lista.py --comprobar   no toca nada: dice si está al día, y si no, sale con error

Solo entran los que están en git: los que cada uno añade a `listos/` no salen. Los que se descargan aparte se
apuntan a mano en `COMMUNITY`.
"""
import subprocess, sys, tomllib, unicodedata
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "docs/vehiculos.md"

# Cada vehículo va al primer apartado que encaja: por sus etiquetas o por cómo se conduce.
SECTIONS = [
    ("Policía", {"policia"}, set()),
    ("Ambulancias, bomberos y emergencias", {"ambulancia", "bomberos", "emergencias", "ume"}, set()),
    ("Militares", {"militar"}, set()),
    ("Aeropuerto", {"aeropuerto"}, set()),
    ("Campo y monte", {"agricola", "forestal"}, set()),
    ("Obra y mina", {"obra", "mina"}, set()),
    ("Autobuses", {"autobus"}, set()),
    ("Taxis", {"taxi"}, set()),
    ("Campers y autocaravanas", {"camper"}, set()),
    ("Motos, bicicletas y patinetes", set(), {"patinete"}),
    ("Con remolque", {"remolque", "trailer"}, set()),
    ("Camiones, furgonetas y servicios", {"trabajo"}, {"camion"}),
    ("Deportivos", set(), {"deportivo"}),
    ("Clásicos", {"historico", "viejo"}, set()),
    ("Todoterrenos, camionetas y furgonetas", set(), {"todoterreno"}),
    ("Turismos", set(), {"berlina", "utilitario"}),
]
AUTHORS = {"@NecesitaTu": "[@NecesitaTu](https://x.com/NecesitaTu)", "Cdevida": "[Cdevida](https://github.com/Cdevida/vehiculos-3D-espa-a)"}
SOURCES = ("Vehículos 3D de España, https://github.com/Cdevida/vehiculos-3D-espa-a, ", "Colección «Coches 3D», ")

# Colecciones que no vienen aquí: nombre, dirección, autor, licencia y (vehículo, carpeta).
COMMUNITY = [
    ("Vehículos de Albacete", "https://github.com/rubmoyanop/vehiculos-albacete", "Rubén Moyano", "CC0 1.0", [
        ("Albacete · Línea B · 986", "ab_bus"), ("Albacete GT-02", "albacete_gt02"), ("Carga 02", "carga_02"),
        ("Cuarzo 04", "cuarzo_04"), ("La Quince D", "la_quince_d"), ("Patrulla Azul", "patrulla_azul"),
        ("Patrulla Distrito 02", "patrulla_02"), ("Portes Albacete", "portes_albacete"), ("Servicios 02", "servicios_02"),
        ("Taxi 042", "taxi_042"), ("Urgencias 112", "urgencias_112"),
    ]),
]


def order(name):
    return unicodedata.normalize("NFKD", name).encode("ascii", "ignore").decode().lower()


def cell(text):
    return text.replace("|", "\\|")


def section(car):
    tags = set(car["etiquetas"])
    return next(name for name, any_tag, drives in SECTIONS if tags & any_tag or car["conduce_como"] in drives)


def main():
    tracked = subprocess.run(["git", "ls-files", "-z", "--", "listos/*/ficha.toml"], cwd=ROOT, check=True, capture_output=True, text=True).stdout
    groups = {name: [] for name, *_ in SECTIONS}
    count = dict.fromkeys(AUTHORS, 0)
    for path in filter(None, tracked.split("\0")):
        car = tomllib.loads((ROOT / path).read_text())
        author = next(a for a in AUTHORS if car["autor"].startswith(a))
        count[author] += 1
        model = car["procedencia"]
        for source in SOURCES:
            model = model.removeprefix(source)
        groups[section(car)].append((car["nombre"], Path(path).parent.name, model, author))
    groups = {name: sorted(cars, key=lambda c: order(c[0])) for name, cars in groups.items() if cars}

    total = sum(count.values())
    out = ["# Lista de vehículos", "",
           f"Los {total} que trae car-editor. Pulsa en un nombre para ver su foto. La carpeta es la de `listos/`.", "",
           "Todos son obra de Cdevida, que en X es @NecesitaTu ([créditos](CREDITOS.md)):", "",
           f"- **{count['Cdevida']} vienen de sus [Vehículos 3D de España](https://github.com/Cdevida/vehiculos-3D-espa-a)**, con licencia CC BY 4.0.",
           f"- **{count['@NecesitaTu']} nos los pasó antes {AUTHORS['@NecesitaTu']}**, y se publican con su permiso. Su ficha aún dice `privado`.", "",
           "Esta lista la escribe `python3 tools/lista.py` con las fichas: no se cambia a mano.", "",
           "| Apartado | Cuántos |", "| :--- | ---: |"]
    for name, cars in groups.items():
        anchor = name.lower().replace(",", "").replace(" ", "-")
        out.append(f"| [{name}](#{anchor}) | {len(cars)} |")
    apart = sum(len(cars) for *_, cars in COMMUNITY)
    out += [f"| [Para descargar aparte](#para-descargar-aparte), no incluidos | {apart} |"]
    for name, cars in groups.items():
        out += ["", f"## {name}", "", "| Vehículo | Modelo | Carpeta | Autor |", "| :--- | :--- | :--- | :--- |"]
        out += [f"| [{cell(n)}](../miniaturas/{folder}.png) | {cell(model)} | `{folder}` | {author} |" for n, folder, model, author in cars]
    out += ["", "## Para descargar aparte", "", "No vienen con car-editor. Se descomprimen en `listos/`."]
    for name, url, author, licence, cars in COMMUNITY:
        out += ["", f"**[{name}]({url})**, de {author}, con licencia {licence}:", "", "| Vehículo | Carpeta |", "| :--- | :--- |"]
        out += [f"| {cell(n)} | `{folder}` |" for n, folder in cars]
    text = "\n".join(out) + "\n"
    if "--comprobar" in sys.argv[1:]:
        if not OUT.exists() or OUT.read_text() != text:
            sys.exit(f"{OUT.relative_to(ROOT)} no está al día: lanza python3 tools/lista.py")
        print(f"{OUT.relative_to(ROOT)}: al día, {total} vehículos")
        return
    OUT.write_text(text)
    print(f"{OUT.relative_to(ROOT)}: {total} vehículos")


if __name__ == "__main__":
    main()

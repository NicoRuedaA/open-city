"""Pasa a coches del juego las colecciones «Coches 3D» (España 2000 y 2010-2020, Históricos, Lujo, Servicios,
Ambulancias, Camiones y camionetas, y Patinetes y monorruedas) y una selección de «Vehículos 3D de España».
Guía: https://github.com/NicoRuedaA/open-city/blob/main/docs/COCHES.md.

    OC_KTX_BIN=<KTX-Software>/bin python3 tools/colecciones.py <carpeta descomprimida> \
        [--salida listos] [--solo seat_ibiza renault_clio] [--a-la-vez 4]

Cada modelo trae puertas, motor y maletero de verdad (medio millón de triángulos). De ahí a `convierte.py`:
- se parte de su segundo nivel de detalle y se tira lo que no se ve desde fuera ni por las lunas;
- lo que queda se aligera hasta PRESUPUESTO, material a material, para no mezclar colores;
- se gira de frente a −X a frente a −Y y se nombran ruedas y materiales como pide `convierte.py`;
- los rótulos de las patrullas van a una sola lámina, y las luces del puente, a dos piezas `sirena`;
- la ficha sale de COCHES y el puesto de conducción, de los puntos que trae cada modelo.

Los camiones de esas colecciones se quedan sin remolque. De cada ambulancia, que trae varios rótulos, se
usa el que dice COCHES. En patinetes y monorruedas, los puntos dicen dónde van pies, manos y cadera.

Los que no dan la talla (`city_tools validate coches`) no se convierten: se dice por qué. A los que se pasan por
menos de un ENCOGE se les quita ese poco. Una carpeta que ya
existe no se toca, salvo con `--rehacer`.

Todas son de Cdevida (@NecesitaTu en X), que las publica en «Vehículos 3D de España»
(https://github.com/Cdevida/vehiculos-3D-espa-a) con licencia CC BY 4.0. Las que no eran de «Coches 3D» están en ESPANA y
en `espana.csv`. Cada serie nombra los puntos del conductor a su manera: PUNTOS dice dónde buscarlos. Las motos,
las bicicletas y los quads van como los patinetes, con su propio empuje y su peso (`conduccion.toml`).

Los de reparto traen la decoración de ocho pizzerías de verdad y una sin rotular: `decoracion` dice cuál se usa.

Los de `espana_grandes.csv` no caben en las medidas del juego o llevan remolque, orugas o articulación: `conjunto.py`.
"""
import csv
import json
import math
import os
import re
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
# Largo, ancho y alto que admite cada clase, con retrovisores (`city_tools/src/cars.rs` pide lo mismo).
MEDIDAS = {"camion": ((4.5, 12.0), (1.8, 3.3), (1.8, 4.2)), "patinete": ((0.2, 3.7), (0.2, 1.7), (0.2, 2.2))}
COCHE = ((2.3, 7.6), (1.1, 2.4), (0.9, 3.0))
ENCOGE = 0.015
# Triángulos de cerca: por fuera, lo que se ve por las lunas, los bajos y una rueda.
PRESUPUESTO = dict(fuera=46000, dentro=17000, bajos=2000, rueda=4500)
PRESUPUESTO_PATINETE = dict(fuera=22000, dentro=500, bajos=1500, rueda=4500)
# Los que están hechos con otro de la colección, que conserva su código en los nombres.
PREFIJOS = {"GR10": ["CM02"], "GH09": ["PU14"], "GH10": ["PU15"]}
PRESUPUESTO_PARTE = dict(fuera=26000, dentro=2500, bajos=1500, rueda=3000)
PRESUPUESTO_MOTO = dict(fuera=40000, dentro=1000, bajos=1500, rueda=5000)
# La rueda de la Órbita mide 2 m y es casi todo el vehículo: con 4.500 se le abren cortes.
RUEDA_GRANDE = {"monorrueda_orbita": 20000}
# Aligerar quita a todos los materiales por igual. En el Avia las botellas gastan el presupuesto y los
# paneles de la caja, de pocos triángulos, se deshacían: se quedan enteros.
ENTEROS = {"camion_avia_4000": ("Tinta",), "camion_pegaso_cisterna": ("Deposito",)}
# Del centro del asiento a la puerta (m).
CODO = 0.385
CALLE = ["blanco", "gris", "azul", "antracita"]
EPOCA = ["crema", "gris"]


def close_tank(part):
    """A la cisterna de leche le falta el costado: sus caras unen los centros de los dos fondos, y no los bordes."""
    import numpy as np

    pos, nor, uv, mat = part
    spike = (np.ptp(pos[..., 0], axis=1) > 5) & (np.ptp(pos[..., 1:], axis=1).max(axis=1) < 0.05) & (mat == "Satin")
    pts = np.unique(np.round(pos[mat == "Satin"].reshape(-1, 3), 3), axis=0)
    pts = pts[(pts[:, 0] > pos[spike][..., 0].min()) & (pts[:, 0] < pos[spike][..., 0].max())]
    half, middle, tall = 1.167, 2.165, 0.858
    rim = pts[np.abs((pts[:, 1] / half) ** 2 + ((pts[:, 2] - middle) / tall) ** 2 - 1) < 0.01]
    ends = []
    for x in (rim[:, 0].min(), rim[:, 0].max()):
        end = rim[np.abs(rim[:, 0] - x) < 0.01]
        ends.append(end[np.argsort(np.arctan2((end[:, 2] - middle) / tall, end[:, 1] / half))])
    a, b = ends
    assert spike.sum() == 72 and len(a) == len(b) == 36 and np.abs(a - b)[:, 1:].max() < 0.005, "la cisterna no es como era"
    a2, b2 = np.roll(a, -1, axis=0), np.roll(b, -1, axis=0)
    new = np.concatenate([np.stack([a, b, b2], 1), np.stack([a, b2, a2], 1)]).astype(pos.dtype)
    out = np.stack([np.zeros_like(new[..., 0]), new[..., 1] / half**2, (new[..., 2] - middle) / tall**2], -1)
    out /= np.linalg.norm(out, axis=-1, keepdims=True)
    back = np.einsum("ij,ij->i", np.cross(new[:, 1] - new[:, 0], new[:, 2] - new[:, 0]), out[:, 0]) < 0
    new[back], out[back] = new[back][:, ::-1], out[back][:, ::-1]
    old = tuple(v[~spike] for v in part)
    return tuple(np.concatenate(v) for v in zip(old, (new, out, np.zeros((72, 3, 2)), np.full(72, "Deposito"))))


def moderno(nombre, clase, frecuencia, *etiquetas):
    return dict(nombre=nombre, clase=clase, frecuencia=frecuencia, etiquetas=etiquetas, colores=CALLE)


def historico(nombre, clase, frecuencia, *etiquetas, colores=EPOCA):
    return dict(nombre=nombre, clase=clase, frecuencia=frecuencia, etiquetas=("viejo", "historico", *etiquetas), colores=colores)


def clasico(nombre, clase, *etiquetas):
    return historico(nombre, clase, 1, "lujo", *etiquetas, colores=[])


def servicio(nombre, clase, frecuencia, *etiquetas):
    """Rotulado: su pintura no se tiñe."""
    return dict(nombre=nombre, clase=clase, frecuencia=frecuencia, etiquetas=etiquetas, colores=None)


def ambulancia(nombre, rotulo, *etiquetas, frecuencia=1):
    return dict(servicio(nombre, "todoterreno", frecuencia, "trabajo", "ambulancia", *etiquetas), rotulo=rotulo)


def camion(nombre, frecuencia, *etiquetas, colores=(), punta=90):
    return dict(nombre=nombre, clase="camion", frecuencia=frecuencia, etiquetas=("trabajo", *etiquetas), colores=list(colores), punta=punta)


def patinete(nombre, frecuencia, punta, *etiquetas, colores=()):
    return dict(nombre=nombre, clase="patinete", frecuencia=frecuencia, etiquetas=etiquetas, colores=list(colores), punta=punta)


# Carpeta de la colección (su comienzo) -> carpeta del juego y ficha. Los `colores` van detrás del suyo.
COCHES = {
    "T01": ("citroen_xsara", moderno("Citroën Xsara", "berlina", 7)),
    "T02": ("renault_megane", moderno("Renault Mégane", "berlina", 8)),
    "T03": ("seat_ibiza", moderno("SEAT Ibiza", "utilitario", 9)),
    "T04": ("peugeot_206", moderno("Peugeot 206", "utilitario", 8)),
    "T05": ("opel_astra", moderno("Opel Astra", "berlina", 7)),
    "T06": ("ford_focus", moderno("Ford Focus", "berlina", 8)),
    "T07": ("renault_clio", moderno("Renault Clio", "utilitario", 9)),
    "T08": ("peugeot_306_break", moderno("Peugeot 306 Break", "berlina", 5, "familiar")),
    "T09": ("opel_corsa", moderno("Opel Corsa", "utilitario", 8)),
    "T10": ("volkswagen_golf", moderno("Volkswagen Golf", "berlina", 8)),
    "T11": ("citroen_saxo", moderno("Citroën Saxo", "utilitario", 7)),
    "T12": ("seat_cordoba", moderno("SEAT Córdoba", "berlina", 6)),
    "T13": ("volkswagen_polo", moderno("Volkswagen Polo", "utilitario", 7)),
    "T14": ("peugeot_406", moderno("Peugeot 406", "berlina", 6, "familiar")),
    "T15": ("seat_leon", moderno("SEAT León", "berlina", 7)),
    "T16": ("fiat_punto", moderno("Fiat Punto", "utilitario", 7)),
    "T17": ("seat_toledo", moderno("SEAT Toledo", "berlina", 6, "familiar")),
    "T18": ("opel_vectra", moderno("Opel Vectra", "berlina", 6, "familiar")),
    "T19": ("renault_laguna", moderno("Renault Laguna", "berlina", 6, "familiar")),
    "T20": ("citroen_xantia", moderno("Citroën Xantia", "berlina", 6, "familiar")),
    "F01": ("citroen_berlingo", moderno("Citroën Berlingo", "todoterreno", 8, "familiar")),
    "F03": ("peugeot_partner", dict(moderno("Peugeot Partner", "todoterreno", 8, "trabajo"), colores=["gris"])),
    "F04A": ("citroen_c15_1986", dict(moderno("Citroën C15 de 1986", "todoterreno", 4, "trabajo", "viejo"), colores=["blanco"])),
    "F04": ("citroen_c15", dict(moderno("Citroën C15", "todoterreno", 7, "trabajo"), colores=["blanco"])),
    "01": ("seat_600", historico("SEAT 600 D", "utilitario", 2)),
    "02": ("renault_4l", historico("Renault 4L", "utilitario", 2)),
    "03": ("citroen_2cv", historico("Citroën 2 CV", "utilitario", 2)),
    "04": ("citroen_azu", historico("Citroën AZU de la panadería", "todoterreno", 1, "trabajo", colores=[])),
    "05": ("seat_850", historico("SEAT 850 Especial", "utilitario", 2)),
    "06": ("seat_124", historico("SEAT 124", "berlina", 2, "familiar")),
    "07": ("seat_1500_taxi", historico("SEAT 1500 taxi", "berlina", 1, "trabajo", colores=[])),
    "08": ("santana_88", historico("Land Rover Santana 88", "todoterreno", 2, "trabajo", colores=["crema"])),
    "09": ("seat_1430", historico("SEAT 1430", "berlina", 2, "familiar")),
    "10": ("renault_4cv", historico("Renault 4CV", "utilitario", 1)),
    "11": ("seat_1400", historico("SEAT 1400", "berlina", 1, "lujo", colores=["negro"])),
    "12": ("biscuter", historico("Biscúter 100", "utilitario", 1)),
    # El 13 (triciclo Bonet) y el 14 (cuadriciclo Clément) llevan manillar: van como los patinetes, en `espana.csv`.
    "15": ("hispano_suiza", historico("Hispano-Suiza Alfonso XIII", "utilitario", 1, "lujo", colores=[])),
    "16": ("ford_t", historico("Ford T", "utilitario", 1, colores=[])),
    "17": ("renault_4_tl", historico("Renault 4 TL", "utilitario", 3)),
    "18": ("simca_1000", historico("Simca 1000", "utilitario", 2)),
    "19": ("citroen_dyane_6", historico("Citroën Dyane 6", "utilitario", 2)),
    "20": ("seat_127", historico("SEAT 127", "utilitario", 3)),
    "21": ("renault_5", historico("Renault 5", "utilitario", 3)),
    "22": ("seat_131", historico("SEAT 131", "berlina", 3, "familiar")),
    "C01": ("seat_ibiza_iv", moderno("SEAT Ibiza IV", "utilitario", 9)),
    "C02": ("peugeot_207", moderno("Peugeot 207", "utilitario", 8)),
    "C03": ("renault_megane_iii", moderno("Renault Mégane III Sport Tourer", "berlina", 7, "familiar")),
    "C04": ("opel_astra_j", moderno("Opel Astra J", "berlina", 7)),
    "C05": ("ford_fiesta", moderno("Ford Fiesta", "utilitario", 8)),
    "C06": ("citroen_c4_picasso", moderno("Citroën C4 Picasso", "berlina", 7, "familiar")),
    "C07": ("volkswagen_polo_v", moderno("Volkswagen Polo V", "utilitario", 8)),
    "C08": ("nissan_qashqai", moderno("Nissan Qashqai", "todoterreno", 9, "familiar")),
    "C09": ("renault_clio_iv", moderno("Renault Clio IV", "utilitario", 9)),
    "C10": ("volkswagen_golf_vii", moderno("Volkswagen Golf VII", "berlina", 8)),
    "C11": ("dacia_sandero", moderno("Dacia Sandero Stepway", "utilitario", 9)),
    "C12": ("peugeot_308", moderno("Peugeot 308", "berlina", 7)),
    "C13": ("ford_focus_iii", moderno("Ford Focus III Sportbreak", "berlina", 7, "familiar")),
    "C14": ("seat_leon_iii", moderno("SEAT León III", "berlina", 9)),
    "C15": ("opel_corsa_e", moderno("Opel Corsa E", "utilitario", 8)),
    "C16": ("volkswagen_passat", moderno("Volkswagen Passat", "berlina", 6, "familiar")),
    "C17": ("renault_captur", moderno("Renault Captur", "todoterreno", 8)),
    "C18": ("hyundai_tucson", moderno("Hyundai Tucson", "todoterreno", 8, "familiar")),
    "C19": ("citroen_c3", moderno("Citroën C3", "utilitario", 8)),
    "C20": ("seat_ateca", moderno("SEAT Ateca", "todoterreno", 7, "familiar")),
    "C21": ("kia_sportage", moderno("Kia Sportage", "todoterreno", 7, "familiar")),
    "C22": ("toyota_yaris", moderno("Toyota Yaris Hybrid", "utilitario", 8)),
    "C23": ("peugeot_3008", moderno("Peugeot 3008", "todoterreno", 7, "familiar")),
    "C24": ("seat_arona", moderno("SEAT Arona", "todoterreno", 8)),
    "C25": ("fiat_500", moderno("Fiat 500", "utilitario", 7)),
    "C26": ("dacia_duster", moderno("Dacia Duster", "todoterreno", 7)),
    "C27": ("peugeot_2008", moderno("Peugeot 2008", "todoterreno", 7)),
    "C28": ("toyota_corolla_taxi", servicio("Toyota Corolla taxi", "berlina", 5, "trabajo", "taxi")),
    "C29": ("renault_zoe", moderno("Renault ZOE", "utilitario", 5)),
    "C30": ("skoda_octavia", moderno("Škoda Octavia", "berlina", 7, "familiar")),
    "L01": ("hispano_capella", clasico("Hispano-Suiza 30/40 HP Capella", "berlina")),
    "L02": ("hispano_h6", clasico("Hispano-Suiza H6 Duvivier", "berlina")),
    "L03": ("rolls_silver_ghost", clasico("Rolls-Royce Silver Ghost", "berlina")),
    "L04": ("isotta_8a", clasico("Isotta Fraschini 8A", "berlina")),
    "L05": ("rolls_phantom_ii", clasico("Rolls-Royce Phantom II", "berlina")),
    "L06": ("hispano_t56", clasico("Hispano-Suiza T56 Bis", "berlina")),
    "L07": ("bentley_derby", clasico("Bentley 3½ Litre", "berlina")),
    "L08": ("mercedes_540k", clasico("Mercedes-Benz 540 K", "berlina")),
    "L09": ("hispano_k6", clasico("Hispano-Suiza K6", "berlina")),
    "L10": ("pegaso_z102", clasico("Pegaso Z-102", "deportivo", "rapido")),
    "L11": ("mercedes_300_sl", clasico("Mercedes-Benz 300 SL", "deportivo", "rapido")),
    "L12": ("rolls_phantom_iv", clasico("Rolls-Royce Phantom IV", "berlina")),
    "L13": ("ferrari_250_gt", clasico("Ferrari 250 GT Tour de France", "deportivo", "rapido")),
    "L14": ("rolls_phantom_v", clasico("Rolls-Royce Phantom V", "berlina")),
    "L15": ("ferrari_275_gtb", clasico("Ferrari 275 GTB", "deportivo", "rapido")),
    "L16": ("lamborghini_400_gt", clasico("Lamborghini 400 GT", "deportivo", "rapido")),
    "L17": ("ferrari_275_nart", clasico("Ferrari 275 NART Spider", "deportivo", "rapido")),
    "L18": ("cadillac_fleetwood", clasico("Cadillac Fleetwood 75", "berlina")),
    "L19": ("jaguar_e_type", clasico("Jaguar E-Type", "deportivo", "rapido")),
    "L20": ("rolls_camargue", clasico("Rolls-Royce Camargue", "berlina")),
    # Con `policia`, las demás etiquetas dicen con cuántas estrellas sale (https://github.com/NicoRuedaA/open-city/blob/main/docs/COCHES.md, apartado 4).
    "S01": ("policia_sprinter_uip", servicio("Furgón de la UIP", "todoterreno", 3, "policia", "nacional", "pesado")),
    "S02": ("policia_vito_upr", servicio("Furgoneta de la UPR", "todoterreno", 4, "policia", "nacional", "pesado")),
    "S03": ("policia_vidoc", servicio("Oficina móvil del DNI", "todoterreno", 1, "policia", "nacional", "pesado")),
    "S04": ("guardia_civil_grs", servicio("Furgón del GRS", "todoterreno", 3, "policia", "guardia_civil", "pesado")),
    "S05": ("guardia_civil_transporte", servicio("Furgón de la Guardia Civil", "todoterreno", 2, "policia", "guardia_civil", "pesado")),
    "S06": ("policia_peugeot_3008", servicio("Peugeot 3008 zeta", "todoterreno", 6, "policia", "nacional", "normal")),
    "S07": ("policia_c5_aircross", servicio("Citroën C5 Aircross zeta", "todoterreno", 6, "policia", "nacional", "normal")),
    "S08": ("guardia_civil_ateca", servicio("SEAT Ateca de la Guardia Civil", "todoterreno", 4, "policia", "guardia_civil", "normal")),
    "S09": ("guardia_civil_c4", servicio("Citroën C4 de la Guardia Civil", "berlina", 4, "policia", "guardia_civil", "normal")),
    "S10": ("guardia_civil_stelvio", servicio("Alfa Romeo Stelvio de Tráfico", "todoterreno", 4, "policia", "guardia_civil", "potente")),
    "S11": ("guardia_civil_rexton", servicio("KGM Rexton de Tráfico", "todoterreno", 4, "policia", "guardia_civil", "alto")),
    "S12": ("conservacion_duster", servicio("Dacia Duster de carreteras", "todoterreno", 2, "trabajo")),
    "S13": ("conservacion_vito", servicio("Mercedes Vito de carreteras", "todoterreno", 2, "trabajo")),
    "S14": ("conservacion_sprinter", servicio("Mercedes Sprinter de carreteras", "todoterreno", 1, "trabajo")),
    "S15": ("local_murcia_vito", servicio("Policía Local de Murcia", "todoterreno", 1, "policia", "local", "murcia", "normal")),
    "S16": ("local_alicante_transit", servicio("Policía Local de Alicante", "todoterreno", 1, "policia", "local", "alicante", "pesado")),
    "S17": ("local_san_pedro_ateca", servicio("Policía Local de San Pedro del Pinatar", "todoterreno", 1, "policia", "local", "san_pedro", "normal")),
    "S18": ("local_castilleja_3008", servicio("Policía Local de Castilleja de la Cuesta", "todoterreno", 1, "policia", "local", "castilleja", "normal")),
    "S19": ("local_aldaia_2008", servicio("Policía Local de Aldaia", "todoterreno", 1, "policia", "local", "aldaia", "normal")),
    "S20": ("local_murcia_sprinter", servicio("Furgón de la Policía Local de Murcia", "todoterreno", 1, "policia", "local", "murcia", "pesado")),
    # De cada ambulancia, un rótulo. Las de Baleares salen más, que el juego empieza en Palma.
    "AM01": ("ambulancia_sprinter", ambulancia("Ambulancia Mercedes Sprinter", "IB1_B", "baleares", frecuencia=2)),
    "AM02": ("ambulancia_sprinter_ii", ambulancia("Ambulancia Mercedes Sprinter II", "RI1_B", "rioja")),
    "AM03": ("ambulancia_sprinter_caja", ambulancia("Ambulancia Mercedes Sprinter de caja", "MC1_C", "murcia")),
    "AM04": ("ambulancia_man_tge", ambulancia("Ambulancia MAN TGE", "IB2_C", "baleares", frecuencia=2)),
    "AM05": ("ambulancia_man_slim", ambulancia("Ambulancia MAN TGE de caja", "IB3_C", "baleares", frecuencia=2)),
    "AM06": ("ambulancia_crafter", ambulancia("Ambulancia Volkswagen Crafter", "CT2_B", "cataluna")),
    "AM07": ("ambulancia_transit", ambulancia("Ambulancia Ford Transit", "VC2_B", "valencia")),
    "AM08": ("ambulancia_master", ambulancia("Ambulancia Renault Master", "CB2_B", "cantabria")),
    "AM09": ("ambulancia_master_iv", ambulancia("Ambulancia Renault Master IV", "CM2_C", "castilla_la_mancha")),
    "AM10": ("ambulancia_vito", ambulancia("Ambulancia Mercedes Vito", "MC3_A1", "murcia")),
    "AM11": ("ambulancia_trafic", ambulancia("Ambulancia Renault Trafic", "AN6_A1", "andalucia")),
    "AM12": ("ambulancia_ducato", ambulancia("Ambulancia Fiat Ducato", "MD5_A2", "madrid")),
    "AM13": ("ambulancia_boxer", ambulancia("Ambulancia Peugeot Boxer", "CL2_C", "castilla_y_leon")),
    "AM14": ("ambulancia_daily", ambulancia("Ambulancia Iveco Daily", "EX2_C", "extremadura")),
    "PU01": ("chevrolet_3100", historico("Chevrolet 3100", "todoterreno", 1, "trabajo", "camioneta", colores=[])),
    "PU02": ("volkswagen_t2_caja", historico("Volkswagen T2 de caja", "todoterreno", 2, "trabajo", "camioneta", colores=["crema"])),
    "PU03": ("santana_109", historico("Land Rover Santana 109", "todoterreno", 2, "trabajo", "camioneta", colores=["crema"])),
    "PU04": ("volkswagen_caddy", dict(moderno("Volkswagen Caddy", "todoterreno", 3, "trabajo", "camioneta", "viejo"), colores=["blanco"])),
    "PU05": ("skoda_felicia_fun", dict(moderno("Škoda Felicia Fun", "todoterreno", 2, "camioneta"), colores=[])),
    "PU06": ("nissan_pickup", moderno("Nissan Pick-Up", "todoterreno", 5, "trabajo", "camioneta")),
    "PU07": ("mazda_bt50", moderno("Mazda BT-50", "todoterreno", 4, "trabajo", "camioneta")),
    "PU08": ("ssangyong_actyon", moderno("SsangYong Actyon Sports", "todoterreno", 3, "camioneta")),
    "PU09": ("nissan_navara", moderno("Nissan Navara", "todoterreno", 5, "trabajo", "camioneta")),
    "PU10": ("fiat_fullback", moderno("Fiat Fullback", "todoterreno", 3, "trabajo", "camioneta")),
    "PU11": ("mercedes_x", moderno("Mercedes-Benz Clase X", "todoterreno", 2, "camioneta")),
    "PU12": ("volkswagen_amarok", moderno("Volkswagen Amarok", "todoterreno", 4, "camioneta")),
    "PU13": ("mahindra_goa", moderno("Mahindra Goa Pik Up", "todoterreno", 2, "trabajo", "camioneta")),
    "PU14": ("toyota_hilux", moderno("Toyota Hilux", "todoterreno", 6, "trabajo", "camioneta")),
    "PU15": ("ford_ranger", moderno("Ford Ranger", "todoterreno", 5, "camioneta")),
    "PU16": ("mitsubishi_l200", moderno("Mitsubishi L200", "todoterreno", 5, "trabajo", "camioneta")),
    "PU17": ("isuzu_dmax", moderno("Isuzu D-Max", "todoterreno", 4, "trabajo", "camioneta")),
    "PU18": ("jeep_gladiator", moderno("Jeep Gladiator", "todoterreno", 1, "camioneta")),
    "PU19": ("ssangyong_musso", moderno("SsangYong Musso", "todoterreno", 3, "trabajo", "camioneta")),
    "PU20": ("maxus_t90", moderno("MAXUS T90 EV", "todoterreno", 2, "camioneta")),
    "CM01": ("camion_pegaso_comet", camion("Pegaso Comet", 1, "viejo", "historico", punta=75)),
    "CM02": ("camion_barreiros_grua", camion("Barreiros Super Azor grúa", 1, "viejo", "historico", punta=75)),
    "CM03": ("camion_avia_4000", camion("Avia 4000 de bebidas", 1, "viejo", "historico", punta=80)),
    "CM04": ("camion_pegaso_europa", camion("Pegaso Europa del pescado", 1, "viejo", "historico", punta=80)),
    "CM05": ("camion_pegaso_cisterna", camion("Pegaso 1086 cisterna de leche", 1, "viejo", "historico", punta=80)),
    "CM06": ("camion_iveco_turbostar", camion("Iveco TurboStar", 2, "viejo", "tractora", colores=["blanco", "rojo"])),
    "CM07": ("camion_pegaso_troner", camion("Pegaso Troner", 2, "viejo", "tractora", colores=["azul", "blanco"])),
    "CM08": ("camion_volvo_forestal", camion("Volvo FH16 de troncos", 1)),
    "CM09": ("camion_daf_ganadero", camion("DAF CF ganadero", 2)),
    "CM10": ("camion_daf_xf", camion("DAF XF", 3, colores=["blanco", "azul"])),
    "CM11": ("camion_hormigonera", camion("Renault K hormigonera", 4)),
    "CM12": ("camion_bomberos_rural", camion("Bomba rural de bomberos", 1, "bomberos")),
    "CM13": ("camion_fuso_canter", camion("FUSO Canter de la biblioteca", 3)),
    "CM14": ("camion_bomberos_brazo", camion("Brazo de rescate de bomberos", 1, "bomberos")),
    "CM15": ("camion_man_frigorifico", camion("MAN eTGM frigorífico", 5)),
    "CM16": ("camion_mercedes_actros", camion("Mercedes-Benz Actros", 4, "tractora", colores=["blanco", "azul", "gris"])),
    "CM17": ("camion_basura_electrico", camion("Camión de la basura eléctrico", 3, "basura")),
    "CM18": ("camion_quitanieves", camion("Quitanieves Iveco", 0)),
    "CM19": ("camion_volquete", camion("Iveco T-Way volquete", 4)),
    "CM20": ("camion_renault_grua", camion("Renault D Wide de obras", 4)),
    "CM21": ("camion_bomberos_escala", camion("Autoescala de bomberos", 1, "bomberos")),
    "CM22": ("camion_butano_avia", camion("Avia del butano", 1, "viejo", "historico", "butano", punta=80)),
    "CM23": ("camion_butano_herko", camion("Herko del butano", 4, "butano")),
    "CM24": ("camion_basura_madrid", camion("Camión de la basura de Madrid", 1, "basura", "madrid")),
    "CM25": ("camion_basura_grua", camion("Camión de reciclaje con grúa", 3, "basura")),
    "CM26": ("camion_basura_murcia", camion("Camión de la basura de Murcia", 2, "basura", "murcia")),
    # La punta, en km/h: 25 los eléctricos de calle, que es lo que deja la ley.
    "E01": ("patin_ferve", patinete("FERVE Fervepatín", 1, 12, "historico")),
    "E02": ("patinete_goped_esr750", patinete("Go-Ped ESR750 EX", 2, 32)),
    "E03": ("patinete_xiaomi_m365", patinete("Xiaomi M365", 10, 25)),
    "E04": ("patinete_gotrax", patinete("GOTRAX GXL", 5, 25, colores=["negro"])),
    "E05": ("patinete_smartgyro", patinete("SmartGyro Xtreme Baggio", 7, 25)),
    "E06": ("patinete_etwow", patinete("E-TWOW Booster", 5, 25, colores=["negro"])),
    "E07": ("patinete_xiaomi_pro", patinete("Xiaomi Pro", 9, 25)),
    "E08": ("patinete_cecotec", patinete("Cecotec Bongo", 8, 25, colores=["negro"])),
    "E09": ("patinete_ninebot", patinete("Segway Ninebot MAX", 8, 25)),
    "E10": ("patinete_xiaomi_essential", patinete("Xiaomi Essential", 7, 20)),
    "G01": ("patinete_autoped", patinete("Autoped de 1918", 1, 32, "historico", "gasolina")),
    "G02": ("patinete_krupp", patinete("Krupp Motorroller de 1919", 1, 32, "historico", "gasolina")),
    "G03": ("patinete_goped_sport", patinete("Go-Ped Sport", 2, 32, "gasolina")),
    "G04": ("patinete_goped_bigfoot", patinete("Go-Ped Bigfoot", 2, 32, "gasolina")),
    "G05": ("patinete_goped_xped", patinete("Go-Ped Super X-Ped", 2, 35, "gasolina")),
    "G06": ("patinete_goped_gsr", patinete("Go-Ped GSR", 2, 40, "gasolina")),
    "G07": ("patinete_blatino", patinete("Blata Blatino", 2, 45, "gasolina")),
    "G08": ("patinete_goped_gtr", patinete("Go-Ped GTR Trail Ripper", 2, 48, "gasolina")),
    "G09": ("patinete_xtreme", patinete("X-Treme XG-499", 2, 45, "gasolina")),
    "G10": ("patinete_zipper", patinete("Zipper", 2, 45, "gasolina")),
    "U01": ("monorrueda_vertice", patinete("Monociclo eléctrico Vértice", 5, 35, "monorrueda", colores=["negro"])),
    "U02": ("monorrueda_estela", patinete("Tabla de una rueda Estela", 4, 28, "monorrueda", colores=["negro", "azul"])),
    "U03": ("hoverboard_pulso", patinete("Hoverboard Pulso", 4, 14, "monorrueda", colores=["rojo", "negro"])),
    "U04": ("transporte_nexo", patinete("Transporte de dos ruedas Nexo", 4, 20, "monorrueda", colores=["negro"])),
    "X01": ("monorrueda_dharlingue", patinete("Monorrueda D’Harlingue de 1917", 1, 45, "monorrueda", "historico", "gasolina")),
    "X02": ("monorrueda_orbita", patinete("Monorrueda Órbita 02", 1, 60, "monorrueda")),
}

# Selección de «Vehículos 3D de España», de Cdevida: los que caben en lo que admite el juego y no repiten.
ESPANA = {
    "DP01": ("peugeot_205_gti", dict(moderno("Peugeot 205 GTI", "deportivo", 3, "rapido", "viejo"), colores=["blanco", "negro"])),
    "DP02": ("mazda_mx5", dict(moderno("Mazda MX-5", "deportivo", 3, "rapido"), colores=["rojo", "blanco"])),
    "DP03": ("seat_leon_cupra_r", dict(moderno("SEAT León Cupra R", "deportivo", 4, "rapido"), colores=["rojo", "negro"])),
    "DP04": ("renault_clio_rs", dict(moderno("Renault Clio RS", "deportivo", 4, "rapido"), colores=["blanco", "rojo"])),
    "DP06": ("toyota_gr_yaris", dict(moderno("Toyota GR Yaris", "deportivo", 3, "rapido"), colores=["rojo", "negro"])),
    "DP08": ("bmw_m2", dict(moderno("BMW M2", "deportivo", 2, "rapido", "lujo"), colores=["negro", "blanco"])),
    "DP09": ("ford_mustang", dict(moderno("Ford Mustang GT", "deportivo", 2, "rapido"), colores=["rojo", "negro"])),
    "DP10": ("toyota_supra", dict(moderno("Toyota GR Supra", "deportivo", 2, "rapido"), colores=["rojo", "blanco"])),
    "DP12": ("bmw_z4", dict(moderno("BMW Z4", "deportivo", 2, "rapido", "lujo"), colores=["blanco", "negro"])),
    "DP13": ("porsche_taycan", dict(moderno("Porsche Taycan Turbo S", "deportivo", 2, "rapido", "lujo"), colores=["blanco", "negro"])),
    "DP14": ("ferrari_f40", dict(moderno("Ferrari F40", "deportivo", 1, "rapido", "lujo"), colores=[])),
    "DP15": ("lamborghini_aventador", dict(moderno("Lamborghini Aventador", "deportivo", 1, "rapido", "lujo"), colores=["blanco", "negro"])),
    "EC01": ("bmw_m3_gtr", dict(moderno("BMW M3 GTR", "deportivo", 1, "rapido"), colores=[])),
    "EC03": ("nissan_skyline_r34", dict(moderno("Nissan Skyline GT-R R34", "deportivo", 1, "rapido"), colores=["blanco", "gris"])),
    "PZ01": ("toyota_aygo_reparto", dict(moderno("Toyota Aygo de reparto", "utilitario", 3, "trabajo", "reparto"), colores=["rojo", "verde"], decoracion="SinRotular")),
    "PZ02": ("moto_piaggio_liberty_reparto", dict(patinete("Piaggio Liberty de reparto", 3, 90, "moto", "scooter", "trabajo", "reparto", colores=["rojo", "verde"]), decoracion="SinRotular")),
    "PL02": ("mossos_tarraco", servicio("SEAT Tarraco de los Mossos", "todoterreno", 1, "policia", "mossos", "normal")),
    "PL04": ("mossos_ranger", servicio("Ford Ranger de los Mossos", "todoterreno", 1, "policia", "mossos", "alto")),
    "PL05": ("mossos_crafter", servicio("Furgón de los Mossos", "todoterreno", 1, "policia", "mossos", "pesado")),
    "PL09": ("ertzaintza_renault_21", servicio("Renault 21 de la Ertzaintza", "berlina", 1, "policia", "ertzaintza", "normal")),
    "PL10": ("ertzaintza_patrol", servicio("Nissan Patrol de la Ertzaintza", "todoterreno", 1, "policia", "ertzaintza", "alto")),
    "PL11": ("ertzaintza_x1", servicio("BMW X1 de la Ertzaintza", "todoterreno", 1, "policia", "ertzaintza", "normal")),
    "PL12": ("foral_x3", servicio("BMW X3 de la Policía Foral", "todoterreno", 1, "policia", "foral", "potente")),
    "PL15": ("local_madrid_outlander", servicio("Policía Municipal de Madrid", "todoterreno", 1, "policia", "local", "madrid", "normal")),
    "PL16": ("local_madrid_i3", servicio("BMW i3 de la Policía Municipal de Madrid", "utilitario", 1, "policia", "local", "madrid", "normal")),
    "PL18": ("local_barcelona_picasso", servicio("Guardia Urbana de Barcelona", "berlina", 1, "policia", "local", "barcelona", "normal")),
    "TX02": ("taxi_barcelona_caddy", dict(moderno("Taxi de Barcelona", "todoterreno", 2, "trabajo", "taxi", "barcelona"), colores=[])),
    "TX08": ("tesla_model_3", moderno("Tesla Model 3", "berlina", 5)),
    "TX09": ("autoescuela_ibiza", dict(moderno("SEAT Ibiza de autoescuela", "utilitario", 3, "trabajo", "autoescuela"), colores=[])),
    "TX10": ("correos_kangoo", dict(moderno("Furgoneta de Correos", "todoterreno", 4, "trabajo", "correos"), colores=[])),
    "TX12": ("funebre_bergadana", dict(moderno("Coche fúnebre", "berlina", 1, "trabajo", "lujo"), colores=[])),
    "TX13": ("camion_ebro_comida", camion("Ebro de los bocadillos", 1, "viejo", "comida", punta=80)),
    "FO09": ("camion_bomberos_unimog", camion("Unimog de bomberos forestales", 1, "bomberos")),
    "FO11": ("forestal_defender", servicio("Land Rover Defender del INFOCA", "todoterreno", 1, "trabajo", "forestal")),
    "FO13": ("camion_bomberos_ume", camion("Autobomba de la UME", 1, "bomberos", "ume")),
    "FO14": ("camion_grua_ume", camion("Grúa Luna de la UME", 1, "ume", punta=75)),
    "ME07": ("camion_mercadona", camion("Camión de Mercadona", 3, "supermercado")),
    "ME09": ("camion_mercadona_reparto", camion("Reparto a domicilio de Mercadona", 4, "supermercado", punta=110)),
    "BU03": ("autobus_escolar", camion("Autobús escolar", 2, "autobus")),
    "BU06": ("autobus_turistico", camion("Autobús turístico descubierto", 1, "autobus", punta=70)),
    "BU07": ("autobus_pegaso_6420", camion("Pegaso 6420 de Barcelona", 1, "autobus", "viejo", "historico", punta=70)),
}
# El resto de los que admite el juego, uno por línea. En `colores`, «-» es que va rotulado y no se tiñe.
with open(Path(__file__).with_name("espana.csv"), newline="") as f:
    for row in csv.DictReader(f):
        cfg = dict(nombre=row["nombre"], clase=row["clase"], frecuencia=int(row["frecuencia"]), etiquetas=tuple(row["etiquetas"].split()))
        cfg["colores"] = None if row["colores"] == "-" else row["colores"].split()
        ESPANA[row["codigo"]] = (row["carpeta"], cfg | (dict(punta=int(row["punta_kmh"])) if row["punta_kmh"] else {}))
# Los que se salen de lo corriente, para car-editor. El juego aún no los sabe llevar: `frecuencia` 0.
GRANDES = {}
with open(Path(__file__).with_name("espana_grandes.csv"), newline="") as f:
    for row in csv.DictReader(f):
        GRANDES[row["codigo"]] = row
        cfg = dict(nombre=row["nombre"], clase=row["clase"], frecuencia=0, etiquetas=tuple(row["etiquetas"].split()), kg=row["kg"])
        cfg["colores"] = None if row["colores"] == "-" else row["colores"].split()
        ESPANA[row["codigo"]] = (row["carpeta"], cfg | (dict(punta=int(row["punta_kmh"])) if row["punta_kmh"] else {}))
COCHES |= ESPANA
# Su segundo nivel de detalle trae por error los rótulos de la Guardia Civil: se parte del primero.
PRIMER_NIVEL = ("mossos_ranger",)

# Los que no tienen `Esmalte`: el material que hace de chapa.
SIN_ESMALTE = {"AP01": "Piel", "AP02": "Piel", "AP04": "Piel", "LV05": "Azul", "LV06": "Panel", "LV07": "Rojo", "LV11": "Panel", "LV12": "Panel"}
# De camuflaje: el dibujo se repite por toda la chapa y la lona.
CAMUFLADO, CAMUFLAJE = ("militar_vamtac",), ("Esmalte", "Lona")
# Cómo llama cada serie a la cadera de quien conduce, a sus ojos, al volante, y a sus pies y manos (izquierdos).
PUNTOS = dict(
    cadera=("Pelvis_DI", "Pelvis_D01", "Pelvis_Conductor", "D01", "Pelvis_DC", "Conductor", "Piloto", "Cabina", "RutaI"),
    ojos=("Ojos_D01", "CAM_Ojos_D01", "Ojos_Conductor", "Ojos_Cabina", "CAM_Ojos_Cabina", "Vista_Cabina", "Ojos_RutaI", "Vista_D01", "Ojos_DC", "CAM_Conductor"),
    volante=("Volante", "Volante_D01", "Volante_Cabina", "Volante_RutaI"),
    pie=("Pie_I", "Pie_D01_I", "Pie_D01I", "Pie_DII"),
    mano=("Puno_I", "Mano_D01_I", "Mano_D01_180", "Mano_I"),
)
# El suyo derecho.
DERECHO = {"Pie_I": "Pie_D", "Pie_D01_I": "Pie_D01_D", "Puno_I": "Puno_D", "Mano_D01_I": "Mano_D01_D", "Mano_D01_180": "Mano_D01_0", "Mano_I": "Mano_D"}
# De la cadera a los ojos, sentado (m). Donde hay menos es que el punto es la cadera; donde hay más, el asiento.
TORSO = 0.62
# Quien va en la cesta va de pie: no se pone a nadie.
SIN_CONDUCTOR = ("obra_plataforma", "obra_tijera")

PINTURA = ("Esmalte", "Interior_chapa", "Reverso")
VIDRIO = ("Cristal", "Vidrio_")
# Lo que alumbra. El espejo que hay detrás no: brillaría también de día.
FARO = ("Luz_cruce", "Luz_carretera", "Carretera", "Luz_cortas", "Luz_largas", "Foco_corto", "Foco_largo")
# Resplandores que el modelo enseña al encender: aquí taparían la luz.
APAGADO = ("Emisor_", "Destello")
# La manguera de carga: el autor la enseña solo al enchufarlo.
ENCHUFE = re.compile(r"(Conectar|Enchufar)_|Cable_(Carga|Traccion|Parcela)")
# Lo que recubre el vinilo de una ambulancia.
RECUBRE = ("Vinilo", "Luna_vinilada")
# La monorrueda de 1917 no tiene chapa: hace de pintura esto.
MADERA = "Barniz"
RUEDAS = ("Rueda_DI", "Rueda_DD", "Rueda_TI", "Rueda_TD", "Rueda_delantera", "Rueda_trasera", "Rueda_trasera_I", "Rueda_trasera_D", "Rueda_unica", "Rueda_I", "Rueda_D", "Corona")
RUEDA_ESPANA = re.compile(r"Rueda_([DT][ID]|TC|(Delantera|Trasera)(_[ID])?|Lateral|([A-Z][a-z]*)?\d[ID])")
# De noche van siempre encendidos: solo la luz de posición, no la de freno.
PILOTO = ("Posicion", "Luz_posicion", "Foco_posicion")
CALCA = ("Grafica_", "Esfera_", "Escala_", "Caratula_", "Rotulo_")
# Casillas para dibujos en la lámina de `convierte.py`: si hay más, los menores se quedan en su color medio.
DIBUJOS = 15
# Vinilos sueltos sobre la chapa: van como los letreros, algo por fuera y sin aligerar.
VINILO = ("Taxi_rojo",)
# Chapa rotulada, y su sitio en la lámina `pintura` de 2048 px: x, y, ancho y alto. Los colores lisos, en LISOS.
LAMINA = 2048
ROTULOS = {"Costado_I": (0, 0, 2048, 748), "Costado_D": (0, 748, 2048, 748), "Capot": (0, 1496, 1104, 552), "Posterior": (1104, 1496, 640, 552)}
LISOS, LISO = (1744, 1496), 64
# Las luces del puente: transparentes, para que se vea dentro el destello del juego.
SIRENA = ("Azul_I", "Azul_D")
# El rótulo de la panadería, sobre chapa ondulada que lo tapa a trozos.
ONDULADO = "Grafica_Soler"


def ficha(cfg, src, seat):
    f = src["ficha"]
    seat = "\n".join(f"{k} = {json.dumps(v)}" for k, v in seat.items())
    f = {**f, "pintura": src["esmalte"] if src["sin_esmalte"] else f.get("pintura") or src["esmalte"]}
    punta = f"punta_kmh = {cfg['punta']}\n" if "punta" in cfg else ""
    colores = ["propio"] if cfg["colores"] is None else ["#" + f["pintura"], *cfg["colores"]]
    year = f", {f['anio']}" if f.get("anio") else ""
    origin, author = "Vehículos 3D de España, https://github.com/Cdevida/vehiculos-3D-espa-a", "Cdevida (Vehículos 3D de España)"
    licence = '"CC-BY-4.0"   # hay que citar al autor. Modelo adaptado: aligerado y con ficha de conducción'
    return f"""# Hecha por tools/colecciones.py. Guía: https://github.com/NicoRuedaA/open-city/blob/main/docs/COCHES.md
nombre = {json.dumps(cfg["nombre"], ensure_ascii=False)}
conduce_como = "{cfg["clase"]}"
etiquetas = {json.dumps(list(cfg["etiquetas"]), ensure_ascii=False)}
frecuencia = {cfg["frecuencia"]}
colores = {json.dumps(colores)}
{punta}autor = {json.dumps(author, ensure_ascii=False)}
licencia = {licence}
procedencia = {json.dumps(f"{origin}, {f['modelo']}{year}", ensure_ascii=False)}
""" + (f"\n[{'montado' if cfg['clase'] == 'patinete' else 'conductor'}]\n{seat}\n" if seat else "")


def conduccion(cfg):
    """Empuje, agarre, freno y peso (con quien la lleva) de una moto, un quad o un kart, según lo que corre."""
    top = cfg["punta"]
    push, grip, weight = next(v for limit, *v in ((50, 2.5, 0.9, 140), (115, 3.8, 0.95, 200), (165, 5.5, 1.05, 260), (205, 7.0, 1.15, 290), (999, 9.0, 1.3, 290)) if top <= limit)
    if "bicicleta" in cfg["etiquetas"]:
        push, grip, weight = 1.6, 0.9, 90
    if "sidecar" in cfg["etiquetas"] or "quad" in cfg["etiquetas"]:
        weight += 90
    return f"""# Hecho por tools/colecciones.py. Solo lo que cambia respecto a su clase.
empuje = {push}
freno = {6.0 if top <= 50 else 9.0}
agarre = {grip}
masa_kg = {cfg.get("kg") or weight}.0
"""


# --- Dentro de Blender: un coche.


def rotulo(material):
    """Qué parte rotulada es: `Costado_S06_I` -> `Costado_I`."""
    part = material.split("_")
    key = part[0] + (f"_{part[2]}" if len(part) == 3 else "")
    return key if key in ROTULOS else None


def datos(folder):
    """La ficha de un modelo. A los de ESPANA se les deja solo lo que se usa igual que en los demás."""
    src = json.loads((folder / "Ficha.json").read_text())
    code = folder.name.split("_")[0]
    if code not in ESPANA:
        return src | dict(espana=False)
    f = src.get("ficha") if isinstance(src.get("ficha"), dict) else {}
    axles = src.get("ejes") if isinstance(src.get("ejes"), list) else []
    # «TX02 · Eurotaxi de Barcelona · Volkswagen Caddy» y «Ferrari F40 · 1987»: el código sobra.
    model = re.sub(r"^[A-Z]{2}\d\d · ", "", f.get("modelo") or src.get("modelo") or f.get("nombre") or src["nombre"])
    model = re.sub(r"^[A-Z]{2}\d\d_", "", model).replace("_", " ")
    return dict(espana=True, codigo=code, ficha=dict(modelo=model), ejes=[a for a in axles if "nombre" in a])


def one(folder, name, out, work, part=0, store=None):
    """Un coche; o, de los de `espana_grandes.csv`, una de sus partes. Lo que tienen en común se deja en `store`."""
    import bpy
    import numpy as np
    from mathutils import Matrix, Vector
    from mathutils.bvhtree import BVHTree

    import conjunto
    import convierte as cv

    big = GRANDES.get(folder.name.split("_")[0])
    label = f"{name}/remolque{part}" if part else name
    src, scale = datos(folder), shrink(folder)
    cfg = next(c for n, c in COCHES.values() if n == name)
    glb = next(folder.glob("*_LOD0.glb" if name in PRIMER_NIVEL else "*_LOD1.glb"))
    rides = cfg["clase"] == "patinete"
    budget = (PRESUPUESTO_MOTO if src["espana"] else PRESUPUESTO_PATINETE) if rides else PRESUPUESTO
    budget = PRESUPUESTO_PARTE if part else budget | dict(rueda=RUEDA_GRANDE.get(name, budget["rueda"]))
    if big:
        glb = conjunto.prepara(glb, [big["codigo"], *PREFIJOS.get(big["codigo"], [])], work / f"{name}-{part}.glb")
    if "decoracion" in cfg:
        glb = conjunto.retoca(glb, work / f"{name}-decorado.glb", lambda doc: decorate(doc, folder, cfg["decoracion"]))
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(glb))
    bpy.context.view_layer.update()
    head = glb.read_bytes()
    doc = json.loads(head[20:20 + int.from_bytes(head[12:16], "little")])

    # Los camiones llevan el número del modelo delante de cada nombre: `CM16_Volante`.
    # Los taxis dicen `Rueda_DelanteraI`, y no `Rueda_DI`.
    plain_name = lambda n: re.sub(r"^Rueda_([DT])(?:elant|ras)era([ID])$", r"Rueda_\1\2", re.sub(r"^[A-Z]{2}\d\d_" if src["espana"] else r"^(CM|PU)\d\d_", "", n))
    if big:
        plain_name = lambda n: n
    for ob in list(bpy.data.objects):
        ob.name = plain_name(ob.name)
    for n in doc["nodes"]:
        n["name"] = plain_name(n["name"])
    # El Defender lleva la carrocería de otra serie: `Auto_Techo` es su `Techo`.
    taken = {m["name"] for m in doc["materials"]}
    for m in doc["materials"]:
        short = m["name"].removeprefix("Auto_")
        if short != m["name"] and short not in taken:
            if m["name"] in bpy.data.materials:
                bpy.data.materials[m["name"]].name = short
            m["name"] = short
    skin = SIN_ESMALTE.get(folder.name.split("_")[0])
    if skin:
        bpy.data.materials[skin].name = "Esmalte"
        next(m for m in doc["materials"] if m["name"] == skin)["name"] = "Esmalte"
    axles = "Rueda_Eje_1_I" in bpy.data.objects
    hitch = bpy.data.objects.get("Articulacion")
    split = conjunto.Reparto(bpy, conjunto.partes(big)) if big else None
    if hitch and not big:
        # Con el remolque se van sus mangueras.
        loose = [hitch, *(o for o in bpy.data.objects if o.name.startswith(("Conexiones", "Conector_")))]
        gone = {o.name for h in loose for o in [h, *h.children_recursive]}
        for k in gone:
            bpy.data.objects.remove(bpy.data.objects[k])
        bpy.context.view_layer.update()

    def mean(texture):
        img = bpy.data.images[doc["images"][doc["textures"][texture["index"]]["source"]]["name"]]
        return img, cv.pixels(img, (32, 32)).reshape(-1, 4)

    # Sitio de cada pieza, para los que no traen sus puntos en la ficha.
    nodes = {o.name: list(o.matrix_world.translation) for o in bpy.data.objects}
    clear = {m["name"] for m in doc["materials"] if m.get("alphaMode") == "BLEND" or m["name"].startswith(VIDRIO)}
    camo = name in CAMUFLADO
    looks = {}
    for m in doc["materials"]:
        # Los demás rótulos de una ambulancia (`Vinilo__MC1_C`): no se usan, y Blender ni los carga.
        if "rotulo" in cfg and "__" in m["name"]:
            continue
        pbr = m.get("pbrMetallicRoughness", {})
        rgba, metal, rough = np.array(pbr.get("baseColorFactor", [1, 1, 1, 1.0])), pbr.get("metallicFactor", 1.0), pbr.get("roughnessFactor", 1.0)
        img = None
        if "baseColorTexture" in pbr:
            img, px = mean(pbr["baseColorTexture"])
            rgba[:3] *= cv.linear(px[:, :3]).mean(axis=0)
        if "metallicRoughnessTexture" in pbr:
            px = mean(pbr["metallicRoughnessTexture"])[1]
            rough, metal = rough * float(px[:, 1].mean()), metal * float(px[:, 2].mean())
        looks[m["name"]] = dict(rgba=rgba, metal=metal, rough=rough, img=img if m["name"].startswith(CALCA) or rotulo(m["name"]) or (camo and m["name"] in CAMUFLAJE) else None)

    wrapped = wrap_of(doc, cfg["rotulo"]) if "rotulo" in cfg else None
    if wrapped:
        for m, rgba in wrapped["colores"].items():
            looks[m]["rgba"][:3] = rgba
        (work / f"{name}-rotulo.png").write_bytes(chunk(head, doc, wrapped["imagen"]))
        wrapped["lamina"] = bpy.data.images.load(str(work / f"{name}-rotulo.png"))
        # Las lunas con vinilo no dejan ver nada: van como chapa.
        clear.discard("Luna_vinilada")
    enamel = looks[PINTURA[0] if PINTURA[0] in looks else MADERA]["rgba"][:3]
    src["esmalte"] = "".join(f"{round(float(c) * 255):02x}" for c in cv.encoded(enamel))
    src["sin_esmalte"] = "Esmalte" not in looks
    lettered = list(RECUBRE) if wrapped else list(CAMUFLAJE) if camo else [m for m in looks if rotulo(m)]
    drawn = set()

    # Lo que se arrastra lleva sus colores, no los que se elijan para el coche.
    plain_part = part and not split.parts[part - 1]["pintado"] and not lettered

    def kind_of(material, front):
        if material == "_chapa":
            return "pintura"
        if plain_part and material.startswith((*PINTURA, "Techo")):
            return "resto"
        if lettered and (material in lettered or material == "Techo"):
            return "pintura"
        if material == "Luz_taxi":
            return "faro"
        if material.startswith(PINTURA) or (material == MADERA and "Esmalte" not in looks) or (material == "Techo" and np.abs(looks[material]["rgba"][:3] - enamel).max() < 0.03):
            return "pintura"
        if material in clear:
            return "vidrio"
        if material in drawn:
            return "calca"
        if material.startswith(FARO) and front:
            return "faro"
        if material.startswith(PILOTO) and not front:
            return "piloto"
        return "resto"

    def wheel_of(ob):
        if big:
            return split.wheel.get(ob.name)
        while ob:
            # En una camioneta, `Rueda_delantera` es un adorno; las suyas van por ejes.
            if re.fullmatch(r"Rueda_Eje_\d_[ID]", ob.name) if axles else (RUEDA_ESPANA.fullmatch(ob.name) if src["espana"] else ob.name in RUEDAS):
                return ob.name
            ob = ob.parent
        return None

    # Todo en una lista de triángulos: sitio, normal, UV y material, por rueda o carrocería.
    soup = {}
    for ob in bpy.data.objects:
        if src["espana"] and ENCHUFE.match(ob.name):
            continue
        # Lo guardado o plegado viene encogido a nada.
        if ob.type != "MESH" or not len(ob.data.polygons) or abs(ob.matrix_world.determinant()) < 1e-9:
            continue
        pos, nor, uv, mats = cv.corners(ob, ob.data, Matrix.Identity(4))
        names = np.array([s.material.name for s in ob.material_slots])
        lit = np.char.startswith(names[mats].astype(str), APAGADO[0]) | np.char.startswith(names[mats].astype(str), APAGADO[1])
        if lit.any():
            pos, nor, uv, mats = (a[~lit] for a in (pos, nor, uv, mats))
        if big and not (part == 0 and ob.name in split.kind):
            mine = split.mine(ob.name, part, pos)
            pos, nor, uv, mats = (a[mine] for a in (pos, nor, uv, mats))
        if not len(pos):
            continue
        # El dorsal del Ferrari 250 viene del revés por la derecha.
        u, side = uv - uv[:, :1], names[mats] == "Grafica_Dorsal"
        mirrored = side & (u[:, 1, 0] * u[:, 2, 1] < u[:, 1, 1] * u[:, 2, 0])
        uv[mirrored, :, 0] = 1 - uv[mirrored, :, 0]
        aside = split.kind.get(ob.name) if big else None
        soup.setdefault(aside[1] if aside else wheel_of(ob) or "carroceria", []).append((pos, nor, uv, names[mats]))
    soup = {k: tuple(np.concatenate(a) for a in zip(*v)) for k, v in soup.items()}
    if name == "camion_pegaso_cisterna":
        looks["Deposito"] = looks["Satin"]
        soup["carroceria"] = close_tank(soup["carroceria"])
    if wrapped:
        # La célula sanitaria va completa por dentro y sus lunas no dejan verla: son dos tercios del modelo.
        cell, pos = src["acceso"], soup["carroceria"][0]
        lo = [cell["inicio"] + 0.05, -cell["ancho"] / 2 + 0.02, cell["suelo"] - 0.02]
        hi = [cell["fin"] - 0.05, cell["ancho"] / 2 - 0.02, cell["techo"]]
        hidden = ((pos > lo) & (pos < hi)).all(axis=(1, 2))
        soup["carroceria"] = tuple(a[~hidden] for a in soup["carroceria"])

    def tree(tris):
        return BVHTree.FromPolygons(tris.reshape(-1, 3).tolist(), np.arange(len(tris) * 3).reshape(-1, 3).tolist())

    def fan(elevations, around):
        return [Vector((math.cos(e) * math.cos(a), math.cos(e) * math.sin(a), math.sin(e)))
                for e in map(math.radians, elevations) for a in (2 * math.pi * i / around for i in range(around))]

    above, below = fan([-6, 8, 25, 50], 16) + [Vector((0, 0, 1))], fan([-35], 6) + [Vector((0, 0, -1))]

    def seen(pos, blockers, dirs, chosen, both):
        """Qué triángulos ve alguien desde `dirs`: 1 por delante, −1 solo por detrás, 0 nada."""
        out = np.zeros(len(pos), np.int8)
        normal = np.cross(pos[:, 1] - pos[:, 0], pos[:, 2] - pos[:, 0])
        size = np.linalg.norm(normal, axis=1)
        mid = pos.mean(axis=1)
        for i in np.flatnonzero(chosen & (size > 1e-10)):
            n = Vector(normal[i] / size[i])
            # Los grandes pueden asomar solo por una punta.
            spots = [mid[i]] if size[i] < 2e-3 else [mid[i], *(mid[i] * 0.3 + pos[i] * 0.7)]
            for side in (1, -1) if both else (1,):
                for p in spots:
                    at = Vector(p) + n * (side * 4e-4)
                    if any(d.dot(n) * side > 0.05 and blockers.ray_cast(at, d)[0] is None for d in dirs):
                        out[i] = side
                        break
                if out[i]:
                    break
        return out

    def with_neighbours(part, sight):
        """Suma los triángulos pegados a uno visto y casi en su mismo plano: sin ellos, los bordes finos salen a dientes."""
        pos, mat = part[0], np.unique(part[3], return_inverse=True)[1]
        corner = np.unique(np.round(pos.reshape(-1, 3), 4), axis=0, return_inverse=True)[1].reshape(-1, 3)
        normal = np.cross(pos[:, 1] - pos[:, 0], pos[:, 2] - pos[:, 0])
        normal /= np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-12)
        edges = np.sort(np.concatenate([corner[:, [0, 1]], corner[:, [1, 2]], corner[:, [2, 0]]]), axis=1)
        owner, order = np.tile(np.arange(len(pos)), 3), np.lexsort((edges[:, 1], edges[:, 0]))
        same = (edges[order][1:] == edges[order][:-1]).all(axis=1)
        a, b = owner[order][1:][same], owner[order][:-1][same]
        flat = (np.einsum("ij,ij->i", normal[a], normal[b]) > 0.8) & (mat[a] == mat[b])
        a, b = a[flat], b[flat]
        out = sight.copy()
        for _ in range(2):
            before = out.copy()
            for x, y in ((a, b), (b, a)):
                new = (before[x] == 0) & (before[y] != 0)
                out[x[new]] = before[y[new]]
        return out

    def turned(part, sight):
        """Se queda con lo visto y da la vuelta a lo que solo se ve por detrás."""
        pos, nor, uv, mat = (a[sight != 0].copy() for a in part)
        back = sight[sight != 0] < 0
        pos[back], nor[back], uv[back] = pos[back][:, ::-1], -nor[back][:, ::-1], uv[back][:, ::-1]
        return pos, nor, uv, mat

    def lighten(part, budget):
        """Aligera material a material; los dibujos y las piezas mínimas se quedan enteros."""
        pos, _, uv, mat = part
        if not len(pos):
            return part  # Una tabla de una rueda no tiene nada dentro.
        ratio = min(1.0, budget / max(len(pos), 1))
        out = []
        for m in np.unique(mat):
            sel = mat == m
            one = tuple(a[sel] for a in part[:3])
            if ratio < 0.98 and sel.sum() > 60 and not m.startswith((*CALCA, *FARO, *VINILO, "Reflector", *ENTEROS.get(name, ()))):
                one = cv.simplify(one, ratio, (wrapped is not None and m in RECUBRE) or (camo and m in CAMUFLAJE))
            out.append((*one, np.full(len(one[0]), m)))
        return tuple(np.concatenate(a) for a in zip(*out))

    if big:
        if not part:
            store["orugas"] = conjunto.orugas(split, soup, looks, lighten, bpy.data.objects)
            store["fuelles"] = conjunto.fuelles(split, soup, looks)
        soup = {k: v for k, v in soup.items() if k == "carroceria" or k in split.wheel.values()}
        wheels_n = len(soup) - 1
        if not wheels_n:
            # `convierte.py` pide ruedas: dos dados escondidos dentro del vehículo.
            lo, hi = soup["carroceria"][0].reshape(-1, 3).min(axis=0), soup["carroceria"][0].reshape(-1, 3).max(axis=0)
            for side, y in (("I", -0.1), ("D", 0.1)):
                soup[f"Rueda_fantasma_{side}"] = conjunto.dado([(lo[0] + hi[0]) / 2, y, lo[2] + 0.3 * (hi[2] - lo[2])], soup["carroceria"][3][0])
        budget = budget | dict(rueda=int(min(budget["rueda"], max(900, 60000 / max(wheels_n, 1)))))
    body = soup["carroceria"]
    glass = np.isin(body[3], sorted(clear))
    # Un dibujo pegado no tapa el panel de detrás: alrededor de las letras es transparente.
    stuck = np.char.startswith(body[3].astype(str), CALCA[0])
    for k in CALCA[1:]:
        stuck |= np.char.startswith(body[3].astype(str), k)
    solid, whole = tree(body[0][~glass & ~stuck]), tree(body[0][~stuck])
    every = np.ones(len(glass), bool)
    # De las lunas, solo la cara de fuera; lo demás, según se vea a la intemperie, por las lunas o por debajo.
    outside = seen(body[0], whole, above, every, False)
    outside[~glass & (outside == 0)] = seen(body[0], whole, above, ~glass & (outside == 0), True)[~glass & (outside == 0)]
    outside = with_neighbours(body, outside)
    outside[body[3] == ONDULADO] = 1
    inside = seen(body[0], solid, above, ~glass & (outside == 0), True)
    inside = np.where(outside != 0, 0, with_neighbours(body, inside)).astype(np.int8)
    under = seen(body[0], whole, below, ~glass & (outside == 0) & (inside == 0), False)
    parts = [lighten(turned(body, s), budget[k]) for k, s in (("fuera", outside), ("dentro", inside), ("bajos", under))]
    shell = tuple(np.concatenate(a) for a in zip(*parts))
    # Dos modelos de rueda como mucho: la de delante a la derecha y, si es otra, la de atrás. De los demás
    # sitios solo interesa dónde están.
    spot = {k: (w[0].reshape(-1, 3).min(axis=0) + w[0].reshape(-1, 3).max(axis=0)) / 2 for k, w in soup.items() if k != "carroceria"}
    double = {f"Rueda_{e['nombre']}_{s}" for e in src.get("ejes", []) if e.get("gemelas") for s in "ID"}
    high = {k: float(np.ptp(soup[k][0][..., 2])) for k in spot}
    if src["espana"] and not rides and not big:
        # Una carretilla: las de delante, mayores que las de atrás.
        first = high[min(spot, key=lambda k: spot[k][0])]
        double |= {k for k in spot if abs(high[k] / first - 1) > 0.05}
    if big:
        double = split.second & set(spot)
    elif rides and len({round(p[0], 2) for p in spot.values()}) > 1:
        # El origen no siempre está entre las ruedas: en la de reparto, es el eje de delante.
        along = [p[0] for p in spot.values()]
        double = {k for k, p in spot.items() if p[0] > (min(along) + max(along)) / 2}
    right = lambda names: min(names, key=lambda k: (spot[k][1] < -0.05, round(spot[k][0], 2), -spot[k][1]))
    chosen = {right(set(spot) - double)} | ({right(double & set(spot))} if double & set(spot) else set())
    # Mirando a −X, la derecha es +Y. La que va sola en el centro vale por las dos.
    assert all(spot[k][1] > -0.05 for k in chosen), f"rueda del lado que no es: {chosen}"
    wheels = {}
    for k, w in soup.items():
        if k != "carroceria":
            wheels[k] = lighten(turned(w, seen(w[0], tree(w[0]), above + below, np.ones(len(w[0]), bool), True)), budget["rueda"]) if k in chosen else w
    if not np.isin([kind_of(m, True) for m in np.unique(shell[3])], "pintura").any():
        # Sin chapa que pintar: una mota, que `convierte.py` la pide.
        looks["_chapa"] = dict(rgba=np.array([*enamel, 1.0]), metal=0.3, rough=0.3, img=None)
        mote = shell[0][0, 0] + np.array([[[0, 0, 0], [1e-3, 0, 0], [0, 1e-3, 0]]])
        shell = tuple(np.concatenate([a, b.astype(a.dtype) if a.dtype.kind == "f" else b]) for a, b in zip(shell, (mote, np.tile([0.0, 0.0, 1.0], (1, 3, 1)), np.zeros((1, 3, 2)), np.array(["_chapa"]))))
    print(f"## {label}: de {len(body[0])} triángulos se ven {(outside != 0).sum()} por fuera, {(inside != 0).sum()} por las lunas y {(under != 0).sum()} por debajo; quedan {[len(p[0]) for p in parts]} y {[len(wheels[k][0]) for k in chosen]} de rueda")

    area = {}
    for pos, _, _, mat in [shell, *(wheels[k] for k in chosen)]:
        size = np.linalg.norm(np.cross(pos[:, 1] - pos[:, 0], pos[:, 2] - pos[:, 0]), axis=1)
        for m in np.unique(mat):
            if m.startswith(CALCA) and looks[m]["img"]:
                area[m] = area.get(m, 0) + size[mat == m].sum()
    drawn.update(sorted(area, key=area.get, reverse=True)[:DIBUJOS])

    # Escena limpia, de frente a −Y y centrada a lo largo, con los nombres de `convierte.py`.
    middle = (shell[0][..., 0].min() + shell[0][..., 0].max()) / 2
    axle = np.mean([(w[0][..., 0].min() + w[0][..., 0].max()) / 2 for w in wheels.values()])
    turn = np.array([[0, -1, 0], [1, 0, 0], [0, 0, 1]], float)
    for ob in list(bpy.data.objects):
        bpy.data.objects.remove(ob)
    made, plain = {}, {}
    sheet = np.ones((LAMINA, LAMINA, 4), np.float32)
    places = {m: (0, 0, LAMINA, LAMINA - LISO) if wrapped or camo else ROTULOS[rotulo(m)] for m in lettered}
    for m in lettered[:1] if wrapped or camo else lettered:
        x, y, w, h = places[m]
        # Un borde repetido, para que de lejos no se mezcle con el de al lado.
        sheet[y:y + h, x:x + w] = np.pad(cv.pixels(wrapped["lamina"] if wrapped else looks[m]["img"], (w - 8, h - 8)), ((4, 4), (4, 4), (0, 0)), "edge")
    for i, m in enumerate(m for m in looks if (m.startswith(PINTURA) or m == "Techo") and not (camo and m in lettered)):
        x, y = (i * LISO, LAMINA - LISO) if wrapped or camo else (LISOS[0] + i % 4 * LISO, LISOS[1] + i // 4 * LISO)
        sheet[y:y + LISO, x:x + LISO, :3] = cv.encoded(looks[m]["rgba"][:3])
        plain[m] = ((x + LISO / 2) / LAMINA, (y + LISO / 2) / LAMINA)
    if lettered:
        letters = bpy.data.images.new("rotulos", LAMINA, LAMINA)
        letters.pixels.foreach_set(sheet.ravel())
        letters.pack()

    def on_sheet(uv, mat):
        """De la UV de cada chapa a su sitio en la lámina."""
        uv = uv.copy()
        for m in np.unique(mat):
            sel = mat == m
            if m in plain:
                uv[sel] = plain[m]
            elif m in lettered:
                x, y, w, h = places[m]
                uv[sel] = (np.array([x, y]) + 4 + cv.wrap(uv[sel])[0] * [w - 8, h - 8]) / LAMINA
        return uv

    def material(kind, m):
        if kind == "pintura" and lettered:
            m = "Esmalte"
        if (kind, m) in made:
            return made[kind, m]
        look, mat = looks[m], bpy.data.materials.new(f"{kind}_{m}")
        mat.use_nodes = True
        node = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
        node.inputs["Base Color"].default_value = (*look["rgba"][:3], 1)
        node.inputs["Alpha"].default_value = look["rgba"][3]
        node.inputs["Metallic"].default_value, node.inputs["Roughness"].default_value = look["metal"], look["rough"]
        if kind == "vidrio" and m in SIRENA:
            node.inputs["Alpha"].default_value = 0.45
        if kind == "calca" or (kind == "pintura" and lettered):
            mat.node_tree.nodes.new("ShaderNodeTexImage").image = look["img"] if kind == "calca" else letters
        made[kind, m] = mat
        return mat

    def build(label, part):
        pos, nor, uv, mat = part
        kinds = ["vidrio" if label.startswith("sirena") else kind_of(m, x < axle) for m, x in zip(mat, pos[..., 0].mean(axis=1))]
        if lettered:
            uv = on_sheet(uv, mat)
        keys = sorted(set(zip(kinds, mat)))
        me = bpy.data.meshes.new(label)
        # Letreros y matrículas, 3 mm por fuera: la chapa aligerada ya no pasa justo por debajo.
        lift = np.where(mat == ONDULADO, 0.016, np.where((np.array(kinds) == "calca") | np.isin(mat, VINILO), 0.003, 0.0))
        at = (pos + nor * lift[:, None, None]).reshape(-1, 3) - [middle, 0, 0]
        me.from_pydata((at @ turn.T).tolist(), [], np.arange(len(at)).reshape(-1, 3).tolist())
        for k in keys:
            me.materials.append(material(*k))
        index = {k: i for i, k in enumerate(keys)}
        me.polygons.foreach_set("material_index", [index[k] for k in zip(kinds, mat)])
        me.uv_layers.new().data.foreach_set("uv", uv.astype(np.float32).ravel())
        me.normals_split_custom_set((nor.reshape(-1, 3) @ turn.T).tolist())
        ob = bpy.data.objects.new(label, me)
        bpy.context.scene.collection.objects.link(ob)

    lamps = np.zeros(len(shell[0]), bool)
    if "policia" in cfg["etiquetas"]:
        # Las de la calandra, más abajo, se quedan de adorno.
        lamps = np.isin(shell[3], SIRENA) & (shell[0][..., 2].mean(axis=1) > 0.85 * shell[0][..., 2].max())
        build("sirena", tuple(a[lamps] for a in shell))
    build("carroceria", tuple(a[~lamps] for a in shell))
    for k, w in wheels.items():
        build("rueda2_" + k.lower() if big and k in double else k.lower().replace("rueda", "rueda2", 1) if k in double else "rueda_" + k.lower(), w)
    work.mkdir(parents=True, exist_ok=True)
    blend = work / f"{label.replace('/', '-')}.blend"
    bpy.ops.wm.save_as_mainfile(filepath=str(blend), copy=True)

    # Un sidecar o una rueda de más a un lado mueven el centro.
    aside = float(np.mean([p[1] for p in spot.values()]))
    aside = aside if abs(aside) > 0.02 else 0.0
    game = lambda p: [round(float(p[1] - aside) * scale, 3), round(float(p[2]) * scale + cv.GROUND_Y, 3), round(float(p[0] - middle) * scale, 3)]
    dest = out / label
    setup = dict(own=True, scale=scale, wheels=len(wheels), paint="tal cual" if lettered else None, atlas=1024) | (dict(floor=0.0) if big else {})
    if big:
        full = shell[0].reshape(-1, 3)
        store.setdefault("partes", []).append(dict(medio=float(middle), lado=aside, caja=(full.min(axis=0), full.max(axis=0)), ruedas=[split.box[w] for w in split.wheels(part)]))
        store["corte"] = split.parts
    if part:
        cv.convert(label, setup, blend, out)
        (dest / "ficha.toml").unlink()
        return

    def finish(seat):
        dest.mkdir(parents=True, exist_ok=True)
        (dest / "ficha.toml").write_text(ficha(cfg, src, seat))
        if rides and src["espana"]:
            (dest / "conduccion.toml").write_text(conduccion(cfg))
        cv.convert(name, setup, blend, out)

    spot_of = lambda what: next((k for k in PUNTOS[what] if k in nodes), None)
    if src["espana"]:
        # La cadera de quien va sentado, medida desde los ojos: unas series dan la cadera y otras el asiento.
        key = next((k for k in (f"Pelvis_{src['codigo']}_D01",) if k in nodes), None) or spot_of("cadera")
        sit = list(nodes[key]) if key else [0, 0, 0]
        if key and "Pelvis" not in key:
            eyes = nodes.get(spot_of("ojos"))
            sit[2] += min(max(eyes[2] - sit[2] - TORSO, 0), 0.1) if eyes else 0.08
    if name in SIN_CONDUCTOR or (big and not rides and sit[2] < 0.3):
        return finish({})
    if rides and big:
        # Se lleva a pie, empujando: la cadera, a su altura y detrás de los mangos.
        grips = [nodes[k] for k in ("Mano_mango_I", "Mano_mango_D") if k in nodes]
        behind = max(shell[0][..., 0].max(), 0) + 0.3
        grips = grips or [[behind - 0.36, y, 1.0] for y in (-0.24, 0.24)]
        return finish(dict(cadera=game([behind + 0.1, 0, 0.93]), pies=[game([behind + 0.1 + x, y, 0.0]) for x, y in ((-0.18, -0.1), (0.18, 0.1))], sentado=False, manos=[game(p) for p in grips]))
    if rides and src["espana"]:
        feet, hands = spot_of("pie"), spot_of("mano")
        # La de Correos y los históricos no dicen dónde van los pies.
        feet = [nodes[feet], nodes[DERECHO[feet]]] if feet else [[sit[0] - 0.42, sit[1] + y, sit[2] - 0.45] for y in (-0.14, 0.14)]
        if not hands and "Manillar" in nodes:
            bar = nodes["Manillar"]
            reach = max(bar[0], sit[0] - 0.55)
            hands = [[reach, bar[1] + y, max(bar[2], sit[2] + 0.12)] for y in (-0.27, 0.27)]
        else:
            hands = [nodes[hands], nodes[DERECHO[hands]]]
        return finish(dict(cadera=game(sit), pies=[game(p) for p in feet], sentado=True, manos=[game(p) for p in hands]))
    if rides:
        seat = dict(cadera=game(nodes["IK_Pelvis"]), pies=[game(nodes["IK_Pie_I"]), game(nodes["IK_Pie_D"])], sentado=nodes["IK_Pelvis"][2] - nodes["IK_Pie_I"][2] < 0.85)
        if "IK_Mano_I" in nodes:
            seat["manos"] = [game(nodes["IK_Mano_I"]), game(nodes["IK_Mano_D"])]
        return finish(seat)
    # El puesto de conducción, de los puntos del modelo a los ejes del juego.
    points = {k: v["centro"] for part in ("mecanismos", "anclajes") for k, v in src.get(part, {}).items()}
    points.update({p["nombre"]: p["posicion"] for p in src.get("pivotes", [])})
    axes = {n["name"]: n["extras"]["eje"] for n in doc["nodes"] if "eje" in n.get("extras", {})}
    if isinstance(src.get("nodos"), dict):
        # Camiones y camionetas: del pedal, el tobillo queda algo detrás y más abajo.
        points.update({k: nodes[k] for k in ("Volante", "Conductor")})
        points["Pie_Freno"] = [nodes["Freno"][0] + 0.08, nodes["Freno"][1], nodes["Freno"][2] - 0.12]
        axes["Volante"] = src["nodos"]["Volante"]["eje"]
    if src["espana"]:
        points["Conductor"] = sit
        # La tapabaches y la Bobcat van con palancas: las manos, a su altura.
        points["Volante"] = nodes.get(spot_of("volante")) or [sit[0] - 0.42, sit[1], sit[2] + 0.2]
        axes.setdefault("Volante", [0.891, 0.454, 0.0])
        # En los de reparto `Freno` es la luz, y el pie va en `Pie_freno`.
        foot = next((k for k in ("Pie_Freno", "Pie_D01I", "Pie_freno") if k in nodes), None)
        if foot:
            points["Pie_Freno"] = nodes[foot]
        elif "Freno" in nodes:
            points["Pie_Freno"] = [nodes["Freno"][0] + 0.08, nodes["Freno"][1], nodes["Freno"][2] - 0.12]
    axes.update({p["nombre"]: p.get("eje") for p in src.get("pivotes", [])})
    axes.update({k: v.get("eje") for k, v in src.get("mecanismos", {}).items()})
    if isinstance(src.get("acceso"), list):
        # Los de lujo: el asiento que cae detrás del volante, que en algunos está a la derecha.
        points.update({k: nodes[k] for k in ("Volante", "Pie_Freno")})
        points["Pelvis_DI"] = min((a["cadera"] for a in src["acceso"]), key=lambda c: (abs(c[1] - nodes["Volante"][1]) > 0.15, c[0]))
    hip = next(points[k] for k in ("Pelvis_DI", "Conductor") if k in points)
    ax, ay = axes["Volante"][0], axes["Volante"][1]
    rim = next((b for k in PUNTOS["volante"] for b in (glb_bounds(doc, k + "_partes"), glb_bounds(doc, k)) if b), None)
    rim = (wheel_size(rim) if rim else 0.18) * scale
    foot = points.get("Pie_Freno")
    if foot is None:
        pedal = glb_bounds(doc, "Pedal_freno_partes")
        # Los pedales de los históricos cuelgan de su punto de giro: el pie va en la punta.
        foot = [points["Pedal_freno"][0] + pedal[1][0] + 0.03, 0, points["Pedal_freno"][2] + pedal[0][1] + 0.04] if pedal else [hip[0] - 0.62, 0, hip[2] - 0.28]
    # En los estrechos, algo hacia el centro: si no, el codo atraviesa la puerta.
    side = 1 if hip[1] > 0 else -1
    gaps = [d for up in (0.2, 0.3) for d in [solid.ray_cast(Vector((hip[0] + 0.02, hip[1], hip[2] + up)), Vector((0, side, 0)))[3]] if d]
    hip = [hip[0], hip[1] - side * min(max(CODO - min(gaps, default=CODO), 0), 0.12), hip[2]]
    top = solid.ray_cast(Vector((hip[0] + 0.12, hip[1], hip[2] + 0.45)), Vector((0, 0, 1)))[0]
    print(f"## {name}: del asiento a la puerta, {[round(g, 2) for g in gaps]} m")
    seat = dict(
        cadera=game(hip),
        espalda=0.22,
        techo=round((top.z if top else hip[2] + 1.2) * scale + cv.GROUND_Y - 0.015, 3),
        volante=game(points["Volante"]),
        radio_volante=round(rim, 3),
        subida_volante=[0.0, round(abs(ax) * rim, 3), round(-abs(ay) * rim, 3)],
        pedales=[game(foot)[1], game(foot)[2]],
    )
    finish(seat)


def chunk(head, doc, image):
    """Los bytes de una imagen metida en el `.glb`."""
    view = doc["bufferViews"][doc["images"][image]["bufferView"]]
    start = 20 + int.from_bytes(head[12:16], "little") + 8 + view.get("byteOffset", 0)
    return head[start:start + view["byteLength"]]


def wrap_of(doc, code):
    """Un rótulo de una ambulancia: su dibujo y el color de lo que no lleva vinilo."""
    first = doc["extensions"]["KHR_materials_variants"]["variants"][0]["name"] == code
    mats = {m["name"].split("__")[0]: m["pbrMetallicRoughness"] for m in doc["materials"] if m["name"].endswith("__" + code) or (first and "__" not in m["name"])}
    image = doc["textures"][mats["Vinilo"]["baseColorTexture"]["index"]]["source"]
    return dict(imagen=image, colores={m: mats[m]["baseColorFactor"][:3] for m in ("Esmalte", "Techo") if m in mats})


def decorate(doc, folder, skin):
    """Deja solo una de las decoraciones de un vehículo de reparto, sin lo que esa esconde ni sus dibujos vacíos."""
    hidden = json.loads((folder / "Skins" / skin / "Skin.json").read_text())["ocultar"]
    number = [v["name"] for v in doc["extensions"]["KHR_materials_variants"]["variants"]].index(skin)
    names = [m["name"] for m in doc["materials"]]
    used = {}
    for node in doc["nodes"]:
        if node["name"] in hidden:
            node.pop("mesh", None)
    for mesh in doc["meshes"]:
        kept = []
        for prim in mesh["primitives"]:
            maps = prim.pop("extensions", {}).get("KHR_materials_variants", {}).get("mappings", [])
            m = next((x["material"] for x in maps if number in x["variants"]), prim["material"])
            # Sin rotular, las láminas de la decoración son transparentes enteras.
            if skin == "SinRotular" and names[m].startswith(f"{skin}__Grafica_"):
                continue
            prim["material"] = used.setdefault(m, len(used))
            kept.append(prim)
        mesh["primitives"] = kept
    # Una malla sin nada no es válida: se quita de su pieza.
    for node in doc["nodes"]:
        if "mesh" in node and not doc["meshes"][node["mesh"]]["primitives"]:
            del node["mesh"]
    doc["materials"] = [doc["materials"][m] for m in used]
    del doc["extensions"]["KHR_materials_variants"]
    for m in doc["materials"]:
        m["name"] = m["name"].removeprefix(f"{skin}__")
        # La franja de los costados es chapa: se tiñe con ella.
        if m["name"] == "Franja":
            m["name"] = "Esmalte_franja"


def measures(folder):
    """Largo, ancho y alto con todo puesto, si la ficha los trae; si no, los de catálogo."""
    code = folder.name.split("_")[0]
    if code in ESPANA:
        file = folder.parents[1] / "Vistas" / "medidas.json"
        sizes = json.loads(file.read_text()) if file.exists() else {}
        if code in sizes:
            return dict(zip(("largo", "ancho", "alto"), sizes[code]["x_y_z_m"]))
    src = json.loads((folder / "Ficha.json").read_text())
    levels = src.get("niveles", {})
    if any("Remolque" in k for k in src.get("nodos", {})):
        return {}  # Con remolque no se sabe: ya lo dirá el validador.
    box = levels.get("1", {}) if isinstance(levels, dict) else next((l for l in levels if l.get("nivel") == 1), {})
    if "limites" in box:
        lo, hi = box["limites"]
        return dict(zip(("largo", "ancho", "alto"), (b - a for a, b in zip(lo, hi))))
    return {k: src["ficha"][k] for k in ("largo", "ancho")}


def limits(folder):
    clase = COCHES[folder.name.split("_")[0]][1]["clase"]
    return dict(zip(("largo", "ancho", "alto"), MEDIDAS.get(clase, COCHE)))


def shrink(folder):
    """Escala: 1, o lo justo para que quepa uno que se pasa por muy poco."""
    if folder.name.split("_")[0] in GRANDES:
        return 1.0
    size = measures(folder)
    over = max((size[k] / top for k, (_, top) in limits(folder).items() if k in size), default=1)
    return 0.998 / over if 1 < over <= 1 + ENCOGE else 1.0


def glb_bounds(doc, name):
    """Caja de una pieza en sus propios ejes (Y arriba), o nada si no está."""
    node = next((n for n in doc["nodes"] if re.fullmatch(name + r"(_\d+)?", n.get("name", "")) and "mesh" in n), None)
    if node is None:
        return None
    acc = [doc["accessors"][p["attributes"]["POSITION"]] for p in doc["meshes"][node["mesh"]]["primitives"]]
    return [min(a["min"][i] for a in acc) for i in range(3)], [max(a["max"][i] for a in acc) for i in range(3)]


def wheel_size(box):
    """Radio al centro del aro: el volante mide lo mismo de lado a lado gire como gire."""
    return (box[1][2] - box[0][2]) / 2 - 0.012


# --- Fuera de Blender: todos.


def main():
    import argparse

    cli = argparse.ArgumentParser(prog="colecciones.py")
    cli.add_argument("coleccion", type=Path)
    cli.add_argument("--salida", type=Path, default=HERE.parent / "listos")
    cli.add_argument("--solo", nargs="*", default=[])
    cli.add_argument("--a-la-vez", type=int, default=4)
    cli.add_argument("--trabajo", type=Path, default=Path(".cache/coches-colecciones"))
    cli.add_argument("--rehacer", action="store_true", help="vuelve a hacer los que ya están, con su ficha")
    a = cli.parse_args()
    jobs = []
    for file in sorted(a.coleccion.rglob("Ficha.json")):
        key = file.parent.name.split("_")[0]
        if key not in COCHES or (a.solo and COCHES[key][0] not in a.solo):
            continue
        name, size, scale = COCHES[key][0], measures(file.parent), shrink(file.parent)
        wrong = [f"{size[k]:.2f} m de {k}" for k, (lo, hi) in limits(file.parent).items() if key not in GRANDES and k in size and not lo <= size[k] * scale <= hi]
        if wrong:
            print(f"-- {name}: aparte, mide {' y '.join(wrong)}")
        elif (a.salida / name).exists() and not a.rehacer:
            print(f"-- {name}: ya está, no se toca")
        else:
            jobs.append((file.parent, name))
    a.trabajo.mkdir(parents=True, exist_ok=True)

    def run(job):
        folder, name = job
        cmd = ["blender", "-b", "--factory-startup", "--python-exit-code", "1", "--python", __file__, "--", "--uno",
               str(folder.resolve()), name, str(a.salida.resolve()), str(a.trabajo.resolve())]
        done = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, env={**os.environ, "OMP_NUM_THREADS": "2"})
        (a.trabajo / f"{name}.log").write_text(done.stdout)
        lines = [l for l in done.stdout.splitlines() if l.startswith("##")]
        print("\n".join(lines) if done.returncode == 0 else f"!! {name}: ha fallado, mira {a.trabajo / name}.log", flush=True)
        return done.returncode == 0

    with ThreadPoolExecutor(a.a_la_vez) as pool:
        ok = list(pool.map(run, jobs))
    print(f"Hechos {sum(ok)} de {len(jobs)}")
    sys.exit(0 if all(ok) else 1)


if __name__ == "__main__":
    if "--uno" in sys.argv:
        sys.path.insert(0, str(HERE))
        folder, name, out, work = sys.argv[sys.argv.index("--uno") + 1:]
        big = GRANDES.get(Path(folder).name.split("_")[0])
        store = {}
        for part in range(1 + (len(big["partes"].split()) if big else 0)):
            one(Path(folder), name, Path(out), Path(work), part, store)
        if big:
            import conjunto
            import convierte

            conjunto.escribe(Path(out) / name, big, store["corte"], store["partes"], store, convierte)
    else:
        main()

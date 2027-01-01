"""Pruebas de tools/benchmark.py: solo funciones puras, nunca lanza el juego."""
import io, json, os, sys, tempfile, unittest
from contextlib import redirect_stdout
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import benchmark


def stats(fps=94.0, low=59.0, p99=16.9, pasa=True):
    return {"fps_mean": fps, "fps_1pct_low": low, "p99_ms": p99, "passes_60fps": pasa}


def corrida(scenario="tour", city="palma", quality="alta", gpu="GPU T", load=1400.0, **kw):
    r = {"scenario": scenario, "city": city, "quality": quality, "load_ms": load, "stats": stats(**kw)}
    if gpu:
        r["gpu"] = {"name": gpu, "backend": "Metal", "device_type": "IntegratedGpu"}
    return r


def informe(runs, cpu="CPU T"):
    return {
        "schema_version": 1,
        "machine": {"os": "macos", "os_version": "1.0", "arch": "arm64",
                    "cpu": cpu, "cores": 8, "ram_gb": 16},
        "git": {"commit": "abc1234", "dirty": False},
        "config": {"city": "palma", "resolution": "1920x1080", "seconds": 12, "gpu_passes": False},
        "runs": runs,
        "summary": benchmark.summarize(runs),
    }


def escribe(carpeta, obj, nombre):
    ruta = Path(carpeta) / nombre
    ruta.write_text(json.dumps(obj), encoding="utf-8")
    return ruta


class TestVistas(unittest.TestCase):
    """La ristra OC_BENCH_TOUR sale de vistas.json, sin duplicar coordenadas."""

    def test_palma(self):
        paradas = benchmark.tour_stops("palma")
        self.assertEqual(paradas, "|".join(benchmark.VISTAS["palma"].values()))
        self.assertIn("376.0,40.0,300.0;384.0,20.0,200.0", paradas)

    def test_formato_de_cada_parada(self):
        for city, vistas in benchmark.VISTAS.items():
            paradas = benchmark.tour_stops(city).split("|")
            self.assertEqual(len(paradas), len(vistas), city)
            for parada in paradas:
                pos, _, mira = parada.partition(";")
                self.assertEqual(len(pos.split(",")), 3, parada)
                self.assertEqual(len(mira.split(",")), 3, parada)

    def test_ciudad_sin_vistas(self):
        self.assertIsNone(benchmark.tour_stops("burgo_de_osma"))
        self.assertIsNone(benchmark.tour_stops("no_existe", vistas={}))


class TestFiltroEscenarios(unittest.TestCase):
    """Sin parcelas no hay `interiores`; sin vistas no hay `ciudad`; y avisa, no falla."""

    def test_santander_real_sin_interiores(self):
        que_si, avisos = benchmark.filter_scenarios(list(benchmark.ESCENARIOS), benchmark.ROOT, "santander")
        self.assertEqual(que_si, ["ciudad", "multitud"])
        self.assertTrue(any("interiores" in a for a in avisos))

    def test_palma_real_los_tres(self):
        que_si, avisos = benchmark.filter_scenarios(list(benchmark.ESCENARIOS), benchmark.ROOT, "palma")
        self.assertEqual(que_si, ["interiores", "ciudad", "multitud"])
        self.assertEqual(avisos, [])

    def test_sin_parcelas(self):
        with tempfile.TemporaryDirectory() as d:
            (Path(d) / "ciudades" / "x").mkdir(parents=True)
            que_si, avisos = benchmark.filter_scenarios(["interiores", "multitud"], d, "x")
            self.assertEqual(que_si, ["multitud"])
            self.assertTrue(avisos)

    def test_con_parcelas_y_sin_vistas(self):
        with tempfile.TemporaryDirectory() as d:
            parcels = Path(d) / "ciudades" / "x" / "parcels"
            parcels.mkdir(parents=True)
            (parcels / "p.bin").write_bytes(b"1")
            que_si, avisos = benchmark.filter_scenarios(list(benchmark.ESCENARIOS), d, "x", vistas={})
            self.assertEqual(que_si, ["interiores", "multitud"])
            self.assertTrue(any("ciudad" in a for a in avisos))

    def test_parcels_vacio_cuenta_como_nada(self):
        with tempfile.TemporaryDirectory() as d:
            (Path(d) / "ciudades" / "x" / "parcels").mkdir(parents=True)
            que_si, _ = benchmark.filter_scenarios(["interiores"], d, "x")
            self.assertEqual(que_si, [])


class TestResumen(unittest.TestCase):
    def test_puntuacion_y_veredictos(self):
        s = benchmark.summarize([corrida(quality="alta", fps=90.0), corrida(quality="media", fps=100.0)])
        self.assertEqual(s["score"], 95.0)
        self.assertEqual(s["verdicts"], {"baja": None, "media": "bien", "alta": "bien"})
        self.assertEqual((s["runs_ok"], s["runs_failed"]), (2, 0))

    def test_uno_no_pasa_los_60(self):
        s = benchmark.summarize([corrida(quality="alta"), corrida(quality="alta", fps=40.0, pasa=False)])
        self.assertEqual(s["verdicts"]["alta"], "mal")
        self.assertEqual(s["runs_ok"], 2)

    def test_corridas_fallidas_fuera(self):
        s = benchmark.summarize([corrida(), {"scenario": "tour", "city": "palma", "quality": "alta", "error": "x"}])
        self.assertEqual((s["runs_ok"], s["runs_failed"]), (1, 1))
        self.assertEqual(s["score"], 94.0)

    def test_sin_nada(self):
        s = benchmark.summarize([])
        self.assertIsNone(s["score"])
        self.assertEqual(s["verdicts"], {q: None for q in benchmark.CALIDADES})


class TestTarjetaDiscord(unittest.TestCase):
    def test_contenido(self):
        card = benchmark.discord_card(informe([corrida(), corrida(scenario="interiores", quality="baja", fps=120.0)]))
        for trozo in ("GPU T (Metal)", "CPU T", "16 GB RAM", "palma", "1920x1080", "`abc1234`", "tour", "alta", "94.0",
                      "59.0", "16.9", "1.4", "bien", "interiores", "120.0"):
            self.assertIn(trozo, card)
        self.assertTrue(any(line.startswith("| escenario |") for line in card.splitlines()))

    def test_corrida_fallida(self):
        card = benchmark.discord_card(informe([{"scenario": "tour", "city": "palma", "quality": "alta", "error": "x"}]))
        self.assertIn("falló", card)
        self.assertIn("GPU desconocida", card)

    def test_commit_sucio(self):
        report = informe([corrida()])
        report["git"]["dirty"] = True
        self.assertIn("con cambios", benchmark.discord_card(report))


class TestComparar(unittest.TestCase):
    def _comp(self, antes_stats, despues_stats, **kw):
        antes = informe([corrida(**antes_stats)])
        despues = informe([corrida(**despues_stats)])
        comp = benchmark.compare_evals(antes, despues, **kw)
        self.assertEqual(len(comp["rows"]), 1)
        return comp["rows"][0]

    def test_mejora(self):
        row = self._comp(dict(fps=100.0), dict(fps=120.0))
        self.assertEqual(row["estado"], "MEJORA")

    def test_igual(self):
        row = self._comp(dict(fps=100.0, low=60.0), dict(fps=99.0, low=60.5))
        self.assertEqual(row["estado"], "IGUAL")

    def test_aviso(self):
        row = self._comp(dict(fps=100.0), dict(fps=97.0))  # baja un 3 %: más de la mitad del umbral
        self.assertEqual(row["estado"], "AVISO")

    def test_regresion_fps(self):
        row = self._comp(dict(fps=100.0), dict(fps=90.0))
        self.assertEqual(row["estado"], "REGRESIÓN")

    def test_regresion_low(self):
        row = self._comp(dict(low=50.0), dict(low=40.0))
        self.assertEqual(row["estado"], "REGRESIÓN")

    def test_regresion_p99(self):
        row = self._comp(dict(p99=16.0), dict(p99=18.0))
        self.assertEqual(row["estado"], "REGRESIÓN")

    def test_umbral_propio(self):
        row = self._comp(dict(fps=100.0), dict(fps=85.0), umbral_fps=20.0)  # baja un 15 %: AVISO con umbral 20
        self.assertEqual(row["estado"], "AVISO")

    def test_deltas(self):
        row = self._comp(dict(fps=100.0), dict(fps=80.0))
        self.assertEqual(row["fps_mean"], [100.0, 80.0, -20.0])

    def test_corrida_que_falta(self):
        antes = informe([corrida(), corrida(scenario="interiores")])
        despues = informe([corrida()])
        comp = benchmark.compare_evals(antes, despues)
        estados = sorted(r["estado"] for r in comp["rows"])
        self.assertEqual(estados, ["AVISO", "IGUAL"])

    def test_markdown(self):
        antes = informe([corrida(fps=100.0)])
        despues = informe([corrida(fps=80.0)])
        md = benchmark.compare_markdown("a.json", "b.json", benchmark.compare_evals(antes, despues))
        self.assertIn("REGRESIÓN", md)
        self.assertIn("100.0 → 80.0", md)

    def test_codigos_de_salida(self):
        with tempfile.TemporaryDirectory() as d:
            antes = escribe(d, informe([corrida(fps=100.0)]), "antes.json")
            igual = escribe(d, informe([corrida(fps=100.0)]), "igual.json")
            mal = escribe(d, informe([corrida(fps=80.0)]), "mal.json")
            with redirect_stdout(io.StringIO()):
                self.assertEqual(benchmark.main(["comparar", str(antes), str(igual)]), 0)
                self.assertEqual(benchmark.main(["comparar", str(antes), str(mal)]), 2)
                self.assertEqual(benchmark.main(["comparar", str(antes), str(mal), "--formato", "json"]), 2)


class TestTabla(unittest.TestCase):
    def test_varios_ordenadores_ordenados(self):
        with tempfile.TemporaryDirectory() as d:
            rutas = [
                escribe(d, informe([corrida(fps=90.0)], cpu="CPU portatil"), "a.json"),
                escribe(d, informe([corrida(fps=140.0), corrida(quality="baja", fps=200.0)], cpu="CPU sobremesa"), "b.json"),
            ]
            tabla = benchmark.multi_table(rutas, calidad="alta")
            self.assertLess(tabla.index("sobremesa"), tabla.index("portatil"))  # por FPS
            self.assertNotIn("200.0", tabla)  # la calidad baja quedó fuera
            for trozo in ("portatil", "sobremesa", "GPU T", "macos 1.0", "1920x1080", "90.0", "140.0"):
                self.assertIn(trozo, tabla)

    def test_sin_filtro(self):
        with tempfile.TemporaryDirectory() as d:
            rutas = [escribe(d, informe([corrida(), corrida(quality="baja", fps=200.0)]), "a.json")]
            tabla = benchmark.multi_table(rutas)
            self.assertIn("200.0", tabla)
            self.assertIn("baja", tabla)

    def test_resolucion_como_lista(self):
        with tempfile.TemporaryDirectory() as d:
            run = corrida()
            run["resolution"] = [2560, 1440]
            rutas = [escribe(d, informe([run]), "a.json")]
            self.assertIn("2560x1440", benchmark.multi_table(rutas))


class TestMaquina(unittest.TestCase):
    def test_info(self):
        info = benchmark.collect_machine_info()
        for campo in ("os", "os_version", "arch", "cpu", "cores", "ram_gb"):
            self.assertIn(campo, info)
        self.assertNotIn("host", info)  # puede ser el nombre de una persona
        self.assertIn(info["os"], ("macos", "linux", "windows"))
        self.assertGreaterEqual(info["cores"], 1)
        self.assertIsInstance(info["ram_gb"], int)
        self.assertGreaterEqual(info["ram_gb"], 0)

    def test_git(self):
        g = benchmark.collect_git_info()
        self.assertTrue(g["commit"])
        self.assertIsInstance(g["dirty"], bool)

    def test_clean_env(self):
        previa = os.environ.get("OC_PRUEBA_TEST")
        os.environ["OC_PRUEBA_TEST"] = "1"
        try:
            env = benchmark.clean_env()
            self.assertNotIn("OC_PRUEBA_TEST", env)
            self.assertEqual(env["RUST_MIN_STACK"], benchmark.RUST_MIN_STACK)
        finally:
            if previa is None:
                os.environ.pop("OC_PRUEBA_TEST", None)
            else:
                os.environ["OC_PRUEBA_TEST"] = previa


if __name__ == "__main__":
    unittest.main()

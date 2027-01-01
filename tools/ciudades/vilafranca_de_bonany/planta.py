"""Las plantas del Catastro de los monumentos de Vilafranca (`zonas/plantas.json`) y la cuesta de cada sitio."""
from plantas import Plantas

_P = Plantas("vilafranca_de_bonany")
sitio, cambia, cuerpos, contornos, relieve, suelo = _P.sitio, _P.cambia, _P.cuerpos, _P.contornos, _P.relieve, _P.suelo

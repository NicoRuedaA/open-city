"""Las plantas del Catastro de los monumentos de Algaida (`zonas/plantas.json`) y la cuesta de cada sitio."""
from plantas import Plantas

_P = Plantas("algaida")
sitio, cuerpos, contornos, relieve, suelo = _P.sitio, _P.cuerpos, _P.contornos, _P.relieve, _P.suelo

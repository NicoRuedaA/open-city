"""Las plantas del Catastro de los monumentos de Sant Joan (`zonas/plantas.json`) y la cuesta de cada sitio."""
from plantas import Plantas

_P = Plantas("sant_joan")
sitio, cambia, cuerpos, contornos, relieve, suelo = _P.sitio, _P.cambia, _P.cuerpos, _P.contornos, _P.relieve, _P.suelo

// Para ampliar media hay que renovar el extracto OSM, el MDT y las dos escalas de ortofoto.
// Véase docs/research/151-torrecica-circuito.md para la secuencia completa.
const BASE_AREA = {
  name: 'albacete-centro',
  // WGS84 (ampliado al sur hasta 38.9750 para Pórtico de La Mancha y Mirage F-1)
  south: 38.9750, west: -1.8770, north: 39.0070, east: -1.8440,
  // Origen de coordenadas locales: Plaza del Altozano (aprox.)
  origin: { lat: 38.9946, lon: -1.8544 },
};

export const USER_AGENT = 'albacete-mundo-abierto/0.1 (open-data city game prototype)';
// Datum común de todos los mundos, independiente de la extensión de la rejilla.
export const GROUND_Y = 681.33;
export const CORE_AREA = BASE_AREA;

// Prototipo experimental: activar también durante la descarga y la generación.
const areas = {
  airport: { ...BASE_AREA, name: 'albacete-corredor-aeropuerto', south: 38.93, west: -1.89, east: -1.83 },
  media: { ...BASE_AREA, name: 'albacete-media', south: 38.930, west: -1.910, north: 39.040, east: -1.775 },
};
export const MEDIA_AREA = areas.media;
if (process.env.WORLD_AREA && !areas[process.env.WORLD_AREA]) throw new Error(`WORLD_AREA desconocida: ${process.env.WORLD_AREA}`);
export const AREA = areas[process.env.WORLD_AREA] ?? BASE_AREA;

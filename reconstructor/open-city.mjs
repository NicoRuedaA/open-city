// Adaptador independiente. Lee fichas originales sin modificar el archivo de Albacete.
import { readFileSync, existsSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { parse } from 'smol-toml';
import proj4 from 'proj4';
import './tools/lib.mjs'; // Registra EPSG:25830.

export const profiles = new Map([
  ['murcia', { lat: 37.9838, lon: -1.1285, x: 434, z: 120, projection: 'EPSG:25830' }],
  ['santander', { lat: 43.465, lon: -3.8, x: 848, z: -256, projection: 'EPSG:25830' }],
]);

const rad = Math.PI / 180;
const round = value => Number(value.toFixed(5));

function checkPoint({ lat, lon }) {
  if (![lat, lon].every(Number.isFinite) || Math.abs(lat) >= 90 || Math.abs(lon) > 180)
    throw Error('Se necesitan lat y lon válidas en grados WGS84.');
}

function position(camera, anchor) {
  checkPoint(camera);
  checkPoint(anchor);
  if (![anchor.x, anchor.z].every(Number.isFinite)) throw Error('Falta el anclaje x, z en metros.');
  const { lat, lon } = camera;
  if (anchor.projection === 'local') {
    const m = 6378137 * rad;
    return [anchor.x + (lon - anchor.lon) * m * Math.cos(anchor.lat * rad),
      anchor.z - (lat - anchor.lat) * m, 0];
  }
  if (anchor.projection !== 'EPSG:25830') throw Error('Elige projection "local" o "EPSG:25830".');
  const utm = proj4('EPSG:4326', anchor.projection);
  const [e0, n0] = utm.forward([anchor.lon, anchor.lat]);
  const [e, n] = utm.forward([lon, lat]);
  // En UTM el norte geográfico no coincide con el eje vertical de la cuadrícula.
  const [en, nn] = utm.forward([lon, lat + 0.00001]);
  return [anchor.x + e - e0, anchor.z + n0 - n, Math.atan2(en - e, nn - n)];
}

// Misma diagonal NE-SO que Relief::height en city_proto.
export function terrain({ at, cell, heights }, x, z) {
  const col = (x - at[0]) / cell, row = (z - at[1]) / cell;
  const lastX = heights[0].length - 1, lastZ = heights.length - 1;
  if (!(cell > 0 && lastX >= 1 && lastZ >= 1 && col >= 0 && col <= lastX && row >= 0 && row <= lastZ))
    throw Error('Cámara fuera del relieve. Revisa la ciudad y el anclaje.');
  const i = Math.min(Math.floor(col), lastX - 1), j = Math.min(Math.floor(row), lastZ - 1);
  const u = col - i, v = row - j;
  const [nw, ne] = heights[j].slice(i, i + 2);
  const [sw, se] = heights[j + 1].slice(i, i + 2);
  if (![nw, ne, sw, se].every(Number.isFinite)) throw Error('Celda de relieve inválida.');
  return u + v <= 1 ? nw + u * (ne - nw) + v * (sw - nw)
    : se + (1 - u) * (sw - se) + (1 - v) * (ne - se);
}

export function exportCamera(camera, anchor, city, relief) {
  const { heading, pitch, heightAboveGround, viewport } = camera;
  if (![heading, pitch, heightAboveGround].every(Number.isFinite) ||
      Math.abs(pitch) >= 90 || heightAboveGround <= 0 ||
      ![viewport?.width, viewport?.height].every(n => Number.isInteger(n) && n > 0 && n <= 16384))
    throw Error('Revisa heading, pitch, heightAboveGround y viewport de la ficha.');
  const [x, z, north] = position(camera, anchor);
  const district = [Math.floor(x / 256), Math.floor(z / 256)];
  if (!city.district?.some(({ at }) => at[0] === district[0] && at[1] === district[1]))
    throw Error('La cámara queda fuera de los distritos instalados. Revisa la ciudad y el anclaje.');
  const y = heightAboveGround + (relief ? terrain(relief, x, z) : 0);
  const h = heading * rad + north, p = pitch * rad;
  const eye = [x, y, z], d = 10 * Math.cos(p);
  const target = [x + d * Math.sin(h), y + 10 * Math.sin(p), z - d * Math.cos(h)];
  if (![...eye, ...target].every(Number.isFinite)) throw Error('Proyección inválida.');
  return {
    OC_CAM: [eye, target].map(point => point.map(round).join(',')).join(';'),
    OC_BENCH_RES: viewport.width + 'x' + viewport.height,
  };
}

function main([file, folder, config]) {
  if (!file || !folder) throw Error('Uso: npm run open-city -- ficha.json ../open-city/ciudades/murcia [anclaje.json]');
  const id = basename(resolve(folder));
  if (!/^[a-z0-9_-]+$/.test(id)) throw Error('Nombre de carpeta de ciudad inválido.');
  const read = path => readFileSync(path, 'utf8');
  const anchor = config ? JSON.parse(read(config)) : profiles.get(id);
  if (!anchor) throw Error('Falta el anclaje JSON de esta ciudad. Consulta el README.');
  const camera = JSON.parse(read(file));
  const city = parse(read(join(folder, 'city.toml')));
  const path = join(folder, 'relief.toml');
  const relief = existsSync(path) ? parse(read(path)) : null;
  const { OC_CAM, OC_BENCH_RES } = exportCamera(camera, anchor, city, relief);
  if (!relief) console.warn('Sin relief.toml, se asume terreno plano a 0 m.');
  if (camera.fov !== 60) console.warn('OC_CAM no fija el campo de visión. El encuadre puede variar.');
  const output = 'vista-' + id + '-' + Date.now() + '.png';
  console.log(`OC_CIUDAD=${id} OC_CAM='${OC_CAM}' OC_BENCH_RES=${OC_BENCH_RES} OC_SCREENSHOT=${output} cargo run --release -p city_app`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try { main(process.argv.slice(2)); }
  catch (error) { console.error(error.message); process.exitCode = 1; }
}

import { mkdir, writeFile } from 'node:fs/promises';
import { dirname } from 'node:path';
import { AREA, USER_AGENT } from './area.mjs';

// Proyección local equirectangular: suficiente (<0,1 % de error) para unos pocos km.
const R = 6378137;
const lat0 = (AREA.origin.lat * Math.PI) / 180;
export function project(lon, lat) {
  const x = ((lon - AREA.origin.lon) * Math.PI / 180) * R * Math.cos(lat0);
  const z = -((lat - AREA.origin.lat) * Math.PI / 180) * R; // z = sur
  return [Math.round(x * 100) / 100, Math.round(z * 100) / 100];
}

export function unproject(x, z) {
  const lon = AREA.origin.lon + (x / (R * Math.cos(lat0))) * 180 / Math.PI;
  const lat = AREA.origin.lat - (z / R) * 180 / Math.PI;
  return [lon, lat];
}

export async function fetchTo(url, file, init = {}) {
  const res = await fetch(url, { ...init, headers: { 'User-Agent': USER_AGENT, ...(init.headers ?? {}) } });
  if (!res.ok) throw new Error(`${res.status} ${res.statusText} ← ${url}`);
  const buf = Buffer.from(await res.arrayBuffer());
  await mkdir(dirname(file), { recursive: true });
  await writeFile(file, buf);
  console.log(`  ${file} (${(buf.length / 1e6).toFixed(2)} MB)`);
  return buf;
}

// ETRS89 / UTM 30N (EPSG:25830), el CRS de Catastro e IGN.
import proj4 from 'proj4';
proj4.defs('EPSG:25830', '+proj=utm +zone=30 +ellps=GRS80 +towgs84=0,0,0,0,0,0,0 +units=m +no_defs');
export const utmToLonLat = (x, y) => proj4('EPSG:25830', 'EPSG:4326', [x, y]);
export const lonLatToUtm = (lon, lat) => proj4('EPSG:4326', 'EPSG:25830', [lon, lat]);
export function areaUtmBbox(a) {
  const pts = [[a.west, a.south], [a.east, a.south], [a.west, a.north], [a.east, a.north]].map(([lo, la]) => lonLatToUtm(lo, la));
  const xs = pts.map((p) => p[0]), ys = pts.map((p) => p[1]);
  return { minX: Math.floor(Math.min(...xs)), minY: Math.floor(Math.min(...ys)), maxX: Math.ceil(Math.max(...xs)), maxY: Math.ceil(Math.max(...ys)) };
}

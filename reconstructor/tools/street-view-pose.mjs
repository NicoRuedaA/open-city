import { project } from './lib.mjs';

// Solo la URL de una panorámica ya resuelta identifica la cámara efectiva.
// Una búsqueda o un viewpoint solicitado puede acabar en otra calle.
export function panoramaPose(href) {
  const url = new URL(href);
  if (!url.pathname.includes('!1e1') || !url.pathname.includes('!1s')) return null;
  const match = url.pathname.match(/\/@(-?[\d.]+),(-?[\d.]+),(?:[\d.]+)a,([^/]+)/);
  if (!match) return null;
  const tokens = match[3].split(',');
  const read = suffix => {
    const field = tokens.find(token => token.endsWith(suffix));
    return field ? Number(field.slice(0, -1)) : NaN;
  };
  const lat = Number(match[1]), lon = Number(match[2]);
  // Maps omite «0h» en algunas vistas al norte. Exigir el cero explícito en la
  // miniatura del panorama resuelto, nunca inferirlo de una búsqueda incompleta.
  const north = !tokens.some(t => t.endsWith('h')) && /%26yaw%3D0(?:\.0+)?(?:!|%26|$)/i.test(url.pathname);
  const heading = north ? 0 : read('h'), pitch = read('t') - 90, fov = read('y');
  if (![lat, lon, heading, pitch, fov].every(Number.isFinite) || Math.abs(lat) > 90 || Math.abs(lon) > 180 ||
      Math.abs(pitch) > 90 || fov <= 0 || fov >= 180) return null;
  const [x, z] = project(lon, lat);
  return { lat, lon, x, z, heading: (heading % 360 + 360) % 360, pitch, fov };
}

export function gameLink(pose, height, aspect, base = 'http://127.0.0.1:5180/') {
  const url = new URL(base);
  if (!['https:', 'http:'].includes(url.protocol)) throw Error('La URL del juego debe usar HTTP o HTTPS.');
  url.searchParams.set('vista', [pose.x, pose.z, pose.heading, +pose.pitch.toFixed(5), pose.fov, height, +aspect.toFixed(7)].join(','));
  return url.href;
}

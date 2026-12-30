import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { extname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createHash, randomUUID } from 'node:crypto';
import { unproject } from '../lib.mjs';
import { compassFromYaw, yawFromDir } from '../orient.mjs';
import { gameLink } from '../street-view-pose.mjs';

export const raw = fileURLToPath(new URL('../../data/raw/', import.meta.url));

export function segment(value) {
  if (!/^[\p{L}\d_-][\p{L}\d_. -]*$/u.test(value ?? '')) throw Error('Nombre inválido para el archivo de capturas');
  return value;
}

export const sha256 = bytes => createHash('sha256').update(bytes).digest('hex');

export function framePose(camera) {
  const { position: [x,y,z], direction: [dx,dy,dz], fov, aspect, ground } = camera;
  const [lon,lat] = unproject(x,z);
  const heightAboveGround = y - ground;
  const heading = compassFromYaw(yawFromDir(dx,dz));
  const pitch = Math.atan2(dy, Math.hypot(dx,dz)) * 180 / Math.PI;
  return { x,y,z,lat,lon,heading,pitch,fov,aspect,heightAboveGround };
}

export function saveFrame(file, { zone, tag, view, backend, camera }, root = raw) {
  const dir = join(root, 'zones', segment(zone), 'comparacion-juego');
  mkdirSync(dir, { recursive: true });
  const ext = extname(file).toLowerCase();
  const image = [segment(zone), segment(tag), segment(view.id), Date.now(), randomUUID().slice(0,8)].join('-') +
    (['.webp','.avif'].includes(ext) ? ext : '.png');
  const pose = framePose(camera);
  const { heightAboveGround, aspect } = pose;
  const game = heightAboveGround > 0 && heightAboveGround <= 2000 ? gameLink(pose, heightAboveGround, aspect) : null;
  const bytes = readFileSync(file);
  const record = { zone, tag, image, sha256:sha256(bytes), capturedAt: new Date().toISOString(), backend, view, camera,
    ...pose, crs: 'WGS84', fovAxis: 'vertical', game };
  writeFileSync(join(dir,image), bytes, { flag:'wx' });
  writeFileSync(join(dir,image.replace(/\.[^.]+$/, '.json')), JSON.stringify(record,null,2)+'\n', { flag:'wx' });
  return join(dir,image);
}

// Playwright serializa esta función sin las importaciones del módulo.
function observeCamera(atCopy) {
  const { camera, renderer, data, scene, heightAt } = window.__game;
  const canvas = renderer.domElement;
  function snapshot() {
    const p = camera.getWorldPosition(camera.position.clone());
    const { atmosphere:a, pipeline } = window.__render ?? {};
    const time = a?.lastTime;
    const q = pipeline?.currentQuality;
    const quality = ['Bajo','Medio','Alto','Ultra'].indexOf(q?.name);
    // WeatherController interpola durante cuatro segundos. Solo acreditar un preset completo.
    const weather = [[0,0,1], [.65,0,.7], [.88,.12,.3], [.7,1,.48]].findIndex(
      ([cloud,fog,sun]) => a?.cloudCover === cloud && a.weatherFog === fog && a.weatherSun === sun);
    const season = scene?.getObjectByName?.('trees')?.userData?.treeStats?.season;
    const gpu = renderer.backend?.isWebGPUBackend === true, gl = renderer.backend?.isWebGLBackend === true;
    return { position: p.toArray(), direction: camera.getWorldDirection(p.clone()).toArray(),
      ground: heightAt(p.x, p.z), aspect: camera.aspect, fov: camera.getEffectiveFOV?.() ?? camera.fov,
      width: canvas.width, height: canvas.height, backend: gpu === gl ? undefined : gpu ? 'WebGPU' : 'WebGL2',
      mundo: data?.generated, hora: Number.isFinite(time?.getTime?.()) ? time.toTimeString().slice(0,5) : undefined,
      clima: weather >= 0 ? String(weather) : undefined,
      season: ['winter','spring','summer','autumn'].includes(season) ? season : undefined,
      calidad: quality >= 0 ? String(quality) : undefined,
      // La salida directa de Bajo no distingue Nítido y Suavizado (imageMode.ts).
      nitido: q?.composer === true && !q.taau && typeof q.smaa === 'boolean' && typeof q.temporal === 'boolean'
        ? (q.smaa || q.temporal ? '0' : '1') : undefined,
      sombras: renderer.shadowMap?.enabled };
  }
  if (!atCopy) return snapshot();

  // render-capture.cjs copia el lienzo en el mismo turno del draw. Evitar leer otro fotograma
  // tras transferir el PNG a Node. No dejar cambios en el lienzo aunque falle la captura.
  const original = canvas.toDataURL;
  const own = Object.hasOwn(canvas, 'toDataURL');
  let observed;
  canvas.toDataURL = function (...args) {
    if (observed) throw Error('Varias copias del lienzo durante la captura');
    observed = snapshot();
    return original.apply(this, args);
  };
  return () => {
    if (own) canvas.toDataURL = original;
    else delete canvas.toDataURL;
    return observed;
  };
}

export async function captureCamera(page, take) {
  const probe = await page.evaluateHandle(observeCamera, true);
  let camera;
  try { await take(); }
  finally {
    try { camera = await probe.evaluate(finish => finish()); }
    finally { await probe.dispose(); }
  }
  if (!camera) throw Error('No se observó la copia del lienzo');
  return camera;
}

export async function archivePage(page, file, options, root = raw) {
  const camera = await page.evaluate(observeCamera);
  return saveFrame(file, { ...options, backend: camera.backend, camera }, root);
}

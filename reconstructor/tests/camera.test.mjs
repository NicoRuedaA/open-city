import test from 'node:test';
import assert from 'node:assert/strict';
import { panoramaPose, gameLink } from '../tools/street-view-pose.mjs';
import { segment, raw } from '../tools/zones/archive.mjs';
import { collect } from '../tools/zones/references.mjs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import { mkdtempSync, rmSync, writeFileSync, mkdirSync } from 'node:fs';

const url = 'https://www.google.com/maps/@39.0028268,-1.8656284,678a,80y,233h,94t/data=!3m7!1e1!3m5!1sejemplo!2e0';

test('La cámara de Albacete conserva la proyección y los siete campos de vista', () => {
  const pose = panoramaPose(url);
  assert.deepEqual(pose, { lat: 39.0028268, lon: -1.8656284, x: -971.46, z: -915.8, heading: 233, pitch: 4, fov: 80 });
  const link = new URL(gameLink(pose, 2.5, 1.5, 'http://localhost:5350/?prueba=1'));
  assert.equal(link.searchParams.get('vista'), '-971.46,-915.8,233,4,80,2.5,1.5');
  assert.equal(link.searchParams.get('prueba'), '1');
  assert.throws(() => gameLink(pose, 2.5, 1.5, 'file:///example'));
});

test('Descarta solicitudes sin resolver, mapas planos y datos inválidos', () => {
  for (const href of ['https://www.google.com/maps/@39,-1.8,16z',
    'https://www.google.com/maps/@?api=1&map_action=pano&viewpoint=39,-1.8',
    url.replace('80y','180y'), url.replace('39.0028268','91'), url.replace('94t','181t')])
    assert.equal(panoramaPose(href), null);
});

test('El rumbo omitido exige confirmación explícita de norte', () => {
  const north = url.replace(',233h', '');
  assert.equal(panoramaPose(north), null);
  assert.equal(panoramaPose(north + '!6sminiatura%26yaw%3D0!7i16384').heading, 0);
  assert.equal(panoramaPose(north + '!6sminiatura%26yaw%3D0.9!7i16384'), null);
});

test('El catálogo local incluye las cámaras sin fotografía', t => {
  assert.throws(() => segment('../fuera'));
  assert.match(raw.replaceAll('\\', '/'), /data\/raw\/$/);
  const root = mkdtempSync(join(tmpdir(), 'city-reconstruction-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const dir = join(root, 'street-view');
  mkdirSync(dir);
  writeFileSync(join(dir, 'vista.json'), JSON.stringify({ ...panoramaPose(url), streetView: url, image: null }));
  const [record] = collect(dir, root);
  assert.equal(record.poseOnly, true);
  assert.equal(record.url, url);
  assert.equal(record.located, true);
});

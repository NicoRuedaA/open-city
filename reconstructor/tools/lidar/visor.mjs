// Cada HTML lleva la geometría, los módulos de Three y las licencias. No requiere servidor.
import { readModels } from '../zones/audit.mjs';
import { build } from 'esbuild';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const read = (file, encoding = 'utf8') => readFileSync(join(import.meta.dirname, file), encoding);
const { outputFiles } = await build({
  entryPoints: [join(import.meta.dirname, 'escena.js')],
  bundle: true, minify: true, write: false, format: 'iife', legalComments: 'inline',
});
const { models } = readModels(join(import.meta.dirname, '../../examples/feria/city.toml'));
// El suelo del juego incluye manzanas de fondo que sobresalen del recorte LiDAR.
const pieces = models.filter(m => m.file !== 'models/suelo.glb');
const assets = {};
for (const {file} of pieces) {
  if (!/^models\/[a-z0-9-]+\.glb$/.test(file)) throw Error('Modelo desconocido');
  assets[file] ??= read('../../examples/feria/' + file, 'base64');
}
const html = read('visor.html')
  .replace('<!-- PLY -->', read('../../examples/feria/lidar/feria.ply', 'base64'))
  .replace('<!-- GLB -->', () => JSON.stringify({pieces, assets}))
  .replace('<!-- THREE -->', () => '<!--\n' + read('../../node_modules/three/LICENSE') + '\n-->')
  .replace('/* ESCENA */', () => outputFiles[0].text);
const dir = join(import.meta.dirname, '../../data/visor');
mkdirSync(dir, { recursive: true });
const out = join(dir, 'feria.html');
writeFileSync(out, html);
console.log(out);

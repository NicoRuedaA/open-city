// Importador Rocketbox -> GLB limpio para Bevy (Open City, fase 1 personajes).
//
// Entrada: conversión glTF de Microsoft Rocketbox (MIT) con
// EXT_meshopt_compression + EXT_texture_webp + KHR_mesh_quantization y morphs
// faciales sparse, que Bevy 0.20 rechaza. Salida por identidad:
//   <out>/<Id>/lod0.glb, lod1.glb, lod2.glb  (sin extensiones requeridas)
//   <out>/<Id>/tex/<mapa>.ktx2               (BC7 + zstd, compartidos por LOD)
// y un manifiesto JSON por identidad en stdout (lo recoge city_tools).
//
// Pipeline: descomprimir meshopt (decoder), des-cuantizar a f32, retirar
// morphs faciales (multitud sin expresión; héroes en fase posterior),
// reasignar clips compartidos (walk/idle_breathe/stroll) al esqueleto por
// nombre de hueso, texturas WebP -> PNG -> UASTC (toktx) -> transcode BC7
// (ktx) -> supercompresión zstd. LOD1/LOD2 por simplificación meshoptimizer
// (índices sobre los mismos vértices: skinning y UV intactos).
//
// Uso: node import.mjs --mid <dir> --anim <dir> --out <dir> --ktx-bin <dir>
//        (--only Id1,Id2 | --all) [--tmp <dir>]

import { Logger, NodeIO } from '@gltf-transform/core';
import { ALL_EXTENSIONS } from '@gltf-transform/extensions';
import { cloneDocument, dequantize, dedup, prune, simplify, weld } from '@gltf-transform/functions';
import { MeshoptDecoder, MeshoptEncoder, MeshoptSimplifier } from 'meshoptimizer';
import sharp from 'sharp';
import { execFile } from 'node:child_process';
import { mkdir, readFile, readdir, rm, writeFile } from 'node:fs/promises';
import { existsSync } from 'node:fs';
import path from 'node:path';
import { promisify } from 'node:util';

const exec = promisify(execFile);
// stdout es solo el manifiesto JSON; los logs de transforms van a stderr.
const printManifest = console.log;
console.log = (...a) => console.error(...a);
const CLIPS = ['walk', 'idle_breathe', 'stroll'];
const LODS = [
  { name: 'lod0', ratio: 1.0 },
  { name: 'lod1', ratio: 0.45, error: 0.02 },
  { name: 'lod2', ratio: 0.16, error: 0.05 },
];

function args() {
  const a = process.argv.slice(2);
  const out = {};
  for (let i = 0; i < a.length; i++) {
    if (a[i] === '--all') out.all = true;
    else if (a[i].startsWith('--')) out[a[i].slice(2)] = a[++i];
  }
  return out;
}

const opt = args();
for (const k of ['mid', 'anim', 'out', 'ktx-bin']) {
  if (!opt[k]) throw new Error(`falta --${k}`);
}
const tmpRoot = opt.tmp || path.join(opt.out, '.tmp-import');

await MeshoptDecoder.ready;
await MeshoptEncoder.ready;
await MeshoptSimplifier.ready;
const io = new NodeIO()
  .registerExtensions(ALL_EXTENSIONS)
  .registerDependencies({ 'meshopt.decoder': MeshoptDecoder, 'meshopt.encoder': MeshoptEncoder });

async function readDoc(file) {
  return io.read(file);
}

// Clips compartidos por esqueleto (female/male), leídos una vez.
const animDocs = {};
for (const sex of ['female', 'male']) {
  animDocs[sex] = await readDoc(path.join(opt.anim, `rocketbox-anims-${sex}.glb`));
}

function nodeByName(doc) {
  const map = new Map();
  for (const n of doc.getRoot().listNodes()) if (n.getName()) map.set(n.getName(), n);
  return map;
}

function pelvisY(doc) {
  const p = nodeByName(doc).get('Bip01 Pelvis');
  return p ? p.getTranslation()[1] : 0.9;
}

/** Esqueleto de animación que mejor casa por nombre de hueso. */
function pickSex(doc) {
  const names = nodeByName(doc);
  let best = 'female';
  let bestScore = -1;
  for (const sex of ['female', 'male']) {
    const walk = animDocs[sex].getRoot().listAnimations().find((a) => a.getName() === 'walk');
    let score = 0;
    for (const ch of walk.listChannels()) {
      if (names.has(ch.getTargetNode()?.getName())) score++;
    }
    // Desempate por altura de pelvis (Police_Female_01 lleva rig masculino).
    const d = Math.abs(pelvisY(doc) - pelvisY(animDocs[sex]));
    const total = score - d * 100;
    if (total > bestScore) { bestScore = total; best = sex; }
  }
  return best;
}

/** Copia los clips compartidos al documento, remapeando por nombre de hueso.
 *  La traslación de pelvis se escala por la razón de alturas (niños) y se
 *  deja EN SITIO: los clips fuente traen root motion (la pelvis avanza
 *  1,21-1,46 m por ciclo de walk) y el avance lo hace el sistema de
 *  movimiento del juego; si no, al repetirse el clip el personaje salta
 *  atrás. Se resta la rampa lineal horizontal (X/Z) entre el primer y el
 *  último fotograma, conservando el balanceo vertical (Y) y las
 *  desviaciones laterales/de avance dentro del ciclo. */
function mergeClips(doc, sex) {
  const src = animDocs[sex];
  const targets = nodeByName(doc);
  const ratio = pelvisY(doc) / pelvisY(src);
  const copied = [];
  for (const name of CLIPS) {
    const srcAnim = src.getRoot().listAnimations().find((a) => a.getName() === name);
    if (!srcAnim) throw new Error(`clip ${name} no está en rocketbox-anims-${sex}`);
    const anim = doc.createAnimation(name);
    const samplerMap = new Map();
    for (const ch of srcAnim.listChannels()) {
      const targetName = ch.getTargetNode()?.getName();
      const target = targets.get(targetName);
      if (!target) continue;
      const srcSampler = ch.getSampler();
      if (!samplerMap.has(srcSampler)) {
        const copyAccessor = (acc, scalePelvis) => {
          const arr = acc.getArray().slice();
          if (scalePelvis) {
            // En sitio: fuera la rampa horizontal neta del ciclo.
            const times = srcSampler.getInput().getArray();
            const t0 = times[0];
            const span = times[times.length - 1] - t0;
            const n = times.length;
            if (arr.length !== n * 3) throw new Error('pelvis: sampler no lineal, revisar en-sitio');
            for (const c of [0, 2]) {
              const net = arr[(n - 1) * 3 + c] - arr[c];
              for (let i = 0; i < n; i++) {
                const f = span > 0 ? (times[i] - t0) / span : 0;
                arr[i * 3 + c] -= net * f;
              }
            }
            for (let i = 0; i < arr.length; i++) arr[i] *= ratio;
          }
          return doc.createAccessor()
            .setType(acc.getType())
            .setArray(arr)
            .setNormalized(acc.getNormalized());
        };
        const isPelvis = targetName === 'Bip01 Pelvis' && ch.getTargetPath() === 'translation';
        const sampler = doc.createAnimationSampler()
          .setInput(copyAccessor(srcSampler.getInput(), false))
          .setOutput(copyAccessor(srcSampler.getOutput(), isPelvis))
          .setInterpolation(srcSampler.getInterpolation());
        anim.addSampler(sampler);
        samplerMap.set(srcSampler, sampler);
      }
      const channel = doc.createAnimationChannel()
        .setTargetNode(target)
        .setTargetPath(ch.getTargetPath())
        .setSampler(samplerMap.get(srcSampler));
      anim.addChannel(channel);
    }
    copied.push(name);
  }
  return copied;
}

function isSrgb(texture) {
  const n = texture.getName().toLowerCase();
  return n.endsWith('_color') || n.includes('color');
}

/** WebP -> KTX2 BC7 (zstd). Devuelve {bytes, width, height}. */
async function textureToKtx2(texture, workDir) {
  const name = texture.getName();
  const webp = texture.getImage();
  // Mapas de equipo (equipment/pistol/helmet/armas) a <=512 px: son
  // accesorios y a 1024 disparan el presupuesto por identidad (p. ej.
  // Police_Male_01: 14,7 MB GPU); cuerpo y cabeza quedan a 1024.
  const accessory = !/_(body|head|opacity)_/.test(name);
  let img = sharp(Buffer.from(webp));
  const srcMeta = await img.metadata();
  if (accessory && srcMeta.width > 512) {
    img = img.resize({ width: 512 });
  }
  const png = await img.png().toBuffer();
  const meta = await sharp(png).metadata();
  const pngPath = path.join(workDir, `${name}.png`);
  const uastcPath = path.join(workDir, `${name}.uastc.ktx2`);
  const bc7Path = path.join(workDir, `${name}.bc7.ktx2`);
  const finalPath = path.join(workDir, `${name}.ktx2`);
  await writeFile(pngPath, png);
  const srgb = isSrgb(texture);
  await exec(path.join(opt['ktx-bin'], 'toktx'), [
    '--t2', '--encode', 'uastc', '--uastc_quality', '2', '--genmipmap',
    '--assign_oetf', srgb ? 'srgb' : 'linear',
    '--assign_primaries', srgb ? 'srgb' : 'none',
    uastcPath, pngPath,
  ]);
  await exec(path.join(opt['ktx-bin'], 'ktx'), ['transcode', '--target', 'bc7', uastcPath, bc7Path]);
  await exec(path.join(opt['ktx-bin'], 'ktx'), ['deflate', '--zstd', '10', bc7Path, finalPath]);
  const bytes = await readFile(finalPath);
  return { bytes, width: meta.width, height: meta.height, srgb };
}

function triangles(doc) {
  let tris = 0;
  let verts = 0;
  let prims = 0;
  for (const mesh of doc.getRoot().listMeshes()) {
    for (const prim of mesh.listPrimitives()) {
      prims++;
      tris += (prim.getIndices()?.getCount() ?? 0) / 3;
      verts += prim.getAttribute('POSITION')?.getCount() ?? 0;
    }
  }
  return { tris: Math.round(tris), verts, prims };
}

/** GLB con imágenes externalizadas a tex/<nombre>.ktx2 (uri + mimeType).
 *  Reempaqueta el chunk binario sin los bufferViews de imagen. */
function externalizeImages(glb, uriByImageIndex) {
  const jsonLen = glb.readUInt32LE(12);
  const json = JSON.parse(glb.subarray(20, 20 + jsonLen).toString('utf8'));
  const binStart = 20 + jsonLen + 8;
  const bin = glb.subarray(binStart);
  const imageViews = new Set((json.images || []).map((im) => im.bufferView).filter((v) => v !== undefined));
  const remap = new Map();
  const newViews = [];
  const chunks = [];
  let offset = 0;
  (json.bufferViews || []).forEach((bv, i) => {
    if (imageViews.has(i)) return;
    const start = bv.byteOffset || 0;
    const data = bin.subarray(start, start + bv.byteLength);
    const pad = (4 - (offset % 4)) % 4;
    if (pad) { chunks.push(Buffer.alloc(pad)); offset += pad; }
    remap.set(i, newViews.length);
    newViews.push({ ...bv, byteOffset: offset });
    chunks.push(Buffer.from(data));
    offset += data.length;
  });
  for (const acc of json.accessors || []) {
    if (acc.bufferView !== undefined) acc.bufferView = remap.get(acc.bufferView);
  }
  (json.images || []).forEach((im, i) => {
    delete im.bufferView;
    im.uri = uriByImageIndex[i];
    im.mimeType = 'image/ktx2';
  });
  json.bufferViews = newViews;
  json.buffers = [{ byteLength: offset }];
  delete json.extensionsUsed;
  delete json.extensionsRequired;
  let jsonBuf = Buffer.from(JSON.stringify(json), 'utf8');
  const jsonPad = (4 - (jsonBuf.length % 4)) % 4;
  if (jsonPad) jsonBuf = Buffer.concat([jsonBuf, Buffer.alloc(jsonPad, 0x20)]);
  const binBuf = Buffer.concat(chunks);
  const total = 12 + 8 + jsonBuf.length + 8 + binBuf.length;
  const out = Buffer.alloc(total);
  out.write('glTF', 0, 'ascii');
  out.writeUInt32LE(2, 4);
  out.writeUInt32LE(total, 8);
  out.writeUInt32LE(jsonBuf.length, 12);
  out.write('JSON', 16, 'ascii');
  jsonBuf.copy(out, 20);
  out.writeUInt32LE(binBuf.length, 20 + jsonBuf.length);
  out.write('BIN\0', 24 + jsonBuf.length, 'ascii');
  binBuf.copy(out, 28 + jsonBuf.length);
  return out;
}

async function importIdentity(id) {
  const srcFile = path.join(opt.mid, `${id}.mid.glb`);
  const doc = await readDoc(srcFile);
  doc.setLogger(new Logger(Logger.Verbosity.WARN));
  const sex = pickSex(doc);
  const root = doc.getRoot();

  // Morphs faciales sparse fuera (Bevy los rechaza; multitud sin expresión).
  let morphTargets = 0;
  for (const mesh of root.listMeshes()) {
    for (const prim of mesh.listPrimitives()) {
      for (const t of prim.listTargets()) { prim.removeTarget(t); morphTargets++; }
    }
    mesh.setWeights([]);
  }
  await doc.transform(dequantize());

  // Pelo/tarjetas alfa: MASK en vez de BLEND (ordenación en multitud).
  for (const mat of root.listMaterials()) {
    if (mat.getAlphaMode() === 'BLEND') {
      mat.setAlphaMode('MASK').setAlphaCutoff(0.45);
    }
  }

  const clips = mergeClips(doc, sex);
  // Fuera accessors de morph huérfanos y duplicados de clips (tiempos).
  await doc.transform(prune(), dedup());

  // Texturas a KTX2/BC7, compartidas por los tres LOD.
  const outDir = path.join(opt.out, id);
  const texDir = path.join(outDir, 'tex');
  const workDir = path.join(tmpRoot, id);
  await mkdir(texDir, { recursive: true });
  await mkdir(workDir, { recursive: true });
  const textures = root.listTextures();
  const texInfo = [];
  const uriByIndex = [];
  // Pool de 6 conversiones en paralelo (toktx es multihilo; no saturar).
  let next = 0;
  async function worker() {
    while (next < textures.length) {
      const i = next++;
      const tex = textures[i];
      const file = `${tex.getName()}.ktx2`;
      const { bytes, width, height, srgb } = await textureToKtx2(tex, workDir);
      await writeFile(path.join(texDir, file), bytes);
      tex.setImage(bytes).setMimeType('image/ktx2').setURI(`tex/${file}`);
      uriByIndex[i] = `tex/${file}`;
      texInfo[i] = { name: tex.getName(), file: `tex/${file}`, width, height, srgb, bytes: bytes.length };
    }
  }
  await Promise.all(Array.from({ length: Math.min(6, textures.length) }, worker));

  const lods = [];
  for (const lod of LODS) {
    let lodDoc = doc;
    if (lod.ratio < 1) {
      lodDoc = cloneDocument(doc);
      await lodDoc.transform(
        weld(),
        simplify({ simplifier: MeshoptSimplifier, ratio: lod.ratio, error: lod.error, lockBorder: true }),
        prune(),
      );
    }
    // Sin extensiones: fuera meshopt/webp/cuantización del documento.
    for (const ext of lodDoc.getRoot().listExtensionsUsed()) ext.dispose();
    const glb = Buffer.from(await io.writeBinary(lodDoc));
    const clean = externalizeImages(glb, uriByIndex);
    const file = `${lod.name}.glb`;
    await writeFile(path.join(outDir, file), clean);
    lods.push({ name: lod.name, file, bytes: clean.length, ...triangles(lodDoc) });
  }
  await rm(workDir, { recursive: true, force: true });

  return {
    id,
    sex,
    pelvis_m: Number(pelvisY(doc).toFixed(4)),
    clips,
    morph_targets_removed: morphTargets,
    materials: root.listMaterials().map((m) => m.getName()),
    textures: texInfo,
    texture_bytes: texInfo.reduce((s, t) => s + t.bytes, 0),
    // Residente GPU: BC7 1 byte/px con mips (×4/3) por mapa.
    texture_gpu_bytes: texInfo.reduce((s, t) => s + Math.round(t.width * t.height * 4 / 3), 0),
    lods,
  };
}

let ids;
if (opt.all) {
  ids = (await readdir(opt.mid)).filter((f) => f.endsWith('.mid.glb')).map((f) => f.slice(0, -8)).sort();
} else if (opt.only) {
  ids = opt.only.split(',').map((s) => s.trim()).filter(Boolean);
} else {
  throw new Error('falta --only o --all');
}

const results = [];
for (const id of ids) {
  const t0 = Date.now();
  const r = await importIdentity(id);
  r.seconds = Number(((Date.now() - t0) / 1000).toFixed(1));
  results.push(r);
  console.error(`${id}: ${r.sex} lod0 ${r.lods[0].tris} tris, lod1 ${r.lods[1].tris}, lod2 ${r.lods[2].tris}, tex ${(r.texture_bytes / 1e6).toFixed(1)} MB (${r.seconds}s)`);
}
printManifest(JSON.stringify(results, null, 1));

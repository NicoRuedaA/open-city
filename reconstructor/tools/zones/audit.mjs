// Adaptación del auditor de Albacete para fichas locales y escenarios planos de Open City.
import { readFileSync, mkdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve, sep } from "node:path";
import { pathToFileURL } from "node:url";
import { parse } from "smol-toml";
import * as THREE from 'three';

const GLB_MAGIC = 0x46546c67; // "glTF"
const CHUNK_JSON = 0x4e4f534a; // "JSON"

function dequantize(value, componentType, normalized) {
  if (!normalized) return value;
  switch (componentType) {
    case 5120: return Math.max(value / 127, -1);     // BYTE
    case 5121: return value / 255;                   // UNSIGNED_BYTE
    case 5122: return Math.max(value / 32767, -1);   // SHORT
    case 5123: return value / 65535;                 // UNSIGNED_SHORT
    default: return value;
  }
}

function nodeLocalMatrix(node) {
  const m = new THREE.Matrix4();
  if (Array.isArray(node.matrix) && node.matrix.length === 16) {
    m.fromArray(node.matrix);
    return m;
  }
  const t = node.translation ? new THREE.Vector3(...node.translation) : new THREE.Vector3();
  const q = node.rotation ? new THREE.Quaternion(...node.rotation) : new THREE.Quaternion();
  const s = node.scale ? new THREE.Vector3(...node.scale) : new THREE.Vector3(1, 1, 1);
  return m.compose(t, q, s);
}

/**
 * Lee el bloque JSON de un GLB y calcula la caja local (THREE.Box3) a partir de los
 * min/max de los accessors POSITION (estándar glTF 2.0, compatible con KHR_mesh_quantization
 * y EXT_meshopt_compression sin descomprimir búferes).
 */
export function parseGlbBounds(buffer) {
  if (!buffer || buffer.byteLength < 20) throw new Error('GLB truncado');
  const view = new DataView(buffer.buffer, buffer.byteOffset, buffer.byteLength);
  if (view.getUint32(0, true) !== GLB_MAGIC || view.getUint32(4,true) !== 2 || view.getUint32(8,true) !== buffer.length) throw new Error('Cabecera GLB inválida');
  const chunkLen = view.getUint32(12, true);
  const chunkType = view.getUint32(16, true);
  if (chunkType !== CHUNK_JSON || 20 + chunkLen > buffer.byteLength) throw new Error('Bloque JSON de GLB inválido');
  const json = JSON.parse(Buffer.from(buffer.buffer, buffer.byteOffset + 20, chunkLen).toString('utf8'));
  const nodes = json.nodes ?? [];
  const meshes = json.meshes ?? [];
  const accessors = json.accessors ?? [];

  const box = new THREE.Box3();
  const corner = new THREE.Vector3();
  let primitives = 0, triangles = 0;
  const visited = new Set();

  const visit = (nodeIndex, parentMatrix) => {
    const node = nodes[nodeIndex];
    if (!node || visited.has(nodeIndex)) throw Error("Jerarquía GLB inválida");
    visited.add(nodeIndex);
    const world = new THREE.Matrix4().multiplyMatrices(parentMatrix, nodeLocalMatrix(node));
    if (Number.isInteger(node.mesh) && meshes[node.mesh]) {
      for (const prim of meshes[node.mesh].primitives ?? []) {
        const posIndex = prim.attributes?.POSITION;
        if (!Number.isInteger(posIndex)) continue;
        const acc = accessors[posIndex];
        if (!acc || !Array.isArray(acc.min) || !Array.isArray(acc.max) || acc.min.length < 3 || acc.max.length < 3) continue;
        primitives++;
        const count = accessors[prim.indices ?? posIndex].count;
        if ((prim.mode ?? 4) === 4) triangles += count / 3;
        else if ([5,6].includes(prim.mode)) triangles += Math.max(0,count-2);
        const lo = [
          dequantize(acc.min[0], acc.componentType, acc.normalized),
          dequantize(acc.min[1], acc.componentType, acc.normalized),
          dequantize(acc.min[2], acc.componentType, acc.normalized),
        ];
        const hi = [
          dequantize(acc.max[0], acc.componentType, acc.normalized),
          dequantize(acc.max[1], acc.componentType, acc.normalized),
          dequantize(acc.max[2], acc.componentType, acc.normalized),
        ];
        for (let ix = 0; ix < 2; ix++) {
          for (let iy = 0; iy < 2; iy++) {
            for (let iz = 0; iz < 2; iz++) {
              corner.set(ix ? hi[0] : lo[0], iy ? hi[1] : lo[1], iz ? hi[2] : lo[2]).applyMatrix4(world);
              box.expandByPoint(corner);
            }
          }
        }
      }
    }
    for (const child of node.children ?? []) visit(child, world);
  };

  const identity = new THREE.Matrix4();
  const sceneIdx = Number.isInteger(json.scene) ? json.scene : 0;
  const roots = json.scenes?.[sceneIdx]?.nodes;
  if (Array.isArray(roots) && roots.length) {
    for (const idx of roots) visit(idx, identity);
  } else {
    const childSet = new Set();
    for (const n of nodes) for (const c of n.children ?? []) childSet.add(c);
    for (let i = 0; i < nodes.length; i++) if (!childSet.has(i)) visit(i, identity);
  }
  if (box.isEmpty()) throw new Error('GLB sin geometría con POSITION min/max');
  return { box, primitives, triangles, materials: json.materials?.length ?? 0, bytes: buffer.byteLength };
}

export function readModels(file) {
  const read = path => readFileSync(path, 'utf8');
  if (!file.endsWith('city.toml')) return JSON.parse(read(file));
  const models = [];
  for (const {at:[x,z]} of parse(read(file)).district) {
    const name = 'd'+x+'_'+z+'.toml';
    const {group} = parse(read(join(dirname(file), 'scenery', name)));
    for (const piece of group.flatMap(g => g.pieces).filter(p => p.kind === 'model')) {
      models.push({file:'models/'+piece.file, at:[piece.at[0],piece.y ?? 0,piece.at[1]],
        yaw:(piece.yaw_deg ?? 0)*Math.PI/180, scale:piece.scale ?? 1});
    }
  }
  return {id:parse(read(file)).name, models};
}

const round = x => Math.round(x*1000)/1000;
const center = b => b.getCenter(new THREE.Vector3());

export function audit(file) {
  file = resolve(file);
  const {id, models} = readModels(file);
  if (!models?.length) throw Error('Faltan modelos');
  const cache = new Map(), boxes = [], warnings = [];
  function load(name) {
    const path = resolve(dirname(file), name);
    if (!path.startsWith(dirname(file)+sep) || !name.endsWith('.glb')) throw Error('Usa un GLB de la zona');
    if (!cache.has(name)) cache.set(name, parseGlbBounds(readFileSync(path)));
    return cache.get(name);
  }
  const placements = models.map(({file:name, at, yaw=0, scale=1, lod1, ground}, i) => {
    if (at.length !== 3 || ![...at,yaw,scale].every(Number.isFinite) || scale<=0) throw Error('Pose inválida');
    const {box, ...metrics} = load(name);
    const matrix = new THREE.Matrix4().makeRotationY(yaw).scale(new THREE.Vector3().setScalar(scale)).setPosition(...at);
    const world = box.clone().applyMatrix4(matrix);
    if (world.isEmpty() || ![...world.min,...world.max].every(Number.isFinite)) throw Error('Caja inválida');
    boxes.push(world);
    const row = {i, name, ...metrics, min:world.min.toArray().map(round), max:world.max.toArray().map(round)};
    if (lod1) {
      const other = load(lod1);
      const far = other.box.clone().applyMatrix4(matrix);
      row.lod1 = {file:lod1, triangles:other.triangles, materials:other.materials,
        deltaCenter:round(center(world).distanceTo(center(far))), deltaBase:round(far.min.y-world.min.y)};
      if (row.lod1.deltaCenter>.25 || Math.abs(row.lod1.deltaBase)>.1) warnings.push({i, reason:'Comprobar LOD'});
    }
    if (Number.isFinite(ground)) {
      row.base = round(world.min.y-ground);
      if (Math.abs(row.base)>.1) warnings.push({i, reason:'Comprobar apoyo'});
    }
    return row;
  });
  const overlaps = [];
  for (const [i,box] of boxes.entries()) {
    for (let j=0; j<i; j++) {
      const size = box.clone().intersect(boxes[j]).getSize(new THREE.Vector3());
      if (Math.min(...size)>.05) overlaps.push({i,j,size:size.toArray().map(round)});
    }
  }
  return {id, placements, overlaps, warnings, uniqueFiles:cache.size,
    bytes:[...cache.values()].reduce((s,m)=>s+m.bytes,0)};
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const file=process.argv[2] ?? 'examples/feria/city.toml';
  const report=audit(file);
  const dir=resolve('data/auditoria');
  mkdirSync(dir,{recursive:true});
  const path=join(dir,report.id.replace(/[^\w-]/g,'_')+'.json');
  writeFileSync(path,JSON.stringify(report,null,2)+'\n');
  console.table(report.placements.map(({i,name,triangles,materials,lod1})=>
    ({i,name,triangles,materials,LOD1:lod1?.triangles})));
  console.log(report.warnings.length,'avisos ·',report.overlaps.length,'cruces de cajas para revisar ·',path);
}

// Record samples of every mesh the JavaScript original builds for the reference faces.
// Usage: node reference/meshes.mjs [path/to/face-generator] [output-dir] [samples-per-array]
// SPDX-License-Identifier: GPL-2.0-only
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

const here = import.meta.dirname;
const source = path.resolve(process.argv[2] ?? "/mnt/dev/face-generator");
const output = path.resolve(process.argv[3] ?? here);
const samples = Number(process.argv[4] ?? 48);
const load = (file) => import(pathToFileURL(path.join(source, "src", file)));

const { parseFaceCode } = await load("face-model.js");
const { parseWebglGlb } = await load("gnm-assets.js");
const { parseGnmPlayerPayload } = await load("gnm-player-model.js");
const renderer = await load("gnm-player-renderer.js");
const work = path.join(source, "tools/gnm/work");
const read = (name) => {
  const buffer = fs.readFileSync(path.join(work, name));
  return buffer.buffer.slice(buffer.byteOffset, buffer.byteOffset + buffer.byteLength);
};
const model = parseGnmPlayerPayload(JSON.parse(fs.readFileSync(path.join(work, "gnm-player-generator.json"), "utf8")), read("gnm-player-generator.bin"));
const staticData = renderer.buildGnmPlayerStatic(parseWebglGlb(read("gnm-official-head-render.glb")), model);

const blob = [];
/** Keep every `step`-th row, so a few dozen rows cover the array. */
const sample = (values, width) => {
  const rows = values.length / width;
  const step = Math.max(1, Math.floor(rows / samples));
  const offset = blob.length;
  const kept = [];
  for (let row = 0; row < rows; row += step) kept.push(...values.slice(row * width, row * width + width));
  blob.push(...kept);
  return { offset, rows, width, step };
};
const mesh = (item) => (item ? {
  positions: sample(item.vertices, 3),
  normals: sample(item.normals, 3),
  uvs: sample(item.uvs, item.uvs.length / (item.vertices.length / 3) || 2),
  indices: sample(item.indices, 3),
} : null);
const strands = (item) => ({
  ...mesh(item),
  surface: sample(item.surface, 4),
  roots: sample(item.rootVertices, 1),
  tiers: [item.strandCount, item.tiers.reducedIndexCount, item.tiers.aoIndexCount],
  tipFade: item.tipFade,
  roughness: item.roughness ?? null,
});
const faces = JSON.parse(fs.readFileSync(path.join(here, "faces.json"), "utf8")).map(({ id, code }) => {
  const frame = renderer.computeGnmPlayerFrame({ model, staticData }, parseFaceCode(code));
  const { eyes, groom } = frame;
  return {
    id,
    normals: sample(frame.renderNormals, 3),
    cavity: sample(frame.renderCavity, 1),
    curvature: sample(frame.renderCurvature, 1),
    facial: sample(frame.facialUnderlay, 2),
    envelope: sample(frame.shell.positions, 3),
    envelopeNormals: sample(frame.shell.normals, 3),
    bust: mesh(frame.bust),
    collar: frame.bust.collarPlane,
    frames: mesh(frame.glasses?.frames),
    lenses: mesh(frame.glasses?.lenses),
    bun: mesh(frame.bun),
    lashes: { ...mesh(eyes.lashes), surface: sample(eyes.lashes.surface, 4) },
    tearLine: mesh(eyes.tearLine),
    eyes: eyes.uniforms && Object.fromEntries(Object.entries(eyes.uniforms).map(([key, value]) => [key, Array.from(value)])),
    lashPigment: eyes.lashPigment,
    iris: eyes.iris,
    hair: strands(groom.hair),
    part: groom.hair.part,
    beard: strands(groom.beard),
    brows: strands(groom.brow),
  };
});
fs.writeFileSync(path.join(output, "meshes.json"), `${JSON.stringify(faces)}\n`);
fs.writeFileSync(path.join(output, "meshes.f32"), new Uint8Array(Float32Array.from(blob).buffer));
console.log(`${faces.length} faces, ${blob.length} values -> ${output}`);

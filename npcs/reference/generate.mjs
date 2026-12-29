// Record the JavaScript original's identity and geometry output.
// Usage: node reference/generate.mjs [path/to/face-generator] [output-dir]
// SPDX-License-Identifier: GPL-2.0-only
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

const here = import.meta.dirname;
const source = path.resolve(process.argv[2] ?? "/mnt/dev/face-generator");
const output = path.resolve(process.argv[3] ?? here);
const load = (file) => import(pathToFileURL(path.join(source, "src", file)));

const face = await load("face-model.js");
const { parseWebglGlb } = await load("gnm-assets.js");
const gnm = await load("gnm-player-model.js");
const { buildGnmPlayerStatic } = await load("gnm-player-renderer.js");

const presentations = ["masculine", "feminine", "neutral"];
const random = new face.Randomizer(20261222);
const pick = (list) => list[random.int(list.length)];
const checksum = (text) => face.hashSeed(text).toString(36).padStart(7, "0").slice(-7);
const sealed = (fields, separator) => {
  const payload = fields.join(separator);
  return `${payload}${separator}${checksum(payload)}`;
};
const color = () => random.int(0x1000000).toString(16).padStart(6, "0");
const age = () => 16 + random.int(45);

// ---- Identity -------------------------------------------------------------
const lines = [];
const record = (...fields) => lines.push(fields.join("\t"));
const seeds = Array.from({ length: 995 }, (_, index) => `player-${index}`).concat(["", "Íñigo Muñoz", "李雷", "⚽🧤", "0"]);
seeds.forEach((seed, index) => {
  const years = 16 + (index % 45);
  const who = presentations[index % 3];
  const profile = face.createProfile({ seed, age: years, presentation: who });
  const values = face.getFaceValues(profile);
  const assets = face.getFaceAssetIds(profile);
  record("text", seed, years, who, face.formatFaceCode(profile),
    face.FACE_VARS.map(({ key }) => values[key]).join(","), face.FACE_VARS.map(({ key }) => assets[key]).join(","));
});
for (const seed of [0, 1, 0x7fffffff, 0x80000000, 0xffffffff, ...Array.from({ length: 1000 }, () => random.nextU32())]) {
  const years = age();
  const who = pick(presentations);
  record("number", seed, years, who, face.formatFaceCode(face.createProfile({ seed, age: years, presentation: who })));
}
for (let index = 0; index < 1000; index += 1) {
  const sf1 = sealed(["SF1", random.nextU32().toString(36), random.nextU32().toString(36), age().toString(36), pick(["m", "f", "n"]), color(), color()], "-");
  const raw = sealed(["SF2", face.DEFAULT_STYLE_LABEL, random.nextU32().toString(36), random.nextU32().toString(36), random.nextU32().toString(36), age().toString(36), pick(["m", "f", "n"]), color(), color()], "~");
  record("parse", sf1, face.formatFaceCode(face.parseFaceCode(sf1)));
  record("parse", raw, face.formatFaceCode(face.parseFaceCode(raw)));

  const base = face.createProfile({ seed: random.nextU32(), age: age(), presentation: pick(presentations) });
  const code = face.formatFaceCode(base);
  const variable = face.FACE_VARS[index % face.FACE_VARS.length];
  const value = random.int(variable.validValues + 2);
  const delta = random.int(41) - 20;
  const years = age();
  const who = pick(presentations);
  record("set", code, variable.key, value, face.formatFaceCode(face.setFeature(base, variable.key, value)));
  record("cycle", code, variable.key, delta, face.formatFaceCode(face.changeFeature(base, variable.key, delta)));
  record("age", code, years, face.formatFaceCode(face.ageProfile(base, years - base.age)));
  record("present", code, who, face.formatFaceCode(face.setPresentation(base, who)));
}
const good = ["SF2", face.DEFAULT_STYLE_LABEL, "1", "1", "1", "o", "n", "112233", "445566"];
const broken = (index, value) => sealed(good.with(index, value), "~");
const rejected = [
  "", "SF3~x", "SF2~", `${sealed(good, "~")}x`, sealed(good, "~").slice(0, -1), sealed([...good, "x"], "~"),
  broken(1, "other/style"), broken(2, "zzzzzzz"), broken(2, "+1"), broken(3, "-1"), broken(4, ""), broken(5, "f"),
  broken(5, "1p"), broken(6, "x"), broken(7, "11223"), broken(8, "gggggg"), "SF1-1-1-o-n-112233-445566-0000000",
  sealed(["SF1", "1", "1", "1", "n", "112233", "445566"], "-"),
];
for (const code of rejected) {
  let accepted = true;
  try { face.parseFaceCode(code); } catch { accepted = false; }
  if (accepted) throw new Error(`Original accepts supposedly invalid code: ${code}`);
  record("reject", code);
}

// ---- Fifty reference faces ------------------------------------------------
const work = path.join(source, "tools/gnm/work");
const read = (name) => {
  const buffer = fs.readFileSync(path.join(work, name));
  return buffer.buffer.slice(buffer.byteOffset, buffer.byteOffset + buffer.byteLength);
};
const model = gnm.parseGnmPlayerPayload(JSON.parse(fs.readFileSync(path.join(work, "gnm-player-generator.json"), "utf8")), read("gnm-player-generator.bin"));
const { template } = buildGnmPlayerStatic(parseWebglGlb(read("gnm-official-head-render.glb")), model);
fs.mkdirSync(path.join(output, "geometry"), { recursive: true });

const faces = Array.from({ length: 50 }, (_, index) => {
  const id = String(index + 1).padStart(2, "0");
  let profile = face.createProfile({ seed: `reference-${id}`, age: 18 + ((index * 7) % 43), presentation: presentations[index % 3] });
  // Cover every hairstyle, beard and skin tone; the last two faces are bald.
  profile = face.setFeature(profile, "hairVisible", index < 48 ? 1 : 0);
  profile = face.setFeature(profile, "hair", index % 12);
  profile = face.setFeature(profile, "beard", (index + Math.floor(index / 12)) % 6);
  profile = face.setFeature(profile, "skin", (index + Math.floor(index / 8)) % 8);
  const identity = gnm.sampleGnmPlayerIdentity(profile, model);
  const expression = gnm.gnmPlayerExpression(profile, "auto");
  const positions = gnm.reconstructGnmPlayerPositions(model, template, identity, expression.weights);
  // Source-vertex positions in meters, little-endian f32 xyz.
  fs.writeFileSync(path.join(output, "geometry", `${id}.f32`), new Uint8Array(Float32Array.from(positions).buffer));
  return {
    id,
    code: face.formatFaceCode(profile),
    assets: face.getFaceAssetIds(profile),
    expressionWeights: expression.weights,
    coefficients: Array.from(identity.coefficients),
    featureWeights: Array.from(identity.featureWeights),
    landmarks: Array.from(gnm.gnmPlayerLandmarks(model, positions)),
    measuredMm: gnm.measureGnmPlayerFeatures(model, positions),
  };
});
for (const [key, count] of [["hair", 12], ["beard", 6], ["skin", 8]]) {
  const seen = new Set(faces.map((item) => item.assets[key]));
  if (seen.size !== count) throw new Error(`Reference faces cover only ${seen.size}/${count} ${key} values`);
}
fs.writeFileSync(path.join(output, "identity.tsv"), `${lines.join("\n")}\n`);
fs.writeFileSync(path.join(output, "faces.json"), `${JSON.stringify(faces, null, 1)}\n`);
console.log(`${lines.length} identity records, ${faces.length} faces -> ${output}`);

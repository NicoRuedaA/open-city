// Saca de murcia3d (mazarzycki) los edificios de Murcia como modelos .glb para Open City, uno por cuadrado.
// Se copia en `game/src/` de ese proyecto y corre en su página de desarrollo: ver LEEME.md.
//
// Las plantas de los edificios vienen del Catastro, y las plazas y el río, de la foto aérea (PNOA).
// Las calles, los comercios, los árboles y los arriates salen de OpenStreetMap: se tiran aquí, nada
// más abrirlos, para que la carpeta de Murcia pueda seguir siendo CC-BY 4.0.
import * as THREE from 'three'
import { buildCathedral } from './cathedral'
import { Batch, buildChunk, type Arrays, type Chunk, type ChunkData } from './chunk'
import { box, join, tinted } from './shapes'
import type { Building, City, Ring } from './city'
import { M, loadMaterials } from './materials'
import { addOldTown, houseShops } from './oldtown'
import { ROOFTOPS } from './roofs'
import { assignShops, KINDS, NAMES } from './shopList'
import { shopPictures } from './shops'
import { Bridges, bridgeLamp, BRIDGE_LAMPS, bridgeStone } from './puentes'
import { CatalinaSquare, plantCatalina } from './catalinasquare'
import { FlowerSquare, plantFlores } from './flowersquare'
import { Gardens, plantSquares } from './gardens'
import { Squares } from './squares'
import { BEDS, Glorieta, GLORIETA_SEATS } from './glorieta'
import { cathedral as nave } from './interiors'
import { home } from './home'
import { Jets, type Stream } from './jets'
import { River } from './river'
import { Builder } from './room'
import { cityTexture, L } from './textures'

/** De las coordenadas de murcia3d (x este, z sur) a las del juego. */
const MOVE = [434, 120]
/** Cuadrados de 256 m que se sacan, en las coordenadas del juego, y cuánto se asoma la ciudad alrededor. */
const SQUARES = [[0, -1], [1, -1], [0, 0], [1, 0]], SIDE_M = 256, RING = 48, CELL = 88
/** Todo junto, en las de murcia3d. */
const ZONE = [0 - MOVE[0], -256 - MOVE[1], 512 - MOVE[0], 256 - MOVE[1]]
/** Casas que no van en el modelo: un punto de dentro, en el juego, y por qué (`parcela`: se entra en ella, está en `parcels/`; `iglesia`: hay un modelo mejor). */
const OWN_PARCEL: [number, number, string][] = await (await fetch('./quitar.json')).json().catch(() => [])
/** Cuadrado que le toca a un punto (los del borde, al más cercano), o -1 si queda lejos. */
const squareOf = (x: number, z: number) => {
  if (x < ZONE[0] - RING || x > ZONE[2] + RING || z < ZONE[1] - RING || z > ZONE[3] + RING) return -1
  const at = [x + MOVE[0], z + MOVE[1]].map((v, i) => Math.min(1 - i, Math.max(-i, Math.floor(v / SIDE_M))))
  return SQUARES.findIndex(q => q[0] === at[0] && q[1] === at[1])
}
const centreOf = (q: number[]) => [(q[0] + 0.5) * SIDE_M - MOVE[0], (q[1] + 0.5) * SIDE_M - MOVE[1]]
const nameOf = (q: number[]) => `${q[0]}_${q[1]}`
/** Metros que cubre cada foto y cuánto sube su brillo (los colores van aparte, en los vértices). */
const METRES = [2.2, 3, 4, 1.8, 2, 3, 2.5, 2.4], GAIN = 2
const FACADES = [L.classic, L.modern, L.brick, L.bay, L.small, L.ornate, L.office, L.portal, L.garage, L.shopAwning, L.shopGlass, L.cafe]

type V = { p: number[]; n: number[]; t: number[]; u: number[]; c: number[]; i: number[] }
interface Mat { name: string; rough: number; metal?: number; color?: number[]; albedo?: string; normal?: string; mr?: string; alpha?: 'MASK' | 'BLEND'; cutoff?: number; both?: boolean; plain?: boolean; glow?: { map?: string; color: number[] }; flat?: boolean; opacity?: number }
const materials = new Map<string, Mat>(), pictures = new Map<string, { rgba: ImageData; srgb: boolean }>()
const mat = (m: Mat) => { if (!materials.has(m.name)) materials.set(m.name, m); return m.name }

/** Lo que va en un nodo: un montón de triángulos por material. */
class Pile {
  parts = new Map<string, V>()
  of(name: string) { let v = this.parts.get(name); if (!v) this.parts.set(name, (v = { p: [], n: [], t: [], u: [], c: [], i: [] })); return v }
}
const add3 = (o: number[], a: number, b: number, c: number) => { o.push(a, b, c) }
/** Metros sobre la superficie: a lo largo y a lo alto en las paredes, el plano en lo horizontal. */
const onSurface = (p: number[], n: number[]) => {
  if (Math.abs(n[1]) > 0.8) return { at: [p[0], -p[2]], t: [1, 0, 0] }
  const l = Math.hypot(n[0], n[2]) || 1, t = [n[2] / l, 0, -n[0] / l]
  const b = [n[1] * t[2] - n[2] * t[1], n[2] * t[0] - n[0] * t[2], n[0] * t[1] - n[1] * t[0]]
  return { at: [p[0] * t[0] + p[2] * t[2], p[0] * b[0] + p[1] * b[1] + p[2] * b[2]], t }
}
/** La luz de Open City es más fuerte que la de murcia3d: los colores bajan un poco para no quemarse. */
const tone = (q: number) => 0.8 * Math.max(0, q) ** 1.35
const vertex = (v: V, p: number[], n: number[], uv: number[], c: number[], t = [1, 0, 0]) => {
  add3(v.p, p[0], p[1], p[2]); add3(v.n, n[0], n[1], n[2]); v.t.push(t[0], t[1], t[2], 1); v.u.push(uv[0], uv[1]); v.c.push(tone(c[0]), tone(c[1]), tone(c[2]), 1)
  return v.p.length / 3 - 1
}
const photo = (k: number, name: string, rough: number, both = false) => mat({ name: both ? `${name}_2` : name, rough, albedo: `${name}_albedo`, normal: `${name}_nor`, both, color: [GAIN, GAIN, GAIN, 1] })

/** Un vértice sobre una foto: la UV sale de su sitio en el mundo. */
const onPhoto = (v: V, k: number, p: number[], n: number[], c: number[], zoom = 1) => {
  const { at, t } = onSurface(p, n)
  return vertex(v, p, n, [(at[0] * zoom) / METRES[k], (-at[1] * zoom) / METRES[k]], c, t)
}

const PHOTOS: Record<number, [number, string, number]> = {
  [L.plain]: [M.plaster, 'revoco', 0.92], [L.side]: [M.plaster, 'revoco', 0.92], [L.roof]: [M.terrace, 'azotea', 0.95],
  [L.stone]: [M.stone, 'sillar', 0.88], [L.brickwork]: [M.brick, 'ladrillo', 0.9], [L.tiles]: [M.clay, 'teja', 0.85], [L.rubble]: [M.stone, 'sillar', 0.9],
}
const hash = (a: number, b: number) => { const s = Math.sin(a * 127.1 + b * 311.7) * 43758.5453; return s - Math.floor(s) }

let shops: ReturnType<typeof shopPictures>, sheets: ReturnType<typeof cityTexture>
/** Dónde caen el rótulo y el escaparate en cada tipo de bajo, de 0 a 1 (los mismos números que `shops.ts`). */
const PLATE: Record<number, number[]> = { 8: [0.07, 0.803, 0.93, 0.932], 9: [0.023, 0.797, 0.977, 0.93], 11: [0.02, 0.805, 0.98, 0.932] }
const PANE: Record<number, number[]> = { 8: [0.1, 0.133, 0.617, 0.72], 9: [0.04, 0.094, 0.625, 0.766], 11: [0.516, 0.234, 0.953, 0.742] }
const SIDE = 8, LINES = Math.ceil((KINDS * NAMES) / SIDE), COLS = 7, ROWS = 4
/** Todos los rótulos en una lámina y todos los géneros en otra: las tiendas solo dicen qué trozo les toca. */
function atlas(which: 'signs' | 'goods') {
  const name = which === 'signs' ? 'rotulos' : 'generos'
  if (!materials.has(name)) {
    const c = shops[which].image as HTMLCanvasElement
    pictures.set(`${name}_albedo`, { rgba: c.getContext('2d')!.getImageData(0, 0, c.width, c.height), srgb: true })
    if (which === 'signs') mat({ name: 'rotulos@noche', rough: 0.6, albedo: 'rotulos_albedo', glow: { map: 'rotulos_albedo', color: [GLOW * 0.7, GLOW * 0.7, GLOW * 0.7] } })
    mat({ name, rough: 0.35, albedo: `${name}_albedo`, alpha: 'MASK', cutoff: 0.5 })
  }
  return which === 'signs' ? 'rotulos@noche' : name
}
/** Brillo de una hoja: el cristal refleja y lo demás no. */
function gloss(sheet: number, name: string) {
  if (pictures.has(name)) return
  const S = 512, out = new ImageData(S, S), lamps = sheets.g.image.data as Uint8Array
  for (let y = 0; y < S; y++) for (let x = 0; x < S; x++) { const s = (sheet * S * S + (S - 1 - y) * S + x) * 4, d = (y * S + x) * 4; out.data.set([255, lamps[s + 1] > 127 ? 22 : 225, 0, 255], d) }
  pictures.set(name, { rgba: out, srgb: false })
}
/** Hoja de fachada en dos capas: lo que toma el color de la casa y, encima, ventanas y persianas. */
function facadeSheet(sheet: number) {
  const base = `fachada_${sheet}`, top = `huecos_${sheet}`
  if (materials.has(base)) return [base, top]
  const S = 512, a = new ImageData(S, S), b = new ImageData(S, S), data = sheets.t.image.data as Uint8Array
  for (let y = 0; y < S; y++) for (let x = 0; x < S; x++) {
    const s = (sheet * S * S + (S - 1 - y) * S + x) * 4, d = (y * S + x) * 4, own = data[s + 3] > 127
    for (let k = 0; k < 3; k++) { a.data[d + k] = own ? data[s + k] : 235; b.data[d + k] = data[s + k] }
    a.data[d + 3] = 255; b.data[d + 3] = own ? 0 : 255
  }
  pictures.set(`${base}_albedo`, { rgba: a, srgb: true }); pictures.set(`${top}_albedo`, { rgba: b, srgb: true }); gloss(sheet, `${top}_mr`)
  mat({ name: base, rough: 0.92, albedo: `${base}_albedo` }); mat({ name: top, rough: 1, albedo: `${top}_albedo`, mr: `${top}_mr`, alpha: 'MASK', cutoff: 0.5 })
  return [base, top]
}
/** De noche: la mitad de las casas tiene luz, y casi todas las tiendas. */
const LIT = 0.5, OPEN = 0.88, WARM = [[1, 0.62, 0.28], [1, 0.76, 0.46]], GLOW = 2.4
/** La misma hoja con la luz encendida: el nombre acaba en `@noche` y el juego la enciende al anochecer. */
function litSheet(sheet: number) {
  const top = facadeSheet(sheet)[1], name = `luces_${sheet}@noche`
  if (materials.has(name)) return name
  const S = 512, out = new ImageData(S, S), lamps = sheets.g.image.data as Uint8Array
  for (let y = 0; y < S; y++) for (let x = 0; x < S; x++) { const s = (sheet * S * S + (S - 1 - y) * S + x) * 4, k = lamps[s]; out.data.set([k, k, k, 255], (y * S + x) * 4) }
  pictures.set(`luces_${sheet}`, { rgba: out, srgb: true })
  return mat({ ...materials.get(top)!, name, glow: { map: `luces_${sheet}`, color: WARM[sheet % 2].map(c => c * GLOW) } })
}
/** Marco de ventana: el cristal es otra pieza, que va detrás. */
function paneSheet(sheet: number) {
  const name = `marco_${sheet}`
  if (materials.has(name)) return name
  const S = 512, a = new ImageData(S, S), lamps = sheets.g.image.data as Uint8Array
  for (let y = 0; y < S; y++) for (let x = 0; x < S; x++) { const s = (sheet * S * S + (S - 1 - y) * S + x) * 4; a.data.set([255, 255, 255, lamps[s + 1] > 127 ? 0 : 255], (y * S + x) * 4) }
  pictures.set(`${name}_albedo`, { rgba: a, srgb: true })
  return mat({ name, rough: 0.6, albedo: `${name}_albedo`, alpha: 'MASK', cutoff: 0.5 })
}

/** Reparte los triángulos de un montón de murcia3d entre los materiales de aquí. */
function sort(a: Arrays | null, to: Pile) {
  if (!a) return
  const P = (i: number) => [a.pos[i * 3], a.pos[i * 3 + 1], a.pos[i * 3 + 2]], N = (i: number) => { const n = [a.nor[i * 3] / 127, a.nor[i * 3 + 1] / 127, a.nor[i * 3 + 2] / 127], l = Math.hypot(...n) || 1; return n.map(q => q / l) }
  const C = (i: number) => [a.col[i * 3], a.col[i * 3 + 1], a.col[i * 3 + 2]], U = (i: number) => [a.sur[i * 3], a.sur[i * 3 + 1]]
  const out = (p: number[], n: number[], d: number) => p.map((q, k) => q + n[k] * d), memo = new Map<string, number>()
  /** ¿Empieza en `k` un rectángulo de cuatro vértices seguidos (dos triángulos)? */
  const quad = (k: number) => { const i = a.idx, n = i[k]; return i[k + 1] === n + 1 && i[k + 2] === n + 2 && i[k + 3] === n && i[k + 4] === n + 2 && i[k + 5] === n + 3 }
  for (let k = 0; k < a.idx.length; k += 3) {
    const tri = [a.idx[k], a.idx[k + 1], a.idx[k + 2]], code = a.sur[tri[0] * 3 + 2], sheet = Math.floor(code + 0.5)
    const put = (name: string, make: (v: V, i: number) => number, tag = name) => { const v = to.of(name); for (const i of tri) { const key = `${tag}|${i}`; let j = memo.get(key); if (j === undefined) memo.set(key, (j = make(v, i))); v.i.push(j) } }
    const ph = PHOTOS[sheet]
    if (ph) {
      const [m, name, rough] = ph
      put(photo(m, name, rough), (v, i) => (sheet === L.tiles ? vertex(v, P(i), N(i), [(U(i)[0] * 1.9) / METRES[m], (-U(i)[1] * 2.4) / METRES[m]], C(i), onSurface(P(i), N(i)).t) : onPhoto(v, m, P(i), N(i), C(i))))
    } else if (sheet === L.pane2 || sheet === L.pane3) {
      // Cada ventana llega como un rectángulo de cuatro vértices seguidos: abajo, abajo, arriba, arriba.
      if (!quad(k)) continue
      const q = [tri[0], tri[1], tri[2], a.idx[k + 5]], cell = [Math.floor(U(q[0])[0]), Math.floor(U(q[0])[1])], die = hash(cell[0] + 5, cell[1] + 3), n = N(q[0])
      const down = die < 0.34 || cell[1] > 99 ? 0 : die < 0.68 ? (die - 0.34) * 2.4 : die < 0.93 ? 1 : 0.12
      const at = (side: number, h: number) => { const lo = P(q[side ? 1 : 0]), hi = P(q[side ? 2 : 3]); return lo.map((v, j) => v + (hi[j] - lo[j]) * h) }
      const face = (name: string, h0: number, h1: number, d: number, c: number[], uv: (s: number, h: number) => number[]) => { const v = to.of(name), j = [[0, h0], [1, h0], [1, h1], [0, h1]].map(([s, h]) => vertex(v, out(at(s, h), n, d), n, uv(s, h), c)); v.i.push(j[0], j[1], j[2], j[0], j[2], j[3]) }
      const u = [U(q[0])[0] - cell[0], U(q[1])[0] - cell[0]], glass = { rough: 0.07, color: [0.035, 0.05, 0.06, 1], plain: true }, warm = hash(cell[0] + 2, cell[1] + 8) < 0.5 ? 0 : 1
      const on = hash(cell[0] + 11, cell[1] + 17 + Math.round(P(q[0])[0])) < LIT
      face(on ? mat({ ...glass, name: `cristal_${warm}@noche`, glow: { color: WARM[warm].map(c => c * GLOW * 0.45) } }) : mat({ name: 'cristal', ...glass }), 0, 1 - down, 0, [1, 1, 1], () => [0, 0])
      if (down) { // persiana: lamas de unos 5 cm
        const high = Math.abs(P(q[2])[1] - P(q[1])[1]), hue = hash(cell[0] + 9, cell[1] + 5), c = hue > 0.93 ? [0.147, 0.1, 0.06] : hue > 0.62 ? [0.296, 0.263, 0.204] : [0.462, 0.434, 0.367]
        face(mat({ name: 'persiana', rough: 0.7, albedo: 'persiana_albedo', normal: 'persiana_nor' }), 1 - down, 1, 0.006, c, (s, h) => [s, ((1 - h) * high) / 0.4])
      }
      face(paneSheet(sheet), 0, 1, 0.014, C(q[0]), (s, h) => [u[s], 1 - h])
    } else if (FACADES.includes(sheet)) {
      const [base, over] = facadeSheet(sheet)
      put(base, (v, i) => vertex(v, P(i), N(i), [U(i)[0], -U(i)[1]], C(i)))
      put(over, (v, i) => vertex(v, out(P(i), N(i), 0.012), N(i), [U(i)[0], -U(i)[1]], [1, 1, 1]))
      if (quad(k)) {
        // Cada hueco con luz, encima del apagado.
        const q = [tri[0], tri[1], tri[2], a.idx[k + 5]], [u0, v0] = U(q[0]), u1 = U(q[1])[0], v1 = U(q[3])[1], n = N(q[0]), p = P(q[0]), ex = P(q[1]).map((e, j) => e - p[j]), ey = P(q[3]).map((e, j) => e - p[j])
        if (u1 > u0 && v1 > v0) for (let x = Math.floor(u0 + 1e-3); x < u1 - 1e-3; x++) for (let y = Math.floor(v0 + 1e-3); y < v1 - 1e-3; y++) {
          if (hash(x + 7 + Math.round(p[0]) * 3, y + 3 + Math.round(p[2])) > (sheet >= 8 ? OPEN : LIT)) continue
          const v = to.of(litSheet(sheet)), j = [[x, y], [x + 1, y], [x + 1, y + 1], [x, y + 1]].map(([e, f]) => { const s = Math.min(u1, Math.max(u0, e)), h = Math.min(v1, Math.max(v0, f)), g = (s - u0) / (u1 - u0), i = (h - v0) / (v1 - v0); return vertex(v, out(p.map((c, m) => c + ex[m] * g + ey[m] * i), n, 0.015), n, [s, -h], [1, 1, 1]) })
          v.i.push(j[0], j[1], j[2], j[0], j[2], j[3])
        }
      }
      if (PLATE[sheet] && quad(k)) {
        // Un bajo es un rectángulo (abajo, abajo, arriba, arriba); si dobla una esquina, un trozo de él.
        const q = [tri[0], tri[1], tri[2], a.idx[k + 5]], id = Math.floor((code - sheet) * 1000), whole = Math.floor(U(q[0])[0]), u0 = U(q[0])[0] - whole, u1 = U(q[1])[0] - whole, n = N(q[0])
        const stick = (name: string, r: number[], d: number, uv: (x: number, y: number) => number[]) => {
          const lo = Math.max(r[0], u0), hi = Math.min(r[2], u1)
          if (hi - lo < 0.01) return
          const v = to.of(name), at = (u: number, h: number) => { const s = (u - u0) / (u1 - u0), g = P(q[0]).map((e, j) => e + (P(q[1])[j] - e) * s), f = P(q[3]).map((e, j) => e + (P(q[2])[j] - e) * s); return g.map((e, j) => e + (f[j] - e) * h) }
          const j = [[lo, r[1]], [hi, r[1]], [hi, r[3]], [lo, r[3]]].map(([u, h]) => vertex(v, out(at(u, h), n, d), n, uv((u - r[0]) / (r[2] - r[0]), (h - r[1]) / (r[3] - r[1])), [1, 1, 1]))
          v.i.push(j[0], j[1], j[2], j[0], j[2], j[3])
        }
        const kind = Math.floor(id / NAMES), inside = (x: number) => Math.min(0.995, Math.max(0.005, x))
        stick(atlas('signs'), PLATE[sheet], 0.024, (x, y) => [((id % SIDE) + inside(x)) / SIDE, (Math.floor(id / SIDE) + 1 - Math.min(0.97, Math.max(0.03, y))) / LINES])
        stick(atlas('goods'), PANE[sheet], 0.02, (x, y) => [((kind % COLS) + inside(x)) / COLS, (Math.floor(kind / COLS) + 1 - inside(y)) / ROWS])
      }
    } else throw new Error(`hoja ${sheet} sin material`)
  }
}

/** Barandillas: cuatro dibujos con huecos. */
function rails(a: Arrays | null, to: Pile) {
  if (!a) return
  for (let k = 0; k < a.idx.length; k += 3) {
    const kind = Math.round(a.sur[a.idx[k] * 3 + 2]), glass = kind === 2, name = `baranda_${kind}`
    if (!materials.has(name)) {
      const W = 512, H = 256, img = new ImageData(W, H), every = [1, 1.5, 1.2, 1.04][kind]
      for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
        const u = ((x + 0.5) / W) * every, v = 1 - (y + 0.5) / H, line = (x: number, e: number, w: number) => Math.abs((((x / e + 0.5) % 1) + 1) % 1 - 0.5) * e < w / 2
        const edge = v > 0.94 || v < 0.04, on = kind === 0 ? edge || line(u, 0.125, 0.028) : kind === 1 ? edge || line(v, 0.33, 0.07) || line(u, 1.5, 0.05) : kind === 2 ? edge || line(u, 1.2, 0.05) : line(u, 0.26, 0.1 + 0.07 * Math.sin(v * 9 - 0.9))
        img.data.set([255, 255, 255, on ? 255 : glass ? 90 : 0], (y * W + x) * 4)
      }
      pictures.set(`${name}_albedo`, { rgba: img, srgb: true })
      mat({ name, rough: glass ? 0.12 : 0.5, metal: glass ? 0 : 0.3, albedo: `${name}_albedo`, alpha: glass ? 'BLEND' : 'MASK', cutoff: 0.35, both: true })
    }
    const v = to.of(name), every = [1, 1.5, 1.2, 1.04][kind]
    for (const i of [a.idx[k], a.idx[k + 1], a.idx[k + 2]]) v.i.push(vertex(v, [a.pos[i * 3], a.pos[i * 3 + 1], a.pos[i * 3 + 2]], [a.nor[i * 3] / 127, 0, a.nor[i * 3 + 2] / 127], [a.sur[i * 3] / every, 1 - a.sur[i * 3 + 1]], [a.col[i * 3], a.col[i * 3 + 1], a.col[i * 3 + 2]]))
  }
}
/** Piezas sueltas de un solo color por vértice (balcones, toldos, azoteas). */
function loose(g: THREE.BufferGeometry, to: Pile, m = new THREE.Matrix4(), c = [1, 1, 1], both = true) {
  const f = g.index ? g.toNonIndexed() : g, p = f.getAttribute('position'), n = f.getAttribute('normal'), k = f.getAttribute('color'), q = new THREE.Vector3(), w = new THREE.Vector3(), turn = new THREE.Matrix3().getNormalMatrix(m)
  const v = to.of(mat({ name: both ? 'liso_2' : 'liso', rough: 0.85, both, plain: true }))
  for (let i = 0; i < p.count; i++) { q.fromBufferAttribute(p, i).applyMatrix4(m); w.fromBufferAttribute(n, i).applyMatrix3(turn).normalize(); v.i.push(vertex(v, q.toArray(), w.toArray(), [0, 0], k ? [k.getX(i) * c[0], k.getY(i) * c[1], k.getZ(i) * c[2]] : c)) }
}
function copies(list: Chunk['balconies'], shape: THREE.BufferGeometry, to: Pile) {
  for (const l of list) for (let i = 0; i < l.m.length / 16; i++) loose(shape, to, new THREE.Matrix4().fromArray(l.m, i * 16), l.c ? [l.c[i * 3], l.c[i * 3 + 1], l.c[i * 3 + 2]] : undefined)
}

/** La Catedral: piedra tallada. El cuarto color dice si es sillar (1), liso (0) o teja (2). */
function carved(mesh: THREE.Mesh, to: Pile) {
  const g = mesh.geometry, p = g.getAttribute('position'), n = g.getAttribute('normal'), c = g.getAttribute('color'), idx = g.index!, memo = new Map<string, number>()
  for (let k = 0; k < idx.count; k += 3) {
    const tri = [idx.getX(k), idx.getX(k + 1), idx.getX(k + 2)], kind = Math.round(c.getW(tri[0])), stone = c.getX(tri[0]) / Math.max(0.01, c.getZ(tri[0])) > 1.16
    const name = kind === 2 ? photo(M.clay, 'teja', 0.85, true) : kind === 1 && stone ? photo(M.stone, 'sillar_suave', 0.88, true) : mat({ name: 'liso_2', rough: 0.85, both: true, plain: true }), v = to.of(name)
    for (const i of tri) {
      const key = `${name}|${i}`
      let j = memo.get(key)
      if (j === undefined) {
        const P = [p.getX(i), p.getY(i), p.getZ(i)], q = [n.getX(i), n.getY(i), n.getZ(i)], l = Math.hypot(...q) || 1, N = q.map(e => e / l), C = [c.getX(i), c.getY(i), c.getZ(i)]
        if (kind === 2) { const s = Math.hypot(N[0], N[2]) || 1, f = [N[0] / s, N[2] / s]; j = vertex(v, P, N, [(P[2] * f[0] - P[0] * f[1]) / 2.5, Math.hypot((P[0] * f[0] + P[2] * f[1]), 0) * Math.sign(P[0] * f[0] + P[2] * f[1]) / 2.5], C, [-f[1], 0, f[0]]) }
        else if (kind === 1 && stone) j = onPhoto(v, M.stone, P, N, C, 1.35)
        else j = vertex(v, P, N, [0, 0], C)
        memo.set(key, j)
      }
      v.i.push(j)
    }
  }
}

/** Las fotos de Poly Haven (CC0): una tira de 8 cuadros con la variación de color y otra con el relieve. */
async function photos() {
  const read = async (name: string) => { const b = await createImageBitmap(await (await fetch(`./materials/${name}.jpg`)).blob()), c = document.createElement('canvas'); c.width = 512; c.height = 4096; const g = c.getContext('2d', { willReadFrequently: true })!; g.drawImage(b, 0, 0); return g }
  const [colour, relief] = await Promise.all([read('colour'), read('relief')])
  const encode = (v: number) => 255 * (v <= 0.0031308 ? v * 12.92 : 1.055 * Math.min(1, v) ** (1 / 2.4) - 0.055)
  for (const [k, name, soft] of [[M.plaster, 'revoco', 1], [M.terrace, 'azotea', 1], [M.stone, 'sillar', 1], [M.stone, 'sillar_suave', 0.5], [M.brick, 'ladrillo', 1], [M.clay, 'teja', 1]] as const) {
    const a = colour.getImageData(0, k * 512, 512, 512)
    for (let i = 0; i < a.data.length; i += 4) for (let j = 0; j < 3; j++) a.data[i + j] = encode((1 + (Math.pow(a.data[i + j] / 255 / 0.588, 1.5) - 1) * soft) / GAIN)
    pictures.set(`${name}_albedo`, { rgba: a, srgb: true }); pictures.set(`${name}_nor`, { rgba: relief.getImageData(0, k * 512, 512, 512), srgb: false })
  }
  const S = 256, slat = new ImageData(S, S), bump = new ImageData(S, S)
  for (let y = 0; y < S; y++) for (let x = 0; x < S; x++) { const f = (y / 32) % 1, k = f < 0.14 ? 150 : 255; slat.data.set([k, k, k, 255], (y * S + x) * 4); bump.data.set([128, 128 + (f < 0.14 ? -70 : (f - 0.57) * 70), 235, 255], (y * S + x) * 4) }
  pictures.set('persiana_albedo', { rgba: slat, srgb: true }); pictures.set('persiana_nor', { rgba: bump, srgb: false })
}

// Copiadas de `cityMesh.ts`, que no las deja usar desde fuera.
function balconyShape() {
  const iron = '#2b2a2b', bars = [box(1.5, 0.1, 0.62, 0, 0, 0.31, '#d9cdb8'), box(1.5, 0.05, 0.05, 0, 0.98, 0.6, iron)]
  for (const x of [-0.73, 0.73]) bars.push(box(0.05, 0.05, 0.6, x, 0.98, 0.3, iron))
  for (let i = 0; i < 9; i++) bars.push(tinted(new THREE.PlaneGeometry(0.035, 0.95).translate(-0.72 + i * 0.18, 0.5, 0.6), iron))
  for (const x of [-0.73, 0.73]) for (const z of [0.15, 0.4]) bars.push(tinted(new THREE.PlaneGeometry(0.035, 0.95).rotateY(Math.PI / 2).translate(x, 0.5, z), iron))
  return join(bars)
}
function awningShape() {
  const top = new THREE.PlaneGeometry(1, 1.35).rotateX(-1.12).translate(0, 0.02, 0.62), flap = new THREE.PlaneGeometry(1, 0.22).translate(0, -0.38, 1.23)
  return join([tinted(top, '#fff'), tinted(flap, '#ddd')])
}

/** Un .glb con las texturas fuera (`tex/*.ktx2`), que así las comparten todos. */
function glb(nodes: [string, Pile][], origin: number[]) {
  const blob: Uint8Array[] = [], views: object[] = [], accessors: object[] = [], used: string[] = [], images: object[] = [], textures: object[] = [], mats: object[] = [], names: string[] = []
  let size = 0
  const put = (d: Float32Array | Uint32Array | Uint16Array, type: string, target: number, span = false) => {
    views.push({ buffer: 0, byteOffset: size, byteLength: d.byteLength, target }); blob.push(new Uint8Array(d.buffer)); size += d.byteLength
    const n = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4 }[type]!, a: Record<string, unknown> = { bufferView: views.length - 1, componentType: d instanceof Uint32Array ? 5125 : d instanceof Uint16Array ? 5123 : 5126, ...(d instanceof Uint16Array ? { normalized: true } : {}), count: d.length / n, type }
    if (span) { const lo = [1e9, 1e9, 1e9], hi = [-1e9, -1e9, -1e9]; for (let i = 0; i < d.length; i++) { lo[i % 3] = Math.min(lo[i % 3], d[i]); hi[i % 3] = Math.max(hi[i % 3], d[i]) } a.min = lo; a.max = hi }
    accessors.push(a)
    return accessors.length - 1
  }
  const extensions = new Set<string>()
  const tex = (name: string) => { let i = names.indexOf(name); if (i < 0) { i = names.push(name) - 1; images.push({ uri: `tex/${name}.ktx2`, mimeType: 'image/ktx2' }); textures.push({ source: i, sampler: 0 }) } return { index: i } }
  const material = (name: string) => {
    let i = used.indexOf(name)
    if (i >= 0) return i
    const m = materials.get(name)!; i = used.push(name) - 1
    // Los brillos pasan de 1: van en su extensión.
    const top = m.glow ? Math.max(...m.glow.color) : 0
    if (m.glow) extensions.add('KHR_materials_emissive_strength'); if (m.flat) extensions.add('KHR_materials_unlit')
    mats.push({ name, doubleSided: !!m.both, ...(m.glow ? { emissiveFactor: m.glow.color.map(c => c / top), ...(m.glow.map ? { emissiveTexture: tex(m.glow.map) } : {}) } : {}),
      ...(m.glow || m.flat ? { extensions: { ...(m.glow ? { KHR_materials_emissive_strength: { emissiveStrength: top } } : {}), ...(m.flat ? { KHR_materials_unlit: {} } : {}) } } : {}), ...(m.alpha ? { alphaMode: m.alpha, ...(m.alpha === 'MASK' ? { alphaCutoff: m.cutoff } : {}) } : {}), ...(m.normal ? { normalTexture: tex(m.normal) } : {}),
      pbrMetallicRoughness: { baseColorFactor: m.color ?? [1, 1, 1, 1], metallicFactor: m.metal ?? 0, roughnessFactor: m.rough, ...(m.albedo ? { baseColorTexture: tex(m.albedo) } : {}), ...(m.mr ? { metallicRoughnessTexture: tex(m.mr) } : {}) } })
    return i
  }
  const meshes = nodes.map(([name, pile]) => ({ name, primitives: [...pile.parts].filter(([, v]) => v.i.length).map(([m, v]) => {
    const pos = new Float32Array(v.p); for (let i = 0; i < pos.length; i += 3) { pos[i] -= origin[0]; pos[i + 2] -= origin[1] }
    const d = materials.get(m)!
    return { material: material(m), indices: put(new Uint32Array(v.i), 'SCALAR', 34963), attributes: { POSITION: put(pos, 'VEC3', 34962, true), NORMAL: put(new Float32Array(v.n), 'VEC3', 34962), COLOR_0: put(Uint16Array.from(v.c, q => Math.round(Math.min(1, Math.max(0, q)) * 65535)), 'VEC4', 34962), ...(d.albedo ? { TEXCOORD_0: put(new Float32Array(v.u), 'VEC2', 34962) } : {}), ...(d.normal ? { TANGENT: put(new Float32Array(v.t), 'VEC4', 34962) } : {}) } }
  }) })).filter(m => m.primitives.length)
  const doc = { ...(extensions.size ? { extensionsUsed: [...extensions] } : {}), asset: { version: '2.0', generator: 'tools/ciudades/murcia/exporta.ts', copyright: 'murcia3d, mazarzycki / NubeCode; plantas: Dirección General del Catastro; fotos: Poly Haven (CC0)' }, scene: 0, scenes: [{ nodes: meshes.map((_, i) => i) }], nodes: meshes.map((m, i) => ({ name: m.name, mesh: i })), meshes, materials: mats, ...(images.length ? { images, textures, samplers: [{ magFilter: 9729, minFilter: 9987, wrapS: 10497, wrapT: 10497 }] } : {}), buffers: [{ byteLength: size }], bufferViews: views, accessors }
  let text = new TextEncoder().encode(JSON.stringify(doc)); const pad = (4 - (text.length % 4)) % 4, json = new Uint8Array(text.length + pad).fill(32); json.set(text)
  const total = 28 + json.length + size, file = new Uint8Array(total), h = new DataView(file.buffer)
  h.setUint32(0, 0x46546c67, true); h.setUint32(4, 2, true); h.setUint32(8, total, true); h.setUint32(12, json.length, true); h.setUint32(16, 0x4e4f534a, true); file.set(json, 20)
  h.setUint32(20 + json.length, size, true); h.setUint32(24 + json.length, 0x004e4942, true); let at = 28 + json.length; for (const b of blob) { file.set(b, at); at += b.length }
  return { file, triangles: [...nodes].reduce((s, [, p]) => s + [...p.parts.values()].reduce((q, v) => q + v.i.length / 3, 0), 0) }
}

/** Recorta de un montón de triángulos los que cumplen `keep`. */
function only(g0: THREE.BufferGeometry, keep: (p: number[][]) => boolean) {
  const g = g0.index ? g0.toNonIndexed() : g0, p = g.getAttribute('position'), good: number[] = []
  for (let i = 0; i + 2 < p.count; i += 3) if (keep([0, 1, 2].map(k => [p.getX(i + k), p.getY(i + k), p.getZ(i + k)]))) good.push(i, i + 1, i + 2)
  const part = new THREE.BufferGeometry()
  for (const k of ['position', 'normal', 'color']) { const a = g.getAttribute(k); part.setAttribute(k, new THREE.Float32BufferAttribute(good.flatMap(i => [a.getX(i), a.getY(i), a.getZ(i)]), 3)) }
  return part
}
/** Un dibujo hecho en un lienzo, con lados múltiplos de cuatro (los pide la compresión). */
function drawn(map: THREE.Texture, name: string) {
  const c = map.image as HTMLCanvasElement, w = Math.ceil(c.width / 4) * 4, h = Math.ceil(c.height / 4) * 4, o = document.createElement('canvas')
  o.width = w; o.height = h
  const g = o.getContext('2d')!; g.drawImage(c, 0, 0, w, h)
  pictures.set(name, { rgba: g.getImageData(0, 0, w, h), srgb: true })
}
/** Cualquier cosa de murcia3d con dibujos propios: salas y placas. */
function dressed(root: THREE.Object3D, to: Pile, name: string) {
  const seen = new Map<THREE.Texture, string>()
  root.updateMatrixWorld(true)
  root.traverseVisible(o => {
    const mesh = o as THREE.Mesh, m = mesh.material as THREE.MeshBasicMaterial
    // El espejo de verdad y la vista pintada de la terraza no se llevan: aquí la terraza da a la ciudad.
    if (!mesh.isMesh || (m.map && m.transparent && m.fog === false)) return
    if (!m.map) {
      if (!mesh.geometry.getAttribute('color')) { loose(tinted(mesh.geometry.clone(), m.color), to, mesh.matrixWorld); return }
      if (!m.isMeshBasicMaterial) { loose(mesh.geometry, to, mesh.matrixWorld); return }
      const v = to.of(mat({ name: 'brillo', rough: 1, both: true, plain: true, flat: true })), g = mesh.geometry.index ? mesh.geometry.toNonIndexed() : mesh.geometry, p = g.getAttribute('position'), c = g.getAttribute('color'), q = new THREE.Vector3()
      for (let i = 0; i < p.count; i++) { q.fromBufferAttribute(p, i).applyMatrix4(mesh.matrixWorld); v.i.push(vertex(v, q.toArray(), [0, 1, 0], [0, 0], [c.getX(i), c.getY(i), c.getZ(i)])) }
      return
    }
    let id = seen.get(m.map)
    if (!id) { seen.set(m.map, (id = `${name}_${seen.size}`)); drawn(m.map, `${id}_albedo`) }
    const v = to.of(mat({ name: id, rough: 0.8, both: true, albedo: `${id}_albedo`, color: [0.85, 0.85, 0.85, m.transparent ? m.opacity : 1], ...(m.isMeshBasicMaterial && !m.transparent ? { flat: true } : {}), ...(m.transparent ? { alpha: 'BLEND' as const } : {}) }))
    const g = mesh.geometry.index ? mesh.geometry.toNonIndexed() : mesh.geometry, p = g.getAttribute('position'), n = g.getAttribute('normal'), u = g.getAttribute('uv'), q = new THREE.Vector3(), w = new THREE.Vector3(), turn = new THREE.Matrix3().getNormalMatrix(mesh.matrixWorld)
    for (let i = 0; i < p.count; i++) {
      q.fromBufferAttribute(p, i).applyMatrix4(mesh.matrixWorld); w.fromBufferAttribute(n, i).applyMatrix3(turn).normalize()
      const at = v.p.length / 3; vertex(v, q.toArray(), w.toArray(), [u.getX(i) * m.map.repeat.x, -u.getY(i) * m.map.repeat.y], [1, 1, 1]); for (let k = 1; k < 4; k++) v.c[v.c.length - 1 - k] = 1
      v.i.push(at)
    }
  })
}
/** Una sala con el centro en el origen, sus paredes y dónde se aparece. */
function room(build: (b: Builder) => { start: readonly [number, number]; home?: { arrange(k: unknown): void } }, name: string) {
  const b = new Builder(0, 0), plan = build(b), scene = new THREE.Scene(), pile = new Pile()
  b.done(scene)
  // En casa: el tablón y la estantería, todavía sin nada ganado.
  plan.home?.arrange({ medals: [0, 0, 0], penalties: 0, story: false, album: false, cards: new Array(12).fill(false) })
  dressed(scene, pile, name)
  return { pile, plan: { walls: b.walls, start: plan.start } }
}

export async function run(save: (name: string, bytes: Uint8Array) => Promise<void>) {
  await Promise.all(['44px "Yeseva One"', '700 44px Rubik', '600 44px Rubik'].map(f => document.fonts.load(f, 'Ñañú')))
  const raw = (await (await fetch('./world/city.json')).json()) as City
  const middle = (r: Ring) => { let x = 0, z = 0; for (let i = 0; i < r.length; i += 2) { x += r[i]; z += r[i + 1] } return [(x * 2) / r.length, (z * 2) / r.length] }
  // Fuera todo lo que no sea del Catastro.
  const city: City = { ...raw, surfaces: [], roads: [], places: [], trees: [], groves: [], rails: [], tram: [], motorway: [], river: [], deck: [], street: { signals: [], taxis: [], stops: [], benches: [], fountains: [] }, police: [], buildings: raw.buildings, outer: { ...raw.outer, buildings: [], surfaces: [], trees: [], roads: [], river: [] } }
  addOldTown(city)
  const inside = (r: Ring, x: number, z: number) => { let on = false; for (let i = 0, j = r.length - 2; i < r.length; j = i, i += 2) if (r[i + 1] > z !== r[j + 1] > z && x < ((r[j] - r[i]) * (z - r[i + 1])) / (r[j + 1] - r[i + 1]) + r[i]) on = !on; return on }
  const at = (b: Building) => { const [x, z] = middle(b.r[0]); return squareOf(x, z) }
  const why = new Map(city.buildings.flatMap(b => { const o = OWN_PARCEL.find(([x, z]) => inside(b.r[0], x - MOVE[0], z - MOVE[1])); return o ? [[b, o[2]] as const] : [] })), gone = [...why.keys()]
  const mine = city.buildings.filter(b => at(b) >= 0 && !gone.includes(b))
  assignShops(mine, [], houseShops({ ...city, buildings: mine }))
  shops = shopPictures(); sheets = cityTexture(); await photos(); await loadMaterials()
  await new Promise(r => setTimeout(r, 300))
  const report: Record<string, unknown> = {}, files: [string, [string, Pile][], number[]][] = []
  const shapes = { balcony: balconyShape(), awning: awningShape(), tops: ROOFTOPS.map(f => f()) }
  SQUARES.forEach((q, n) => {
    const cells = new Map<string, Building[]>(), houses: [string, Pile][] = [], origin = centreOf(q)
    for (const b of mine) if (at(b) === n) { const [x, z] = middle(b.r[0]), key = `${Math.floor((x - origin[0] + SIDE_M / 2) / CELL)}_${Math.floor((z - origin[1] + SIDE_M / 2) / CELL)}`; cells.set(key, [...(cells.get(key) ?? []), b]) }
    for (const [key, buildings] of cells) {
      const data: ChunkData = { key, buildings, far: [], streets: [], level: [], around: [], ground: [], roads: [], area: [], bays: [], x: 0, z: 0 }, c = buildChunk(data)
      const body = new Pile(), mid = new Pile(), fine = new Pile()
      sort(c.body, body); for (const f of c.fine) sort(f.a, f.r ? mid : fine)
      rails(c.rails, mid); copies(c.balconies, shapes.balcony, mid); copies(c.awnings, shapes.awning, mid); c.tops.forEach((l, k) => copies([l], shapes.tops[k], body))
      houses.push([`cuerpo ${key}`, body], [`medio ${key}@280m`, mid], [`fino ${key}@150m`, fine])
    }
    files.push([`casas_${nameOf(q)}`, houses, origin])
  })
  const church = buildCathedral(city).map((m, i): [string, Pile] => { const p = new Pile(); carved(m.mesh, p); return [i ? 'fino catedral' : 'cuerpo catedral', p] })
  // Lo suelto de las plazas (la cruz, fuentes, toldos, macetas, puestos, el puente), por cuadrado, y sus paredes.
  const things = SQUARES.map(() => new Pile()), small = SQUARES.map(() => new Pile()), walls: { q: number; kind: string; h: number; r: number[] }[] = []
  const share = (g0: THREE.BufferGeometry, m: THREE.Matrix4, to = things) => {
    const g = g0.index ? g0.toNonIndexed() : g0.clone(); g.applyMatrix4(m)
    if (!g.getAttribute('color')) tinted(g, '#fff')
    SQUARES.forEach((_, n) => { const part = only(g, t => squareOf((t[0][0] + t[1][0] + t[2][0]) / 3, (t[0][2] + t[1][2] + t[2][2]) / 3) === n); if (part.getAttribute('position').count) loose(part, to[n]) })
  }
  const note = (kind: string, h: number) => (r: number[], own?: number | boolean) => { const q = squareOf(r[0], r[1]); if (q >= 0) walls.push({ q, kind, h: typeof own === 'number' ? own : h, r: [...r] }) }
  const walled = { addRoom: note('room', 2), addRail: note('rail', 1), addThing: note('thing', 0.9), addIsland: note('island', 0), addPost: (x: number, z: number, r = 0.12) => note('post', 1)([x - r, z - r, x + r, z - r, x + r, z + r, x - r, z + r]), addEdge() {}, addSlope() {} } as never
  /** Un grupo entero de murcia3d: lo pintado con dibujos aparte, y el agua y los chorros los pone el juego. */
  const group = (root: THREE.Object3D, name: string, glow = true) => {
    root.updateMatrixWorld(true)
    root.traverse(o => {
      const mesh = o as THREE.Mesh, m = mesh.material as THREE.MeshBasicMaterial, p = mesh.geometry?.getAttribute?.('position')
      if (!mesh.isMesh || !p?.count || (m as unknown as THREE.ShaderMaterial).isShaderMaterial) return
      const c = new THREE.Vector3().fromBufferAttribute(p, 0).applyMatrix4(mesh.matrixWorld), q = squareOf(c.x, c.z)
      if (m.map) { if (q >= 0) { const one = new THREE.Group(), copy = mesh.clone(false); copy.matrixAutoUpdate = false; copy.matrix.copy(mesh.matrixWorld); one.add(copy); dressed(one, things[q], `${name}${pictures.size}`) } return }
      if (m.isMeshBasicMaterial && glow) { if (q >= 0) lamp(mesh.geometry, mesh.matrixWorld, things[q]); return }
      share(mesh.geometry, mesh.matrixWorld, p.count > 60000 ? small : things)
    })
  }
  /** Cristal de farol: se enciende al anochecer. */
  const lamp = (g0: THREE.BufferGeometry, m: THREE.Matrix4, to: Pile) => {
    const g = g0.index ? g0.toNonIndexed() : g0.clone(), v = to.of(mat({ name: 'farol@noche', rough: 0.3, plain: true, both: true, color: [0.9, 0.86, 0.76, 1], glow: { color: WARM[1].map(c => c * GLOW * 2) } })); g.applyMatrix4(m)
    const p = g.getAttribute('position'), n = g.getAttribute('normal'); for (let i = 0; i < p.count; i++) v.i.push(vertex(v, [p.getX(i), p.getY(i), p.getZ(i)], [n.getX(i), n.getY(i), n.getZ(i)], [0, 0], [1, 1, 1]))
  }
  // La Glorieta y el río, sin los arriates (OpenStreetMap) ni los bancos (los pone el juego). El
  // agua y los chorros no son mallas: se apuntan sus números, y los mueve el juego.
  const streams: Stream[] = [], still = new THREE.Mesh(new THREE.BufferGeometry(), new THREE.ShaderMaterial())
  Jets.prototype.streams = function (list: Stream[]) { streams.push(...list); return still.clone() }
  const pools: number[][] = []
  Jets.prototype.pool = function (g: THREE.BufferGeometry) { pools.push([...g.getAttribute('position').array].map(v => Math.round(v * 100) / 100)); return still.clone() } as never
  BEDS.length = 0; GLORIETA_SEATS.length = 0
  const world = new Proxy({}, { get: () => () => {} }) as never, garden = new Glorieta(world)
  group(new Squares(walled).group, 'plaza'); group(new FlowerSquare(walled).group, 'flores'); group(new CatalinaSquare(walled).group, 'catalina'); group(new Gardens(walled).group, 'jardin')
  // El Puente Viejo: la piedra con las fotos de los sillares, el hierro y los faroles. El Nuevo queda lejos y se cae solo.
  const stone = new Batch(), bridge = SQUARES.map(() => new Pile()); bridgeStone(stone)
  { const a = stone.arrays!, keep: number[][] = SQUARES.map(() => []); for (let k = 0; k < a.idx.length; k += 6) { const i = a.idx[k], q = squareOf(a.pos[i * 3], a.pos[i * 3 + 2]); if (q >= 0) for (let j = k; j < Math.min(k + 6, a.idx.length); j++) keep[q].push(a.idx[j]) } keep.forEach((idx, n) => idx.length && sort({ ...a, idx: new Uint32Array(idx) }, bridge[n])) }
  group(new Bridges(walled).group, 'puente')
  const [post, glass] = bridgeLamp(); for (const [x, z] of BRIDGE_LAMPS) { const m = new THREE.Matrix4().setPosition(x, 0, z), q = squareOf(x, z); share(post, m); lamp(glass, m, things[q]) }
  const HEDGES = [[[-200.5, 76.8], [-166.8, 80.5]], [[-149, 83.1], [-128.2, 85.2]]], away = (p: number[], [a, b]: number[][]) => { const l = Math.hypot(b[0] - a[0], b[1] - a[1]), dx = (b[0] - a[0]) / l, dz = (b[1] - a[1]) / l, s = (p[0] - a[0]) * dx + (p[2] - a[1]) * dz; return s < -1 || s > l + 1 ? 9 : Math.abs((p[2] - a[1]) * dx - (p[0] - a[0]) * dz) }
  for (const o of garden.group.children as THREE.Mesh[]) {
    if (!o.geometry.getAttribute('position')) continue
    if ((o.material as THREE.MeshLambertMaterial).map) { const one = new THREE.Group(); one.add(o.clone()); dressed(one, things[3], 'cardenal'); continue }
    // La bandera cuelga del mástil a más de 9 m; la pone el juego, que la hace ondear.
    const pole = [-161, 74.1]
    loose(only(o.geometry, q => !q.every(p => HEDGES.some(h => away(p, h) < 0.7)) && !q.every(p => p[1] > 9 && p[1] < 14.05 && p[0] - pole[0] > 0.055 && Math.hypot(p[0] - pole[0], p[2] - pole[1]) < 2)), things[3], new THREE.Matrix4().setPosition(o.position))
  }
  // El embarcadero, la sardina y las barcas; sin los montones de tierra, que aquí no llevan árbol.
  const river = new River(world).group.children as THREE.Mesh[], boats = new Pile(), DOCK = [-157.6, 121.7], C = Math.cos(-0.239), S = Math.sin(-0.239)
  const stage = (p: number[]) => { const x = p[0] - DOCK[0], z = p[2] - DOCK[1]; return [C * x - S * z, S * x + C * z] }
  loose(only(river[0].geometry, q => !q.every(p => p[1] < -2.7 && [[-216, 108.6], [-142.5, 125.4], [-101.2, 182]].some(c => Math.hypot(p[0] - c[0], p[2] - c[1]) < 2.4))
    // La barandilla del lado por el que se sale del agua.
    && !q.every(p => { const [u, v] = stage(p); return Math.abs(u + 2.92) < 0.05 && v > -0.6 && v < 2.25 && p[1] > -2.81 && p[1] < -1.6 })), things[3])
  loose(river[1].geometry, boats)
  // Un peldaño de tablas junto al embarcadero, para salir.
  loose(box(0.62, 0.12, 2.1, 0, 0, 0, '#8d6d4e').applyMatrix4(new THREE.Matrix4().makeRotationY(-0.239).setPosition(DOCK[0] + C * -3.33 + S * 1.05, -3.06, DOCK[1] - S * -3.33 + C * 1.05)), things[3])
  const church_ = room(nave as never, 'nave'), flat = room(home as never, 'piso')
  await save('salas.json', new TextEncoder().encode(JSON.stringify({ streams, pools, catedral: church_.plan, piso: flat.plan })))
  // La nave está 200 m por encima de la calle: con «@100m» no se ve desde abajo.
  for (const [name, pile] of [['sala_catedral', church_.pile], ['sala_piso', flat.pile]] as [string, Pile][]) { const { file, triangles } = glb([[`cuerpo ${name}${name === 'sala_catedral' ? '@100m' : ''}`, pile]], [0, 0]); report[name] = { triangles, bytes: file.length }; await save(`${name}.glb`, file) }
  const home_ = centreOf([1, 0])
  files.push(['catedral', church, home_], ['barcas', [['medio barcas', boats]], home_])
  SQUARES.forEach((q, n) => files.push([`plaza_${nameOf(q)}`, [['cuerpo puente', bridge[n]], ['medio plaza', things[n]], ['fino plaza', small[n]]], centreOf(q)]))
  for (const [name, nodes, origin] of files) { const { file, triangles } = glb(nodes, origin); report[name] = { triangles, bytes: file.length }; await save(`${name}.glb`, file) }
  for (const [name, { rgba, srgb }] of pictures) { const c = new OffscreenCanvas(rgba.width, rgba.height); c.getContext('2d')!.putImageData(rgba, 0, 0); await save(`tex/${name}.${srgb ? 'srgb' : 'lin'}.png`, new Uint8Array(await (await c.convertToBlob({ type: 'image/png' })).arrayBuffer())) }
  // Plantas para los choques, el minimapa y el revisor.
  // Los árboles que murcia3d coloca a mano en estas plazas (los de OpenStreetMap ya no están).
  plantSquares(city); plantFlores(city); plantCatalina(city)
  const own = city.planted ?? [], planted: number[][] = []; for (let i = 0; i < own.length; i += 6) planted.push([...own.slice(i, i + 5)])
  await save('plantas.json', new TextEncoder().encode(JSON.stringify({ move: MOVE, squares: SQUARES, walls, buildings: mine.map(b => ({ q: at(b), h: b.h, s: b.s, own: b.own ?? null, r: b.r })), planted, quitadas: gone.map(b => ({ por: why.get(b), h: b.h, s: b.s, r: b.r })) })))
  return { ...report, edificios: mine.length, quitados: gone.length, paredes: walls.length, materiales: materials.size, texturas: pictures.size }
}

import * as T from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { PLYLoader } from 'three/addons/loaders/PLYLoader.js';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';

const $ = id => document.getElementById(id);
function bytes(raw) {
  raw = atob(raw);
  const data = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i++) data[i] = raw.charCodeAt(i);
  return data.buffer;
}

async function start() {
  const canvas = document.querySelector('canvas');
  const renderer = new T.WebGLRenderer({ canvas, antialias: true, alpha: true });
  const scene = new T.Scene();
  const camera = new T.OrthographicCamera(-1, 1, 1, -1, 0.1, 2000);
  const controls = new OrbitControls(camera, canvas);
  controls.maxPolarAngle = Math.PI / 2;
  controls.minZoom = 0.5;
  controls.maxZoom = 20;
  const geometry = new PLYLoader().parse(bytes($('ply').textContent));
  // De XY en planta y Z vertical (Blender) a +Y vertical y +Z hacia la plaza (glTF).
  $('ply').remove();
  geometry.rotateX(-Math.PI / 2);
  const points = new T.Points(geometry, new T.PointsMaterial({vertexColors:true, sizeAttenuation:false}));
  points.renderOrder = 2;
  scene.add(points);

  const {assets, pieces} = JSON.parse($('glb').textContent);
  $('glb').remove();
  const loader = new GLTFLoader();
  const origin = pieces.find(p => p.file === 'models/puerta.glb');
  const buildings = new T.Group();
  const models = new Map();
  let gate;
  for (const {file, at, yaw, scale} of pieces) {
    if (!models.has(file)) {
      models.set(file, (await loader.parseAsync(bytes(assets[file]), '')).scene);
      delete assets[file];
    }
    const model = models.get(file).clone();
    model.position.fromArray(at).sub(new T.Vector3(...origin.at));
    model.rotation.y = yaw;
    model.scale.setScalar(scale);
    if (file === origin.file) gate = model;
    buildings.add(model);
  }
  buildings.rotation.y = -origin.yaw;
  scene.add(buildings, new T.HemisphereLight(0xfff9ea, 0xb7d3fe, 1.65));
  const sun = new T.DirectionalLight(0xffeed9, 2.45);
  sun.position.set(-5, 9, 6);
  scene.add(sun);

  // Al acercarse se aíslan los retornos alrededor del edificio. Así el paseo no tapa el alzado.
  const indexes = [];
  const xyz = geometry.attributes.position;
  for (let i = 0; i < xyz.count; i++) {
    if (Math.abs(xyz.getX(i)) < 22 && Math.abs(xyz.getZ(i)) < 7) indexes.push(i);
  }
  const closeIndex = new T.Uint32BufferAttribute(indexes, 1);
  const views = {
    recinto: {target:[0,5,-125], eye:[-400,310,175], width:374, height:217},
    planta: {target:[0,0,-125], eye:[-0.01,500,0], width:332, height:222},
    puerta: {target:[0,9,0], eye:[38,32,89], width:49, height:33, close:true},
    alzado: {target:[0,10,0], eye:[0,0,100], width:46, height:25, close:true},
  };
  let current = 'recinto';
  const slider = document.querySelector('input');
  let overlay = false;
  function render() {
    const {clientWidth:w, clientHeight:h} = canvas;
    const alpha = slider.valueAsNumber / 100;
    const cut = Math.round((1 - alpha) * w);
    const line = $('linea');
    line.hidden = overlay || alpha === 0 || alpha === 1;
    line.style.left = cut + 'px';
    points.material.size = Math.min(7, Math.max(1.4, w * camera.zoom / camera.right * (views[current].close ? 0.09 : 0.30)));
    points.material.depthTest = !overlay;
    points.material.transparent = overlay;
    points.material.opacity = overlay ? 1 - alpha : 1;
    if (overlay) {
      buildings.visible = alpha > 0;
      points.visible = alpha < 1;
      renderer.render(scene, camera);
      return;
    }
    renderer.setScissorTest(true);
    for (const mesh of [false, true]) {
      const width = mesh ? w - cut : cut;
      if (!width) continue;
      renderer.setScissor(mesh ? cut : 0, 0, width, h);
      buildings.visible = mesh;
      points.visible = !mesh;
      renderer.render(scene, camera);
    }
    renderer.setScissorTest(false);
  }
  function resize() {
    const w = canvas.clientWidth, h = canvas.clientHeight;
    const view = views[current];
    const half = Math.max(view.width, view.height * w/h) / 2;
    Object.assign(camera, { left:-half, right:half, top:half*h/w, bottom:-half*h/w });
    camera.updateProjectionMatrix();
    renderer.setPixelRatio(Math.min(2, devicePixelRatio));
    renderer.setSize(w, h, false);
    render();
  }
  function select(key) {
    current = key;
    const view = views[key];
    for (const id of Object.keys(views)) $(id).setAttribute('aria-pressed', id === key);
    geometry.setIndex(view.close ? closeIndex : null);
    for (const obj of buildings.children) obj.visible = !view.close || obj === gate;
    $('info').textContent = (view.close ? indexes.length : xyz.count).toLocaleString('es-ES') +
      (view.close ? ' RETORNOS · PUERTA DE HIERROS' : ' RETORNOS · 320 × 210 m');
    controls.target.fromArray(view.target);
    camera.position.fromArray(view.eye).add(controls.target);
    camera.zoom = 1;
    controls.update();
    resize();
  }
  for (const key of Object.keys(views)) $(key).onclick = () => select(key);
  $('superponer').onclick = () => {
    overlay = !overlay;
    $('superponer').setAttribute('aria-pressed', overlay);
    render();
  };
  $('reset').onclick = () => {
    if (overlay) $('superponer').click();
    slider.value = 48;
    select(current);
  };
  slider.oninput = render;
  controls.addEventListener('change', render);
  new ResizeObserver(resize).observe(canvas);
  select(current);
}
start().catch(error => {
  $('info').textContent = 'No se pudo abrir la escena. Comprueba que WebGL 2 esté disponible.';
  console.error(error);
});

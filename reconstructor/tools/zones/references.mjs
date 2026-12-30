// Catálogo local regenerable. Las imágenes y sus metadatos originales son la fuente.
import { mkdirSync, readdirSync, existsSync, readFileSync, writeFileSync, renameSync } from 'node:fs';
import { join, relative, dirname, basename } from 'node:path';
import { pathToFileURL } from 'node:url';
import { raw } from './archive.mjs';
import { unproject } from '../lib.mjs';
import { gameLink } from '../street-view-pose.mjs';

function read(file) {
  if (!existsSync(file)) return null;
  try { return JSON.parse(readFileSync(file, 'utf8')); }
  catch { console.warn('JSON ilegible',file); return null; }
}
function* files(dir) {
  for (const e of readdirSync(dir,{withFileTypes:true})) {
    const file = join(dir,e.name);
    if (e.isDirectory() && !['node_modules','.git','public'].includes(e.name)) yield* files(file);
    if (e.isFile()) yield file;
  }
}
export function collect(dir, root = raw) {
  const images = new Set(), records = new Map(), poses = new Map();
  for (const file of files(dir)) {
    if (/\.(jpe?g|png|webp|avif)$/i.test(file)) images.add(file);
    if (!/\.json$/i.test(file)) continue;
    const name = basename(file), folder = dirname(file);
    function add(image, data) {
      records.set(join(folder,image), { metadata: relative(root,file), ...data });
    }
    if (name === 'manifest.json') {
      const m = read(file);
      if (Array.isArray(m?.items)) for (const row of m.items) {
        if (row?.file) add(row.file, { ...row, source: m.source, url: row.page });
      }
    } else if (['vistas.json','poses.json','camaras.json','vistas-parroquia.json'].includes(name)) {
      const rows = read(file);
      if (!Array.isArray(rows)) continue;
      for (const r of rows) {
        if (Array.isArray(r.pose) && r.zone && r.pose.length === 7) {
          const [x,z,heading,pitch,fov,heightAboveGround,aspect] = r.pose;
          const pose = { x,z,heading,pitch,fov,heightAboveGround,aspect };
          for (const tag of ['antes','despues']) add(r.zone+'-'+r.id+'-'+tag+'.png',
            { ...pose, source:'Juego', url:r.source, game:gameLink(pose,heightAboveGround,aspect) });
        } else if (r?.game && (r.url || r.source)) {
          const data = { ...(r.pose ?? r), game:r.game, url:r.url ?? r.source, source:'Street View',
            heightAboveGround:r.height, aspect:r.aspect, observation:r.observation ?? r.detail, date:r.date };
          const image = r.name ? r.name+'.local.jpg' : 'rev-'+r.id+'.jpg';
          if (existsSync(join(folder,image))) add(image,data);
          else poses.set(data.url, { ...data, label:r.id ?? r.name, poseOnly:true, file:relative(root,file) });
        }
      }
    } else if (name.endsWith('ortho.json')) {
      const m = read(file);
      if (m?.local) add(name.replace('.json','.jpg'),{x:m.local[0], z:m.local[1], source:'Centro de ortofoto'});
    } else if (['street-view','comparacion-juego'].includes(basename(folder))) {
      const m = read(file);
      if (m?.image || (m?.image === null && m.streetView)) {
        const key = m.image || name;
        if (!m.image) images.add(file);
        const html = file.replace(/\.json$/,'.html');
        const comparison = existsSync(html) ? relative(root,html) : null;
        add(key,{...m, comparison, source:m.source ?? (m.streetView ? 'Street View' : 'Juego'), url:m.streetView ?? m.url, poseOnly:!m.image});
      }
    }
  }
  for (const row of records.values()) poses.delete(row.url);
  const items = [...images].sort().map(file => ({ ...records.get(file), file:relative(root,file) }));
  return [...items, ...poses.values()].map(row => {
    const {x,z} = row;
    const located = Number.isFinite(x) && Number.isFinite(z);
    const [lon,lat] = located ? unproject(x,z) : [];
    return { ...row, located, lon:row.lon ?? lon, lat:row.lat ?? lat };
  }).sort((a,b)=>Number(!!b.game)-Number(!!a.game)||Number(b.located)-Number(a.located));
}
const escape = s => String(s).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('"','&quot;');
const href = file => file.split('/').map(encodeURIComponent).join('/');
const link = (url,title) => /^https?:\/\//i.test(url) ? '<a href="'+escape(url)+'">'+title+'</a>' : '';
function card(row) {
  const file = href(row.file);
  const position = row.candidateView ? 'Cámara posible sin verificar · X '+row.candidateView.cam[0]+' Z '+row.candidateView.cam[2] : row.located ? row.lat.toFixed(7)+', '+row.lon.toFixed(7)+' · X '+row.x.toFixed(2)+' Z '+row.z.toFixed(2) : 'Sin posición documentada';
  return `<article><a href="${file}">${row.poseOnly?'Solo cámara · ':`<img loading="lazy" src="${file}" alt="">`}${escape(row.label ?? basename(row.file))}</a>
  <p>${escape(row.source ?? '')} · ${position}</p>${link(row.game,'Abrir en el juego')} ${link(row.url,'Fuente')}
  ${row.comparison ? '<a href="'+href(row.comparison)+'">Comparar</a>' : ''} ${row.metadata ? '<a href="'+href(row.metadata)+'">Datos</a>' : ''}</article>`;
}
// Cada par procede de referencias:comparar. El historial sigue en el catálogo completo.
export function officialPairs(index) {
  const latest = new Map();
  for (const [zone, rows] of Object.entries(index)) {
    const photos = new Map(rows.map(row=>[row.file,row]));
    for (const row of rows) {
      const v = row.view;
      if (row.tag !== 'oficial' || !row.comparison || !v?.reference || !Array.isArray(v.pose) || !v.pose.every(Number.isFinite) || v.pose.length !== 7) continue;
      const real = 'zones/'+zone+'/street-view/'+v.reference;
      const photo = photos.get(real);
      if (!photo || photo.poseOnly || latest.get(real)?.capturedAt >= row.capturedAt) continue;
      const before = rows.filter(r=>r.tag==='antes' && r.comparison && r.view?.reference===v.reference &&
        v.pose.every((n,i)=>n===r.view.pose?.[i])).sort((a,b)=>b.capturedAt.localeCompare(a.capturedAt))[0];
      latest.set(real,{ zone, id:v.id, title:photo.label || photo.observation || v.id, real, game:row.file,
        source:v.source, pose:v.pose, capturedAt:row.capturedAt, comparison:row.comparison, before:before?.comparison });
    }
  }
  return [...latest.values()].sort((a,b)=>a.zone.localeCompare(b.zone)||a.id.localeCompare(b.id));
}

function gallery(pairs) {
  return `<!doctype html><html lang="es"><meta charset="utf-8"><meta name="viewport" content="width=device-width">
  <title>Albacete · Fotografía y juego</title><style>
  body{margin:0;background:#15191c;color:#eee;font:15px system-ui;display:flex;flex-direction:column;height:100dvh}
  nav{padding:1em 3vw;display:flex;align-items:center;gap:12px;flex-wrap:wrap;border-bottom:1px solid #394248}
  select{max-width:100%;padding:.55em;background:#263137;border:1px solid #60707a;border-radius:6px;color:inherit;font:inherit}
  iframe{width:100%;flex:1;border:0}a{color:#a7d7ff}</style>
  <nav><strong>Albacete · ${pairs.length} vistas</strong><select aria-label="Zona y cámara">${pairs.map(p=>
    '<option value="'+href(p.comparison)+'" data-before="'+(p.before?href(p.before):'')+'">'+escape(p.zone+' · '+p.title+' · '+p.pose[2]+'°')+'</option>').join('')}</select>
  <a id="before" target="_blank" hidden>Ver antes</a><a href="referencias-zonas.html">Archivo</a></nav>
  <iframe title="Comparación de la fotografía y el juego"></iframe><script>
  const select=document.querySelector('select'), link=document.querySelector('#before');
  function show(){document.querySelector('iframe').src=select.value;
  link.href=select.selectedOptions[0].dataset.before;link.hidden=!select.selectedOptions[0].dataset.before}
  select.onchange=show;show()</script></html>`;
}

export function catalog() {
  mkdirSync(join(raw,"zones"), { recursive:true });
  const dirs = readdirSync(join(raw,'zones'),{withFileTypes:true}).filter(e=>e.isDirectory()).map(e=>'zones/'+e.name);
  if (existsSync(join(raw,'street-view'))) dirs.push('street-view');
  const sections = [], index = {};
  for (const dir of dirs) {
    const rows = collect(join(raw,dir)).filter(row => dir !== 'street-view' ||
      !Object.values(index).some(zone => zone.some(r => r.file.endsWith('/'+row.file) && r.capturedAt === row.capturedAt)));
    if (!rows.length) continue;
    const zone = basename(dir);
    index[zone] = rows;
    sections.push(`<details><summary>${escape(zone)} · ${rows.length} registros · ${rows.filter(r=>r.located).length} con posición · ${rows.filter(r=>r.game).length} reproducibles</summary><div>${rows.map(card).join('')}</div></details>`);
  }
  const pairs = officialPairs(index);
  const html = `<!doctype html><html lang="es"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Referencias de Albacete</title>
  <style>body{background:#16191a;color:#eee;font:16px system-ui;margin:3vw}a{color:#bcdbed;overflow-wrap:anywhere;margin-right:.6em}summary{cursor:pointer;padding:1em;border-bottom:1px solid #444}div{display:grid;grid-template-columns:repeat(auto-fill,minmax(min(260px,100%),1fr));gap:1.2em;margin:1em 0}article{font-size:.84em}img{background:#222729;object-fit:contain;display:block;width:100%;height:175px;margin-bottom:.5em}</style>
  <h1>Referencias de Albacete</h1>${pairs.length ? '<a href="comparativas-reales.html">Comparar fotografías y juego</a>' : ''}<p>Archivo local · <a href="referencias-zonas.json">Índice JSON</a></p>
  <p>La posición de una foto procede de su ficha. En ortofotos indica el centro. Para abrir las cámaras, inicia el juego en el puerto 5180.</p>${sections.join('')}</html>`;
  const outputs = [['referencias-zonas.html',html],['referencias-zonas.json',JSON.stringify(index,null,2)+'\n']];
  if (pairs.length) outputs.push(['comparativas-reales.html',gallery(pairs)],['comparativas-reales.json',JSON.stringify(pairs,null,2)+'\n']);
  for (const [name,content] of outputs) {
    const file = join(raw,name);
    writeFileSync(file+'.'+process.pid,content);
    renameSync(file+'.'+process.pid,file);
  }
  return Object.values(index).flat();
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const rows = catalog();
  console.log(rows.length,'registros,',rows.filter(r=>r.located).length,'con posición,',rows.filter(r=>r.game).length,'con cámara');
}

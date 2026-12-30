const { createInterface } = require('node:readline');
const { mkdir, writeFile } = require('node:fs/promises');
const path = require('node:path');
const { randomUUID } = require('node:crypto');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || '/home/rub/.npm-global/lib/node_modules/playwright');

// Playwright aplica estos estilos solo durante la captura, sin recortar el visor.
// Conservar el lienzo, la marca de Google y la franja de atribución inferior.
const cleanStyle = `
  .UL7Qtf > :is(.Owrmqf, .tGgADf, .mYn9J, .jsXHHe), .UL7Qtf .AJQtp, .UL7Qtf .Owrmqf * {
    display: none !important;
  }
`;

async function main() {
  const { panoramaPose, gameLink } = await import('./street-view-pose.mjs');
  const height = Number(process.env.STREET_VIEW_HEIGHT ?? 2.5);
  if (!(height > 0 && height <= 50)) throw Error('STREET_VIEW_HEIGHT debe estar entre 0 y 50 metros.');
  const { segment, raw } = await import('./zones/archive.mjs');
  const args = process.argv.slice(2);
  const withUI = args.indexOf('--con-interfaz');
  if (withUI >= 0) args.splice(withUI, 1);
  const i = args.indexOf('--zona');
  const zone = i < 0 ? null : segment(args.splice(i, 2)[1]);
  const place = args.join(' ').trim();
  const url = /^https:\/\/www\.google\.[^/]+\/maps\//.test(place) ? place : place
    ? 'https://www.google.com/maps/search/?api=1&query=' + encodeURIComponent(place)
    : 'https://www.google.com/maps/@?api=1&map_action=pano&viewpoint=38.9943,-1.8585';
  const output = path.join(raw, ...(zone ? ['zones', zone] : []), 'street-view');
  const browser = await chromium.launch({
    executablePath: process.env.CHROME_EXECUTABLE || '/usr/bin/google-chrome',
    headless: false,
    args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'],
  });
  const input = createInterface({ input: process.stdin, output: process.stdout });
  try {
    const page = await browser.newPage({ viewport: { width: Number(process.env.STREET_VIEW_WIDTH ?? 1200), height: Number(process.env.STREET_VIEW_HEIGHT_PX ?? 800) } });
    page.on('close', () => input.close());
    await page.goto(url, { waitUntil: 'commit' });
    console.log('Elige el sitio y encuadra en Street View. En esta terminal pulsa Intro para capturar con el modo elegido. Escribe limpia para ocultar controles, interfaz para conservarlos o vista para guardar solo la posición. Si aparece el aviso de cookies, puedes escribir rechazar. Salir cierra el navegador.');
    for await (const line of input) {
      if (line.trim().toLowerCase() === 'salir') break;
      const command = line.trim().toLowerCase();
      if (command === 'rechazar') {
        const button = page.getByRole('button', { name: /Rechazar todo|Reject all/i }).first();
        if (await button.isVisible()) await button.click();
        continue;
      }
      if (!['', 'vista', 'limpia', 'interfaz'].includes(command)) continue;
      const clean = command === 'limpia' || (!command && withUI < 0);
      const href = page.url();
      await page.waitForTimeout(600);
      if (page.url() !== href) { console.log('Espera a que termine el giro y repite.'); continue; }
      const pose = panoramaPose(href);
      // Maps deja el mismo texto fuera de la pantalla, para lectores, aunque la panorámica se haya abierto.
      const notice = page.getByText(/No hay imágenes de Street View disponibles|No Street View imagery available/i).first();
      const empty = await notice.isVisible() && (await notice.boundingBox())?.y >= 0;
      if (!pose || empty) {
        console.log('Abre una panorámica y espera a que la dirección muestre sus coordenadas y orientación.');
        continue;
      }
      await mkdir(output, { recursive: true });
      const id = Date.now() + '-' + randomUUID().slice(0, 8);
      const base = path.join(output, id);
      const viewport = await page.evaluate(() => ({ width: innerWidth, height: innerHeight }));
      const game = gameLink(pose, height, viewport.width / viewport.height, process.env.STREET_VIEW_GAME_URL);
      const panel = page.locator('.UL7Qtf > .tGgADf').first();
      const credit = await panel.count() ? await panel.innerText() : null;
      const hideControls = clean && await page.locator('[aria-label="Street View"] canvas').first().isVisible()
        && !!credit && /Google\s+Street View/i.test(credit);
      if (clean && !hideControls) console.warn('Se conserva la interfaz para proteger la atribución de la panorámica.');
      const png = command === 'vista' ? null : await page.screenshot(hideControls ? { style: cleanStyle } : {});
      if (page.url() !== href) {
        console.log('La cámara se ha movido. Repite al terminar el giro.');
        continue;
      }
      const metadata = { zone, ...pose, crs: 'WGS84', worldAxes: 'X este, Z sur, metros', fovAxis: 'vertical',
        heightAboveGround: height, heightSource: process.env.STREET_VIEW_HEIGHT ? 'manual' : 'estimada', viewport, capturedAt: new Date().toISOString(),
        interfaceHidden: png ? hideControls : null, panoramaInfo: credit,
        streetView: href, game, image: png ? id + '.png' : null };
      if (png) {
        await writeFile(base + '.png', png);
        // Ambas vistas usan el mismo aspecto aunque se redimensione la ventana.
        const escapedGame = game.replaceAll('&', '&amp;').replaceAll('"', '&quot;').replaceAll('<', '&lt;');
        await writeFile(base + '.html', `<!doctype html><html lang="es"><meta charset="utf-8">
<title>Comparación a pie de calle</title><style>body{background:#181818;color:white;font:16px system-ui;margin:1rem}
main{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:1rem}figure{margin:0}img,iframe{display:block;width:100%;aspect-ratio:${viewport.width}/${viewport.height};border:0}figcaption{padding:.5rem 0}a{color:#abd7ff}</style>
<p>${pose.lat}, ${pose.lon} · rumbo ${pose.heading.toFixed(2)}° · inclinación ${pose.pitch.toFixed(2)}° · altura adoptada ${height} m</p>
<main><figure><figcaption>Street View</figcaption><img src="${id}.png" alt="Referencia a pie de calle"></figure>
<figure><figcaption><a href="${escapedGame}">Abrir en el mundo abierto</a></figcaption><iframe src="${escapedGame}" title="Mundo abierto"></iframe></figure></main></html>`);
      }
      await writeFile(base + '.json', JSON.stringify(metadata, null, 2) + '\n');
      (await import('./zones/references.mjs')).catalog();
      console.log(`Cámara WGS84 ${pose.lat}, ${pose.lon} · mundo X ${pose.x}, Z ${pose.z} · rumbo ${pose.heading.toFixed(2)}° · inclinación ${pose.pitch.toFixed(2)}° · campo ${pose.fov}°`);
      console.log(game, base + '.json', ...(png ? [base + '.html'] : []));
    }
  } finally {
    input.close();
    await browser.close();
  }
}

main().catch(error => { console.error(error.message); process.exitCode = 1; });

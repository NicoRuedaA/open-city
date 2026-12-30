// Utiliza los mismos controles públicos que la descarga manual. No almacena sesiones.
import { chromium } from 'playwright';
import { join } from 'node:path';
import { writeFile } from 'node:fs/promises';

const [folder, staging, json] = process.argv.slice(2);
const url = 'https://centrodedescargas.cnig.es/CentroDescargas/lidar-tercera-cobertura';

async function fetchTile(page, {key, lon, lat}) {
  await page.goto(url, {waitUntil: 'domcontentloaded'});
  await page.selectOption('#comboDivAdm', 'optCoord');
  await page.check('#radCoordGeo');
  await page.fill('#coordLon', Math.abs(lon).toFixed(7));
  await page.selectOption('#comboLon', lon < 0 ? '-' : '');
  await page.fill('#coordLat', lat.toFixed(7));
  // El formulario se despliega gradualmente al activar las coordenadas geográficas.
  await page.waitForFunction(() => getComputedStyle(document.querySelector('#capaCoordsGeo')).overflow !== 'hidden');
  await page.locator('#capaCoordenadas').screenshot({path: join(folder, key + '-coordenadas.png')});
  await page.click('#bFiltroArchSerie');
  const row = page.locator('tr').filter({hasText: new RegExp(key + '.*\\.laz', 'i')})
    .filter({has: page.locator('a[id^=linkDescDir_]')});
  await row.first().waitFor();
  if (await row.count() !== 1) throw Error('Hay varias campañas. Selecciona una manualmente.');
  const link = await row.getByTitle('Ver detalles').first().getAttribute('href');
  const detail = new URL(link, url).href;
  console.log(key, detail);
  await writeFile(join(folder, key + '.txt'), detail + '\n');
  await page.locator('#modalEspera').waitFor({state: 'hidden'});
  await row.screenshot({path: join(folder, key + '-resultado.png')});
  if (!staging) return;
  const result = Promise.race([
    page.waitForEvent('download'),
    page.waitForResponse(r => r.status() >= 400 && r.url().startsWith(new URL(url).origin)
      && /descargaDir/i.test(r.url())).then(r => { throw Error('HTTP ' + r.status()); }),
    page.locator('#modalMsj:visible, #modalGral:visible').first().waitFor()
      .then(() => { throw Error('El portal requiere intervención.'); })
  ]);
  const [file] = await Promise.all([result, row.getByTitle('Descargar', {exact: true}).first().click()]);
  const name = file.suggestedFilename();
  if (!/^[\w.-]+\.laz$/i.test(name) || !name.includes(key)) throw Error('Archivo inesperado.');
  // Python valida el LAZ antes de moverlo a la caché.
  await file.saveAs(join(staging, name));
}

const browser = await chromium.launch({headless: false});
try {
  const page = await browser.newPage({viewport: {width: 1440, height: 960}});
  page.setDefaultTimeout(90000);
  for (const tile of JSON.parse(json)) await fetchTile(page, tile);
} catch (error) {
  console.error(error.message, '\nDescarga manual en', url, '· conserva los LAZ en la caché.');
  process.exitCode = 1;
} finally {
  await browser.close();
}

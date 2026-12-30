// Adaptar las rutas de la instalación sin cambiar el capturador de Albacete.
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
process.env.PLAYWRIGHT_MODULE ||= require.resolve('playwright');
process.env.CHROME_EXECUTABLE ||= chromium.executablePath();
if (!require('node:fs').existsSync(process.env.CHROME_EXECUTABLE)) {
  console.error('Falta el navegador. Ejecuta npx playwright install chromium o indica CHROME_EXECUTABLE.');
  process.exitCode = 1;
} else {
  require('./tools/street-view.cjs');
}

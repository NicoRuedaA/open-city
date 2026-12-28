// Abre la página del extractor en un Chromium sin ventana y guarda lo que fabrica.
//   node corre.mjs <carpeta game/ de murcia3d> <carpeta de salida>
import { spawn } from 'node:child_process'
import { mkdirSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { createRequire } from 'node:module'
const [game, out] = process.argv.slice(2).map(p => resolve(p))
const { chromium } = createRequire(join(process.cwd(), 'x.js'))('playwright-core')
const vite = spawn('npx', ['vite', '--port', '5188', '--strictPort'], { cwd: game, stdio: 'pipe', detached: true })
try {
  await new Promise((ok, no) => { vite.stdout.on('data', d => String(d).includes('5188') && ok()); vite.on('exit', () => no(new Error('vite no arranca'))) })
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM ?? '/usr/bin/chromium', headless: true, args: ['--enable-unsafe-swiftshader'] })
  const page = await browser.newPage()
  page.on('console', m => m.type() === 'error' && console.error('página:', m.text())); page.on('pageerror', e => console.error('página:', e.message))
  await page.exposeFunction('guarda', (name, b64) => { const f = join(out, name); mkdirSync(dirname(f), { recursive: true }); writeFileSync(f, Buffer.from(b64, 'base64')) })
  await page.goto('http://localhost:5188/exporta.html')
  await page.waitForFunction('window.ready', undefined, { timeout: 8000 })
  console.log(JSON.stringify(await page.evaluate(() => window.run(async (name, bytes) => {
    const url = await new Promise(r => { const f = new FileReader(); f.onload = () => r(f.result); f.readAsDataURL(new Blob([bytes])) })
    await window.guarda(name, url.slice(url.indexOf(',') + 1))
  })), null, 1))
  await browser.close()
} finally { process.kill(-vite.pid) }

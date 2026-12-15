// Vérification visuelle de l'app préparée par natif:prepare sur un profil éphémère.
// Aucun accès réseau, compte, chemin ou coffre personnel dans le navigateur.
import { journey } from './os-journey.mjs'
import { chromium } from 'playwright'
import { mkdir, readFile, writeFile } from 'node:fs/promises'
import { extname, resolve, sep } from 'node:path'
import { existsSync } from 'node:fs'
const root = resolve('natif/.work/app/dist')
const out = resolve('tests/.artefacts/os')
await mkdir(out, { recursive: true })
const browser = await chromium.launch({
  executablePath: existsSync('/usr/bin/google-chrome') ? '/usr/bin/google-chrome' : undefined,
  args: ['--enable-unsafe-swiftshader']
})
const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, locale: 'fr-FR', timezoneId: 'Europe/Paris' })
const types = {'.js':'text/javascript','.mjs':'text/javascript','.html':'text/html','.css':'text/css','.woff2':'font/woff2','.wasm':'application/wasm','.png':'image/png','.webp':'image/webp'}
const errors = []
page.on('pageerror', err => errors.push(err.stack))
page.on('console', msg => { if(msg.type()==='error') errors.push(msg.text()) })
await page.route('**/*', async route=>{
  const url = new URL(route.request().url())
  const path = resolve(root, '.' + decodeURIComponent(url.pathname))
  if(url.origin !== 'https://os.test' || !path.startsWith(root+sep)) return route.abort()
  if(!existsSync(path)) return route.fulfill({ status:404, body:'Introuvable' })
  return route.fulfill({ path, contentType: types[extname(path)] || 'application/octet-stream' })
})
const preview = async (label, show = false) => {
  await page.evaluate(() => document.fonts.ready)
  const bytes = await page.screenshot({path:out+'/'+label+'.jpg',type:'jpeg',quality:86})
  // Petites planches de contrôle de la démo pour la revue depuis le journal de CI.
  if(show) for(const line of bytes.toString('base64').match(/.{1,6000}/g)) console.log('OS_IMAGE '+label+' '+line)
  console.log('Rendu', label, await page.evaluate(()=>[document.querySelector('.view:not([hidden]) h1')?.textContent, document.documentElement.scrollWidth, document.querySelector('#content-view').scrollWidth]))
}
try {
  await page.goto('https://os.test/index.html')
  await page.locator('#app-version:not(:empty)').waitFor()
  await page.waitForTimeout(1400)
  await page.evaluate(()=>document.querySelector('#modal[open]')?.close())
  for(const [width,height] of [[1440,900],[1024,700]]) {
    await page.setViewportSize({width,height})
    for(const view of ['home','notes','agenda','journal','assistant','coworking','atlas']) {
      await page.locator('.station-rail [data-view="'+view+'"]').first().evaluate(button=>button.click())
      await page.waitForTimeout(view==='atlas'?3000:600)
      await preview(view+'-'+width, ['notes','assistant','coworking'].includes(view)&&width===1440)
    }
  }
  await journey(page,preview)
  if(errors.length) throw Error(errors.slice(0,4).join('\n'))
} finally {
  await writeFile(out+'/erreurs.json', JSON.stringify(errors,null,2))
  await browser.close()
}

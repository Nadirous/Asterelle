#!/usr/bin/env node
// Le bureau est greffé sur la VRAIE version 0.8.3 de Claude, jamais sur la démo du site.
// La chaîne de distribution et les anciens correctifs restent utilisables séparément.
import { execFileSync } from 'node:child_process'
import { readFile, readdir, writeFile, cp } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
import { resolve, join } from 'node:path'
import { createHash } from 'node:crypto'
import { existsSync } from 'node:fs'

const repo = fileURLToPath(new URL('../..', import.meta.url))
const work = join(repo, 'natif/.work')
const dest = join(work, 'app')
const version = '0.8.3'
execFileSync(process.execPath, ['natif/scripts/prepare.mjs'], {
  cwd: repo, env: { ...process.env, ASTERELLE_BASE_VERSION: version }, stdio: 'inherit'
})
const read = p => readFile(join(dest,p),'utf8')
const json = JSON.parse(await read('package.json'))
if (json.version !== version) throw new Error('La base attendue est Asterelle 0.8.3.')
const html = await read('dist/index.html')
const index = html.match(/src="\.\/assets\/(index-[^"]+\.js)"/)?.[1]
if (!index || !html.includes('data-action="network"')) throw new Error('Atlas Réseau ou point d’entrée manquant')
const bundle = 'dist/assets/'+index
const js = await read(bundle)
const main = await read('desktop/main.mjs')
const preload = await read('desktop/preload.cjs')
const sha = s => createHash('sha256').update(s).digest('hex')
console.log('Version', version, index, 'SHA-256', sha(js))
console.log('Contrats natifs', sha(main), sha(preload))
for (const [label,content,markers] of [
  ['principal',main,["listen('vault:read',","function notify(","app.on('will-quit'",'const claudeDesk','let vault;','function watchVault()','function listen(']],
  ['préchargement',preload,["contextBridge.exposeInMainWorld('asterelle',Object.freeze({","const invoke =","const subscribe ="]],
  ['rendu',js,['Pj.mount()}function $k()', 'function Qk(){','function cA(e){','function sA(e,t=!1){','function gA(e,t,n=null){','function iA(e){','Ij=new','function DJ(','function Dj()','function UA(e)','JO=`0.8.3`','G.index.edges', 'function HA(']]
]) console.log('Contrats',label, JSON.stringify(markers.map(marker=>[marker,content.split(marker).length-1])))
const os = join(repo,'natif/os')
const bridge = join(os,'renderer/desktop.mjs')
if (!existsSync(bridge)) {
  console.log('Inventaire de la version de référence')
} else {
  const { install } = await import('../os/install.mjs')
  await install({ os, dest, read, version, js, main, preload, html, bundle, sha })
  const statePath = join(work,'state.json')
  const state = JSON.parse(await readFile(statePath,'utf8'))
  state.rendererPatches.push('asterelle-os')
  await writeFile(statePath, JSON.stringify(state,null,2))
}

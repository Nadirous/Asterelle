#!/usr/bin/env node
// Inventaire A01.03 : clique chaque bouton d'action visible de chaque vue de l'application native
// et signale les boutons sans effet ou qui déclenchent une erreur. Profil jetable ; les sélecteurs de fichiers,
// liens externes et mises à la corbeille sont neutralisés (aucun effet hors du profil de test).
//   xvfb-run -a node natif/scripts/inventaire.mjs [dossier-app]
import { createRequire } from 'node:module';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
const require = createRequire(import.meta.url);
const { _electron } = require('playwright');
const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const app = path.resolve(repo, process.argv[2] || 'natif/.work/app');
const out = path.join(repo, 'tests', '.artefacts');
const electron = process.env.ASTERELLE_ELECTRON || require('electron');
const env = { ...process.env }; delete env.NODE_OPTIONS;

    const prof=fs.mkdtempSync(path.join(os.tmpdir(),'asterelle-inventaire-'));
    const e=await _electron.launch({executablePath:electron,args:[app,'--no-sandbox','--user-data-dir='+prof],env});
  // Neutralise les boîtes de dialogue natives (sélecteurs de fichiers) pour que le robot ne reste pas bloqué.
  await e.evaluate(({dialog})=>{dialog.showOpenDialog=async()=>({canceled:true,filePaths:[]});dialog.showSaveDialog=async()=>({canceled:true});dialog.showMessageBox=async()=>({response:0});});
  await e.evaluate(({shell})=>{shell.openExternal=async()=>{};shell.openPath=async()=>'';shell.trashItem=async()=>{};shell.showItemInFolder=()=>{};});
  const w=await e.firstWindow(); await w.waitForSelector('#app-version:not(:empty)');
  const errors=[];w.on('pageerror',x=>errors.push(x.message));w.on('console',m=>{if(m.type()==='error')errors.push(m.text())});
  await w.evaluate(()=>{window.__mut=0;new MutationObserver(l=>window.__mut+=l.length).observe(document.body,{subtree:true,childList:true,attributes:true,characterData:true});});
  const report=[];
  for (const view of ['home','notes','atlas','agenda','journal','coworking','assistant']) {
    const go=async()=>{await w.keyboard.press('Escape').catch(()=>{});await w.evaluate(v=>{const m=document.querySelector('#modal');if(m.open)m.close();document.querySelector(`.station-rail [data-view="${v}"]`).click();},view);await w.waitForTimeout(400);};
    await go();
    const actions=await w.evaluate(()=>[...new Set([...document.querySelectorAll('.workspace [data-action]')].filter(b=>b.offsetParent&&!b.disabled).map(b=>b.dataset.action+'|'+(b.getAttribute('aria-label')||b.textContent.trim()).slice(0,50)))]);
    for (const key of actions.slice(0,40)) {
      const [action,label]=key.split('|');
      await go();
      const before=errors.length;
      const loc=w.locator(`.workspace [data-action="${action}"]`).filter({visible:true}).first();
      if(!(await loc.count())) continue;
      await w.evaluate(()=>window.__mut=0);
      const st0=await w.evaluate(()=>document.querySelector('#status-message')?.textContent+'|'+document.querySelector('#toast')?.textContent);
      try{await loc.click({timeout:2000});}catch(err){report.push({view,action,label,result:'non cliquable'});continue;}
      await w.waitForTimeout(600);
      const after=await w.evaluate(()=>({mut:window.__mut,modal:document.querySelector('#modal').open,title:document.querySelector('#modal-title')?.textContent||'',st:document.querySelector('#status-message')?.textContent+'|'+document.querySelector('#toast')?.textContent}));
      const effect=after.mut>0||after.modal||after.st!==st0;
      report.push({view,action,label,result:errors.length>before?'ERREUR '+errors.slice(before).join(' / '):effect?'ok':'AUCUN EFFET',modal:after.modal?after.title:''});
    }
  }
  fs.mkdirSync(out,{recursive:true});
  fs.writeFileSync(path.join(out,'natif-inventaire.json'),JSON.stringify(report,null,1));
  const rows=report.map(r=>`| ${r.view} | \`${r.action}\` | ${r.label.replace(/\|/g,'/')} | ${r.result}${r.modal?' → « '+r.modal+' »':''} |`).join('\n');
  fs.writeFileSync(path.join(out,'natif-inventaire.md'),'| Vue | Action | Libellé | Résultat |\n|---|---|---|---|\n'+rows+'\n');
  const bad=report.filter(r=>r.result!=='ok');
  console.log('boutons testés',report.length,'problèmes',bad.length);
  for(const r of bad) console.log(JSON.stringify(r));
  await e.close();

process.exit(report.some(r=>r.result.startsWith('ERREUR'))?1:0);

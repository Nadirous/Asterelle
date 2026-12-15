// Point d'intégration spécifique au rendu 0.8.3 publié. Aucun remplacement approximatif.
// Les modules de l'OS restent du code source lisible, indépendant des symboles du compilateur.
import { readFile, writeFile, cp } from 'node:fs/promises'
import { join } from 'node:path'
export function replaceOnce(text,marker,replacement){
  if(text.split(marker).length!==2)throw Error('Contrat 0.8.3 manquant ou ambigu : '+marker)
  return text.replace(marker,()=>replacement)
}
export async function install({os,dest,version,js,main,preload,html,bundle,sha}){
  if(version!=='0.8.3'||
     sha(js)!=='1650dadd14750853dbeece2c685a81abc0cfd373498cbabff55e1f1714492335'||
     sha(main)!=='476241d1d61a36634c4183a51d5e5910b51286baad2ac1e52d4f93e335adf5a2'||
     sha(preload)!=='d373b30865b349a53f7d91b6bfbdf0bb4ada5c7e70447da25832b03ca3eba0b7')throw Error('Les sources ne correspondent pas aux empreintes 0.8.3.')
  const bridge=await readFile(join(os,'adapter.js'),'utf8')
  const searchStart='function IA(e,t=!1){let n=['
  const commands=[
    ['os-bureau','Ouvrir mon bureau','accueil os'],
    ['os-memory','Ma mémoire','notes dossiers sources'],
    ['os-route','Relier deux idées','chemin pont entre notes'],
    ['os-duo','Mode Duo','Claude Code Codex comparer'],
    ['os-accounts','Mes connexions IA','comptes Claude Codex'],
    ['os-share','Dossier partagé','mémoire git synchroniser'],
    ['os-personalize','Personnaliser mon bureau','décor prénom widgets']
  ]
  const indexed=replaceOnce(js,searchStart,searchStart+commands.map(row=>JSON.stringify(row)).join(',')+',')
  const enhanced=replaceOnce(indexed,'Pj.mount()}function $k()','Pj.mount();osDesktop?.refresh()}function $k()')+'\n'+bridge
  const head=replaceOnce(html,'</head>','  <link rel="stylesheet" href="./os/desktop.css">\n  <link rel="stylesheet" href="./os/panels.css">\n</head>')
  let wired=replaceOnce(main,"function watchVault() {","function watchVault() {\n  osNative?.stopAll();")
  // Une préversion ne doit pas ouvrir automatiquement le dernier coffre de la version stable.
  const dataMarker="const data = app.getPath('userData');"
  wired=replaceOnce(wired,dataMarker,`
import {mkdirSync as ensureOsDirectory} from 'node:fs';
if(/^0[.]9[.]0-rc[.]/.test(app.getVersion())&&!process.argv.some(arg=>arg.startsWith('--user-data-dir'))){
  const profile=join(app.getPath('appData'),'Asterelle OS Apercu');
  ensureOsDirectory(profile,{recursive:true});
  app.setPath('userData',profile);
  app.setPath('sessionData',profile);
}
${dataMarker}`)
  wired=replaceOnce(wired,"listen('vault:read',",`
    osNative = registerAsterelleOS({
      listen, notify, app, shell, vault:()=>vault, claudePath:()=>claudeConnection.executable(),
      claudeBusy:()=>claudeDesk.busy, model:osProfiles.eco.model, budget:osDefault.budget,
      query:osQuery, makePacket:osMakePacket
    });
    listen('vault:read',`)
  wired+=`
import {register as registerAsterelleOS} from './os/jobs.mjs';
import {dossier as osMakePacket} from '../dist/os/memory.mjs';
import {claudeProfiles as osProfiles,defaultClaudeOptions as osDefault} from './claude-options.mjs';
import {query as osQuery} from '@anthropic-ai/claude-agent-sdk';
var osNative;
`
  const marker="contextBridge.exposeInMainWorld('asterelle',Object.freeze({"
  const exposed=replaceOnce(preload,marker,marker+`
  osStatus:invoke('os:status'), osSignIn:invoke('os:signin'), osConsult:invoke('os:consult'),
  osStop:invoke('os:stop'), onOsState:subscribe('os:state'), osFolder:invoke('os:folder'),
  osStorage:invoke('os:storage'), osCodexHelp:invoke('os:codex-help'),`)
  await cp(join(os,'renderer'),join(dest,'dist/os'),{recursive:true})
  await cp(join(os,'native'),join(dest,'desktop/os'),{recursive:true})
  await Promise.all([[bundle,enhanced],['dist/index.html',head],['desktop/main.mjs',wired],['desktop/preload.cjs',exposed]]
    .map(([path,data])=>writeFile(join(dest,path),data)))
  console.log('Asterelle OS · point d’entrée 0.8.3 contrôlé, modules locaux chargés, CSP inchangée')
}

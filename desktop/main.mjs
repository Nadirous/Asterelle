import { app, BrowserWindow, clipboard, dialog, globalShortcut, ipcMain, Menu, net, safeStorage, shell } from 'electron';
import { readFile, lstat, readdir, realpath } from 'node:fs/promises';
import { watch } from 'node:fs';
import { randomUUID } from 'node:crypto';
import { dirname, join, extname, resolve, relative, sep, isAbsolute } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { Vault, atomicWrite, makeBundledVault, makeDemo, setVaultCodec, validatePath } from './vault.mjs';
import { openVaultCodec } from './vault-codec.mjs';
import { RustCore } from './rust-search.mjs';
import { graphNotes } from '../src/model.mjs';
import courseLibrary from './smartuniv.json' with {type:'json'};
import { AgentMonitor } from './agent-monitor.mjs';
import { ClaudeDesk } from './claude-desk.mjs';
import { ClaudeConnection } from './claude-connection.mjs';
import { RobloxBridge } from './roblox-bridge.mjs';
import { readRoblox, robloxPath, robloxPlaceId, scenarioCapturePath } from './roblox-project.mjs';
import { gameTestsPath, readTests } from '../src/game-tests.mjs';
import { generatedAssetTemplate, previewAsset, releaseBytes, scanAssets, scanProjectFiles, searchCreatorStore } from './project-assets.mjs';
import { blenderArgs, blenderExecutable, findBlender, openBlender } from './blender.mjs';
import { checkedEngineExecutable, launchEngineProject, writeEngineProject } from './engine-project.mjs';
import { shareAddresses, TeamSharing } from './team-sharing.mjs';
import { RunRecovery, separateVault } from './local-recovery.mjs';
import { backupDestination, backupKey, EncryptedBackups, restoreBackupFolder } from './encrypted-backups.mjs';
import { CalendarOAuth } from './calendar-oauth.mjs';
import { inspectWebhook, sendDiscord } from './discord-release.mjs';
import { ProjectSnapshots, verifyTransfer } from './project-snapshots.mjs';
import { transcribeWindows } from './speech.mjs';
import { providers, readConnector, streamChat, testProvider } from './providers.mjs';

const data = app.getPath('userData');
const coursesRoot=join(data,courseLibrary.name);
const settingsFile = join(data,'settings.json');
const recovery = join(data,'Recupérations');
const page = fileURLToPath(new URL('../dist/index.html',import.meta.url));
const permittedPage = pathToFileURL(page).href;
const coreFiles=[
  app.isPackaged?join(process.resourcesPath,'rust-search','worker.mjs'):new URL('./search-worker.mjs',import.meta.url),
  app.isPackaged?join(process.resourcesPath,'rust-search','core.wasm'):new URL('../dist/native/asterelle-search.wasm',import.meta.url),
];
const rustSearch=new RustCore(...coreFiles), rustGraph=new RustCore(...coreFiles);
const graphs=new WeakMap();

function computeGraph(snapshot) {
  if(graphs.has(snapshot)) return graphs.get(snapshot);
  let size=0;
  for(const note of snapshot.notes) {
    size+=note.path.length+note.text.length;
    if(size>24_000_000) return null;
  }
  const pending=rustGraph.graph(graphNotes(snapshot.notes));
  if(pending) graphs.set(snapshot,pending);
  return pending;
}
const services = new Set([...Object.keys(providers),'gmail','calendar','drive','notion']);
const defaultShortcut = 'CommandOrControl+Alt+N';
const chats = new Map();
const agents=new AgentMonitor(data,snapshot=>notify('agents:update',snapshot));
const claudeConnection=new ClaudeConnection({changed:snapshot=>notify('claude:connection-update',snapshot),
  openExternal:url=>shell.openExternal(url),preferred:()=>settings.claudeExecutable});
const claudeDesk=new ClaudeDesk(agents,snapshot=>notify('claude:update',snapshot),{executable:()=>claudeConnection.executable()});
const roblox=new RobloxBridge(join(data,'roblox-studio.json'),scope=>notify('studio:update',scope));
const projectSnapshots=new ProjectSnapshots(join(data,'Versions de projets'));
const teamSharing=new TeamSharing();
const runRecovery=new RunRecovery(data);
const backups=new EncryptedBackups({vault:()=>vault,settings:()=>settings.backup,
  unprotect:value=>Buffer.from(safeStorage.decryptString(Buffer.from(value,'base64')),'base64'),persist:()=>persist(),onError:()=>{}});
const calendarOAuth=new CalendarOAuth({openExternal:url=>shell.openExternal(url),
  readCredentials:()=>{
    if(!settings.calendarOAuth||!encryptionAvailable()) return null;
    try {return JSON.parse(safeStorage.decryptString(Buffer.from(settings.calendarOAuth,'base64')));} catch {return null;}
  },
  async saveCredentials(value) {
    if(value&&!encryptionAvailable()) throw new Error('Le stockage sécurisé est indisponible.');
    if(value) settings.calendarOAuth=safeStorage.encryptString(JSON.stringify(value)).toString('base64');
    else delete settings.calendarOAuth;
    await persist();
  },
});
const studioHelp={
  plugin:'https://create.roblox.com/docs/studio/plugins',
  setup:'https://create.roblox.com/docs/studio/setup',
};
const projectFolders=['Jeux','Jeux Roblox','Révisions','Dessin','Business','Organisation','Montage vidéo','Libre'];
let searchingCreatorStore=false;
let discordPlan=null;
let publishingDiscord=false;
let window;
let vault;
let vaultWatcher;
let vaultNotice;
let unavailableRoot='';
let demo;
let settings = {};
let shortcut = '';
let settingsWrites = Promise.resolve();
let opening = false;
const smoke = process.argv.includes('--asterelle-smoke');

function persist() {
  const json = JSON.stringify(settings,null,2);
  const result = settingsWrites.then(()=>atomicWrite(settingsFile,json));
  settingsWrites = result.catch(()=>{});
  return result;
}

function secret(id) {
  if (!settings.tokens?.[id]) return '';
  if (!encryptionAvailable()) throw new Error('Le coffre de clés du système est indisponible.');
  return safeStorage.decryptString(Buffer.from(settings.tokens[id],'base64'));
}

function encryptionAvailable() {
  return safeStorage.isEncryptionAvailable() && (process.platform!=='linux' || safeStorage.getSelectedStorageBackend()!=='basic_text');
}

function listen(channel,callback) {
  ipcMain.handle(channel,(event,...args)=>{
    if (event.sender!==window?.webContents || event.senderFrame?.url!==permittedPage) throw new Error('Fenêtre non autorisée.');
    return callback(...args);
  });
}

function notify(channel,data) {
  if (window && !window.isDestroyed()) window.webContents.send(channel,data);
}

function watchVault() {
  vaultWatcher?.close();
  clearTimeout(vaultNotice);
  const current=vault;
  try {
    vaultWatcher=watch(current.root,{recursive:true,persistent:false},()=>{
      if(vault!==current) return;
      clearTimeout(vaultNotice);
      vaultNotice=setTimeout(()=>notify('vault:changed',current.root),180);
    });
    const watcher=vaultWatcher;
    watcher.on('error',()=>watcher.close());
  } catch {
    // The renderer also refreshes on focus and periodically for unwatched drives.
    vaultWatcher=undefined;
  }
}

function bindShortcut(next) {
  if (next===shortcut) return;
  if (next && !globalShortcut.register(next,()=>{
    if (window.isMinimized()) window.restore();
    window.show();
    window.focus();
    notify('capture:open');
  })) throw new Error('Le raccourci est déjà utilisé.');
  if (shortcut) globalShortcut.unregister(shortcut);
  shortcut = next;
}

async function changeVault(source) {
  if (opening) return null;
  opening = true;
  try {
    let candidate = demo;
    if (source==='choose') {
      const result=await dialog.showOpenDialog(window,{properties:['openDirectory'],title:'Ouvrir un coffre Markdown'});
      if(result.canceled) return null;
      candidate=await Vault.open(result.filePaths[0],recovery);
    } else if(source==='courses') {
      candidate=await makeBundledVault(coursesRoot,recovery,courseLibrary.notes,'.asterelle-smartuniv');
    } else if(source==='returnCourses') {
      if(vault.root!==coursesRoot) return null;
      if(settings.coursePreviousRoot) candidate=await Vault.open(settings.coursePreviousRoot,recovery);
    }
    const snapshot = await candidate.snapshot();
    if(candidate.root!==vault.root) {
      if(source==='courses') settings.coursePreviousRoot=vault===demo?null:vault.root;
      rustSearch.reset();
      rustGraph.reset();
      roblox.stopVault(vault.root);
    }
    vault = candidate;
    unavailableRoot='';
    watchVault();
    settings.root = vault===demo ? null : vault.root;
    await persist();
    return {...snapshot,graph:await computeGraph(snapshot),demo:vault===demo,courses:vault.root===coursesRoot};
  } finally { opening = false; }
}

async function supportedProject(root,path,kinds) {
  const target=vault;
  if(root!==target.root||typeof path!=='string'||path.length>500) {
    throw new Error('Choisis un projet dans le coffre actif.');
  }
  const [base,kind,title,file,...nested]=path.split('/');
  if(base!=='Projets'||!kinds.includes(kind)||!title||file!==title+'.md'||nested.length) throw new Error('Projet introuvable.');
  const project=await target.securePath(path);
  if(!(await lstat(project)).isFile()||target!==vault) throw new Error('Projet introuvable dans le coffre actif.');
  return {target,project,folder:[base,kind,title].join('/')};
}

async function claudeWorkspaceFolder(target,root,path) {
  if(root!==target.root||typeof path!=='string') throw new Error('Choisis un dossier dans le coffre actif.');
  return path?dirname((await supportedProject(root,path,projectFolders)).project):target.root;
}

async function projectSubfolders(folder) {
  const found=[],queue=[''];
  for(let i=0;i<queue.length&&found.length<120;i++) {
    const current=queue[i];
    const entries=await readdir(join(folder,current),{withFileTypes:true}).catch(error=>{
      if(error.code==='ENOENT') return [];
      throw error;
    });
    for(const entry of entries.sort((a,b)=>a.name.localeCompare(b.name,'fr'))) {
      if(!entry.isDirectory()||entry.name==='node_modules') continue;
      const short=current?current+'/'+entry.name:entry.name;
      try {validatePath(short,false);} catch {continue;}
      const absolute=resolve(folder,short);
      if(await realpath(absolute).catch(()=>null)!==absolute) continue;
      found.push(short);
      if(short.split('/').length<3) queue.push(short);
      if(found.length>=120) break;
    }
  }
  return found;
}

function includesFolder(parent,child) {
  const delta=relative(parent,child);
  return delta!=='..'&&!delta.startsWith('..'+sep)&&!isAbsolute(delta);
}

function checkClaudeProject(project) {
  if(!claudeDesk.busy) return;
  const work=claudeDesk.folder;
  const folder=dirname(project);
  if(work&&(includesFolder(work,folder)||includesFolder(folder,work))) {
    throw new Error('Interromps la mission Claude Code avant de déplacer le projet ou ses fichiers.');
  }
}

async function studioScope(root,path,place,{configured=false}={}) {
  if(typeof place!=='string'||robloxPlaceId(place)!==place) throw new Error('Choisis une place de test dans le coffre actif.');
  const {target,folder}=await supportedProject(root,path,['Jeux Roblox']);
  let document;
  if(configured) {
    let secondary=false;
    if(place!=='0') {
      const path=robloxPath({folder},place);
      const located=await target.securePath(path);
      secondary=await lstat(located).then(()=>true,error=>{if(error.code==='ENOENT') return false;throw error;});
    }
    const config=await target.securePath(robloxPath({folder},secondary?place:''));
    if((await lstat(config)).size>4_000_000) throw new Error('La note Studio est trop volumineuse.');
    document=readRoblox(await readFile(config,'utf8'));
    if(document.place!==place) throw new Error('Enregistre cette place dans le projet avant de la relier.');
  }
  if(target!==vault) throw new Error('Le coffre actif a changé.');
  return {scope:{root,path,place},document,target,folder};
}

function saveSettingsShortcut(next) {
  if (typeof next!=='string' || next.length>60 || (next && !/^(?:CommandOrControl|Control|Alt|Shift)(?:\+(?:CommandOrControl|Control|Alt|Shift))*\+[A-Z0-9]$/.test(next))) {
    throw new Error('Format attendu : CommandOrControl+Alt+N.');
  }
  bindShortcut(next);
  settings.shortcut = next;
  return persist();
}

function createWindow() {
  const headless=app.commandLine.hasSwitch('headless')||app.commandLine.getSwitchValue('ozone-platform')==='headless';
  const integratedTitle=process.platform==='win32'||process.platform==='linux'&&!headless;
  window = new BrowserWindow({
    width:1440,height:940,minWidth:760,minHeight:580,backgroundColor:'#f0eff5',title:'Asterelle',
    ...(integratedTitle&&{titleBarStyle:'hidden',titleBarOverlay:{color:'#00000000',symbolColor:'#f5eaff',height:38},autoHideMenuBar:true}),
    icon:fileURLToPath(new URL('../dist/studio-mark.png',import.meta.url)),
    webPreferences:{preload:fileURLToPath(new URL('./preload.cjs',import.meta.url)),sandbox:true,contextIsolation:true,nodeIntegration:false,spellcheck:true,
      additionalArguments:integratedTitle?['--asterelle-integrated-title']:[]},
  });
  const contents = window.webContents;
  contents.setWindowOpenHandler(()=>({action:'deny'}));
  contents.on('will-navigate',event=>event.preventDefault());
  window.on('app-command',(event,command)=>{
    const history=contents.navigationHistory;
    if(command==='browser-backward') {
      event.preventDefault();
      if(history.canGoBack()) history.goBack();
    } else if(command==='browser-forward') {
      event.preventDefault();
      if(history.canGoForward()) history.goForward();
    }
  });
  const samePage=(source,details)=>source===contents && contents.mainFrame?.url===permittedPage && details.isMainFrame!==false;
  contents.session.setPermissionRequestHandler((_contents,permission,callback,details)=>{
    callback(samePage(_contents,details) && permission==='media' && details.mediaTypes?.length===1 && details.mediaTypes[0]==='audio');
  });
  contents.session.setPermissionCheckHandler((_contents,permission,_origin,details)=>
    samePage(_contents,details) && permission==='media' && details.mediaType==='audio');
  window.loadFile(page);
  window.on('show',()=>notify('window:visibility',true));
  window.on('hide',()=>notify('window:visibility',false));
  window.on('minimize',()=>notify('window:visibility',false));
  window.on('restore',()=>notify('window:visibility',true));
  window.on('closed',()=>{vaultWatcher?.close();clearTimeout(vaultNotice);claudeConnection.cancel(false);for(const task of chats.values()) task.abort();});
  const menu=Menu.buildFromTemplate([
    {label:'Fichier',submenu:[{label:'Capture rapide',accelerator:'Ctrl+Shift+N',click:()=>notify('capture:open')},{role:'quit',label:'Quitter'}]},
    {label:'Édition',submenu:[{role:'undo',label:'Annuler'},{role:'redo',label:'Rétablir'},{role:'cut',label:'Couper'},{role:'copy',label:'Copier'},{role:'paste',label:'Coller'},{role:'selectAll',label:'Tout sélectionner'}]},
    {label:'Affichage',submenu:[{label:'Plein écran',accelerator:'F11',click:()=>window.setFullScreen(!window.isFullScreen())},{role:'zoomIn',label:'Agrandir'},{role:'zoomOut',label:'Réduire'},{role:'resetZoom',label:'Taille réelle'}]},
  ]);
  Menu.setApplicationMenu(menu);
  if(integratedTitle) {
    window.setMenu(null);
    listen('window:menu',()=>menu.popup({window,x:10,y:38}));
    contents.on('before-input-event',(event,input)=>{
      if(input.type!=='keyDown'||input.isAutoRepeat||input.alt||input.meta) return;
      if(input.key==='F11'&&!input.control&&!input.shift) {
        event.preventDefault();window.setFullScreen(!window.isFullScreen());
      } else if(input.control&&input.shift&&input.code==='KeyN') {
        event.preventDefault();notify('capture:open');
      } else if(input.control&&['+','=','-','0'].includes(input.key)) {
        event.preventDefault();
        const level=input.key==='0'?0:contents.getZoomLevel()+(input.key==='-'?-1:1);
        contents.setZoomLevel(Math.min(3,Math.max(-3,level)));
      }
    });
  }
  if (smoke) {
    contents.on('did-fail-load',()=>app.exit(1));
    contents.on('render-process-gone',()=>app.exit(1));
    contents.on('did-finish-load',async()=>{
      try {
        await new Promise(resolve=>setTimeout(resolve,2200));
        const count = await contents.executeJavaScript('document.querySelectorAll(".legend-row").length');
        if (count!==5) throw Error('Rendu incomplet : '+count);
        console.log('Electron : rendu natif et IPC du coffre de démonstration vérifiés.');
        const capture = process.argv.find(arg=>arg.startsWith('--asterelle-capture='));
        if (capture) await atomicWrite(resolve(capture.slice('--asterelle-capture='.length)), (await contents.capturePage()).toPNG());
        app.quit();
      } catch(error) { console.error(error); app.exit(1); }
    });
  }
}

if (!app.requestSingleInstanceLock()) app.quit();
else {
  app.on('second-instance',()=>{ if(window?.isMinimized()) window.restore(); window?.focus(); });
  app.whenReady().then(async()=>{
    try { settings = JSON.parse(await readFile(settingsFile,'utf8')); } catch { settings = {}; }
    setVaultCodec(await openVaultCodec(coreFiles[1]));
    await runRecovery.start();
    demo = await makeDemo(join(data,'Démonstration'),recovery);
    const second=process.argv.find(value=>value.startsWith('--asterelle-secondary-vault='))?.slice('--asterelle-secondary-vault='.length);
    if (second||settings.root) {
      try { vault = await Vault.open(second||settings.root,recovery); }
      catch { vault = demo;unavailableRoot=second||settings.root; }
    }
    else vault = demo;
    watchVault();
    listen('vault:read',async knownRevision=>{
      const current = vault;
      const snapshot = await current.snapshot(knownRevision);
      if(!snapshot||current!==vault) return null;
      const graph=await computeGraph(snapshot);
      return current===vault?{...snapshot,graph,demo:current===demo,courses:current.root===coursesRoot,unavailableRoot}:null;
    });
    listen('vault:search',async(key,revision,query)=>{
      const current=vault, snapshot=current?.latestSnapshot;
      if(!snapshot||snapshot.key!==key||snapshot.revision!==revision||typeof query!=='string'||query.length>2000) return null;
      const hits=await rustSearch.search(snapshot,query);
      return current===vault&&current.latestSnapshot?.revision===revision?hits:null;
    });
    listen('vault:choose',()=>changeVault('choose'));
    listen('vault:courses',()=>changeVault('courses'));
    listen('vault:return-courses',()=>changeVault('returnCourses'));
    listen('vault:note-support',async(root,path)=>{
      const current=vault;
      if(root!==current.root) throw new Error('Le coffre actif a changé.');
      const note=await current.securePath(validatePath(path));
      const relative=path.replace(/\.md$/i,'.pdf');
      const file=await current.securePath(relative,false,false);
      if(current!==vault||!(await lstat(note)).isFile()||!(await lstat(file)).isFile()) throw new Error('Le support illustré est introuvable.');
      const error=await shell.openPath(file);
      if(error) throw new Error(error);
    });
    listen('vault:separate',async()=>{
      const selected=await dialog.showOpenDialog(window,{title:'Ouvrir un autre coffre dans une nouvelle fenêtre',properties:['openDirectory']});
      if(selected.canceled) return null;
      const target=await realpath(selected.filePaths[0]);
      if(target===vault.root) throw new Error('Choisis un autre dossier pour cette fenêtre.');
      const opened=await separateVault(target,{profile:data,program:process.execPath,appPath:app.getAppPath(),packaged:app.isPackaged});
      return {folder:opened.root};
    });
    listen('recovery:status',()=>({crashed:runRecovery.prior}));
    listen('backups:status',()=>{
      const {enabled,folder,hours,last,lastFile,root}=settings.backup||{};
      return {available:encryptionAvailable(),enabled:!!enabled&&root===vault.root,folder,hours,last,lastFile};
    });
    listen('backups:configure',async(passphrase,hours)=>{
      if(!encryptionAvailable()) throw new Error('Le stockage de clés du système est indisponible.');
      if(![1,6,24].includes(hours)) throw new Error('Choisis une fréquence de sauvegarde.');
      const target=vault;
      const selected=await dialog.showOpenDialog(window,{title:'Choisir le dossier des sauvegardes chiffrées',properties:['openDirectory','createDirectory']});
      if(selected.canceled) return null;
      if(vault!==target) throw new Error('Le coffre actif a changé.');
      const folder=backupDestination(target,await realpath(selected.filePaths[0]));
      const {salt,key}=backupKey(passphrase);
      settings.backup={root:target.root,folder,hours,salt:salt.toString('base64'),key:safeStorage.encryptString(key.toString('base64')).toString('base64'),enabled:true,last:0};
      await persist();
      return backups.run(true);
    });
    listen('backups:now',()=>backups.run(true));
    listen('backups:stop',async()=>{if(settings.backup?.root===vault.root) {settings.backup.enabled=false;await persist();}return true;});
    listen('backups:restore',async passphrase=>{
      const selection=await dialog.showOpenDialog(window,{title:'Choisir une sauvegarde chiffrée',properties:['openFile'],filters:[{name:'Sauvegarde Asterelle',extensions:['asterelle-backup']}]});
      if(selection.canceled) return null;
      const file=selection.filePaths[0],info=await lstat(file);
      if(!info.isFile()||info.size>150_000_000) throw new Error('La sauvegarde est illisible ou trop volumineuse.');
      const target=await dialog.showOpenDialog(window,{title:'Choisir où créer le coffre restauré',properties:['openDirectory','createDirectory']});
      if(target.canceled) return null;
      return restoreBackupFolder(target.filePaths[0],await readFile(file),passphrase);
    });
    listen('calendar-oauth:status',()=>({...calendarOAuth.status(),available:encryptionAvailable()}));
    listen('calendar-oauth:start',async()=>{
      if(!encryptionAvailable()) throw new Error('Le stockage sécurisé est indisponible pour cette liaison.');
      const file=await dialog.showOpenDialog(window,{title:'Choisir la configuration Google OAuth pour ordinateur',properties:['openFile'],filters:[{name:'Configuration JSON',extensions:['json']}]});
      if(file.canceled) return null;
      const path=file.filePaths[0],info=await lstat(path);
      if(!info.isFile()||info.size>32000) throw new Error('Choisis la configuration OAuth JSON du client pour ordinateur.');
      return calendarOAuth.approve(JSON.parse(await readFile(path,'utf8')));
    });
    listen('calendar-oauth:list',day=>calendarOAuth.list(day));
    listen('calendar-oauth:disconnect',()=>calendarOAuth.disconnect());
    listen('vault:demo',()=>changeVault('demo'));
    listen('vault:save',(key,path,text,rev)=>{
      const target = vault;
      if (key!==target.root) throw new Error('Le coffre actif a changé.');
      return target.save(path,text,rev);
    });
    listen('vault:move',(key,path,next,rev)=>{
      const target=vault;
      if(key!==target.root) throw new Error('Le coffre actif a changé.');
      return target.relocate(path,next,rev);
    });
    listen('vault:trash',(key,path,rev)=>{
      const target=vault;
      if(key!==target.root) throw new Error('Le coffre actif a changé.');
      return target.trash(path,rev,file=>shell.trashItem(file));
    });
    listen('project:files',async(root,path)=>{
      const {target,project}=await supportedProject(root,path,projectFolders);
      return scanProjectFiles(target,project);
    });
    listen('project:trash-file',async(root,path,filename,rev)=>{
      const {target,project,folder}=await supportedProject(root,path,projectFolders);
      if(typeof filename!=='string'||filename===path||!filename.startsWith(folder+'/')) throw new Error('Choisis un fichier du projet.');
      checkClaudeProject(project);
      const recycle=file=>{
        checkClaudeProject(project);
        if(target!==vault) throw new Error('Le dossier actif a changé.');
        return shell.trashItem(file);
      };
      return /\.md$/i.test(filename)&&rev!==null?target.trash(filename,rev,recycle):target.trashFile(filename,recycle);
    });
    listen('project:trash',async(root,path,rev)=>{
      const {target,project}=await supportedProject(root,path,projectFolders);
      checkClaudeProject(project);
      await target.trashProject(path,rev,folder=>{
        checkClaudeProject(project);
        if(target!==vault) throw new Error('Le dossier actif a changé.');
        return shell.trashItem(folder);
      });
      roblox.stopProject(root,path);
    });
    listen('vault:folder',async place=>{
      const folders={vault:vault.root,recover:recovery,profile:data};
      if(!Object.hasOwn(folders,place)) throw new Error('Dossier inconnu.');
      const error=await shell.openPath(folders[place]);
      if(error) throw new Error('Le dossier demandé est indisponible.');
    });
    listen('voice:transcribe',transcribeWindows);
    listen('settings:read',()=>({shortcut, secure:encryptionAvailable(), voiceNative:process.platform==='win32', tokens:Object.keys(settings.tokens||{})}));
    listen('settings:shortcut',saveSettingsShortcut);
    listen('settings:secret',async(id,key)=>{
      if (!services.has(id) || typeof key!=='string' || key.length>4000) throw new Error('Service ou clé invalide.');
      settings.tokens ??= {};
      if (!key.trim()) delete settings.tokens[id];
      else {
        if (!encryptionAvailable()) throw new Error('Le coffre de clés du système est indisponible.');
        settings.tokens[id] = safeStorage.encryptString(key.trim()).toString('base64');
      }
      await persist();
    });
    listen('assistant:test',id=>testProvider(id,id==='ollama'?'':secret(id)));
    listen('assistant:cancel',id=>{chats.get(id)?.abort();});
    listen('assistant:send',async(id,provider,model,messages,maxTokens)=>{
      if (typeof id!=='string' || !/^[a-f0-9-]{36}$/.test(id) || chats.size || !Object.hasOwn(providers,provider)) throw new Error('Demande invalide ou conversation en cours.');
      const key = provider==='ollama' ? '' : secret(provider);
      if (provider!=='ollama' && !key) throw new Error('Ajoutez la clé du fournisseur dans les réglages.');
      const controller = new AbortController();
      chats.set(id,controller);
      try {
        await streamChat({id:provider,model,messages,key,maxTokens,signal:AbortSignal.any([controller.signal,AbortSignal.timeout(180_000)]),onText:text=>notify('assistant:chunk',{id,text})});
      } catch (error) {
        if (controller.signal.aborted) return {cancelled:true};
        if (error.name==='TimeoutError') throw new Error('Délai de réponse dépassé.');
        if (error instanceof TypeError) throw new Error('Connexion impossible. Vérifiez le réseau ou le serveur Ollama.');
        throw error;
      } finally { chats.delete(id); }
      return {cancelled:false};
    });
    listen('agents:state',()=>agents.snapshot());
    listen('agents:connect',()=>agents.connect());
    listen('agents:stop',()=>agents.stop());
    listen('agents:copy',()=>{
      const {command}=agents.snapshot();
      if(!command) throw new Error('Démarrez la liaison Claude Code.');
      clipboard.writeText(command);
    });
    listen('agents:copy-mission',text=>{
      if(typeof text!=='string' || !text.trim() || text.length>4000) throw new Error('Mission invalide.');
      clipboard.writeText(text);
    });
    listen('claude:state',()=>claudeDesk.snapshot());
    listen('claude:connection',()=>claudeConnection.check());
    listen('claude:install',()=>{
      if(claudeDesk.busy) throw new Error('Interromps la mission avant de modifier Claude Code.');
      return claudeConnection.install();
    });
    listen('claude:login',()=>{
      if(claudeDesk.busy) throw new Error('Interromps la mission avant de modifier Claude Code.');
      return claudeConnection.start();
    });
    listen('claude:login-open',()=>claudeConnection.openLogin());
    listen('claude:login-code',code=>claudeConnection.submitCode(code));
    listen('claude:login-cancel',()=>claudeConnection.cancel());
    listen('claude:help',()=>shell.openExternal('https://code.claude.com/docs/en/setup'));
    listen('claude:pick',async()=>{
      if(claudeDesk.busy) throw new Error('Interromps la mission avant de changer d’installation.');
      const options={title:'Choisir le fichier Claude Code',properties:['openFile']};
      if(process.platform==='win32') options.filters=[{name:'Application Windows',extensions:['exe']}];
      const result=await dialog.showOpenDialog(window,options);
      if(result.canceled) return null;
      const file=await claudeConnection.validate(result.filePaths[0]);
      if(claudeDesk.busy) throw new Error('Une mission est en cours.');
      if(file!==settings.claudeExecutable) {
        settings.claudeExecutable=file;
        claudeDesk.close();
        await persist();
      }
      return claudeConnection.check();
    });
    listen('claude:folder',async()=>{
      if(claudeDesk.busy) throw new Error('Interromps la mission avant de changer de dossier.');
      const selected=await dialog.showOpenDialog(window,{title:'Choisir le projet pour Claude Code',properties:['openDirectory'],
        defaultPath:claudeDesk.snapshot().folder||(vault===demo?undefined:vault.root)});
      return selected.canceled?null:claudeDesk.choose(selected.filePaths[0]);
    });
    listen('claude:subfolders',async(root,path)=>{
      const target=vault;
      const folder=await claudeWorkspaceFolder(target,root,path);
      const result=await projectSubfolders(folder);
      if(target!==vault) throw new Error('Le coffre actif a changé.');
      return result;
    });
    listen('claude:workspace',async(root,path,subfolder='')=>{
      const target=vault;
      const base=await claudeWorkspaceFolder(target,root,path);
      const folder=subfolder?resolve(base,validatePath(subfolder,false)):base;
      if(!includesFolder(base,folder)||await realpath(folder).catch(()=>null)!==folder) throw new Error('Choisis un sous-dossier de ce projet.');
      return claudeDesk.choose(folder,()=>target===vault);
    });
    listen('claude:send',(text,options)=>claudeDesk.send(text,options));
    listen('claude:interrupt',()=>claudeDesk.interrupt());
    listen('claude:decide',(id,allow)=>claudeDesk.decide(id,allow));
    listen('claude:close',()=>claudeDesk.close());
    listen('studio:state',async(...args)=>roblox.snapshot((await studioScope(...args)).scope));
    listen('studio:start',async(root,path,place)=>{
      const {scope,target}=await studioScope(root,path,place,{configured:true});
      const next=await roblox.start(scope);
      if(target!==vault) {
        await roblox.stop(scope);
        throw new Error('Le coffre actif a changé.');
      }
      return next;
    });
    listen('studio:stop',async(...args)=>roblox.stop((await studioScope(...args)).scope));
    listen('studio:withdraw',async(...args)=>roblox.withdraw((await studioScope(...args)).scope));
    listen('studio:copy',async(...args)=>{
      const {code}=await roblox.snapshot((await studioScope(...args)).scope);
      if(!code) throw new Error('Démarre la liaison Roblox Studio.');
      clipboard.writeText(code);
    });
    listen('studio:prepare',async(root,path,place,title)=>{
      const {scope,document}=await studioScope(root,path,place,{configured:true});
      return roblox.prepare(scope,{title,module:document.module,source:document.source});
    });
    listen('studio:audit',async(root,path,place,title)=>{
      const {scope}=await studioScope(root,path,place,{configured:true});
      return roblox.prepareAudit(scope,title);
    });
    listen('studio:scenario',async(root,path,place,id)=>{
      const {scope,target,folder}=await studioScope(root,path,place,{configured:true});
      const file=await target.securePath(gameTestsPath({folder}));
      const info=await lstat(file).catch(error=>{if(error.code==='ENOENT') return null;throw error;});
      if(!info?.isFile()) throw new Error('Enregistre d’abord un scénario dans le carnet de test.');
      if(info.size>4_000_000) throw new Error('Le carnet de test est trop volumineux.');
      const {scenarios}=readTests(await readFile(file,'utf8'));
      const scenario=scenarios.find(row=>row.id===id);
      if(target!==vault) throw new Error('Le coffre actif a changé.');
      return roblox.prepareScenario(scope,scenario);
    });
    listen('studio:scenario-capture',async(root,path,place,id)=>{
      const {scope,target,folder}=await studioScope(root,path,place);
      if(typeof id!=='string'||!/^[0-9a-f-]{36}$/.test(id)) throw new Error('Choisis un résultat de scénario.');
      const check=async()=>{
        if((await roblox.snapshot(scope)).scenario?.id!==id||target!==vault) throw new Error('Le résultat du scénario a changé.');
      };
      await check();
      const chosen=await dialog.showOpenDialog(window,{title:'Choisir la capture du scénario',
        properties:['openFile'],filters:[{name:'Capture PNG',extensions:['png']}]});
      if(chosen.canceled) return false;
      const file=chosen.filePaths[0];
      const stat=await lstat(file);
      const message='Choisis une image PNG de 8 Mo maximum.';
      if(!stat.isFile()||stat.size>8_000_000||extname(file).toLowerCase()!=='.png') throw new Error(message);
      const bytes=await readFile(file);
      if(bytes.length<33||bytes.length>8_000_000||bytes.subarray(0,8).toString('hex')!=='89504e470d0a1a0a'||
        bytes.toString('ascii',12,16)!=='IHDR'||bytes.readUInt32BE(16)*bytes.readUInt32BE(20)>25_000_000) throw new Error(message);
      const relative=scenarioCapturePath(folder,id);
      await target.serial(async()=>{
        await check();
        const destination=await target.securePath(relative,true,false);
        await atomicWrite(destination,bytes,async()=>{
          await check();
          await target.securePath(relative,false,false);
        });
      });
      return true;
    });
    listen('studio:help',page=>{
      if(!Object.hasOwn(studioHelp,page)) throw new Error('Page Roblox inconnue.');
      return shell.openExternal(studioHelp[page]);
    });
    listen('assets:scan',async(root,path)=>{
      const {target,project}=await supportedProject(root,path,['Jeux Roblox','Jeux']);
      return scanAssets(target,project);
    });
    listen('assets:save-generated',async(root,path,kind,name,bytes)=>{
      const {target,folder}=await supportedProject(root,path,['Jeux Roblox','Jeux']);
      const asset=generatedAssetTemplate(kind,name,bytes);
      return target.serial(async()=>{
        await supportedProject(root,path,['Jeux Roblox','Jeux']);
        const directory=folder+'/Ressources créées/';
        let relative=directory+asset.name;
        let destination=await target.securePath(relative,true,false);
        const exists=async file=>Boolean(await lstat(file).catch(error=>{if(error.code!=='ENOENT') throw error;}));
        if(await exists(destination)) {
          relative=directory+asset.name.replace(/\.[^.]+$/,match=>'-'+randomUUID().slice(0,8)+match);
          destination=await target.securePath(relative,false,false);
        }
        await atomicWrite(destination,asset.bytes,async()=>{
          await supportedProject(root,path,['Jeux Roblox','Jeux']);
          await target.securePath(relative,false,false);
          if(await exists(destination)) throw new Error('Un fichier a déjà ce nom. Réessaie pour créer un autre exemplaire.');
        });
        return relative;
      });
    });
    const snapshotScope=(root,path)=>supportedProject(root,path,['Jeux Roblox','Jeux']);
    listen('team-share:local',async(root,path)=>{
      const scope=await supportedProject(root,path,projectFolders);
      return {interfaces:shareAddresses(),invitations:teamSharing.list(scope)};
    });
    listen('team-share:invite',async(root,path,values)=>{
      const scope=await supportedProject(root,path,projectFolders);
      return teamSharing.invite(scope,values,()=>vault===scope.target);
    });
    listen('team-share:revoke',async(root,path,id)=>teamSharing.revoke(await supportedProject(root,path,projectFolders),id));
    listen('team-share:join',async()=>{
      const selection=await dialog.showOpenDialog(window,{title:'Ouvrir une invitation Asterelle',properties:['openFile'],filters:[{name:'Invitation JSON',extensions:['json']}]});
      if(selection.canceled) return null;
      const file=selection.filePaths[0],info=await lstat(file);
      if(!info.isFile()||info.size>32_000) throw new Error('Choisis un fichier d’invitation JSON valide.');
      return teamSharing.join(JSON.parse(await readFile(file,'utf8')));
    });
    listen('team-share:remote',(handle,kind,value)=>teamSharing.remote(handle,kind,value));
    listen('engine:open-project',async(root,path,engine,name,files)=>{
      await supportedProject(root,path,['Jeux']);
      if(!['unity','unreal'].includes(engine)) throw new Error('Choisis Unity ou Unreal Engine.');
      const selected=await dialog.showOpenDialog(window,{title:'Choisir la destination du projet de jeu',properties:['openDirectory','createDirectory']});
      if(selected.canceled) return null;
      await supportedProject(root,path,['Jeux']);
      const location=await writeEngineProject(selected.filePaths[0],engine,name,files);
      let executable=await checkedEngineExecutable(engine,settings.gameEditors?.[engine]);
      if(!executable) {
        const label=engine==='unity'?'Unity':'UnrealEditor';
        const chosen=await dialog.showOpenDialog(window,{title:'Choisir '+label+' dans le dossier du moteur installé',properties:['openFile'],
          ...(process.platform==='win32'?{filters:[{name:'Exécutable',extensions:['exe']}]}:{})});
        if(chosen.canceled) {shell.showItemInFolder(location);return {opened:false,path:location};}
        executable=await checkedEngineExecutable(engine,chosen.filePaths[0]);
        if(!executable) {shell.showItemInFolder(location);return {opened:false,path:location};}
        settings.gameEditors={...settings.gameEditors,[engine]:executable};
        await persist();
      }
      try {await launchEngineProject(engine,executable,location);}
      catch {shell.showItemInFolder(location);return {opened:false,path:location};}
      return {opened:true,path:location};
    });
    listen('snapshot:list',async(root,path)=>projectSnapshots.list(await snapshotScope(root,path)));
    listen('snapshot:create',async(root,path,name,kind)=>projectSnapshots.create(await snapshotScope(root,path),name,kind));
    listen('snapshot:compare',async(root,path,id,reference)=>projectSnapshots.compare(await snapshotScope(root,path),id,reference));
    listen('snapshot:text',async(root,path,id,file,reference)=>projectSnapshots.textDiff(await snapshotScope(root,path),id,file,reference));
    listen('snapshot:verify',async(root,path,id)=>projectSnapshots.verify(await snapshotScope(root,path),id));
    listen('snapshot:portable',async(root,path,id)=>projectSnapshots.portable(await snapshotScope(root,path),id));
    listen('snapshot:restore',async(root,path,id,selection)=>projectSnapshots.restore(await snapshotScope(root,path),id,selection));
    listen('snapshot:transfer',async()=>{
      const chosen=await dialog.showOpenDialog(window,{title:'Choisir le dossier du projet décompressé',properties:['openDirectory']});
      return chosen.canceled?null:verifyTransfer(chosen.filePaths[0]);
    });
    listen('release:list',async(root,path)=>{
      const {target,project}=await supportedProject(root,path,['Jeux Roblox','Jeux']);
      return scanAssets(target,project,true);
    });
    listen('release:check-files',async(root,path,files)=>{
      const {target,folder}=await supportedProject(root,path,['Jeux Roblox','Jeux']);
      if(!Array.isArray(files)||files.length>501||files.some(file=>typeof file!=='string'||file.length>500)) {
        throw new Error('Choisis les fichiers de ce projet.');
      }
      const present=[];
      for(const file of new Set(files)) {
        if(!file.startsWith(folder+'/')) continue;
        try {
          const local=await target.securePath(file,false,false);
          if((await lstat(local)).isFile()) present.push(file);
        } catch { /* Un chemin absent ou non autorisé ne peut pas faire partie du build. */ }
      }
      if(target!==vault) throw new Error('Le coffre actif a changé.');
      return present;
    });
    listen('release:read',async(root,path,asset)=>{
      const {target,folder}=await supportedProject(root,path,['Jeux Roblox','Jeux']);
      return releaseBytes(target,folder,asset);
    });
    listen('release:discord-prepare',async(root,path,url,message)=>{
      const {target}=await supportedProject(root,path,['Jeux Roblox','Jeux']);
      if(typeof message!=='string'||!message.trim()||message.length>2000) throw new Error('Écris une annonce de 2 000 caractères maximum.');
      const webhook=await inspectWebhook(url,net.fetch);
      if(target!==vault) throw new Error('Le coffre actif a changé.');
      const id=randomUUID();
      discordPlan={root,path,id,expires:Date.now()+120_000,webhook,message:message.trim()};
      const {name,channel}=webhook;
      return {id,name,channel};
    });
    listen('release:discord-send',async(root,path,id)=>{
      const {target}=await supportedProject(root,path,['Jeux Roblox','Jeux']);
      if(publishingDiscord) throw new Error('Une annonce est déjà en cours d’envoi.');
      const plan=discordPlan;
      if(!plan||plan.root!==root||plan.path!==path||plan.id!==id||Date.now()>plan.expires) {
        throw new Error('Vérifie de nouveau le salon avant de publier.');
      }
      discordPlan=null;
      publishingDiscord=true;
      try {
        const checked=await inspectWebhook(plan.webhook.url.href,net.fetch);
        if(checked.channel!==plan.webhook.channel||target!==vault) throw new Error('Le salon ou le projet a changé. Vérifie la destination avant de publier.');
        return await sendDiscord(checked,plan.message,net.fetch);
      } finally {publishingDiscord=false;}
    });
    listen('release:discord-cancel',id=>{if(discordPlan?.id===id) discordPlan=null;});
    listen('assets:preview',async(root,path,asset)=>{
      const {target,folder}=await supportedProject(root,path,['Jeux Roblox','Jeux']);
      return previewAsset(target,folder,asset);
    });
    listen('assets:blender',async(root,path,asset)=>{
      const {target,folder}=await supportedProject(root,path,['Jeux Roblox','Jeux']);
      if(typeof asset!=='string'||!asset.startsWith(folder+'/')) throw new Error('Choisis un modèle dans le projet actif.');
      blenderArgs(asset);
      let executable=await findBlender(settings.blender);
      if(!executable) {
        const chosen=await dialog.showOpenDialog(window,{title:'Choisir l’application Blender',properties:['openFile'],
          ...(process.platform==='win32'?{filters:[{name:'Exécutable Blender',extensions:['exe']}]}:{})});
        if(chosen.canceled) return false;
        executable=await blenderExecutable(chosen.filePaths[0]);
        if(!executable) throw new Error('Sélectionne l’exécutable de Blender.');
        settings.blender=executable;
        await persist();
      }
      const file=await target.securePath(asset,false,false);
      if(target!==vault||!(await lstat(file)).isFile()) throw new Error('Le fichier du projet n’est plus disponible.');
      await openBlender(executable,file);
      return true;
    });
    listen('assets:open',async link=>{
      if(typeof link!=='string'||link.length>500) throw new Error('Lien de provenance invalide.');
      const url=new URL(link);
      if(url.protocol!=='https:'||url.port||url.username||url.password) throw new Error('Le lien de provenance doit utiliser HTTPS.');
      return shell.openExternal(url.href);
    });
    listen('assets:search',async(root,path,type,query,after)=>{
      await supportedProject(root,path,['Jeux Roblox']);
      if(searchingCreatorStore) throw new Error('Une recherche est déjà en cours.');
      searchingCreatorStore=true;
      try {
        const request=process.env.NODE_USE_ENV_PROXY==='1'?fetch:net.fetch;
        return await searchCreatorStore(type,query,after,request);
      }
      finally {searchingCreatorStore=false;}
    });
    listen('connector:read',id=>{
      if(!['gmail','calendar','drive','notion'].includes(id)) throw new Error('Connecteur inconnu.');
      return readConnector(id,secret(id));
    });
    listen('file:attachment',async()=>{
      const selection = await dialog.showOpenDialog(window,{properties:['openFile'],filters:[{name:'Texte',extensions:['md','txt','csv','json','log','srt']}]});
      if (selection.canceled) return null;
      const file = selection.filePaths[0];
      if (!(await lstat(file)).isFile() || (await lstat(file)).size>120_000) throw new Error('Pièce jointe limitée à 120 Ko de texte.');
      return {name:file.split(/[\\/]/).at(-1),text:await readFile(file,'utf8')};
    });
    listen('file:export',async(kind,name,bytes)=>{
      if (!['webm','md','json','ics','html','png','rbxmx','zip','csv','vtt','glb','wav','epub','docx','ase','pdf','svg'].includes(kind) || !(bytes instanceof Uint8Array) || bytes.byteLength>150_000_000) throw new Error('Export invalide ou trop volumineux.');
      const file = await dialog.showSaveDialog(window,{defaultPath:name,filters:[{name:kind.toUpperCase(),extensions:[kind]}]});
      if (file.canceled) return false;
      const target = file.filePath;
      if (extname(target).toLowerCase()!=='.'+kind) throw new Error('Extension de fichier incorrecte.');
      const relative = resolve(target).toLowerCase();
      if (kind==='md' && (relative.startsWith(vault.root.toLowerCase()+'/') || relative.startsWith(vault.root.toLowerCase()+'\\'))) throw new Error('Choisissez un emplacement hors du coffre pour cet export.');
      await atomicWrite(target,Buffer.from(bytes));
      return true;
    });
    createWindow();
    backups.start();
    void agents.restore();
    try { bindShortcut(settings.shortcut ?? defaultShortcut); } catch { /* réglage affiché comme désactivé */ }
  }).catch(error=>{ console.error(error); app.exit(1); });
  app.on('window-all-closed',()=>app.quit());
  app.on('will-quit',()=>{
    rustSearch.reset();
    rustGraph.reset();
    globalShortcut.unregisterAll();claudeDesk.close();agents.shutdown();roblox.shutdown();teamSharing.shutdown();backups.stop();calendarOAuth.end();
    try {runRecovery.done();} catch (error) {console.error(error.message);}
  });
}

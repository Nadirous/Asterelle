import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdir,mkdtemp,readFile,readdir,rm,writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname,join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { _electron } from 'playwright-core';
import { unzipSync } from 'three/addons/libs/fflate.module.js';

const repo=fileURLToPath(new URL('../',import.meta.url));
const root=await mkdtemp(join(tmpdir(),'asterelle-versions-jeu-'));
const profile=join(root,'Asterelle');
const output=process.env.ASTERELLE_TEST_OUTPUT||root;
const project=join(profile,'Démonstration','Projets','Jeux Roblox','Équinoxe');
const archive=join(root,'Projet Asterelle.zip');
const transfer=join(root,'Transfert');
const code=join(project,'Accueil.luau');
const media=join(project,'Images','carte.png');
const firstCode='return "Première carte"\n';
const secondCode='return "Carte différente"\n';
const firstMedia=Buffer.from([1,4,0,20]);
const secondMedia=Buffer.from([8,5,4,9]);
let desktop;
try {
  await mkdir(join(project,'Images'),{recursive:true});
  await mkdir(transfer,{recursive:true});
  await mkdir(output,{recursive:true});
  await writeFile(join(project,'Équinoxe.md'),'# Équinoxe\n');
  await writeFile(code,firstCode);
  await writeFile(media,firstMedia);
  desktop=await _electron.launch({executablePath:process.env.ELECTRON_BIN||join(repo,'node_modules','electron','dist','electron'),
    args:[repo,'--headless','--ozone-platform=headless','--screen-info={1440x940}','--no-sandbox','--use-gl=angle',
      '--use-angle=swiftshader','--enable-unsafe-swiftshader','--user-data-dir='+profile]});
  await desktop.evaluate(({dialog},files)=>{
    dialog.showSaveDialog=async()=>({canceled:false,filePath:files.archive});
    dialog.showOpenDialog=async()=>({canceled:false,filePaths:[files.transfer]});
  },{archive,transfer});
  const page=await desktop.firstWindow();
  const errors=[];
  page.on('pageerror',error=>errors.push(error.message));
  const buttons=name=>page.getByRole('button',{name,exact:true});
  const main=page.locator('.game-versions');
  const dialog=page.getByRole('dialog',{name:'Enregistrer un point de retour'});
  await buttons('Équinoxe Jeu Roblox').click();
  await buttons('Versions du projet').click();
  async function snapshot(title,kind) {
    await buttons('Enregistrer un point de retour').click();
    await dialog.getByLabel('Nom de la version').fill(title);
    await dialog.getByLabel('Type de version').selectOption(kind);
    await dialog.getByRole('button',{name:'Enregistrer la version'}).click();
    await dialog.waitFor({state:'hidden'});
  }
  await snapshot('Première version', 'test');
  await writeFile(code,secondCode);
  await writeFile(media,secondMedia);
  await writeFile(join(project,'Conserver.txt'),'Contenu ajouté depuis le point.');
  await buttons('Actualiser les différences').click();
  await main.getByText('3 fichiers différents sur 4',{exact:true}).waitFor();
  await buttons('Comparer Accueil.luau').click();
  const diff=page.getByRole('dialog',{name:'Accueil.luau'});
  await diff.locator('pre').first().getByText(/Première carte/).waitFor();
  await diff.locator('pre').last().getByText(/Carte différente/).waitFor();
  await page.keyboard.press('Escape');
  await snapshot('Version publiée', 'published');
  await main.locator('.versions-list').getByRole('button',{name:/Première version/}).click();
  await main.getByLabel('Comparer avec',{exact:true}).selectOption({label:'Version publiée'});
  await main.getByText('3 fichiers différents sur 4',{exact:true}).waitFor();
  await buttons('Vérifier les copies').click();
  await main.getByText('3 fichiers vérifiés. Les empreintes correspondent.',{exact:true}).waitFor();
  await buttons('Exporter le projet en ZIP').click();
  await page.getByText('Archive du projet exportée.').waitFor();
  const entries=unzipSync(await readFile(archive));
  assert.equal(Buffer.from(entries['Projet/Accueil.luau']).toString(),firstCode);
  for(const [name,bytes] of Object.entries(entries)) {
    const file=join(transfer,name);
    await mkdir(dirname(file),{recursive:true});
    await writeFile(file,bytes);
  }
  await buttons('Vérifier un transfert').click();
  let verify=page.getByRole('dialog',{name:'Intégrité du transfert'});
  await verify.getByText('Tous les fichiers attendus correspondent au manifeste.',{exact:true}).waitFor();
  await page.keyboard.press('Escape');
  await rm(join(transfer,'Projet','Images','carte.png'));
  await writeFile(join(transfer,'Projet','Accueil.luau'),secondCode);
  await buttons('Vérifier un transfert').click();
  verify=page.getByRole('dialog',{name:'Intégrité du transfert'});
  await verify.getByText('Images/carte.png · Manquant',{exact:true}).waitFor();
  await verify.getByText('Accueil.luau · Modifié',{exact:true}).waitFor();
  await page.keyboard.press('Escape');
  await main.getByLabel('Comparer avec',{exact:true}).selectOption('current');
  await main.getByLabel('Restaurer Accueil.luau',{exact:true}).check();
  await main.getByLabel('Restaurer Images/carte.png',{exact:true}).check();
  await buttons('Restaurer les fichiers choisis').click();
  const confirmation=page.getByRole('dialog',{name:'Restaurer les fichiers sélectionnés'});
  await confirmation.getByRole('button',{name:'Confirmer la restauration'}).click();
  await confirmation.waitFor({state:'hidden'});
  assert.equal(await readFile(code,'utf8'),firstCode);
  assert.deepEqual(await readFile(media),firstMedia);
  assert.equal(await readFile(join(project,'Conserver.txt'),'utf8'),'Contenu ajouté depuis le point.');
  await main.locator('.versions-list').getByRole('button',{name:/Avant de restaurer Première version/}).waitFor();
  const storage=join(profile,'Versions de projets');
  const folder=(await readdir(storage))[0];
  const hash=createHash('sha256').update(firstMedia).digest('hex');
  await writeFile(join(storage,folder,'fichiers',hash),secondMedia);
  await buttons('Vérifier les copies').click();
  await main.getByText('Copies à vérifier',{exact:true}).waitFor();
  await main.getByText(/Images\/carte.png · L’empreinte de la copie ne correspond plus/).waitFor();
  await page.screenshot({path:join(output,'versions-du-jeu.png'),animations:'disabled'});
  assert.deepEqual(errors,[]);
  console.log('OK versions · code et médias, comparaison, archive et manifeste, rétablissement groupé et détection de corruption.');
} finally {
  await desktop?.close();
  await rm(root,{force:true,recursive:true});
}

import assert from 'node:assert/strict';
import { mkdir,mkdtemp,readFile,rm,writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { _electron } from 'playwright-core';
import { unzipSync } from 'three/addons/libs/fflate.module.js';
import { cleanAsset, freshAssets, writeAssets } from '../src/game-assets.mjs';
import { readRelease } from '../src/game-release.mjs';

const repo=fileURLToPath(new URL('../',import.meta.url));
const root=await mkdtemp(join(tmpdir(),'asterelle-sortie-jeu-'));
const profile=join(root,'Asterelle');
const output=process.env.ASTERELLE_TEST_OUTPUT||root;
const base='Projets/Jeux Roblox/Éclipse';
const project=join(profile,'Démonstration',base);
const zipPath=join(root,'Kit de sortie du jeu.zip');
const mdPath=join(root,'Fiche de disponibilité du jeu.md');
let desktop;
try {
  await mkdir(join(project,'Images'),{recursive:true});
  await mkdir(output,{recursive:true});
  const fixture=Buffer.from('iVBORw0KGgoAAAANSUhEUgAAABAAAAAKCAIAAAAy3EnLAAAAF0lEQVR4nGOUc4tnIAUwkaR6VMOg0QAAiJQA16rIqQQAAAAASUVORK5CYII=', 'base64');
  const build='<html lang="fr"><title>Éclipse</title><p>Une version jouable.</p></html>';
  await writeFile(join(project,'Éclipse.md'),'# Éclipse\n');
  await writeFile(join(project,'Partie.html'),build);
  await writeFile(join(project,'Images','capture.png'),fixture);
  await writeFile(join(project,'Images','icone.png'),fixture);
  const items=[
    cleanAsset({id:'capture',title:'Vue du quai',type:'image',stage:'integrated',path:base+'/Images/capture.png',
      author:'Mina',rights:'Création du projet',source:'https://example.org/capture'}),
    cleanAsset({id:'icon',title:'Icône étoile',type:'image',stage:'integrated',path:base+'/Images/icone.png',
      author:'Sacha',rights:'Création du projet',proof:'https://example.org/accord-icone'}),
  ];
  await writeFile(join(project,'Ressources du jeu.md'),writeAssets('# Ressources du jeu\n',{...freshAssets(),items}));
  desktop=await _electron.launch({executablePath:process.env.ELECTRON_BIN||join(repo,'node_modules','electron','dist','electron'),
    args:[repo,'--headless','--ozone-platform=headless','--screen-info={1440x940}','--no-sandbox','--use-gl=angle',
      '--use-angle=swiftshader','--enable-unsafe-swiftshader','--user-data-dir='+profile]});
  await desktop.evaluate(({dialog},files)=>{dialog.showSaveDialog=async(_window,options)=>({
    canceled:false,filePath:options.defaultPath.endsWith('.zip')?files.zip:files.md,
  });},{zip:zipPath,md:mdPath});
  const page=await desktop.firstWindow();
  const errors=[];
  page.on('pageerror',error=>errors.push(error.message));
  const buttons=name=>page.getByRole('button',{name,exact:true});
  const dialog=page.getByRole('dialog');
  async function enter(launch,fields) {
    await buttons(launch).click();
    for(const [name,value] of Object.entries(fields)) {
      const field=dialog.getByLabel(name,{exact:true});
      const tag=await field.evaluate(element=>element.tagName);
      if(tag==='SELECT') await field.selectOption(value);
      else await field.fill(value);
    }
    await dialog.getByRole('button',{name:'Enregistrer',exact:true}).click();
    await dialog.waitFor({state:'hidden'});
  }
  await buttons('Éclipse Jeu Roblox').click();
  await buttons('Sortie du jeu').click();
  await buttons('Plateformes').click();
  await enter('Ajouter une plateforme',{'Plateforme':'Windows','Commandes ou contrôleur':'Clavier et souris','Résolution visée':'1280 × 720',
    'Format de distribution':'Démo HTML locale','Compatibilité':'yes'});
  await page.getByRole('row').filter({hasText:'Windows'}).getByText('Compatible',{exact:true}).waitFor();
  await buttons('Mises à jour').click();
  await enter('Programmer une mise à jour',{'Version':'Démo 0.1','Date prévue':'2026-12-10','Changements et correctifs':'Correction de la caméra.',
    'Brouillon d’annonce':'La première démo est prête pour les volontaires.'});
  await page.locator('.game-release').getByText('Brouillon d’annonce',{exact:true}).click();
  await page.getByText('La première démo est prête pour les volontaires.').waitFor();
  await buttons('Accessibilité').click();
  await enter('Ajouter un contrôle d’accessibilité',{'Domaine':'subtitles','Besoin à couvrir':'Lire les dialogues sans son.',
    'Essai à effectuer':'Couper le son et suivre le guide.', 'Résultat du contrôle':'todo'});
  await page.getByRole('heading',{name:'Sous-titres',exact:true}).waitFor();
  await buttons('Fiche de sortie').click();
  await enter('Préparer la présentation',{'Titre du jeu':'Éclipse','Description courte':'Un voyage au fil de la lumière.','Nom de la version':'Démo 0.1',
    'Lien vers la version jouable':'https://www.roblox.com/games/314159/Eclipse','Fichier jouable local':base+'/Partie.html',
    'Instructions de prise en main':'Ouvre la démo et choisis la Jetée.','Commandes':'Flèches pour marcher.','Note de version':'Première partie sur la jetée.',
    'Capture pour la miniature':'capture','Description de la miniature':'Le quai sous la lune.','Image pour l’icône':'icon','Description de l’icône':'Une étoile au-dessus de l’eau.'});
  const preview=page.locator('.release-variants');
  await preview.getByRole('img',{name:'Titre à gauche · Le quai sous la lune.'}).waitFor({timeout:15000}).catch(async error=>{
    throw new Error('Aperçu de sortie · '+await preview.textContent(),{cause:error});
  });
  assert.equal(await preview.getByRole('img').count(),3);
  assert.ok((await preview.getByRole('img').first().boundingBox()).width<=200);
  await buttons('Choisir Titre à gauche').click();
  await preview.getByText('Sélectionnée',{exact:true}).waitFor();
  await buttons('Vérifier l’accessibilité de la fiche').click();
  const accessibility=page.getByRole('dialog',{name:'Contrôle d’accessibilité de la fiche'});
  await accessibility.getByText('Un titre principal suivi de sections dans l’ordre.',{exact:true}).waitFor();
  assert.equal(await accessibility.getByText('Renseignée',{exact:true}).count(),2);
  await accessibility.getByText(/pour 1 · Contraste suffisant/).waitFor();
  await page.keyboard.press('Escape');
  await buttons('Exporter la fiche de disponibilité').click();
  await page.getByText('Fiche de disponibilité exportée.').waitFor();
  const md=await readFile(mdPath,'utf8');
  assert.match(md,/Windows · Compatible · Clavier et souris · 1280 × 720 · Démo HTML locale/);
  assert.match(md,/Ouvre la démo et choisis la Jetée/);
  await buttons('Exporter le kit de sortie ZIP').click();
  await page.getByText('Kit de sortie exporté.').waitFor();
  const files=unzipSync(await readFile(zipPath));
  const paths=Object.keys(files);
  for(const name of ['Présentation.md','Miniature.png','Icône.png','Crédits.md','Note de version.md','Version jouable/Partie.html']) assert.ok(paths.includes(name),name);
  assert.equal(Buffer.from(files['Miniature.png']).readUInt32BE(16),1920);
  assert.equal(Buffer.from(files['Miniature.png']).readUInt32BE(20),1080);
  assert.equal(Buffer.from(files['Icône.png']).readUInt32BE(16),512);
  assert.equal(Buffer.from(files['Icône.png']).readUInt32BE(20),512);
  assert.match(Buffer.from(files['Crédits.md']).toString(),/Mina[\s\S]*Sacha[\s\S]*accord-icone/);
  assert.match(Buffer.from(files['Présentation.md']).toString(),/Le quai sous la lune/);
  assert.equal(Buffer.from(files['Version jouable/Partie.html']).toString(),build);
  const record=readRelease(await readFile(join(project,'Sortie du jeu.md'),'utf8'));
  assert.equal(record.kit.mode,'side');
  assert.equal(record.access[0].area,'subtitles');
  assert.equal(record.updates[0].date,'2026-12-10');
  await page.screenshot({path:join(output,'kit-roblox.png'),animations:'disabled'});
  assert.deepEqual(errors,[]);
  console.log('OK sortie · variantes, miniature 1920 × 1080, icône 512 × 512, ZIP jouable, droits, plateformes, accessibilité et calendrier.');
} finally {
  await desktop?.close();
  await rm(root,{force:true,recursive:true});
}

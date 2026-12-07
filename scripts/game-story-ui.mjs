import assert from 'node:assert/strict';
import { mkdir,mkdtemp,readFile,rm,writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { _electron } from 'playwright-core';
import { readStory } from '../src/game-story.mjs';

const repo=fileURLToPath(new URL('../',import.meta.url));
const root=await mkdtemp(join(tmpdir(),'asterelle-recit-jeu-'));
const profile=join(root,'Asterelle');
const output=process.env.ASTERELLE_TEST_OUTPUT||root;
const project=join(profile,'Démonstration','Projets','Jeux Roblox','Les voiles');
const csv=join(root,'Répliques pour le doublage.csv');
let desktop;
try {
  await mkdir(project,{recursive:true});
  await mkdir(output,{recursive:true});
  await writeFile(join(project,'Les voiles.md'),'# Les voiles\n');
  desktop=await _electron.launch({executablePath:process.env.ELECTRON_BIN||join(repo,'node_modules','electron','dist','electron'),
    args:[repo,'--headless','--ozone-platform=headless','--screen-info={1440x940}','--no-sandbox','--use-gl=angle',
      '--use-angle=swiftshader','--enable-unsafe-swiftshader','--user-data-dir='+profile]});
  await desktop.evaluate(({dialog},filePath)=>{dialog.showSaveDialog=async()=>({canceled:false,filePath});},csv);
  const page=await desktop.firstWindow();
  const errors=[];
  page.on('pageerror',error=>errors.push(error.message));
  const buttons=name=>page.getByRole('button',{name,exact:true});
  const story=page.locator('.game-story');
  const dialog=page.getByRole('dialog');
  async function enter(button,fields) {
    await button.click();
    for(const [name,value] of Object.entries(fields)) {
      const field=dialog.getByLabel(name,{exact:true});
      const tag=await field.evaluate(element=>element.tagName);
      if(typeof value==='boolean') await field.setChecked(value);
      else if(tag==='SELECT') await field.selectOption({label:value});
      else await field.fill(value);
    }
    await dialog.getByRole('button',{name:'Enregistrer',exact:true}).click();
    await dialog.waitFor({state:'hidden'});
  }
  await buttons('Les voiles Jeu Roblox').click();
  await buttons('Récit du jeu').click();
  await buttons('Personnages et vocabulaire').click();
  await enter(buttons('Ajouter un personnage'),{'Nom du personnage':'Célia','Rôle dans le récit':'Ouvre les portes du phare.',
    'Évolution prévue':'Elle accepte de transmettre sa carte.', 'Indication de jeu pour la voix':'Calme et précise.'});
  await buttons('Dialogues').click();
  await enter(buttons('Ajouter une scène'),{'Nom de la scène':'Le quai','Personnage':'Célia','Chapitre':'1',
    'Réplique':'Regarde les voiles que la mer emporte. Si tu trouves une lampe cassée, apporte-la au phare.',
    'Contexte pour le doublage':'Chuchoté de nuit.','Pause après la réplique (s)':'2'});
  await enter(buttons('Ajouter une scène'),{'Nom de la scène':'Les archives','Personnage':'Célia','Chapitre':'2','Réplique':'Voici la carte des courants.'});
  await enter(buttons('Ajouter une scène'),{'Nom de la scène':'Le phare','Chapitre':'3','Réplique':'Les voiles rejoignent le port.',
    'Cette scène termine le récit':true});
  await enter(buttons('Ajouter une scène'),{'Nom de la scène':'La cale perdue','Chapitre':'3','Réplique':'Cette porte ne s’ouvre pas.'});
  await story.getByText('Scène sans accès ·').first().waitFor();
  await story.getByText('Branche sans issue ·').first().waitFor();
  const scene=title=>story.locator('.story-scene').filter({has:page.getByRole('heading',{name:title,exact:true})});
  await enter(scene('Le quai').getByRole('button',{name:'Ajouter un choix'}),{'Texte du choix':'Prendre la clé','Scène suivante':'Le quai','Objet obtenu':'Clé du phare'});
  await enter(scene('Le quai').getByRole('button',{name:'Ajouter un choix'}),{'Texte du choix':'Ouvrir les archives','Scène suivante':'Les archives',
    'Objet requis':'Clé du phare','Choix préalable':'Le quai · Prendre la clé','Objectif débloqué':'Retrouver la carte des courants'});
  await enter(scene('Le quai').getByRole('button',{name:'Ajouter un choix'}),{'Texte du choix':'Partir en bateau','Scène suivante':'Le phare',
    'Objectif débloqué':'Rallumer le phare'});
  await enter(scene('Les archives').getByRole('button',{name:'Ajouter un choix'}),{'Texte du choix':'Monter au phare','Scène suivante':'Le phare'});
  await story.getByLabel('Rythme de lecture').selectOption('110');
  await scene('Le quai').getByText(/Chapitre 1 · Célia · 11 s/).waitFor();
  await buttons('Essayer le récit').click();
  assert.equal(await buttons('Ouvrir les archives').isDisabled(),true);
  await buttons('Prendre la clé').click();
  assert.equal(await buttons('Ouvrir les archives').isEnabled(),true);
  await buttons('Ouvrir les archives').click();
  await story.getByRole('heading',{name:'Les archives',exact:true}).waitFor();
  await story.getByText('Retrouver la carte des courants',{exact:true}).waitFor();
  await buttons('Monter au phare').click();
  await story.getByText('Fin du récit',{exact:true}).waitFor();
  await buttons('Recommencer').click();
  await buttons('Partir en bateau').click();
  await story.getByText('Rallumer le phare',{exact:true}).waitFor();
  assert.equal(await story.getByText('Retrouver la carte des courants',{exact:true}).count(),0);
  await buttons('Personnages et vocabulaire').click();
  const people=story.getByRole('heading',{name:'Célia',exact:true}).locator('..');
  await people.getByRole('button',{name:'Les archives',exact:true}).waitFor();
  await enter(buttons('Ajouter un terme'),{'Terme de référence':'Lanterne marine','Définition':'Lampe utilisée sur le quai.','Variantes séparées par des virgules':'lampe cassée'});
  const term=story.getByRole('heading',{name:'Lanterne marine',exact:true}).locator('..');
  await term.getByRole('button',{name:'Le quai',exact:true}).click();
  assert.equal(await scene('Le quai').evaluate(node=>node===document.activeElement),true);
  await buttons('Indices').click();
  await enter(buttons('Ajouter un indice'),{'Nom de l’indice':'La lampe','Première apparition':'Le quai','Révélation du sens':'Les archives',
    'Moment de résolution':'Le phare','Notes sur l’indice':'Le verre porte le code des voiles.'});
  await story.getByText('Le verre porte le code des voiles.').waitFor();
  assert.equal(await story.locator('.release-items li .field-line button').count(),3);
  await buttons('Chronologie').click();
  await enter(buttons('Ajouter un événement'),{'Nom de l’événement':'Allumer la balise','Scène liée':'Le phare','Jour de l’histoire':'3','Heure de l’histoire':'10'});
  await enter(buttons('Ajouter un événement'),{'Nom de l’événement':'Lire la carte','Scène liée':'Les archives','Jour de l’histoire':'2','Heure de l’histoire':'14',
    'Doit arriver après':'Allumer la balise'});
  await story.getByText('Le préalable « Allumer la balise » arrive après l’événement.',{exact:true}).waitFor();
  await buttons('Exporter les répliques').click();
  await page.getByText('Répliques exportées.').waitFor();
  const file=await readFile(csv,'utf8');
  assert.match(file,/"ID de scène"/);
  assert.match(file,/Chuchoté de nuit/);
  assert.match(file,/Calme et précise/);
  const saved=readStory(await readFile(join(project,'Récit du jeu.md'),'utf8'));
  assert.ok(file.includes(saved.scenes[0].id));
  assert.equal(saved.scenes[0].choices.length,3);
  assert.equal(saved.scenes[1].speaker,saved.characters[0].id);
  await page.screenshot({path:join(output,'recit-du-jeu.png'),animations:'disabled'});
  assert.deepEqual(errors,[]);
  console.log('OK récit · branches, états, objectifs, chronologie, personnages, vocabulaire, indices, rythme et export doublage.');
} finally {
  await desktop?.close();
  await rm(root,{force:true,recursive:true});
}

import assert from 'node:assert/strict';
import { mkdir,mkdtemp,readFile,rm,writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { _electron } from 'playwright-core';
import { readProgression } from '../src/game-progression.mjs';

const repo=fileURLToPath(new URL('../',import.meta.url));
const root=await mkdtemp(join(tmpdir(),'asterelle-progression-jeu-'));
const profile=join(root,'Asterelle');
const output=process.env.ASTERELLE_TEST_OUTPUT||root;
const project=join(profile,'Démonstration','Projets','Jeux Roblox','Les glaciers');
let desktop;
try {
  await mkdir(project,{recursive:true});
  await mkdir(output,{recursive:true});
  await writeFile(join(project,'Les glaciers.md'),'# Les glaciers\n');
  desktop=await _electron.launch({executablePath:process.env.ELECTRON_BIN||join(repo,'node_modules','electron','dist','electron'),
    args:[repo,'--headless','--ozone-platform=headless','--screen-info={1440x940}','--no-sandbox','--use-gl=angle',
      '--use-angle=swiftshader','--enable-unsafe-swiftshader','--user-data-dir='+profile]});
  const page=await desktop.firstWindow();
  const errors=[];
  page.on('pageerror',error=>errors.push(error.message));
  const buttons=name=>page.getByRole('button',{name,exact:true});
  const studio=page.locator('.game-progression');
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
  await buttons('Les glaciers Jeu Roblox').click();
  await buttons('Progression du jeu').click();
  await enter('Ajouter un palier',{'Niveau ou palier':'Initiation','Expérience cumulée':'100','Récompense':'Pioche'});
  await enter('Ajouter un palier',{'Niveau ou palier':'Alpiniste','Expérience cumulée':'280','Récompense':'Pioche'});
  await studio.getByText('280 XP cumulés · 180 XP depuis le palier précédent',{exact:true}).waitFor();
  await studio.getByText('Même récompense que le palier précédent.',{exact:true}).waitFor();
  assert.equal(await studio.getByRole('img',{name:'Alpiniste · 280 XP'}).count(),1);
  await buttons('Ressources').click();
  await enter('Ajouter une ressource',{'Zone':'Grotte','Ressource':'Cristaux','Chance par essai (%)':'100','Quantité par apparition':'2'});
  await enter('Ajouter une ressource',{'Zone':'Sommet','Ressource':'Fleurs','Chance par essai (%)':'25','Quantité par apparition':'1'});
  const simulation=studio.locator('.progression-simulation');
  const results=studio.locator('.progression-results');
  await simulation.getByLabel('Zone à simuler').selectOption({label:'Grotte'});
  await simulation.getByLabel('Nombre d’essais').fill('12');
  await results.getByText('Attendu 24 · Obtenu 24',{exact:true}).waitFor();
  assert.equal(await results.getByText('Fleurs',{exact:true}).count(),0);
  await simulation.getByLabel('Zone à simuler').selectOption({label:'Sommet'});
  await results.getByText('Fleurs',{exact:true}).waitFor();
  await buttons('Objectifs et défis').click();
  await enter('Ajouter un objectif',{'Objectif annexe':'Rallumer le camp','Système qui le déclenche':'Interaction du joueur',
    'Événement déclencheur':'Ouvrir le coffre','Récompense prévue':'Carte du sommet'});
  await enter('Ajouter un défi',{'Défi':'Collectionneur','Variable vérifiée':'coins','Condition':'min','Seuil à vérifier':'20'});
  await results.getByText('Non atteint',{exact:true}).waitFor();
  await simulation.getByLabel('Ressources',{exact:true}).fill('24');
  await results.getByText('Réussi',{exact:true}).waitFor();
  await simulation.getByLabel('Déclencheur à essayer').selectOption({label:'Ouvrir le coffre'});
  await results.getByText('Objectifs déclenchés · Rallumer le camp',{exact:true}).waitFor();
  await buttons('Parcours').click();
  await enter('Ajouter un repère',{'Parcours ou scène':'Grotte','Étape du parcours':'3','Obstacle ou passage':'Pente de glace',
    'Besoin du joueur':'practice','Aide ou pause prévue':'Apprendre à utiliser la corde.'});
  await enter('Ajouter un repère',{'Parcours ou scène':'Grotte','Étape du parcours':'5','Obstacle ou passage':'Palier sûr',
    'Besoin du joueur':'rest','Aide ou pause prévue':'Reposer le personnage.'});
  await studio.getByText('Grotte · Étape 5 · Pause ou récupération',{exact:true}).waitFor();
  await enter('Ajouter une amélioration',{'Amélioration':'Pioches légères','Ressources nécessaires':'120','Ressources gagnées par minute':'12'});
  await enter('Ajouter une amélioration',{'Amélioration':'Sac compact','Ressources nécessaires':'40','Ressources gagnées par minute':'10'});
  await studio.getByText('10 min estimées',{exact:true}).waitFor();
  await studio.getByText('4 min estimées',{exact:true}).waitFor();
  await buttons('Bonus et variantes').click();
  await enter('Ajouter un contenu bonus',{'Contenu bonus':'Pioche givrée','Variante déverrouillée':'Turquoise','Variable vérifiée':'level',
    'Condition':'min','Seuil de déverrouillage':'3'});
  await enter('Ajouter un mode',{'Nom du mode':'Exploration','Scène utilisée':'Grotte','Temps disponible (s)':'300','Vies au départ':'5',
    'Ressources obtenues (%)':'100'});
  await enter('Ajouter un mode',{'Nom du mode':'Survie','Scène utilisée':'Grotte','Temps disponible (s)':'30','Vies au départ':'1',
    'Ressources obtenues (%)':'50','Règle particulière':'Une vie et une sortie à atteindre rapidement.'});
  await simulation.getByLabel('Niveau',{exact:true}).fill('3');
  await simulation.getByLabel('Temps (s)',{exact:true}).fill('45');
  await results.getByText('Bonus accessibles · Pioche givrée (Turquoise)',{exact:true}).waitFor();
  await results.getByText('Grotte · Temps dépassé · 12 ressources · 1 vie',{exact:true}).waitFor();
  await results.getByText('Grotte · Dans le temps · 24 ressources · 5 vies',{exact:true}).waitFor();
  const data=readProgression(await readFile(join(project,'Progression du jeu.md'),'utf8'));
  assert.equal(data.resources[0].probability,100);
  assert.equal(data.modes[0].scene,data.modes[1].scene);
  await page.screenshot({path:join(output,'progression-du-jeu.png'),animations:'disabled'});
  assert.deepEqual(errors,[]);
  console.log('OK progression · paliers, ressources, objectifs, défis, obstacles, améliorations, répétitions, bonus et modes.');
} finally {
  await desktop?.close();
  await rm(root,{force:true,recursive:true});
}

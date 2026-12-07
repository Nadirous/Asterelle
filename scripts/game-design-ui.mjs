import assert from 'node:assert/strict';
import { mkdir,mkdtemp,readFile,rm,writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { _electron } from 'playwright-core';
import { readDesign } from '../src/game-design.mjs';

const repo=fileURLToPath(new URL('../',import.meta.url));
const root=await mkdtemp(join(tmpdir(),'asterelle-conception-jeu-'));
const profile=join(root,'Asterelle');
const output=process.env.ASTERELLE_TEST_OUTPUT||root;
const project=join(profile,'Démonstration','Projets','Jeux Roblox','Météores');
let desktop;
try {
  await mkdir(project,{recursive:true});
  await mkdir(output,{recursive:true});
  await writeFile(join(project,'Météores.md'),'# Météores\n');
  desktop=await _electron.launch({executablePath:process.env.ELECTRON_BIN||join(repo,'node_modules','electron','dist','electron'),
    args:[repo,'--headless','--ozone-platform=headless','--screen-info={1440x940}','--no-sandbox','--use-gl=angle',
      '--use-angle=swiftshader','--enable-unsafe-swiftshader','--user-data-dir='+profile]});
  const page=await desktop.firstWindow();
  const errors=[];
  page.on('pageerror',error=>errors.push(error.message));
  const buttons=name=>page.getByRole('button',{name,exact:true});
  const studio=page.locator('.game-design');
  const dialog=page.getByRole('dialog');
  async function enter(launch,fields) {
    await studio.getByRole('button',{name:launch,exact:true}).first().click();
    for(const [name,value] of Object.entries(fields)) {
      const field=dialog.getByLabel(name,{exact:true});
      const tag=await field.evaluate(element=>element.tagName);
      if(tag==='SELECT') await field.selectOption(value);
      else await field.fill(value);
    }
    await dialog.getByRole('button',{name:'Enregistrer',exact:true}).click();
    await dialog.waitFor({state:'hidden'});
  }
  await buttons('Météores Jeu Roblox').click();
  await buttons('Conception du jeu').click();
  await enter('Ajouter un concept',{'Nom du concept':'Pluie d’étoiles','Promesse du jeu':'Retrouver les étoiles avant leur disparition',
    'Public visé':'Joueurs débutants','Mécanique centrale':'Orienter un miroir','Contraintes du concept':'Une place de 10 minutes',
    'Durée estimée (jours)':'4','Compétences nécessaires':'Luau','Matériel nécessaire':'PC'});
  await enter('Ajouter un concept',{'Nom du concept':'Course céleste','Promesse du jeu':'Conduire des vaisseaux en équipe',
    'Public visé':'Joueurs avancés','Mécanique centrale':'Piloter un vaisseau','Contraintes du concept':'Plusieurs pilotes',
    'Durée estimée (jours)':'12','Compétences nécessaires':'Luau, Animation','Matériel nécessaire':'PC, Manette'});
  await enter('Régler les ressources disponibles',{'Temps disponible (jours)':'7','Compétences disponibles':'Luau','Matériel disponible':'PC'});
  const compare=page.getByRole('heading',{name:'Concepts et contraintes disponibles'}).locator('..');
  assert.match(await compare.locator('ol > li').first().textContent(),/Pluie d’étoiles/);
  await compare.getByText('12 j · 5 jours au-delà du temps disponible · Compétences à trouver · Animation · Matériel à trouver · Manette').waitFor();
  await enter('Adapter la description',{'Public':'Enfants curieux','Description adaptée':'Joue avec la lumière et guide les étoiles.'});
  await page.getByText('Joue avec la lumière et guide les étoiles.').waitFor();
  await buttons('Boucle et motivations').click();
  await enter('Ajouter une action',{'Action du joueur':'Observer la carte','Ce que l’action apporte':'Repérer le prochain miroir'});
  await enter('Ajouter une action',{'Action du joueur':'Tourner un miroir','Ce que l’action apporte':'Allumer un rayon et ouvrir un chemin'});
  await buttons('Monter Tourner un miroir').click();
  await page.getByText('Puis retour à Tourner un miroir').waitFor();
  await enter('Relier une motivation',{'Motivation':'mastery','Système de jeu':'Miroirs réglables','Effet attendu pour le joueur':'Passer aux énigmes plus complexes'});
  await page.getByText('Miroirs réglables').waitFor();
  await buttons('Références et hypothèses').click();
  await enter('Ajouter une référence',{'Nom de la référence':'Carnet de lumière','Auteur ou origine':'Atelier personnel',
    'Lien source':'https://example.org/carnet','Ce qui inspire le jeu':'Reprendre le contraste entre rayon et décor'});
  await page.getByText('Reprendre le contraste entre rayon et décor').waitFor();
  await enter('Ajouter une hypothèse',{'Intention à tester':'Le premier miroir est trouvé rapidement',
    'Résultat qui confirmerait l’intention':'Quatre joueurs sur cinq en moins d’une minute','Méthode d’observation':'Chronométrer les premières parties'});
  await enter('Modifier Le premier miroir est trouvé rapidement',{'Résultat':'yes','Résultat observé':'Quatre joueurs sur cinq en 54 secondes.'});
  await studio.getByText('Confirmée',{exact:true}).waitFor();
  await buttons('Limites et tutoriel').click();
  await enter('Fixer une limite',{'Type de contenu':'Niveaux','Limite pour cette version':'3','Quantité prévue':'5'});
  await page.getByText('Dépassement de 2').waitFor();
  await enter('Ajouter une étape',{'Étape du tutoriel':'Relier deux miroirs','Mécanique découverte':'Chaîne de lumière','Consigne affichée au joueur':'Oriente le deuxième miroir'});
  await enter('Ajouter une étape',{'Étape du tutoriel':'Faire pivoter un miroir','Mécanique découverte':'Rotation','Consigne affichée au joueur':'Fais glisser la poignée'});
  await buttons('Monter Faire pivoter un miroir').click();
  await page.getByRole('heading',{name:'Tutoriel progressif'}).locator('..').locator('li').first().getByRole('heading',{name:'Faire pivoter un miroir'}).waitFor();
  await enter('Noter une décision',{'Changement décidé':'La partie se déroule au crépuscule','Date de décision':'2026-12-06',
    'Raison du changement':'Le rayon est plus facile à suivre','Choix précédent':'Carte en plein jour'});
  await page.getByText('2026-12-06',{exact:true}).waitFor();
  const saved=readDesign(await readFile(join(project,'Conception du jeu.md'),'utf8'));
  assert.equal(saved.concepts.length,2);
  assert.equal(saved.loop[0].title,'Tourner un miroir');
  assert.equal(saved.tutorial[0].mechanic,'Rotation');
  assert.equal(saved.hypotheses[0].status,'yes');
  assert.equal(saved.promises[0].audience,'Enfants curieux');
  await page.screenshot({path:join(output,'conception-jeu.png'),animations:'disabled'});
  assert.deepEqual(errors,[]);
  console.log('OK conception · concepts, comparaison, promesses, boucle, motivations, références, hypothèses, limites, tutoriel et décisions.');
} finally {
  await desktop?.close();
  await rm(root,{force:true,recursive:true});
}

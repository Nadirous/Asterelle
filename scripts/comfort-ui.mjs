import assert from 'node:assert/strict';
import { mkdir,mkdtemp,readFile,rm,writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { _electron } from 'playwright-core';

const repo=fileURLToPath(new URL('../',import.meta.url));
const root=await mkdtemp(join(tmpdir(),'asterelle-confort-'));
const profile=join(root,'Asterelle');
const vault=join(profile,'Démonstration');
const filename=join(vault,'Journal de test.md');
const original='# Journal de test\n\nUne entrée dans le coffre.\n';
const start=()=>_electron.launch({executablePath:process.env.ELECTRON_BIN||join(repo,'node_modules','electron','dist','electron'),
  args:[repo,'--headless','--ozone-platform=headless','--screen-info={1440x940}','--no-sandbox','--use-gl=angle',
    '--use-angle=swiftshader','--enable-unsafe-swiftshader','--user-data-dir='+profile]});
let app;
try {
  await mkdir(vault,{recursive:true});
  await writeFile(filename,original);
  app=await start();
  let page=await app.firstWindow();
  const button=(name,area=page)=>area.getByRole('button',{name,exact:true});
  const modal=()=>page.getByRole('dialog',{name:'Personnaliser Asterelle'});
  const close=()=>page.keyboard.press('Escape');
  const menu=()=>page.getByRole('navigation',{name:'Espaces',exact:true});
  async function preferences(tab) {
    await button('Réglages').click();
    await button('Personnaliser Asterelle').click();
    await button(tab,modal().getByRole('navigation')).click();
    return modal();
  }
  async function showNote() {
    await page.getByRole('heading',{name:'Mon atelier',exact:true}).waitFor();
    await page.keyboard.press('Control+k');
    const search=page.getByRole('dialog',{name:'Rechercher'});
    await search.getByRole('combobox').fill('Journal de test');
    await search.getByRole('option').filter({hasText:'Journal de test'}).first().click();
  }
  await showNote();
  let pref=await preferences('Lecture');
  await pref.getByLabel('Garder mes notes en brouillon jusqu’à enregistrement').check();
  await close();
  await button('Modifier').click();
  await page.getByRole('textbox',{name:'Texte Markdown'}).fill(original+'Une amélioration enregistrée d’abord en brouillon.\n');
  await page.locator('#status-message').getByText('Brouillon conservé dans Asterelle').waitFor();
  await page.waitForTimeout(650);
  assert.equal(await readFile(filename,'utf8'),original);
  await app.close();
  app=await start();
  page=await app.firstWindow();
  await showNote();
  await page.getByText('Une amélioration enregistrée d’abord en brouillon.').waitFor();
  assert.equal(await readFile(filename,'utf8'),original);
  await button('Enregistrer dans le coffre').click();
  await page.locator('#status-message').getByText('Enregistré',{exact:true}).waitFor();
  assert.match(await readFile(filename,'utf8'),/amélioration enregistrée/);
  pref=await preferences('Confort');
  await pref.getByLabel('Confirmation visuelle après enregistrement').uncheck();
  await pref.getByLabel('Confirmer la suppression des rendez-vous').check();
  await pref.getByLabel('Son bref pour les alertes').check();
  await pref.getByLabel('Signal des alertes').selectOption('clear');
  await close();
  await button('Modifier').click();
  const editor=page.getByRole('textbox',{name:'Texte Markdown'});
  await editor.fill((await editor.inputValue())+'Confirmation désactivée.\n');
  await editor.press('Control+s');
  await page.waitForFunction(()=>document.querySelector('#status-message').textContent==='');
  assert.match(await readFile(filename,'utf8'),/Confirmation désactivée/);
  await page.evaluate(()=>{
    const oscillator=AudioContext.prototype.createOscillator;
    window.testAlertFrequencies=[];
    AudioContext.prototype.createOscillator=function() {
      const node=oscillator.call(this);
      const start=node.start.bind(node);
      node.start=(...args)=>{window.testAlertFrequencies.push(node.frequency.value);return start(...args);};
      return node;
    };
  });
  async function badNote() {
    await page.getByRole('button',{name:'Nouvelle note',exact:true}).filter({visible:true}).first().click();
    const newNote=page.getByRole('dialog',{name:'Nouvelle note'});
    await newNote.getByLabel('Nom ou chemin du fichier').fill('.nom-invalide');
    await newNote.getByRole('button',{name:'Créer la note',exact:true}).click();
    await page.getByText('Nom ou chemin de note invalide.',{exact:true}).waitFor();
    await close();
  }
  await badNote();
  await page.waitForFunction(()=>window.testAlertFrequencies.length===1);
  assert.deepEqual(await page.evaluate(()=>window.testAlertFrequencies),[660]);
  pref=await preferences('Confort');
  const within=await page.evaluate(()=>{
    const now=new Date();
    const value=(delta)=>new Date(now.getTime()+delta*60_000).toLocaleTimeString('en-GB',{hour:'2-digit',minute:'2-digit',hour12:false});
    return [value(-15),value(15)];
  });
  await pref.getByLabel('Début',{exact:true}).fill(within[0]);
  await pref.getByLabel('Fin',{exact:true}).fill(within[1]);
  await close();
  await badNote();
  await page.waitForTimeout(300);
  assert.deepEqual(await page.evaluate(()=>window.testAlertFrequencies),[660]);
  await button('Agenda',menu()).click();
  await page.getByLabel('Rendez-vous',{exact:true}).fill('Tester la maquette');
  await button('Ajouter').click();
  await page.getByText('Tester la maquette',{exact:true}).waitFor();
  await button('Supprimer le rendez-vous').click();
  const confirmation=page.getByRole('dialog',{name:'Supprimer le rendez-vous'});
  const agenda=page.locator('.agenda-surface');
  await confirmation.getByRole('button',{name:'Annuler',exact:true}).click();
  await agenda.getByText('Tester la maquette',{exact:true}).waitFor();
  await button('Supprimer le rendez-vous').click();
  await button('Supprimer le rendez-vous',confirmation).click();
  await confirmation.waitFor({state:'hidden'});
  assert.equal(await agenda.getByText('Tester la maquette',{exact:true}).count(),0);
  console.log('OK confort · brouillon manuel préservé et enregistré, confirmation d’enregistrement, son, silence et confirmation de suppression.');
} finally {
  await app?.close();
  await rm(root,{force:true,recursive:true});
}

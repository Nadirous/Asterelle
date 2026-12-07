import runtime from './level-runtime.mjs?raw';
import { escapeHtml } from './model.mjs';

export async function windowsGameZip(title,records,activeId) {
  const {zipSync}=await import('three/addons/libs/fflate.module.js');
  const encode=text=>new TextEncoder().encode(text);
  const launcher='@echo off\r\nstart "" "%~dp0Jeu.html"\r\n';
  const guide=[title,'',
    '1. Clique droit sur le ZIP et choisis Extraire tout.',
    '2. Dans le dossier extrait, double-clique sur Lancer le jeu.cmd. Tu peux aussi ouvrir Jeu.html.',
    '3. Le jeu s’ouvre dans le navigateur de Windows. Le fichier contient les niveaux, les commandes et les ressources du jeu.',
    '',
    'Pour partager le jeu, envoie le ZIP complet. Les points de retour et les réglages se conservent dans le navigateur lorsque celui-ci autorise le stockage des fichiers locaux.',
  ].join('\r\n');
  return zipSync({'Jeu.html':encode(webGame(title,records,activeId)),
    'Lancer le jeu.cmd':encode(launcher),'Guide de jeu.txt':encode('\ufeff'+guide)},{level:5});
}

export function webGame(title,records,activeId) {
  const snapshot=JSON.stringify(records).replaceAll('<','\\u003c');
  const current=Math.max(0,records.findIndex(record=>record.level.id===activeId));
  return '<!doctype html><html lang="fr"><head><meta charset="utf-8">'+
    '<meta name="viewport" content="width=device-width, initial-scale=1"><title>'+escapeHtml(title)+'</title>'+
    '<style>html{color-scheme:dark;font:16px/1.5 system-ui;background:#171523;color:#fff4e8}'+
    'body{margin:0 auto;padding:20px;max-width:660px}h1{font:500 2.4em Georgia;margin:.4em 0;overflow-wrap:anywhere}'+
    'canvas{display:block;width:100%;height:auto;max-height:660px;object-fit:contain;background:#222337;image-rendering:pixelated;margin-block:12px;outline-offset:4px}'+
    'button,select{font:inherit;color:inherit;padding:.45em .7em;border:1px solid #776475;border-radius:6px;background:#28213a}'+
    '.directions,#inventory{display:flex;flex-wrap:wrap;gap:6px}p{margin:.45em 0}'+
    '.game-custom-font :is(#help,#hud,#status,#hint,#score,#interaction,#inventory button){font-family:var(--game-font,monospace);font-size:var(--game-size);letter-spacing:var(--game-spacing)}'+
    '#inventory{margin:.7em 0}#inventory [aria-pressed=true]{border-color:#ffdc9b;background:#4b365f}'+
    '#minimap{width:min(185px,100%);height:auto;margin:.5em 0;border-radius:6px}'+
    '#controls{margin-top:1em}#bindings{display:grid;grid-template-columns:repeat(auto-fit,minmax(125px,1fr));gap:8px}'+
    '#bindings label{display:grid}#bindings input,#bindings select{width:100%;box-sizing:border-box;font:inherit}'+
    '[hidden]{display:none!important}</style></head>'+
    '<body><main><h1>'+escapeHtml(title)+'</h1><label>Niveau <select id="level"></select></label>'+
    '<canvas id="map" tabindex="0" role="application" aria-label="Niveau jouable" aria-describedby="help"></canvas>'+
    '<p id="help">Utilise les flèches ou les boutons. Ramasse les cristaux et rejoins la sortie.</p>'+
    '<p id="hud" hidden></p><canvas id="minimap" role="img" aria-label="Minicarte du parcours" hidden></canvas>'+
    '<p id="status" role="status"></p><p id="hint" role="status" hidden></p><p id="score" hidden></p><div class="directions" aria-label="Déplacements">'+
    '<button data-way="up">Haut</button><button data-way="left">Gauche</button><button data-way="down">Bas</button><button data-way="right">Droite</button>'+
    '<button id="restart">Recommencer</button><button id="checkpoint">Revenir au repère</button><button id="pause">Mettre en pause</button>'+
    '<button id="resume" hidden>Reprendre la partie</button><button id="interact" hidden>Interagir</button><button id="jump" hidden>Sauter</button></div>'+
    '<p id="interaction" hidden></p><div id="inventory" role="group" aria-label="Sac du personnage" hidden></div>'+
    '<details id="controls"><summary>Touches et manette</summary><form><div id="bindings"></div>'+
    '<p><button>Enregistrer les commandes</button> <button type="button" id="reset-bindings">Touches d’origine</button></p>'+
    '<p id="bindings-status" role="status"></p></form></details></main>'+
    '<script type="application/json" id="data">'+snapshot+'</script><script type="module">\n'+runtime+
    `
const records=JSON.parse(document.querySelector('#data').textContent);
const menu=document.querySelector('#level'),canvas=document.querySelector('#map'),status=document.querySelector('#status');
const hint=document.querySelector('#hint');
const minimap=document.querySelector('#minimap'),hud=document.querySelector('#hud'),score=document.querySelector('#score'),pause=document.querySelector('#pause');
const interaction=document.querySelector('#interaction'),interactionButton=document.querySelector('#interact'),inventory=document.querySelector('#inventory');
const jumpButton=document.querySelector('#jump');
records.forEach((record,index)=>menu.add(new Option(record.title,String(index))));
const levels=indexLevels(records);
const checkpointKey='asterelle:jeu:'+JSON.stringify([...levels.keys()].sort());
const resume=document.querySelector('#resume');
const controls=document.querySelector('#controls'),bindingForm=controls.querySelector('form');
const bindingsKey=checkpointKey+':commandes';
const defaults={up:['ArrowUp',12],left:['ArrowLeft',14],down:['ArrowDown',13],right:['ArrowRight',15]};
const labels={up:'Haut',left:'Gauche',down:'Bas',right:'Droite'};
const pressedKeys=Object.keys(defaults);
const normalized=key=>key?.length===1?key.toLowerCase():key;
const validBindings=value=>value&&pressedKeys.every(key=>/^(?:[a-z0-9]|ArrowUp|ArrowDown|ArrowLeft|ArrowRight)$/.test(value[key]?.[0])&&Number.isInteger(value[key]?.[1])&&value[key][1]>=0&&value[key][1]<=31)&&
  new Set(pressedKeys.map(key=>value[key][0])).size===4&&new Set(pressedKeys.map(key=>value[key][1])).size===4;
let bindings=defaults,journey,startAt=${current},last=performance.now(),selectedSlot=-1,device='keyboard';
try {
  const saved=JSON.parse(localStorage.getItem(bindingsKey));
  if(validBindings(saved)) bindings=saved;
} catch{}
function fillBindings(){
  const fields=document.querySelector('#bindings');
  fields.replaceChildren();
  for(const key of pressedKeys){
    const keyboard=document.createElement('label');
    keyboard.textContent=labels[key]+' au clavier';
    const input=document.createElement('input');
    input.name=key+'-key';input.value=bindings[key][0];input.maxLength=10;input.autocomplete='off';
    input.addEventListener('keydown',event=>{
      if(event.key==='Tab'||event.key==='Escape') return;
      event.preventDefault();
      const value=normalized(event.key);
      if(/^(?:[a-z0-9]|ArrowUp|ArrowDown|ArrowLeft|ArrowRight)$/.test(value)) input.value=value;
    });
    keyboard.append(input);
    const controller=document.createElement('label');
    controller.textContent=labels[key]+' à la manette';
    const menu=document.createElement('select');menu.name=key+'-pad';
    for(let i=0;i<32;i++) menu.add(new Option('Bouton '+i,String(i)));
    menu.value=String(bindings[key][1]);controller.append(menu);
    fields.append(keyboard,controller);
  }
}
bindingForm.addEventListener('submit',event=>{
  event.preventDefault();
  const fields=new FormData(bindingForm);
  const next=Object.fromEntries(pressedKeys.map(key=>[key,[normalized(fields.get(key+'-key').trim()),Number(fields.get(key+'-pad'))]]));
  const feedback=document.querySelector('#bindings-status');
  if(!validBindings(next)){feedback.textContent='Choisis une commande différente par direction.';return;}
  bindings=next;
  try {localStorage.setItem(bindingsKey,JSON.stringify(next));} catch{}
  feedback.textContent='Commandes enregistrées.';
});
document.querySelector('#reset-bindings').addEventListener('click',()=>{
  bindings=defaults;fillBindings();
  try {localStorage.removeItem(bindingsKey);} catch{}
});
fillBindings();
function savedJourney(){
  try{return restoreCheckpoint(levels,JSON.parse(localStorage.getItem(checkpointKey)));}
  catch{return null;}
}
function paint(){
  const record=journey?.record||records[startAt];
  const level=record.level,run=journey?.run;
  applyLevelFont(document.querySelector('main'),level.font);
  menu.value=String(records.indexOf(record));
  drawLevel(canvas,level,{run});
  drawHUD(hud,level,run);
  drawMinimap(minimap,level,run);
  drawScore(score,level,run);
  drawInventory(inventory,run,selectedSlot);
  const prompt=interactionPrompt(level,run,device);
  interaction.textContent=prompt;
  interaction.hidden=interactionButton.hidden=!prompt;
  jumpButton.hidden=!level.jump;
  jumpButton.disabled=!run||run.paused||run.won||run.expired;
  pause.textContent=run?.paused?'Reprendre':'Mettre en pause';
  pause.disabled=!run||run.won||run.expired;
  status.textContent=run?record.title+' · '+runStatus(level,run):'Ce niveau demande un point de départ praticable.';
  if(hint.textContent!==(run?.hint||'')) hint.textContent=run?.hint||'';
  hint.hidden=!run?.hint;
}
function open(index){
  startAt=index;
  selectedSlot=-1;
  last=performance.now();
  const record=records[index],level=record.level;
  const start=level.layers.objects.findIndex((tile,index)=>tile==='spawn'&&!blocked(level,index));
  journey=beginJourney(levels,record,start);
  paint();
}
function move(direction){
  tick();
  if(advanceJourney(journey,direction)){
    const checkpoint=saveCheckpoint(journey);
    if(checkpoint) try{
      localStorage.setItem(checkpointKey,JSON.stringify(checkpoint));
      resume.hidden=false;
    }catch{journey.run.reason='Repère activé · le navigateur n’a pas enregistré la partie.';}
  }
  paint();
}
function back(){tick();if(journey)returnRun(journey.record.level,journey.run);paint();}
function interact(nextDevice) {
  tick();
  device=nextDevice;
  if(journey) interactAt(journey.record.level,journey.run);
  paint();
}
interactionButton.addEventListener('click',event=>interact(event.pointerType==='touch'?'touch':'keyboard'));
function jump(){
  tick();
  if(journey&&jumpAt(journey.record.level,journey.run)) paint();
}
jumpButton.addEventListener('click',jump);
inventory.addEventListener('click',event=>{
  const button=event.target.closest('[data-inventory-slot]');
  if(!button||!journey||journey.run.paused) return;
  const slot=Number(button.dataset.inventorySlot);
  if(selectedSlot<0) selectedSlot=slot;
  else {if(selectedSlot!==slot) moveInventory(journey.run,selectedSlot,slot); selectedSlot=-1;}
  paint();
  inventory.querySelector('[data-inventory-slot="'+slot+'"]')?.focus({preventScroll:true});
});
function tick(){
  const now=performance.now(),delta=now-last;
  last=now;
  if(!journey) return;
  const {record,run}=journey,expired=run.expired;
  const {index,hint:oldHint}=run;
  tickRun(record.level,run,delta);
  if(!expired&&run.expired||index!==run.index||oldHint!==run.hint) paint();
  else {
    drawHUD(hud,record.level,run);
    if((record.level.sprites?.sheet||record.level.jump||record.level.platforms?.length||record.level.effects||record.level.people?.actors.length)&&!run.paused) drawLevel(canvas,record.level,{run});
  }
}
setInterval(tick,50);
pause.addEventListener('click',()=>{if(journey){tick();journey.run.paused=!journey.run.paused;paint();}});
menu.addEventListener('change',()=>open(Number(menu.value)));
document.querySelector('#restart').addEventListener('click',()=>open(startAt));
document.querySelector('#checkpoint').addEventListener('click',back);
resume.addEventListener('click',()=>{
  const saved=savedJourney();
  if(saved){journey=saved;last=performance.now();paint();canvas.focus({preventScroll:true});}
  else resume.hidden=true;
});
document.querySelectorAll('[data-way]').forEach(button=>button.addEventListener('click',event=>{
  device=event.pointerType==='touch'?'touch':'keyboard';
  move(button.dataset.way);
}));
window.addEventListener('keydown',event=>{
  if(event.target===menu||controls.contains(event.target)||event.ctrlKey||event.metaKey||event.altKey) return;
  const key=normalized(event.key);
  if(key===' '&&journey?.record.level.jump&&event.target===canvas) {
    event.preventDefault();
    if(!event.repeat) jump();
    return;
  }
  if(key==='e'&&journey&&interactionPrompt(journey.record.level,journey.run,'keyboard')) {
    event.preventDefault();
    if(!event.repeat) interact('keyboard');
    return;
  }
  const direction=pressedKeys.find(candidate=>bindings[candidate][0]===key);
  if(direction){event.preventDefault();device='keyboard';move(direction);}
  else if(event.key.toLowerCase()==='r') back();
});
let previousPad=null,repeatAt=0,previousInteract=false,previousJump=false;
setInterval(()=>{
  if(controls.open||document.hidden) return;
  let pad;
  try {pad=[...(navigator.getGamepads?.()||[])].find(Boolean);} catch {return;}
  const action=!!pad?.buttons[3]?.pressed&&journey&&!!interactionPrompt(journey.record.level,journey.run,'pad');
  if(action&&!previousInteract) interact('pad');
  previousInteract=action;
  const jumping=!!(journey?.record.level.jump&&pad?.buttons[2]?.pressed);
  if(jumping&&!previousJump) jump();
  previousJump=jumping;
  const direction=!action&&pad&&pressedKeys.find(key=>pad.buttons[bindings[key][1]]?.pressed);
  const now=performance.now();
  if(direction&&(direction!==previousPad||now>=repeatAt)){device='pad';move(direction);repeatAt=now+160;}
  previousPad=direction;
},45);
open(startAt);
resume.hidden=!savedJourney();
</script></body></html>`;
}

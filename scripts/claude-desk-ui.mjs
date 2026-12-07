import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { mkdtemp,mkdir,readFile,rm,writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join,resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { _electron } from 'playwright-core';

const bin=process.env.ASTERELLE_CLAUDE_BIN;
if(!bin) throw new Error('Définis ASTERELLE_CLAUDE_BIN sur le client officiel Claude Code.');
const repo=fileURLToPath(new URL('../',import.meta.url));
const root=await mkdtemp(join(tmpdir(),'asterelle-pilotage-'));
const profile=join(root,'Asterelle');
const project=join(root,'Atelier des lucioles');
const output=resolve(process.env.ASTERELLE_TEST_OUTPUT||join(root,'captures'));
const refused=join(project,'Refus.md');
const accepted=join(project,'Journal.md');
const prompts={refuse:'Crée un brouillon d’observations.',allow:'Ajoute une note sur les lucioles.',
  follow:'Qu’est-ce qu’on pourrait observer la prochaine fois ?',delegate:'Fais relire la note par deux sous-agents.',
  wait:'Reste en attente.',resume:'On reprend après la pause.'};
const followUps=[];
let sequence=0;
let delegated=false;
let waiting;
const reachedPause=new Promise(resolve=>{waiting=resolve;});
const api=createServer(async(request,response)=>{
  if(request.method!=='POST'||!request.url.startsWith('/v1/messages')) {response.writeHead(404).end();return;}
  if(request.url.includes('count_tokens')) {
    request.resume();response.writeHead(200,{'Content-Type':'application/json'}).end('{"input_tokens":100}');return;
  }
  let input='';
  for await(const part of request) input+=part;
  const body=JSON.parse(input);
  const messages=body.messages||[];
  const content=messages.findLast(message=>message.role==='user')?.content;
  const text=typeof content==='string'?content:(content||[]).filter(block=>block.type==='text').map(block=>block.text).join('\n');
  const last=Object.entries(prompts).filter(([,prompt])=>text.includes(prompt))
    .sort(([,a],[,b])=>text.lastIndexOf(b)-text.lastIndexOf(a))[0]?.[0];
  const defaultReply='J’ai terminé la vérification du dossier.';
  let blocks=[{type:'text',text:defaultReply}];
  if(['refuse','allow'].includes(last)) {
    blocks=[{type:'tool_use',id:'toolu_asterelle_'+(++sequence),name:'Write',input:{
      file_path:last==='refuse'?refused:accepted,content:'# Observations\n\nLes lucioles arrivent au crépuscule.\n',
    }}];
  } else if(last==='follow'||last==='resume') {
    followUps.push(messages.filter(message=>message.role==='assistant').length);
    blocks=[{type:'text',text:last==='follow'?'Note l’heure, la météo et le nombre de lucioles observées.':'Je suis de nouveau prêt à avancer.'}];
  } else if(last==='delegate'&&!delegated) {
    delegated=true;
    const agent=(body.tools||[]).find(tool=>['Agent','Task'].includes(tool.name));
    assert.ok(agent,'Le client doit exposer l’outil de sous-agent.');
    blocks=['Relecture du carnet','Suggestions d’observation'].map((description,index)=>({type:'tool_use',
      id:'toolu_asterelle_agent_'+index,name:agent.name,input:{description,subagent_type:'general-purpose',
        prompt:'Mission de test locale. Réponds avec une suggestion de relecture en une phrase.'}}));
  } else if(last==='wait') {
    response.writeHead(200,{'Content-Type':'text/event-stream'}).write('event: ping\ndata: {"type":"ping"}\n\n');
    waiting();
    return;
  }
  const reason=blocks[0].type==='tool_use'?'tool_use':'end_turn';
  const base={id:'msg_asterelle_'+(++sequence),type:'message',role:'assistant',content:[],model:body.model,
    stop_reason:null,stop_sequence:null,usage:{input_tokens:100,output_tokens:1}};
  if(!body.stream) {
    response.writeHead(200,{'Content-Type':'application/json'}).end(JSON.stringify({...base,content:blocks,stop_reason:reason}));return;
  }
  response.writeHead(200,{'Content-Type':'text/event-stream','Cache-Control':'no-cache','request-id':'req_'+sequence});
  const event=(type,fields)=>response.write('event: '+type+'\ndata: '+JSON.stringify({type,...fields})+'\n\n');
  event('message_start',{message:base});
  blocks.forEach((block,index)=>{
    const tool=block.type==='tool_use';
    event('content_block_start',{index,content_block:tool?{...block,input:{}}:{type:'text',text:''}});
    event('content_block_delta',{index,delta:tool?{type:'input_json_delta',partial_json:JSON.stringify(block.input)}:{type:'text_delta',text:block.text}});
    event('content_block_stop',{index});
  });
  event('message_delta',{delta:{stop_reason:reason,stop_sequence:null},usage:{output_tokens:12}});
  event('message_stop',{});
  response.end();
});

let desktop;
try {
  await Promise.all([mkdir(project,{recursive:true}),mkdir(output,{recursive:true})]);
  for(const [kind,title,body] of [
    ['Dessin','Carnet des lucioles','Une illustration à terminer.\n\n- [x] Choisir les couleurs\n- [ ] Dessiner le décor'],
    ['Jeux','Le jardin de minuit','- [x] Tracer le chemin\n- [ ] Placer les cristaux'],
    ['Jeux Roblox','L’île des lucioles','- [ ] Écrire un premier script Luau'],
    ['Révisions','La nuit des étoiles','- [ ] Préparer trois cartes de révision'],
  ]) {
    const example=join(profile,'Démonstration','Projets',kind,title);
    await mkdir(example,{recursive:true});
    await writeFile(join(example,title+'.md'),'# '+title+'\n\n'+body+'\n');
  }
  await new Promise(resolve=>api.listen(0,'127.0.0.1',resolve));
  const env={...process.env,CLAUDE_CONFIG_DIR:join(root,'Claude'),ANTHROPIC_AUTH_TOKEN:'ASTERELLE_TEST_LOCAL_ONLY',
    ANTHROPIC_BASE_URL:'http://127.0.0.1:'+api.address().port,CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC:'1',
    DISABLE_TELEMETRY:'1',DISABLE_ERROR_REPORTING:'1',DISABLE_AUTOUPDATER:'1'};
  delete env.ANTHROPIC_API_KEY;
  desktop=await _electron.launch({executablePath:process.env.ELECTRON_BIN||join(repo,'node_modules','electron','dist','electron'),
    args:[process.env.ASTERELLE_TEST_APP||repo,'--headless','--ozone-platform=headless','--screen-info={1440x940}','--no-sandbox','--use-gl=angle','--use-angle=swiftshader','--enable-unsafe-swiftshader','--user-data-dir='+profile],env});
  await desktop.evaluate(({dialog},folder)=>{dialog.showOpenDialog=async()=>({canceled:false,filePaths:[folder]});},project);
  const page=await desktop.firstWindow();
  const errors=[];
  page.on('pageerror',error=>errors.push(error.message));
  const button=(name,root=page)=>root.getByRole('button',{name,exact:true});
  const header=name=>button(name,page.getByRole('navigation',{name:'Espaces'}));
  await page.getByRole('heading',{name:'Mon atelier',exact:true}).waitFor();
  await page.getByRole('button',{name:'Carnet des lucioles Dessin'}).waitFor();
  assert.equal(await page.locator('html').getAttribute('data-appearance'),'day');
  assert.ok(await page.locator('.workshop-art').evaluate(async element=>{
    const url=getComputedStyle(element).backgroundImage.match(/url\("?([^"\)]+)"?\)/)?.[1];
    const image=new Image();image.src=url;
    await image.decode();return image.naturalWidth>800;
  }));
  await page.screenshot({path:join(output,'Asterelle-Atelier-clair.png'),animations:'disabled'});
  const desk=page.locator('.claude-desk');
  await button('L’île des lucioles Jeu Roblox').click();
  await button('Préparer une mission Claude Code').click();
  await page.locator('#content-view').getByText(/ton propre compte Claude Code/).waitFor();
  const projectScope=page.getByLabel('Projet',{exact:true});
  assert.match(await projectScope.inputValue(),/Jeux Roblox\/L’île des lucioles/);
  assert.equal(await page.locator('#cowork-mission-preset').inputValue(),'roblox');
  await page.getByLabel('Objectif',{exact:true}).fill('Prépare le script d’une plateforme mobile.');
  await button('Préparer dans Claude Code').click();
  await button('Utiliser le dossier du projet',desk).click();
  await desk.getByText('L’île des lucioles',{exact:true}).waitFor();
  await desk.getByText('Compte Claude Code connecté.',{exact:true}).waitFor();
  assert.match(await desk.getByLabel('Ta consigne').inputValue(),/scripts Luau/);
  assert.equal(await desk.getByLabel('Mode',{exact:true}).inputValue(),'eco');
  assert.equal(await desk.getByLabel('Budget estimé (USD)').inputValue(),'0.25');
  assert.equal(await desk.getByLabel('Autoriser les sous-agents').isChecked(),false);
  assert.ok(await page.locator('#content-view').evaluate(view=>view.scrollWidth<=view.clientWidth));
  await page.screenshot({path:join(output,'Asterelle-Claude-Roblox.png'),animations:'disabled'});
  await button('Changer de dossier',desk).click();
  await desk.getByText('Atelier des lucioles',{exact:true}).waitFor();
  await desk.getByLabel('Autoriser les sous-agents').check();
  const prompt=desk.getByLabel('Ta consigne');
  const send=async text=>{await prompt.fill(text);await button('Envoyer',desk).click();};
  const ready=()=>desk.getByText('Prêt',{exact:true}).waitFor();
  await send(prompts.refuse);
  await desk.getByText('Write',{exact:true}).waitFor();
  assert.match(await desk.locator('pre').textContent(),/Refus\.md/);
  await assert.rejects(readFile(refused),{code:'ENOENT'});
  await button('Refuser',desk).click();
  await ready();
  await assert.rejects(readFile(refused),{code:'ENOENT'});
  await send(prompts.allow);
  await desk.getByText('Write',{exact:true}).waitFor();
  await button('Autoriser une fois',desk).click();
  await ready();
  assert.match(await readFile(accepted,'utf8'),/Les lucioles arrivent au crépuscule/);
  await page.locator('.cowork-avatar').first().waitFor();
  const session=await page.getByLabel('Session Claude Code',{exact:true}).inputValue();
  assert.match(session,/^[a-f0-9-]{36}$/);
  await send(prompts.follow);
  await desk.getByText('Note l’heure, la météo et le nombre de lucioles observées.',{exact:true}).waitFor();
  await ready();
  assert.ok(followUps[0]>=2);
  assert.equal(await page.getByLabel('Session Claude Code',{exact:true}).inputValue(),session);
  await send(prompts.delegate);
  await page.waitForFunction(()=>document.querySelectorAll('.cowork-avatar').length>=3||document.querySelector('.claude-permission'));
  for(let i=0;i<2;i++) {
    const permission=desk.locator('.claude-permission').first();
    if(await permission.isVisible()) {
      assert.match(await permission.locator('strong').textContent(),/^(?:Agent|Task)$/);
      await button('Autoriser une fois',permission).click();
    }
  }
  await ready();
  assert.equal(await page.locator('.cowork-avatar').count(),3);
  await page.screenshot({path:join(output,'Asterelle-Pilotage-Claude-Code.png'),animations:'disabled'});
  await send(prompts.wait);
  await Promise.race([reachedPause,new Promise((_,reject)=>setTimeout(()=>reject(new Error('Claude Code n’a pas reçu le tour à interrompre.')),12_000).unref())]);
  await button('Interrompre',desk).click();
  await ready();
  await send(prompts.resume);
  await desk.getByText('Je suis de nouveau prêt à avancer.',{exact:true}).waitFor();
  await ready();
  await page.reload({waitUntil:'domcontentloaded'});
  await header('Coworking').click();
  await desk.getByText('Je suis de nouveau prêt à avancer.',{exact:true}).waitFor();
  await button('Fermer la session',desk).click();
  assert.equal(await desk.locator('.claude-message').count(),0);
  await page.locator('.top-settings').click();
  await page.getByLabel('Apparence').selectOption('night');
  await page.reload({waitUntil:'domcontentloaded'});
  assert.equal(await page.locator('html').getAttribute('data-appearance'),'night');
  assert.deepEqual(errors,[]);
  console.log('OK Client officiel et API locale de test. Autorisations sur disque, deux sous-agents visibles, interruption et reprise.');
} finally {
  await desktop?.close().catch(()=>{});
  api.closeAllConnections();
  await new Promise(resolve=>api.close(resolve));
  await rm(root,{recursive:true,force:true});
}

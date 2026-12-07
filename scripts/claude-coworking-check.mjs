import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { spawn } from 'node:child_process';
import fs from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { AgentMonitor } from '../desktop/agent-monitor.mjs';

const cli=process.env.ASTERELLE_CLAUDE_BIN;
if(!cli) throw new Error('Définissez ASTERELLE_CLAUDE_BIN sur le binaire Claude Code officiel.');
const directory=await fs.mkdtemp(join(tmpdir(),'asterelle-cli-'));
const project=join(directory,'Projet de vérification');
const plugin=new AgentMonitor(join(directory,'Profil Asterelle'),()=>{});
const messages=[];
const agentsSeen=new Set();
let counter=0;
let delegated=false;
const readers=new Set();
const api=createServer(async(request,response)=>{
  try {
    let source='';
    for await(const part of request) source+=part;
    if(!request.url.startsWith('/v1/messages') || request.method!=='POST') {
      response.writeHead(404,{'Content-Type':'application/json'}).end('{"error":{"type":"not_found_error","message":"Route de test inconnue"}}');
      return;
    }
    const body=JSON.parse(source);
    if(request.url.includes('count_tokens')) {
      response.writeHead(200,{'Content-Type':'application/json'}).end('{"input_tokens":100}');
      return;
    }
    const id='msg_asterelle_'+(++counter);
    const tools=(body.tools||[]).map(tool=>tool.name);
    const dialog=Array.isArray(body.messages)?body.messages:[];
    const printed=JSON.stringify(dialog);
    const marker=printed.includes('ASTERELLE_SUB_A')?'A':printed.includes('ASTERELLE_SUB_B')?'B':'';
    const isSubagent=marker && !printed.includes('ASTERELLE_ROOT');
    if(isSubagent) agentsSeen.add(marker);
    const agentTool=tools.includes('Agent')?'Agent':tools.includes('Task')?'Task':'';
    let blocks=[];
    if(!delegated && !isSubagent && agentTool) {
      delegated=true;
      blocks=['A','B'].map((suffix,index)=>({type:'tool_use',id:'toolu_asterelle_'+suffix,name:agentTool,input:{
        description:index?'Relire la fixture locale':'Lire la fixture locale',
        prompt:'ASTERELLE_SUB_'+suffix+' — Lis le fichier local '+join(project,'Fixture.txt')+' puis réponds par une phrase.',
        subagent_type:'general-purpose',
      }}));
    } else if(isSubagent && !readers.has(marker) && tools.includes('Read')) {
      readers.add(marker);
      blocks=[{type:'tool_use',id:'toolu_read_local_'+marker,name:'Read',input:{file_path:join(project,'Fixture.txt')}}];
    } else blocks=[{type:'text',text:isSubagent?'Lecture terminée.':'Les deux lectures de vérification sont terminées.'}];
    messages.push({tools,blocks:blocks.map(block=>block.name||block.type),subagent:isSubagent?marker:''});
    const reason=blocks.some(block=>block.type==='tool_use')?'tool_use':'end_turn';
    const base={id,type:'message',role:'assistant',model:body.model,content:[],stop_reason:null,stop_sequence:null,
      usage:{input_tokens:100,output_tokens:1,cache_creation_input_tokens:0,cache_read_input_tokens:0}};
    if(!body.stream) {
      response.writeHead(200,{'Content-Type':'application/json'}).end(JSON.stringify({...base,content:blocks,stop_reason:reason}));
      return;
    }
    response.writeHead(200,{'Content-Type':'text/event-stream','Cache-Control':'no-cache','request-id':'req_'+id});
    const event=(type,payload)=>response.write('event: '+type+'\ndata: '+JSON.stringify({type,...payload})+'\n\n');
    event('message_start',{message:base});
    blocks.forEach((block,index)=>{
      event('content_block_start',{index,content_block:block.type==='tool_use'?{...block,input:{}}:{type:'text',text:''}});
      event('content_block_delta',{index,delta:block.type==='tool_use'?{type:'input_json_delta',partial_json:JSON.stringify(block.input)}:{type:'text_delta',text:block.text}});
      event('content_block_stop',{index});
    });
    event('message_delta',{delta:{stop_reason:reason,stop_sequence:null},usage:{output_tokens:8}});
    event('message_stop',{});
    response.end();
  } catch {
    response.writeHead(500).end();
  }
});

try {
  await fs.mkdir(project,{recursive:true});
  await fs.writeFile(join(project,'Fixture.txt'),'Corpus local de vérification Asterelle.\n');
  await new Promise((ok,fail)=>{api.once('error',fail);api.listen(0,'127.0.0.1',ok);});
  const result=await plugin.connect();
  assert.equal(result.state,'listening');
  const env={...process.env,
    CLAUDE_CONFIG_DIR:join(directory,'Claude'),
    ANTHROPIC_BASE_URL:'http://127.0.0.1:'+api.address().port,
    ANTHROPIC_AUTH_TOKEN:'ASTERELLE_MOCK_LOCAL_ONLY',
    CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC:'1',DISABLE_TELEMETRY:'1',DISABLE_ERROR_REPORTING:'1',DISABLE_AUTOUPDATER:'1',
  };
  delete env.ANTHROPIC_API_KEY;
  delete env.CLAUDECODE;
  const args=['--plugin-dir',plugin.plugin,'-p','--output-format','stream-json','--verbose','--no-session-persistence',
    '--model','claude-sonnet-4-6','--allowedTools','Agent','Read','--','ASTERELLE_ROOT — Demande fictive de lecture locale.'];
  const runner=spawn(cli,args,{cwd:project,env,stdio:['ignore','pipe','pipe']});
  let stdout='',stderr='';
  runner.stdout.on('data',data=>{stdout+=data;});
  runner.stderr.on('data',data=>{stderr+=data;});
  const timer=setTimeout(()=>runner.kill(),44_000);
  const code=await new Promise((ok,fail)=>{runner.on('exit',ok);runner.on('error',fail);});
  clearTimeout(timer);
  const snapshot=plugin.snapshot();
  const sessions=snapshot.sessions.map(session=>({project:session.project,agents:session.agents.map(({id,name,phase})=>({id,name,phase})),events:session.events.map(event=>event.detail)}));
  console.log(JSON.stringify({cliExit:code,apiRequests:messages.length,subagentsWithFixture:[...agentsSeen],sessions},null,2));
  if(code!==0 || !snapshot.sessions.some(session=>session.agents.filter(agent=>agent.kind==='subagent'&&agent.phase==='done').length===2)) {
    console.error('Réponse CLI',stdout.slice(-4200),'stderr',stderr.slice(-1700));
    console.error('Scénario API',messages.slice(0,20).map(item=>[item.subagent,item.blocks]));
  }
  assert.equal(code,0);
  const observed=snapshot.sessions.find(session=>session.agents.filter(agent=>agent.kind==='subagent'&&agent.phase==='done').length===2);
  assert.ok(observed);
  assert.match(observed.projectId,/^[a-f0-9]{64}$/);
  for(const agent of observed.agents.filter(agent=>agent.kind==='subagent')) {
    assert.ok(agent.tools.includes('read'));
    assert.ok(agent.timeline.some(change=>change.phase==='working'));
    assert.equal(agent.timeline.at(-1).phase,'done');
  }
  assert.doesNotMatch(JSON.stringify(snapshot.sessions),/Fixture\.txt|ASTERELLE_SUB/);
  console.log('Claude Code a lancé et terminé deux sous-agents, avec remontée des outils à Asterelle. Les réponses du modèle ont été servies en boucle locale.');
} finally {
  plugin.shutdown();
  api.closeAllConnections();
  await new Promise(ok=>api.close(ok));
  await fs.rm(directory,{recursive:true,force:true});
}

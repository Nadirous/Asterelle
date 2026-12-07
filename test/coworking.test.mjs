import test from 'node:test';
import assert from 'node:assert/strict';
import {AgentActivity,monitoredEvents,sanitizeAgentEvent} from '../desktop/agent-state.mjs';
import {observerHooks} from '../desktop/agent-monitor.mjs';
import {durationLabel,groupAgentEvents,observedPeriods} from '../src/cowork-insights.mjs';

const send=(activity,event,fields={})=>activity.accept({
  session_id:'session-atelier',cwd:'C:\\Users\\Exemple\\Atelier',hook_event_name:event,...fields,
},Date.now());

test('Coworking : chaque sous-agent et ses outils sont suivis séparément',()=>{
  const activity=new AgentActivity();
  send(activity,'SessionStart');
  send(activity,'SubagentStart',{agent_id:'a1',agent_type:'Explore'});
  send(activity,'SubagentStart',{agent_id:'a2',agent_type:'Tests'});
  send(activity,'PreToolUse',{agent_id:'a1',tool_name:'Grep',tool_use_id:'grep-1'});
  send(activity,'PreToolUse',{agent_id:'a1',tool_name:'Read',tool_use_id:'read-1'});
  send(activity,'PermissionRequest',{agent_id:'a2',tool_name:'Bash'});
  send(activity,'PostToolUse',{agent_id:'a1',tool_name:'Grep',tool_use_id:'grep-1'});
  const [session]=activity.snapshot();
  assert.equal(session.project,'Atelier');
  assert.deepEqual(session.agents.map(({name,phase,detail})=>[name,phase,detail]),[
    ['Claude','ready','Session ouverte'],['Explore','tool','Lecture de fichier'],['Tests','permission','Commande terminal'],
  ]);
  send(activity,'SubagentStop',{agent_id:'a1'});
  send(activity,'PostToolUse',{agent_id:'a1',tool_name:'Read',tool_use_id:'read-1'});
  assert.equal(activity.snapshot()[0].agents[1].phase,'done');
  send(activity,'Stop');
  assert.equal(activity.snapshot()[0].agents[2].phase,'permission');
  send(activity,'SessionEnd');
  assert.deepEqual(activity.snapshot()[0].agents.map(agent=>agent.phase),['ended','done','ended']);
});

test('Coworking : reprise d’une session et isolation entre projets',()=>{
  const activity=new AgentActivity();
  send(activity,'UserPromptSubmit');
  send(activity,'SubagentStart',{agent_id:'reused'});
  send(activity,'SubagentStart',{session_id:'autre-projet',agent_id:'reused',cwd:'/temp/Autre'});
  send(activity,'SessionEnd');
  assert.equal(send(activity,'PreToolUse',{agent_id:'reused',tool_name:'Edit'}),false);
  send(activity,'SessionStart');
  send(activity,'UserPromptSubmit');
  const snapshots=activity.snapshot();
  assert.equal(snapshots.find(s=>s.id==='autre-projet').agents[1].phase,'working');
  assert.equal(snapshots.find(s=>s.id==='session-atelier').agents[0].phase,'working');
});

test('Coworking : prompt, entrée outil, commande et chemin complet sont écartés',()=>{
  const input={session_id:'session-atelier',hook_event_name:'PreToolUse',cwd:'/secret/Atelier',
    tool_name:'Bash',tool_input:{command:'contenu très privé'},prompt:'message confidentiel',transcript_path:'/secret/log'};
  const event=sanitizeAgentEvent(input);
  assert.equal(event.project,'Atelier');
  assert.equal(event.action,'Commande terminal');
  assert.equal(event.toolGroup,'terminal');
  assert.doesNotMatch(JSON.stringify(event),/outil très privé|contenu très privé|confidentiel|transcript|\/secret/);
  assert.equal(sanitizeAgentEvent({session_id:'x',hook_event_name:'SubagentStart'}),null);
  assert.equal(sanitizeAgentEvent(null),null);
});

test('Les catégories du journal distinguent lecture, modification, web et outils inconnus',()=>{
  const activity=new AgentActivity();
  send(activity,'SessionStart');
  send(activity,'PreToolUse',{tool_name:'Read',tool_use_id:'read'});
  send(activity,'PostToolUse',{tool_name:'Read',tool_use_id:'read'});
  send(activity,'PermissionRequest',{tool_name:'Edit'});
  send(activity,'PreToolUse',{tool_name:'WebSearch'});
  send(activity,'PreToolUse',{tool_name:'mcp__private__unknown'});
  assert.deepEqual(activity.snapshot()[0].events.map(event=>event.toolGroup),['other','web','write','read','read','']);
  assert.doesNotMatch(JSON.stringify(activity.snapshot()),/mcp__private__unknown/);
});

test('Coworking : un plugin local sans permission ni configuration globale',()=>{
  const hook=observerHooks(54321,'test-identifiant');
  assert.deepEqual(Object.keys(hook.hooks),monitoredEvents);
  for(const entry of Object.values(hook.hooks)) {
    assert.equal(entry[0].hooks[0].url,'http://127.0.0.1:54321/claude-code/events');
    assert.equal(entry[0].hooks[0].headers.Authorization,'Bearer test-identifiant');
    assert.equal(entry[0].hooks[0].type,'http');
  }
  assert.doesNotMatch(JSON.stringify(hook),/allow|decision|permissionBehavior|continue/);
});

test('La frise conserve les vrais changements d’état et mesure les périodes jusqu’à la clôture',()=>{
  const activity=new AgentActivity();
  const signal=(event,second,fields={})=>activity.accept({
    session_id:'jardin',cwd:'/projets/Jardin',hook_event_name:event,...fields,
  },second*1000);
  signal('SessionStart',0);
  signal('SubagentStart',1,{agent_id:'a',agent_type:'Tests'});
  signal('PreToolUse',3,{agent_id:'a',tool_name:'Read',tool_use_id:'read'});
  signal('PreToolUse',4,{agent_id:'a',tool_name:'Grep',tool_use_id:'grep'});
  signal('PermissionRequest',6,{agent_id:'a',tool_name:'Edit'});
  signal('PostToolUse',9,{agent_id:'a',tool_name:'Read',tool_use_id:'read'});
  signal('SubagentStop',12,{agent_id:'a'});
  signal('SessionEnd',15);
  const agent=activity.snapshot()[0].agents[1];
  assert.deepEqual(agent.timeline.map(event=>[event.phase,event.at]),[
    ['ready',1000],['working',1000],['tool',3000],['permission',6000],['tool',9000],['done',12000],
  ]);
  assert.deepEqual(observedPeriods(agent).map(period=>period.value),[8000,3000,3000]);
  assert.deepEqual(agent.tools,['read']);
  signal('SessionStart',80);
  assert.equal(observedPeriods(activity.snapshot()[0].agents[1])[2].value,3000);
  assert.equal(durationLabel(183000),'3 min 03 s');
});

test('Les événements répétés gardent les outils, agents et états distincts',()=>{
  const base={agentId:'a',kind:'PreToolUse',phase:'tool',detail:'Lecture de fichier',toolGroup:'read'};
  const events=[{...base,at:4000},{...base,at:3000},{...base,agentId:'b',at:2000},
    {...base,kind:'PostToolUseFailure',phase:'error',at:1000}];
  const groups=groupAgentEvents(events);
  assert.deepEqual(groups.map(event=>[event.agentId,event.count,event.firstAt]),[['a',2,3000],['b',1,2000],['a',1,1000]]);
  assert.equal(events[0].count,undefined);

  const activity=new AgentActivity();
  send(activity,'SessionStart');
  send(activity,'PreToolUse',{tool_name:'Write'});
  for(let i=0;i<110;i++) send(activity,'PreToolUse',{tool_name:'Read'});
  const [session]=activity.snapshot();
  assert.equal(session.events.some(event=>event.toolGroup==='write'),false);
  assert.deepEqual(session.eventGroups.map(event=>[event.toolGroup,event.count]),[['read',110],['write',1],['',1]]);
});

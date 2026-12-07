const eventNames = new Set([
  'SessionStart','SessionEnd','UserPromptSubmit','Stop','StopFailure',
  'SubagentStart','SubagentStop','PreToolUse','PostToolUse','PostToolUseFailure','PermissionRequest',
]);
export const monitoredEvents = Object.freeze([...eventNames]);
const toolNames = new Map([
  ['Read','Lecture de fichier'],['Glob','Repérage des fichiers'],['Grep','Recherche dans le projet'],
  ['Edit','Modification de fichier'],['Write','Écriture de fichier'],['MultiEdit','Modifications de fichiers'],
  ['NotebookEdit','Modification de carnet'],['Bash','Commande terminal'],['PowerShell','Commande terminal'],
  ['Agent','Délégation à un sous-agent'],['Task','Délégation à un sous-agent'],
  ['WebFetch','Consultation web'],['WebSearch','Recherche web'],['AskUserQuestion','Question à l’utilisateur'],
  ['TaskCreate','Création d’une tâche'],['TaskUpdate','Mise à jour d’une tâche'],
  ['TodoWrite','Mise à jour des tâches'],['Skill','Utilisation d’une compétence'],
  ['EnterPlanMode','Préparation du plan'],['ExitPlanMode','Présentation du plan'],
  ['SendMessage','Message à un agent'],['TeamCreate','Création d’une équipe'],
]);
const toolKinds=new Set(['PreToolUse','PostToolUse','PostToolUseFailure','PermissionRequest']);
const toolGroups=new Map([
  ['Read','read'],['Glob','read'],['Grep','read'],
  ['Edit','write'],['Write','write'],['MultiEdit','write'],['NotebookEdit','write'],
  ['Bash','terminal'],['PowerShell','terminal'],['WebFetch','web'],['WebSearch','web'],
]);
const shortId = value => typeof value === 'string' && /^[a-zA-Z0-9._:-]{1,128}$/.test(value) ? value : '';
const shortLabel = (value, limit=64) => typeof value === 'string' ?
  value.replace(/[\p{Cc}\p{Cf}]/gu,'').trim().slice(0,limit) : '';
const projectName = cwd => shortLabel(typeof cwd==='string' ? cwd.split(/[\\/]/).filter(Boolean).at(-1) : '') || 'Projet Claude Code';
const rootId = '@session';
const activePhases = new Set(['working','tool','permission']);
export const phaseLabels = Object.freeze({
  ready:'Disponible',working:'Travaille',tool:'Outil en cours',permission:'Autorisation attendue',
  done:'Terminé',error:'Incident signalé',ended:'Session fermée',
});
const maxSessions = 16;
const maxAgents = 97;
const maxEvents = 96;
const maxTransitions = 128;

export function sameAgentEvent(left,right) {
  return left.agentId===right.agentId&&left.kind===right.kind&&left.detail===right.detail&&
    left.phase===right.phase&&left.toolGroup===right.toolGroup;
}

export function sanitizeAgentEvent(input) {
  if (!input || !eventNames.has(input.hook_event_name)) return null;
  const sessionId=shortId(input.session_id);
  const event=input.hook_event_name;
  const agentId=shortId(input.agent_id);
  if (!sessionId || ((event==='SubagentStart'||event==='SubagentStop') && !agentId)) return null;
  const rawTool=typeof input.tool_name==='string' ? input.tool_name : '';
  return {
    sessionId, agentId, event,
    project:projectName(input.cwd), agentType:shortLabel(input.agent_type),
    action:toolNames.get(rawTool) || (rawTool.startsWith('mcp__') ? 'Outil MCP' : 'Outil'),
    toolGroup:toolKinds.has(event)?toolGroups.get(rawTool)||'other':'',
    call:shortId(input.tool_use_id),
  };
}

function newAgent(id,name,kind,slot,at) {
  const phase='ready',detail='En attente d’activité';
  return {id,name,kind,slot,phase,detail,at,calls:new Map(),phaseAt:at,durations:{},
    timeline:[{phase,detail,at}],tools:new Set()};
}

function durationsAt(agent,at) {
  const elapsed=Math.max(0,at-agent.phaseAt);
  return {...agent.durations,[agent.phase]:(agent.durations[agent.phase]||0)+elapsed};
}

export class AgentActivity {
  constructor() {
    this.sessions=new Map();
    this.sequence=0;
  }

  accept(input,at=Date.now(),projectId='') {
    const event=sanitizeAgentEvent(input);
    if (!event) return false;
    const {sessionId,agentId,event:kind,project,agentType,action,toolGroup,call}=event;
    let session=this.sessions.get(sessionId);
    if (!session) {
      if (this.sessions.size>=maxSessions) {
        const old=[...this.sessions.values()].sort((a,b)=>a.at-b.at);
        this.sessions.delete((old.find(item=>item.closed)||old[0]).id);
      }
      session={id:sessionId,project,projectId,at,closed:false,events:[],eventGroups:[],
        agents:new Map([[rootId,newAgent(rootId,'Claude','lead',0,at)]])};
      this.sessions.set(sessionId,session);
    }
    const root=session.agents.get(rootId);
    if (session.closed && kind!=='SessionStart') return false;
    at=Math.max(at,session.at);
    session.at=at;
    const set=(agent,phase,detail)=>{
      if(agent.phase!==phase) {
        agent.durations=durationsAt(agent,at);
        agent.phaseAt=at;
        if(agent.timeline.length>=maxTransitions) agent.timeline.shift();
        agent.timeline.push({phase,detail,at});
      }
      agent.phase=phase;
      agent.detail=detail;
      agent.at=at;
    };
    const ledger=(agent, phase=agent.phase, detail=agent.detail)=>{
      if(toolGroup&&kind!=='PermissionRequest') agent.tools.add(toolGroup);
      const event={id:++this.sequence,agentId:agent.id,name:agent.name,kind,phase,detail,at,toolGroup};
      session.events.unshift(event);
      if(session.events.length>maxEvents) session.events.pop();
      const previous=session.eventGroups[0];
      if(previous&&sameAgentEvent(previous,event)) {
        session.eventGroups[0]={...event,count:previous.count+1,firstAt:previous.firstAt};
      } else {
        session.eventGroups.unshift({...event,count:1,firstAt:at});
        if(session.eventGroups.length>maxEvents) session.eventGroups.pop();
      }
    };
    if (kind==='SessionStart') {
      if(session.closed) for(const agent of session.agents.values()) agent.phaseAt=at;
      session.closed=false;
      session.project=project;
      if(projectId) session.projectId=projectId;
      root.calls.clear();
      set(root,'ready','Session ouverte');
      ledger(root);
      return true;
    }
    if (kind==='SessionEnd') {
      session.closed=true;
      for(const agent of session.agents.values()){
        agent.calls.clear();
        if(agent===root || activePhases.has(agent.phase) || agent.phase==='ready') set(agent,'ended','Session fermée');
        else {
          agent.durations=durationsAt(agent,at);
          agent.phaseAt=at;
        }
      }
      ledger(root);
      return true;
    }
    const id=agentId || rootId;
    let agent=session.agents.get(id);
    if (!agent) {
      if (session.agents.size>=maxAgents) {
        const inactive=[...session.agents.values()].find(item=>item.id!==rootId && ['done','ended'].includes(item.phase));
        if(!inactive) return false;
        session.agents.delete(inactive.id);
      }
      const occupied=new Set([...session.agents.values()].map(item=>item.slot));
      let slot=0;
      while(occupied.has(slot)) slot++;
      agent=newAgent(id,agentType || 'Sous-agent','subagent',slot,at);
      session.agents.set(id,agent);
    } else if (agent.kind==='subagent' && agentType) {
      agent.name=agentType;
    }
    if (['SubagentStop','Stop','StopFailure','UserPromptSubmit','SubagentStart'].includes(kind)) {
      agent.calls.clear();
    }
    switch (kind) {
      case 'UserPromptSubmit': set(agent,'working','Nouvelle demande'); break;
      case 'SubagentStart': set(agent,'working','Sous-agent démarré'); break;
      case 'SubagentStop': set(agent,'done','Sous-agent terminé'); break;
      case 'Stop': set(agent,'done','Réponse terminée'); break;
      case 'StopFailure': set(agent,'error','Claude Code signale une erreur'); break;
      case 'PreToolUse':
        if (['done','ended'].includes(agent.phase) && agent.kind==='subagent') return false;
        if(agent.calls.size<40) agent.calls.set(call||action,action);
        set(agent,'tool',action);
        break;
      case 'PermissionRequest':
        if (['done','ended'].includes(agent.phase) && agent.kind==='subagent') return false;
        set(agent,'permission',action);
        break;
      case 'PostToolUse':
      case 'PostToolUseFailure': {
        if (['done','ended'].includes(agent.phase) && agent.kind==='subagent') return false;
        const matching=call && agent.calls.has(call) ? call : [...agent.calls].find(([,name])=>name===action)?.[0];
        if(matching) agent.calls.delete(matching);
        const remaining=[...agent.calls.values()].at(-1);
        const failed=kind==='PostToolUseFailure';
        const detail=failed?'Échec · '+action:'Outil terminé · '+action;
        set(agent,remaining?'tool':failed?'error':'working',remaining||detail);
        ledger(agent,failed?'error':'working',detail);
        return true;
      }
    }
    ledger(agent);
    return true;
  }

  closeActive(at=Date.now()) {
    for (const session of this.sessions.values()) {
      if (!session.closed) this.accept({session_id:session.id,hook_event_name:'SessionEnd'},at);
    }
  }

  snapshot() {
    return [...this.sessions.values()].sort((a,b)=>b.at-a.at).map(session=>({
      id:session.id,project:session.project,projectId:session.projectId,at:session.at,closed:session.closed,
      agents:[...session.agents.values()].sort((a,b)=>a.slot-b.slot).map(({calls,phaseAt,durations,timeline,tools,...agent})=>({
        ...agent,durations:durationsAt({phase:agent.phase,phaseAt,durations},session.at),
        timeline:timeline.map(change=>({...change})),tools:[...tools].sort(),
      })),
      events:session.events.map(event=>({...event})),
      eventGroups:session.eventGroups.map(event=>({...event})),
    }));
  }
}

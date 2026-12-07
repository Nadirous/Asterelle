import { phaseLabels } from '../desktop/agent-state.mjs';

const meeting=new Set(['Délégation à un sous-agent','Message à un agent','Présentation du plan']);
const label=value=>typeof value==='string'?value.trim().replace(/[\p{Cc}\p{Cf}]/gu,'').slice(0,72):'';

export function beginOfficeTrace(session,now=Date.now()) {
  const trace={version:1,id:crypto.randomUUID(),session:session.id,project:label(session.project),started:now,frames:[]};
  officeFrame(trace,session,now);
  return trace;
}

export function officeFrame(trace,session,now=Date.now()) {
  if(trace.session!==session.id||trace.frames.length>=380) return false;
  const agents=(session.agents||[]).slice(0,90).filter(agent=>Object.hasOwn(phaseLabels,agent.phase)&&
    Number.isInteger(agent.slot)&&agent.slot>=0&&agent.slot<100).map(agent=>({
    id:label(agent.id),name:label(agent.name),kind:agent.kind==='lead'?'lead':'sub',slot:agent.slot,phase:agent.phase,
    detail:meeting.has(agent.detail)?agent.detail:phaseLabels[agent.phase],
  }));
  const last=trace.frames.at(-1),at=Math.max(last?.at||0,now-trace.started);
  const closed=session.closed===true;
  if(last?.closed===closed&&JSON.stringify(last.agents)===JSON.stringify(agents)) return true;
  const frame={at,closed,agents};
  trace.frames.push(frame);
  if(JSON.stringify(trace).length>570_000) {
    trace.frames.pop();
    return false;
  }
  return true;
}

export function traceSnapshot(trace,index) {
  const frame=trace.frames[index];
  const agents=frame.agents.map(agent=>({...agent,at:trace.started+frame.at,phaseAt:trace.started+frame.at,durations:{},timeline:[]}));
  return {state:'review',sessions:[{id:trace.id,project:trace.project,at:trace.started+frame.at,closed:frame.closed,
    projectId:trace.id,agents,events:[],eventGroups:[]}]};
}

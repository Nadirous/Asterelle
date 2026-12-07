export const toolLabels=Object.freeze({
  read:'Lectures et recherches',write:'Modifications de fichiers',terminal:'Terminal',web:'Web',other:'Autres outils',
});

export function groupAgentEvents(events) {
  const groups=[];
  for(const event of events) {
    const prior=groups.at(-1);
    if(prior&&sameAgentEvent(prior,event)) {
      prior.count+=event.count??1;
      prior.firstAt=event.firstAt??event.at;
    } else groups.push({...event,count:event.count??1,firstAt:event.firstAt??event.at});
  }
  return groups;
}

export function observedPeriods(agent) {
  const times=agent.durations||{};
  return [
    {label:'En activité',value:(times.working||0)+(times.tool||0)},
    {label:'En attente',value:(times.ready||0)+(times.permission||0)},
    {label:'Terminé',value:times.done||0},
  ];
}

export function durationLabel(milliseconds) {
  const seconds=Math.floor(milliseconds/1000);
  const hours=Math.floor(seconds/3600),minutes=Math.floor(seconds/60)%60,rest=seconds%60;
  if(hours) return hours+' h '+String(minutes).padStart(2,'0')+' min';
  if(minutes) return minutes+' min '+String(rest).padStart(2,'0')+' s';
  return rest+' s';
}
import { sameAgentEvent } from '../desktop/agent-state.mjs';


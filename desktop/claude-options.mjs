export const claudeProfiles=Object.freeze({
  eco:{model:'haiku',maxTurns:8,label:'Éco · Haiku'},
  balanced:{model:'sonnet',maxTurns:16,label:'Équilibré · Sonnet'},
});

export const defaultClaudeOptions=Object.freeze({profile:'eco',budget:0.25,team:false});

export function validClaudeOptions(value) {
  return value&&Object.hasOwn(claudeProfiles,value.profile)&&Number.isFinite(value.budget)&&
    value.budget>=0.05&&value.budget<=10&&typeof value.team==='boolean';
}

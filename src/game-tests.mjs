const fence=/^```asterelle-game-tests[ \t]*\r?\n([\s\S]*?)^`{3}[ \t]*(?=\r?$)/m;
export const gameTestsPath=project=>project.folder+'/Essais du jeu.md';
export const reportTypes={bug:'Bug',feedback:'Avis joueur',hesitation:'Hésitation',workaround:'Contournement',success:'Réussite'};
export const scenarioResults={pending:'À jouer',passed:'Réussi',failed:'À corriger'};
export const replayActions={walk:'Rejoindre un objet',jump:'Sauter',wait:'Attendre'};
export const replayPlatforms={any:'Sans émulation',mobile:'Mobile'};
export const maxReplayCommands=6;
export const maxStudioChecks=6;
const bounded=(value,max=120)=>typeof value==='string'?value.trim().slice(0,max):'';
const identity=value=>bounded(value,64);
const code=value=>bounded(value,14).toUpperCase();
const clock=value=>/^(?:(?:[01][0-9]|2[0-3]):[0-5][0-9]|[0-9]{1,3} min)$/.test(value)?value:'';
export const termKey=value=>(typeof value==='string'?value.trim():'').normalize('NFD').replace(/\p{M}/gu,'').toLowerCase();
export const freshTests=()=>({version:1,groups:[],reports:[],terms:[],plans:[],scenarios:[],activity:[],interview:''});

function required(value,message) {if(!value) throw new Error(message);return value;}

export function groupFrom(fields) {
  const grant=code(fields.code);
  const used=code(fields.used);
  if(!/^[A-Z2-9]{6,12}$/.test(grant)||used&&!/^[A-Z2-9]{6,12}$/.test(used)) throw new Error('Choisis un code de 6 à 12 caractères avec des lettres ou des chiffres de 2 à 9.');
  return {id:identity(fields.id),name:required(bounded(fields.name),'Indique le nom du groupe.'),
    version:required(bounded(fields.version,72),'Indique la version attribuée au groupe.'),
    code:grant,used,notes:bounded(fields.notes,500)};
}

export function reportFrom(fields,book) {
  const type=fields.type;
  if(!Object.hasOwn(reportTypes,type)) throw new Error('Choisis le type du retour.');
  const group=identity(fields.group);
  const version=bounded(fields.version,72);
  if(group&&!book.groups.some(item=>item.id===group)) throw new Error('Ce groupe n’existe plus.');
  const player=bounded(fields.player,80);
  const scene=required(bounded(fields.scene,100),'Indique le niveau ou la scène.');
  const moment=bounded(fields.moment,125);
  const minute=clock(fields.minute);
  const expected=bounded(fields.expected,900),steps=bounded(fields.steps,1600);
  const body=required(bounded(fields.body,1600),'Décris ce que tu as observé.');
  if(type==='bug'&&(!steps||!expected||!version&&!group)) throw new Error('Pour un bug, indique la version ou le groupe, les étapes et le résultat attendu.');
  if(type==='feedback'&&(!moment||!player)) throw new Error('Pour un avis, indique le moment ou la mécanique et un alias de testeur.');
  const tags=[...new Set(bounded(fields.tags,340).split(',').map(term=>bounded(term,50)).filter(Boolean))].slice(0,8);
  return {id:identity(fields.id),type,scene,moment,minute,player,group,version,expected,steps,body,tags,
    when:typeof fields.when==='string'&&Number.isFinite(Date.parse(fields.when))?new Date(fields.when).toISOString():new Date().toISOString()};
}

export function termFrom(fields) {
  return {id:identity(fields.id),title:required(bounded(fields.title,50),'Indique le mot commun à utiliser.'),
    definition:required(bounded(fields.definition,380),'Explique le sens de ce mot dans le projet.'),
    aliases:[...new Set(bounded(fields.aliases,300).split(',').map(value=>bounded(value,50)).filter(Boolean))].slice(0,8)};
}

export function planFrom(fields) {
  const minutes=['discover','practice','finish'].map(key=>{
    const value=Number(fields[key]);
    if(!Number.isInteger(value)||value<0||value>360) throw new Error('Indique des durées entières entre 0 et 360 minutes.');
    return value;
  });
  return {id:identity(fields.id),scene:required(bounded(fields.scene,100),'Indique le niveau ou la scène.'),
    discover:minutes[0],practice:minutes[1],finish:minutes[2],notes:bounded(fields.notes,500)};
}

export function scenarioFrom(fields) {
  const steps=bounded(fields.steps,4000).split(/\r?\n/).map(line=>bounded(line,200)).filter(Boolean);
  if(!steps.length||steps.length>20) throw new Error('Indique entre 1 et 20 étapes, une par ligne.');
  if(!Object.hasOwn(scenarioResults,fields.result)) throw new Error('Choisis un résultat de test.');
  const replay=fields.replay?studioReplay(fields.replay):null;
  return {id:identity(fields.id),name:required(bounded(fields.name,90),'Donne un nom au scénario.'),
    place:required(bounded(fields.place,90),'Indique la place ou le niveau à tester.'),
    version:bounded(fields.version,72),steps,expected:required(bounded(fields.expected,900),'Indique ce qui doit se passer.'),
    result:fields.result,observed:bounded(fields.observed,1600),studio:studioChecks(fields.studio),
    ...(replay?.commands.length?{replay}:{})};
}

function studioPath(value) {
  const line=Array.isArray(value)?value.join('/'):value;
  if(typeof line!=='string') throw new Error('Choisis le chemin de l’objet dans Workspace.');
  const path=line.split('/').map(name=>name.trim());
  if(line.length>238||path.length>12||path.some(name=>!name||name.length>80||/[\p{Cc}\p{Cf}]/u.test(name))) {
    throw new Error('Utilise les noms de l’Explorateur séparés par des barres obliques. Exemple · Décor/Porte.');
  }
  return path;
}

export function studioChecks(value) {
  const lines=typeof value==='string'?value.split(/\r?\n/).map(line=>line.trim()).filter(Boolean):[];
  if(lines.length>maxStudioChecks) throw new Error('Ajoute au maximum '+maxStudioChecks+' vérifications Studio.');
  return lines.map(line=>{
    const absent=line.startsWith('- ');
    const path=studioPath(line.replace(/^[+-] /,''));
    return {path,absent};
  });
}

export function studioReplay(fields) {
  const players=Number(fields.players??1);
  if(!Number.isInteger(players)||players<1||players>4||!Object.hasOwn(replayPlatforms,fields.platform)) {
    throw new Error('Choisis entre un et quatre joueurs et un mode de test.');
  }
  if(!Array.isArray(fields.commands)||fields.commands.length>maxReplayCommands) {
    throw new Error('Ajoute au maximum '+maxReplayCommands+' commandes au scénario.');
  }
  const commands=fields.commands.map(row=>{
    const seconds=Number(row.seconds),player=Number(row.player);
    if(!Object.hasOwn(replayActions,row.action)||!Number.isFinite(seconds)||seconds<.25||seconds>6||
      !Number.isInteger(player)||player<0||player>players) throw new Error('Choisis une action, un joueur présent et une durée de 0,25 à 6 secondes.');
    return {action:row.action,player,seconds,...(row.action==='walk'?{path:studioPath(row.path)}:{})};
  });
  return {platform:fields.platform,players,commands};
}

export const studioCheckLines=checks=>(checks||[]).map(({path,absent})=>(absent?'- ':'+ ')+path.join('/')).join('\n');

export function activityFrom(fields) {
  const date=bounded(fields.date,10);
  if(!/^\d{4}-\d{2}-\d{2}$/.test(date)) throw new Error('Choisis la date de mesure.');
  const calendar=new Date(date+'T00:00:00Z');
  if(!Number.isFinite(calendar.getTime())||calendar.toISOString().slice(0,10)!==date) throw new Error('Choisis une date valide.');
  const started=Number(fields.started),continued=Number(fields.continued);
  if(fields.started===''||fields.continued===''||!Number.isInteger(started)||!Number.isInteger(continued)||
    started<1||started>1_000_000_000||continued<0||continued>started) {
    throw new Error('Indique le nombre de joueurs entrés dans l’étape et combien ont continué.');
  }
  return {id:identity(fields.id),date,version:required(bounded(fields.version,72),'Indique la version du jeu.'),
    scene:required(bounded(fields.scene,100),'Indique l’étape observée.'),started,continued,
    source:bounded(fields.source,150)};
}

export function activityFeedback(measure,{groups,reports}) {
  return reports.filter(row=>termKey(row.scene)===termKey(measure.scene)&&termKey(row.version||
    groups.find(group=>group.id===row.group)?.version)===termKey(measure.version));
}

export function actualVersion(group,groups) {
  if(!group.used) return '';
  return groups.find(entry=>entry.code===group.used)?.version||'';
}

export function feedbackThemes(book,rows=book.reports) {
  const vocabulary=new Map();
  for(const entry of book.terms) for(const term of [entry.title,...entry.aliases]) vocabulary.set(termKey(term),entry.title);
  const counts=new Map();
  for(const row of rows) {
    if(row.type!=='feedback'||!row.player) continue;
    const player=termKey(row.player);
    for(const term of row.tags) {
      const title=vocabulary.get(termKey(term))||term;
      const key=termKey(title);
      const entry=counts.get(key)||{title,players:new Set(),scenes:new Set()};
      entry.players.add(player);
      entry.scenes.add(row.scene);
      counts.set(key,entry);
    }
  }
  return [...counts.values()].map(({title,players,scenes})=>({title,players:players.size,scenes:[...scenes]}))
    .sort((a,b)=>b.players-a.players||a.title.localeCompare(b.title,'fr'));
}

export function readTests(text) {
  const match=fence.exec(text);
  if(!match) return freshTests();
  try {
    const data=JSON.parse(match[1]);
    if(data?.version!==1||['groups','reports','terms','plans'].some(key=>!Array.isArray(data[key])||data[key].length>400)) throw new Error();
    const groups=data.groups.map(groupFrom);
    const reports=data.reports.map(report=>reportFrom({...report,tags:report.tags?.join(',')},{groups}));
    const terms=data.terms.map(term=>termFrom({...term,aliases:term.aliases?.join(',')}));
    const plans=data.plans.map(planFrom);
    const storedScenarios=data.scenarios??[],storedActivity=data.activity??[];
    if(!Array.isArray(storedScenarios)||storedScenarios.length>400||!Array.isArray(storedActivity)||storedActivity.length>400) throw new Error();
    const scenarios=storedScenarios.map(row=>scenarioFrom({...row,steps:row.steps.join('\n'),studio:studioCheckLines(row.studio)}));
    const activity=storedActivity.map(activityFrom);
    for(const list of [groups,reports,terms,plans,scenarios,activity]) if(list.some(row=>!row.id)||new Set(list.map(row=>row.id)).size!==list.length) throw new Error();
    return {version:1,groups,reports,terms,plans,scenarios,activity,interview:bounded(data.interview,6000)};
  } catch {throw new Error('Le carnet de test est illisible. Ouvre la note Essais du jeu pour corriger son bloc.');}
}

export function writeTests(text,book) {
  const newline=text.includes('\r\n')?'\r\n':'\n';
  const sep=text.endsWith(newline)?newline:newline+newline;
  const block='```asterelle-game-tests'+newline+JSON.stringify(book)+newline+'```';
  return fence.test(text)?text.replace(fence,()=>block):text+sep+block+newline;
}

const fence=/^```asterelle-game-release[ \t]*\r?\n([\s\S]*?)^`{3}[ \t]*(?=\r?$)/m;
export const gameReleasePath=project=>project.folder+'/Sortie du jeu.md';
export const thumbnailModes={full:'Plein cadre',side:'Titre à gauche',low:'Titre en bas'};
export const availability={todo:'À vérifier',yes:'Compatible',no:'À corriger'};
export const accessAreas={controls:'Remappage des commandes',subtitles:'Sous-titres',contrast:'Lisibilité et contraste',
  touch:'Commandes tactiles',motion:'Mouvements et animations',sound:'Alertes visuelles et sonores'};
const cap=(value,size)=>typeof value==='string'?value.trim().slice(0,size):'';
const identity=value=>cap(value,64);
const required=(value,message)=>{if(!value) throw new Error(message);return value;};

export function playableUrl(value) {
  const clean=cap(value,500);
  if(!clean) return '';
  try {
    const url=new URL(clean);
    if(url.protocol==='https:'&&!url.username&&!url.password&&!url.port&&url.href.length<=500) return url.href;
  } catch { /* message de validation ci-dessous */ }
  throw new Error('Choisis un lien HTTPS vers la version jouable.');
}
export function normalizeKit(fields) {
  return {title:cap(fields.title,80),summary:cap(fields.summary,340),instructions:cap(fields.instructions,2000),
    commands:cap(fields.commands,1200),version:cap(fields.version,72),notes:cap(fields.notes,2300),
    url:playableUrl(fields.url),build:cap(fields.build,500),thumbnail:identity(fields.thumbnail),icon:identity(fields.icon),
    alternative:cap(fields.alternative,230),iconAlternative:cap(fields.iconAlternative,230),
    mode:Object.hasOwn(thumbnailModes,fields.mode)?fields.mode:'full'};
}
export function normalizePlatform(fields) {
  return {id:identity(fields.id),name:required(cap(fields.name,80),'Indique la plateforme.'),input:required(cap(fields.input,100),'Indique les commandes ou le contrôleur.'),
    resolution:required(cap(fields.resolution,90),'Indique la résolution cible.'),distribution:required(cap(fields.distribution,140),'Indique le format de distribution.'),
    state:Object.hasOwn(availability,fields.state)?fields.state:'todo'};
}
export function normalizeUpdate(fields) {
  const date=cap(fields.date,10);
  if(!/^\d{4}-\d{2}-\d{2}$/.test(date)) throw new Error('Choisis une date de livraison.');
  const iso=new Date(date+'T00:00:00Z');
  if(!Number.isFinite(iso.getTime())||iso.toISOString().slice(0,10)!==date) throw new Error('Choisis une date de livraison valide.');
  return {id:identity(fields.id),version:required(cap(fields.version,72),'Indique la version.'),date,
    changes:required(cap(fields.changes,1500),'Indique les changements ou correctifs.'),announcement:cap(fields.announcement,1200)};
}
export function normalizeAccess(fields) {
  return {id:identity(fields.id),area:Object.hasOwn(accessAreas,fields.area)?fields.area:'controls',
    needs:required(cap(fields.needs,450),'Indique le besoin à prendre en compte.'),
    test:required(cap(fields.test,600),'Indique comment vérifier ce besoin.'),
    state:Object.hasOwn(availability,fields.state)?fields.state:'todo'};
}
export function freshRelease() {return {version:1,kit:normalizeKit({}),platforms:[],updates:[],access:[]};}
export function readRelease(text) {
  const match=fence.exec(text);
  if(!match) return freshRelease();
  try {
    const data=JSON.parse(match[1]);
    if(data?.version!==1||!data.kit||['platforms','updates','access'].some(key=>!Array.isArray(data[key])||data[key].length>120)) throw new Error();
    const platforms=data.platforms.map(normalizePlatform),updates=data.updates.map(normalizeUpdate),access=data.access.map(normalizeAccess);
    for(const list of [platforms,updates,access]) if(list.some(row=>!row.id)||new Set(list.map(row=>row.id)).size!==list.length) throw new Error();
    return {version:1,kit:normalizeKit(data.kit),platforms,updates,access};
  } catch {throw new Error('Le bloc de sortie du jeu est illisible. Ouvre la note du projet pour le corriger.');}
}
export function writeRelease(text,book) {
  const line=text.includes('\r\n')?'\r\n':'\n';
  const sep=text.endsWith(line)?line:line+line;
  const block='```asterelle-game-release'+line+JSON.stringify(book)+line+'```';
  return fence.test(text)?text.replace(fence,()=>block):text+sep+block+line;
}

export function availabilityText(kit,platforms) {
  return ['# '+(kit.title||'Fiche de disponibilité'),kit.summary,kit.version?'Version · '+kit.version:'',
    kit.url?'## Accéder au jeu\n\n'+kit.url:'',
    platforms.length?'## Plateformes\n\n'+platforms.map(row=>'- '+row.name+' · '+availability[row.state]+' · '+row.input+' · '+row.resolution+' · '+row.distribution).join('\n'):'',
    kit.instructions?'## Prise en main\n\n'+kit.instructions:'',
    kit.commands?'## Commandes\n\n'+kit.commands:''].filter(Boolean).join('\n\n')+'\n';
}

export function updateAnnouncement(project,kit,row) {
  const heading='**'+(kit.title||project)+' · '+row.version+'**';
  const supplied=row.announcement||row.changes;
  const end=kit.url?'\n\nJouer · '+kit.url:'';
  return heading+'\n\n'+supplied.slice(0,2000-heading.length-end.length-2)+end;
}

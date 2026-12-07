import { dayKey, fromDay, shiftDay } from './model.mjs';

const block=/^```asterelle-portfolio[ \t]*\r?\n([\s\S]*?)^\x60{3}[ \t]*(?=\r?$)/m;
export const portfolioPath=project=>project.folder+'/Portefeuille.md';
const clean=value=>String(value??'').trim();
const limited=(value,max=180)=>clean(value).slice(0,max);
const validDay=value=>/^\d{4}-\d{2}-\d{2}$/.test(value)&&dayKey(fromDay(value))===value;
const date=value=>validDay(value)?value:'';
const goodPath=path=>typeof path==='string'&&path.startsWith('Projets/')&&path.endsWith('.md')&&path.length<=600;
const pace=(value,max)=>Math.round(Math.max(0,Math.min(max,Number(value)||0))*10)/10;
export const weekStart=day=>shiftDay(day,-((fromDay(day).getDay()+6)%7));
const lists=source=>Array.isArray(source)?source.slice(0,300):[];

export function portfolioData(data) {
  return {version:1,items:lists(data?.items).filter(row=>goodPath(row?.path)).map(row=>({path:row.path,goal:limited(row.goal),
    start:date(row.start),end:date(row.end),effort:pace(row.effort,140),state:['planned','active','done'].includes(row.state)?row.state:'planned'})),
    edges:lists(data?.edges).filter(row=>goodPath(row?.before)&&goodPath(row?.after)&&row.before!==row.after).map(row=>({before:row.before,after:row.after,reason:limited(row.reason,420)})),
    roles:lists(data?.roles).filter(row=>typeof row?.id==='string'&&limited(row.name)).map(row=>({id:row.id,name:limited(row.name),roles:roleLines(row.roles)})),
    capacity:pace(data?.capacity??35,280)};
}

export function readPortfolio(text) {
  const match=block.exec(text);
  if(!match) return portfolioData();
  try {return portfolioData(JSON.parse(match[1]));} catch {throw new Error('Le contenu du portefeuille est illisible.');}
}

export function writePortfolio(text,book) {
  const next='```asterelle-portfolio\n'+JSON.stringify(portfolioData(book))+'\n```';
  return block.test(text)?text.replace(block,()=>next):text.trimEnd()+'\n\n'+next+'\n';
}

export function portfolioItem(source) {
  const path=clean(source.path),goal=limited(source.goal),start=date(source.start),end=date(source.end),effort=pace(source.effort,140);
  if(!goodPath(path)||!goal||!start||!end||end<start||!effort) throw new Error('Choisis un projet, un objectif, une période et des heures par semaine.');
  return {path,goal,start,end,effort,state:source.state};
}

export function addProjectEdge(book,before,after,reason) {
  if(!goodPath(before)||!goodPath(after)||before===after) throw new Error('Choisis deux projets distincts.');
  if(book.edges.some(edge=>edge.before===before&&edge.after===after)) throw new Error('Cette dépendance existe déjà.');
  const remaining=[after],seen=new Set();
  while(remaining.length) {
    const path=remaining.pop();
    if(path===before) throw new Error('Ce lien créerait une boucle entre les projets.');
    if(seen.has(path)) continue;
    seen.add(path);remaining.push(...book.edges.filter(edge=>edge.before===path).map(edge=>edge.after));
  }
  return {...book,edges:[...book.edges,{before,after,reason:limited(reason,420)}]};
}

export function capacityWeeks(book,from,count=6) {
  const first=weekStart(from);
  return Array.from({length:count},(_,index)=>{
    const day=shiftDay(first,index*7),last=shiftDay(day,6);
    const active=book.items.filter(row=>row.state!=='done'&&row.start&&row.end&&row.start<=last&&row.end>=day);
    const sum=Math.round(active.reduce((sum,row)=>sum+row.effort,0)*10)/10;
    return {day,last,active,sum,extra:Math.max(0,Math.round((sum-book.capacity)*10)/10)};
  });
}

const roleLines=value=>Array.isArray(value)?value.filter(row=>limited(row?.role)&&limited(row?.person)).slice(0,24).map(row=>
  ({role:limited(row.role),person:limited(row.person),detail:limited(row.detail,400)})):[];
export function roleTemplate(source,id) {
  const name=limited(source.name),lines=String(source.roles??'').split('\n').map(line=>line.trim()).filter(Boolean);
  const roles=roleLines(lines.map(line=>{
    const [role,person,...details]=line.split('|');
    return {role,person,detail:details.join('|')};
  }));
  if(!name||!roles.length||roles.length!==lines.length) throw new Error('Écris un rôle et une personne par ligne, séparés par |.');
  return {id,name,roles};
}

const safeText=value=>value.replace(/\s+/gu,' ').replace(/[<>`*_\\]/g,'');
export const roleNote=template=>['# Rôles du projet','','Modèle · '+safeText(template.name),'',...template.roles.map(row=>
  '- **'+safeText(row.role)+'** · '+safeText(row.person)+(row.detail?' · '+safeText(row.detail):'')),''].join('\n');

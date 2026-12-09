import { blockMarker, blockTarget } from './note-blocks.mjs';

export const escapeHtml = value => String(value ?? '').replace(/[&<>"']/g,char=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'})[char]);
export const titleOf = path => path.split('/').at(-1).replace(/\.md$/i,'');
export const folderOf = path => path.includes('/') ? path.slice(0,path.lastIndexOf('/')) : 'Racine';
const normal = value => value.normalize('NFC').toLocaleLowerCase('fr');
const relaxed = value => normal(value).normalize('NFD').replace(/\p{M}/gu,'');
const hiddenMarkdown = /```[\s\S]*?(?:```|$)|~~~[\s\S]*?(?:~~~|$)|<!--[^]*?(?:-->|$)|`[^`\n]*`/g;
const blank = value => value.replace(/[^\n]/g,' ');
const mask = text => text.replace(hiddenMarkdown,blank);
const linkPattern = /!?\[\[([^\[\]\n]+)\]\]|!?\[([^\]\n]*)\]\((<[^>\n]+>|[^()\s]+)(?: +"[^"\n]*")?\)/g;

function targetPath(value) {
  const cleaned = value.split('#')[0].split('|')[0].trim();
  try { return decodeURIComponent(cleaned).replace(/^<|>$/g,''); } catch { return cleaned; }
}

function normalizedPath(value) {
  const parts = [];
  for (const part of value.split('/')) {
    if (!part || part==='.') continue;
    if (part==='..') {
      if (!parts.length) return null;
      parts.pop();
    } else parts.push(part);
  }
  return parts.join('/');
}

export function linkIndex(notes) {
  const byPath = new Map();
  const byTitle = new Map();
  for (const note of notes) {
    const key = normal(note.path.replace(/\.md$/i,''));
    byPath.set(key,[...(byPath.get(key)||[]),note]);
    const basename = normal(titleOf(note.path));
    byTitle.set(basename,[...(byTitle.get(basename)||[]),note]);
  }
  const exact = name => {
    const matches = byPath.get(normal(name));
    return matches?.length===1 ? matches[0] : null;
  };
  return (value,source,wiki = true) => {
    const target = targetPath(value).replace(/\.md$/i,'');
    if(!target&&blockTarget(value)) return exact(source.replace(/\.md$/i,''));
    if (!target || /^(?:[\w+.-]+:|\/\/)/.test(target)) return null;
    const directory = source.includes('/') ? source.slice(0,source.lastIndexOf('/')+1) : '';
    if (target.startsWith('/')) return exact(normalizedPath(target)||'');
    const relative = normalizedPath(directory+target);
    if (!wiki || /^\.\.?\//.test(target)) return relative ? exact(relative) : null;
    if (target.includes('/')) return exact(normalizedPath(target)||'') || (relative ? exact(relative) : null);
    if (directory && exact(directory+target)) return exact(directory+target);
    const matches = byTitle.get(normal(target));
    return matches?.length===1 ? matches[0] : null;
  };
}

export function linksIn(note,resolve) {
  return [...mask(note.text).matchAll(linkPattern)].map(match=>({
    label:match[1]?.split('|').at(-1) ?? match[2], target:match[1]||match[3],
    wiki:!!match[1], to:resolve(match[1]||match[3],note.path,!!match[1])
  }));
}

const graphSources=new WeakMap();
export function graphNotes(notes) {
  return notes.map(note=>{
    const saved=graphSources.get(note);
    if(saved&&saved.text===note.text&&saved.source.path===note.path) return saved.source;
    const source={path:note.path,links:linksIn(note,target=>target).map(({label,target,wiki})=>{
      const lookup=targetPath(target).replace(/\.md$/i,'');
      return {label,target,wiki,lookup:lookup&&!/^(?:[\w+.-]+:|\/\/)/.test(lookup)?lookup:null,own_block:!lookup&&!!blockTarget(target)};
    })};
    graphSources.set(note,{text:note.text,source});
    return source;
  });
}

function nativeIndex(notes,graph) {
  if(graph?.links?.length!==notes.length||!Array.isArray(graph.edges)) return null;
  const links=new Map(), incoming=new Map(), edges=[];
  for(const [index,note] of notes.entries()) {
    links.set(note.path,graph.links[index].map(({label,target,wiki,to})=>({label,target,wiki,to:notes[to]??null})));
  }
  for(const [from,to] of graph.edges) {
    const source=notes[from], target=notes[to];
    if(!source||!target) return null;
    if(!incoming.has(target.path)) incoming.set(target.path,[]);
    incoming.get(target.path).push(source);
    edges.push([source.path,target.path]);
  }
  let resolve;
  return {resolve:(...args)=>(resolve??=linkIndex(notes))(...args),links,incoming,edges,engine:'rust'};
}

const attachmentExtension=/\.(?:png|jpe?g|gif|webp|svg|avif|bmp|tiff?|pdf|docx?|pptx?|xlsx?|od[tsp]|txt|csv|json|mp[34]|mov|webm|wav|flac|ogg|zip)$/i;

export function brokenNoteLinks(index) {
  const issues=[];
  for(const [path,links] of index.links) {
    const targets=new Set();
    for(const link of links) {
      if(link.to) continue;
      const target=targetPath(link.target);
      if(!target||/^(?:[\w+.-]+:|\/\/)/.test(target)) continue;
      if(/\.md$/i.test(target)||(link.wiki&&!attachmentExtension.test(target))) targets.add(target);
    }
    if(targets.size) issues.push({path,targets:[...targets]});
  }
  return issues.sort((a,b)=>a.path.localeCompare(b.path,'fr'));
}

export function indexNotes(notes,graph) {
  const native=nativeIndex(notes,graph);
  if(native) return native;
  const resolve = linkIndex(notes), links = new Map(), incoming = new Map(), edges = [];
  for (const note of notes) {
    const own = linksIn(note,resolve);
    links.set(note.path,own);
    const targets = new Set(own.map(link=>link.to?.path).filter(path=>path && path!==note.path));
    for (const target of targets) {
      if (!incoming.has(target)) incoming.set(target,[]);
      incoming.get(target).push(note);
      edges.push([note.path,target]);
    }
  }
  return {resolve,links,incoming,edges};
}

export function unlinkedMentions(note,notes,resolve) {
  const source = mask(note.text).replace(linkPattern,blank);
  return notes.filter(candidate=>candidate.path!==note.path).flatMap(candidate=>{
    const title = titleOf(candidate.path);
    if (title.length<3 || resolve(title,note.path)?.path!==candidate.path) return [];
    const pattern = new RegExp('(?<![\\p{L}\\p{N}_])'+title.replace(/[.*+?^${}()|[\]\\]/g,'\\$&')+'(?![\\p{L}\\p{N}_])','giu');
    const match = pattern.exec(source);
    if (!match) return [];
    return [{path:candidate.path,start:match.index,length:match[0].length,label:note.text.slice(match.index,match.index+match[0].length)}];
  });
}

const frontmatter=/^\uFEFF?---[ \t]*\r?\n([\s\S]*?)^(?:---|\.\.\.)[ \t]*(?:\r?\n|$)/m;
const tagValue='[\\p{L}\\p{N}_-]+(?:/[\\p{L}\\p{N}_-]+)*';
const inlineTags=new RegExp('(?:^|[\\s([{])#('+tagValue+')(?![\\p{L}\\p{N}_/-])','gu');
const validTag=new RegExp('^'+tagValue+'$','u');

export function searchTags(value,{strict=false}={}) {
  const tags=value.split(/[\s,]+/u).filter(Boolean).map(part=>normal(part.replace(/^#/,'')));
  if(strict&&tags.some(tag=>!validTag.test(tag))) return null;
  return [...new Set(tags.filter(tag=>validTag.test(tag)))];
}

const withoutYamlComment=line=>line.replace(/("(?:[^"\\]|\\.)*"|'(?:[^']|'')*')|(?:^|[ \t]+)#.*$/g,(_,quote)=>quote||'');

export function noteTags(text) {
  const metadata=frontmatter.exec(text);
  const tags=[];
  if(metadata?.index===0) {
    const properties=metadata[1].split(/\r?\n/);
    const offset=properties.findIndex(line=>/^tags[ \t]*:/i.test(line));
    if(offset>=0) {
      const add=value=>{
        const plain=value.trim().replace(/^(["'])(.*?)\1$/, '$2');
        tags.push(...searchTags(plain));
      };
      const inline=withoutYamlComment(properties[offset].slice(properties[offset].indexOf(':')+1)).trim();
      if(inline) inline.replace(/^\[|\]$/g,'').split(',').forEach(add);
      else for(const line of properties.slice(offset+1)){
        const item=/^[ \t]*-[ \t]+(.+)$/.exec(line);
        if(!item) break;
        add(withoutYamlComment(item[1]));
      }
    }
    text=text.slice(metadata[0].length);
  }
  for(const match of mask(text).replace(linkPattern,blank).normalize('NFC').matchAll(inlineTags)) tags.push(normal(match[1]));
  return [...new Set(tags)];
}

const indexedTags=new WeakMap();
function tagsOf(note) {
  const cached=indexedTags.get(note);
  if(cached&&cached.text===note.text) return cached.tags;
  const tags=new Set(noteTags(note.text));
  indexedTags.set(note,{text:note.text,tags});
  return tags;
}

export function searchFolders(notes) {
  const folders=new Set();
  for(const {path} of notes) {
    const directories=path.split('/').slice(0,-1);
    for(let i=1;i<=directories.length;i++) folders.add(directories.slice(0,i).join('/'));
  }
  return [...folders].sort((a,b)=>a.localeCompare(b,'fr'));
}

const reEscape=value=>value.replace(/[.*+?^${}()|[\]\\]/g,'\\$&');
const phrase=value=>normal(value).trim().replace(/\s+/gu,' ');

const bodyLimit=16_000_000;
const bodyCaches=[relaxed,phrase].map(fold=>({fold,entries:new Map(),size:0}));
const searchNames=new WeakMap();
let searchedNotes;

function syncSearchBodies(notes) {
  if(searchedNotes?.deref()===notes) return;
  searchedNotes=new WeakRef(notes);
  for(const cache of bodyCaches) {
    if(!cache.entries.size) continue;
    const previous=cache.entries;
    cache.entries=new Map();
    cache.size=0;
    for(const note of notes) {
      const entry=previous.get(note.path);
      if(!entry||entry.text!==note.text) continue;
      cache.entries.set(note.path,entry);
      cache.size+=entry.body.length;
    }
  }
}

function searchBody(note,cache) {
  const cached=cache.entries.get(note.path);
  if(cached?.text===note.text) return cached.body;
  if(cached) {
    cache.entries.delete(note.path);
    cache.size-=cached.body.length;
  }
  const body=cache.fold(note.text);
  if(cache.size+body.length<=bodyLimit&&cache.entries.size<20_000) {
    cache.entries.set(note.path,{text:note.text,body});
    cache.size+=body.length;
  }
  return body;
}

function searchName(note,mode) {
  let cached=searchNames.get(note);
  if(cached?.path!==note.path) {
    cached={path:note.path,fields:[]};
    searchNames.set(note,cached);
  }
  const {fold}=bodyCaches[mode];
  return cached.fields[mode]??=[fold(titleOf(note.path)),fold(note.path)];
}

export function searchNotes(notes,query,{folder='',from='',to='',tags=[],exact=false,order='relevance',opened=[],exclude='',hits=null}={}) {
  const words=query.trim()?relaxed(query).trim().split(/\s+/u):[];
  const exactTerm=exact?phrase(query):'';
  const expression=exactTerm?new RegExp('(?<![\\p{L}\\p{M}\\p{N}_])'+reEscape(exactTerm)+'(?![\\p{L}\\p{M}\\p{N}_])','u'):null;
  const hasScope=folder||from||to||tags.length||order==='recent';
  if((!words.length&&!hasScope)||(from&&to&&from>to)) return [];
  const firstDay=from?new Date(from+'T00:00:00').getTime():-Infinity;
  const end=to?new Date(to+'T00:00:00'):null;
  const afterLastDay=end?end.setDate(end.getDate()+1):Infinity;
  const priorities=new Map(opened.map((path,index)=>[path,index]));
  if(!hits) syncSearchBodies(notes);
  const matches=[];
  const count=hits?hits.length/2:notes.length;
  for(let i=0;i<count;i++) {
    const note=notes[hits?hits[i*2]:i];
    if(note.path===exclude) continue;
    if(folder&&(folder==='/'?note.path.includes('/'):!note.path.startsWith(folder+'/'))) continue;
    if((from||to)&&!(note.modified>=firstDay&&note.modified<afterLastDay)) continue;
    if(tags.length) {
      const own=tagsOf(note);
      if(!tags.every(tag=>own.has(tag))) continue;
    }
    let score=0,highlight;
    if(expression) {
      const [name,path]=searchName(note,1);
      if(!expression.test(path)&&!expression.test(searchBody(note,bodyCaches[1]))) continue;
      score=expression.test(name)?8:expression.test(path)?2:1;
      highlight=line=>expression.test(phrase(line));
    } else if(words.length) {
      if(hits) score=hits[i*2+1];
      else {
        const [name,path]=searchName(note,0);
        let body;
        if(!words.every(term=>path.includes(term)||(body??=searchBody(note,bodyCaches[0])).includes(term))) continue;
        score=words.reduce((total,term)=>total+(name.startsWith(term)?8:name.includes(term)?4:path.includes(term)?2:1),0);
      }
      highlight=line=>words.some(term=>relaxed(line).includes(term));
    }
    const snippet=highlight?note.text.split('\n').find(line=>!line.startsWith('#')&&highlight(line)):null;
    matches.push({note,snippet:snippet?.slice(0,240)||note.path,score});
  }
  const rank=path=>priorities.get(path)??Number.MAX_SAFE_INTEGER;
  return matches.sort((a,b)=>(order==='recent'?rank(a.note.path)-rank(b.note.path):0)||
    b.score-a.score||(b.note.modified??0)-(a.note.modified??0)||a.note.path.localeCompare(b.note.path,'fr'));
}

const commonWords=new Set('alors aussi auteur avant avec avoir cette comme dans dehors devient donc elle elles encore entre etre faire faut heure leur leurs meme mots nous notre page parce parte peut plus pour quel quelle sans selon seul sous sur tous tout tres vers voici votre vous work note notes fichier projet projets document asterelle the this that from have which with into were when will'.split(' '));
const subjects=new WeakMap();
const subjectWords=value=>new Set((relaxed(value).match(/[\p{L}][\p{L}\p{M}-]{3,}/gu)||[]).filter(word=>!commonWords.has(word)));

function subject(note) {
  const cached=subjects.get(note);
  if(cached?.text===note.text&&cached?.path===note.path) return cached;
  const metadata=frontmatter.exec(note.text);
  const body=metadata?.index===0?note.text.slice(metadata[0].length):note.text;
  const clean=mask(body.slice(0,32_768)).replace(linkPattern,blank);
  const fields={text:note.text,path:note.path,tags:tagsOf(note),title:subjectWords(titleOf(note.path)),
    words:subjectWords(clean)};
  subjects.set(note,fields);
  return fields;
}

export function relatedNotes(source,notes) {
  const current=subject(source);
  const overlap=(a,b)=>[...a].filter(word=>b.has(word)).length;
  return notes.filter(note=>note.path!==source.path).map(note=>{
    const candidate=subject(note);
    const tags=overlap(current.tags,candidate.tags);
    const titles=overlap(current.title,candidate.title);
    const shared=overlap(current.words,candidate.words);
    return {note,score:tags*15+titles*7+(shared>=2?Math.min(shared,8):0)};
  }).filter(item=>item.score>0).sort((a,b)=>b.score-a.score||a.note.path.localeCompare(b.note.path,'fr'))
    .slice(0,4).map(({note})=>note);
}

export const pad = x => String(x).padStart(2,'0');
export const dayKey = (date = new Date()) => date.getFullYear()+'-'+pad(date.getMonth()+1)+'-'+pad(date.getDate());
export const fromDay = key => new Date(key+'T12:00:00');
export const shiftDay = (key,n) => {const date=fromDay(key); date.setDate(date.getDate()+n); return dayKey(date);};
export const formatDay = key => new Intl.DateTimeFormat('fr-FR',{weekday:'long',day:'numeric',month:'long'}).format(fromDay(key));
export const journalQuestions = {
  energy:'Qu’est-ce qui me donne de l’énergie aujourd’hui ?',
  focus:'Quelle est ma priorité de la journée ?',
  good:'Qu’est-ce qui s’est bien passé aujourd’hui ?',
  tomorrow:'Qu’est-ce que j’emporte pour demain ?',
};

export function dayPath(key,settings) {
  const [y,m,d] = key.split('-');
  const date = fromDay(key);
  const substitutions = {YYYY:y,YY:y.slice(2),MM:m,M:String(+m),DD:d,D:String(+d),MMMM:new Intl.DateTimeFormat('en',{month:'long'}).format(date),MMM:new Intl.DateTimeFormat('en',{month:'short'}).format(date),dddd:new Intl.DateTimeFormat('en',{weekday:'long'}).format(date)};
  const pattern = settings?.format || 'YYYY-MM-DD';
  const name = pattern.replace(/\[([^\]]+)\]|YYYY|MMMM|dddd|MMM|YY|MM|DD|M|D/g,(token,literal)=>literal ?? substitutions[token]);
  const folder = settings?.folder ?? 'Journal';
  return [folder.replace(/^\/+|\/+$/g,''),name+'.md'].filter(Boolean).join('/');
}

const journalPattern = /<!-- Asterelle journal début -->\n[\s\S]*?<!-- Asterelle journal fin -->/;
export function getJournal(text = '') {
  const block = text.match(journalPattern)?.[0];
  const raw = block?.match(/<!-- asterelle-data ([^\n]+) -->/)?.[1];
  try { return raw ? JSON.parse(decodeURIComponent(raw)) : {}; } catch { return {}; }
}

export function writeJournal(text, record) {
  const safe = value => String(value||'').split('\n').map(line=>'> '+line.replaceAll('<!--','&lt;!--')).join('\n');
  const state = encodeURIComponent(JSON.stringify(record)).replaceAll('-','%2D');
  const body = Object.entries(journalQuestions).filter(([id])=>record[id]?.trim()).map(([id,q])=>'### '+q+'\n\n'+safe(record[id])).join('\n\n');
  const section = '<!-- Asterelle journal début -->\n<!-- asterelle-data '+state+' -->\n## Journal Asterelle\n\n'+(record.mood?'Humeur : '+record.mood+'/5\n\n':'')+body+'\n<!-- Asterelle journal fin -->';
  if (journalPattern.test(text)) return text.replace(journalPattern,()=>section);
  return text+(text.endsWith('\n\n')?'':text.endsWith('\n')?'\n':'\n\n')+section+'\n';
}

export function markdown(text,resolve = ()=>null,{title}={}) {
  const inline = raw => {
    let output = '';
    let start = 0;
    const regex = new RegExp(linkPattern.source+'|`([^`]+)`|\\*\\*([^*]+)\\*\\*|\\*([^*]+)\\*','g');
    for (const match of raw.matchAll(regex)) {
      output+=escapeHtml(raw.slice(start,match.index));
      const [full,wiki,caption,url,code,strong,em] = match;
      if (code) output+='<code>'+escapeHtml(code)+'</code>';
      else if (strong || em) output+=strong?'<strong>'+escapeHtml(strong)+'</strong>':'<em>'+escapeHtml(em)+'</em>';
      else {
        const to = resolve(wiki||url,!!wiki);
        const label = escapeHtml(wiki?.split('|').at(-1) || caption || full);
        const anchor=blockTarget(wiki||url);
        output+=to ? '<button class="wiki-link" data-note="'+escapeHtml(to.path)+'"'+(anchor?' data-note-block="'+escapeHtml(anchor)+'"':'')+'>'+label+'</button>' : '<span class="muted" title="Lien non résolu">'+label+'</span>';
      }
      start = match.index+full.length;
    }
    return output+escapeHtml(raw.slice(start));
  };
  let fence = '', list = '', output = '';
  for (const [i,rawLine] of text.replace(/<!--[^]*?(?:-->|$)/g,value=>value.replace(/[^\n]/g,'')).split('\n').entries()) {
    let line=rawLine.replace(/\r$/,'');
    if(i===0&&title&&line==='# '+title) continue;
    const marker = line.match(/^\s*(```|~~~)/)?.[1];
    if (marker) {
      if (list) { output+='</'+list+'>'; list=''; }
      if (!fence) { output+='<pre><code>'; fence=marker; }
      else if (fence===marker) { output+='</code></pre>'; fence=''; }
      continue;
    }
    if (fence) { output+=escapeHtml(line)+'\n'; continue; }
    const marked=blockMarker(line);
    const anchor=marked?' id="note-block-'+escapeHtml(marked[1])+'" tabindex="-1"':'';
    if(marked) line=line.slice(0,marked.index);
    const item = line.match(/^\s*([-*+]|\d+\.) +(.*)$/);
    if (item) {
      const type = item[1].endsWith('.') ? 'ol' : 'ul';
      if (list!==type) { if(list) output+='</'+list+'>'; output+='<'+type+'>'; list=type; }
      const task = item[2].match(/^\[([ xX])\] (.*)$/);
      output+='<li'+anchor+'>'+ (task ? '<button class="tick '+(task[1]===' '?'':'done')+'" data-task="'+i+'" aria-label="Basculer cette tâche">'+(task[1]===' '?'':'✓')+'</button>'+inline(task[2]) : inline(item[2]))+'</li>';
      continue;
    }
    if (list) { output+='</'+list+'>'; list=''; }
    const heading = line.match(/^(#{1,6}) +(.*)$/);
    if (heading) { const level = heading[1].length; output+='<h'+level+anchor+'>'+inline(heading[2])+'</h'+level+'>'; }
    else if (/^\s*---+\s*$/.test(line)) output+='<hr>';
    else if (line.startsWith('> ')) output+='<blockquote'+anchor+'>'+inline(line.slice(2))+'</blockquote>';
    else if (line.trim()) output+='<p'+anchor+'>'+inline(line)+'</p>';
  }
  if (fence) output+='</code></pre>';
  if (list) output+='</'+list+'>';
  return output;
}

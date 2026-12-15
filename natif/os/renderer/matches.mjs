// Rapprochements privés, entièrement calculés à partir des textes ouverts.
// Les correspondances de vocabulaire restent distinctes des liens Markdown écrits.
import {plain, strip, title, MAX_FILES} from './memory.mjs'

const common=new Set(('dans pour avec sans depuis sous mais quand alors aussi quand plus cette apres comme avant rien tout tous tous toute toutes chez deja sont leur leurs elles tres plus puis etre fait fait faire entre afin vers note notes liens sujet jour titre ajout exemple fichier reference references voir sources texte autres autre ici suite points idee idees documents liste travail par quoi dont vous nous cette celui ceux sera faut faire prochaine quel comment bien chaque dire fois').split(' '))
function vocabulary(row){
  const words=new Map()
  const add=(text,boost)=>{
    const parts=strip(text).match(/[\p{L}][\p{L}\d'-]{3,48}/gu)||[]
    for(const word of parts){
      const token=word.replace(/^([dl]['’])/,'').replace(/[-']+$/,'').replace(/(?<=.{4})s$/,'')
      if(token.length<4||common.has(token))continue
      words.set(token,Math.max(words.get(token)||0,boost))
      if(words.size>=96)break
    }
  }
  add(row.title,3)
  add(plain(String(row.note.text||'').slice(0,2000).replace(/\[\[[^\]]+\]\]/g,' ')),1)
  return words
}
export async function suggestions(m,path,{stop=()=>false,pause=()=>new Promise(resolve=>setTimeout(resolve,0)),progress=()=>{}}={}){
  const row=m.byPath.get(path)
  if(!row)return []
  const reference=vocabulary(row)
  if(!reference.size)return []
  const frequencies=new Map()
  const hits=[]
  let scanned=0, next=performance.now()+7
  for(const candidate of m.recent){
    if(stop())return []
    const words=vocabulary(candidate), matches=[]
    for(const [w,score] of words){
      if(!reference.has(w))continue
      frequencies.set(w,(frequencies.get(w)||0)+1)
      matches.push({word:w,weight:reference.get(w)+score})
    }
    if(matches.length&&candidate!==row&&!m.neighbors.get(path).has(candidate.path))hits.push({row:candidate,matches})
    scanned++
    if(performance.now()>=next){
      progress(scanned,m.byPath.size)
      await pause()
      next=performance.now()+7
    }
  }
  if(stop())return []
  const picked=[]
  for(const hit of hits){
    const terms=hit.matches.filter(x=>frequencies.get(x.word)<=Math.max(3,scanned*.55))
      .map(x=>({...x,rank:x.weight*(1+Math.log(scanned/frequencies.get(x.word)))}))
      .sort((a,b)=>b.rank-a.rank).slice(0,4)
    if(!terms.length)continue
    const weight=terms.reduce((s,x)=>s+x.rank,0)*(hit.row.group===row.group?1:1.24)
    picked.push({row:hit.row,weight,reasons:terms.map(x=>x.word)})
  }
  return picked.sort((a,b)=>b.weight-a.weight||a.row.title.localeCompare(b.row.title,'fr')).slice(0,8)
}

export function readGroup(m,path){
  const row=m.byPath.get(path)
  if(!row||!path.startsWith('Mémoire/Dossiers/'))return null
  const body=row.note.text.slice(0,20000)
  const docs=body.match(/^## Documents à consulter\s*$([\s\S]*?)(?=^## |(?![\s\S]))/m)?.[1]||''
  const refs=new Set()
  for(const line of docs.split(/\r?\n/)){
    const target=line.match(/^-\s+\[\[([^\]|#]+)(?:\|[^\]]+)?\]\]\s*$/)?.[1]
    if(target)refs.add(target.replace(/\.md$/i,'')+'.md')
    if(refs.size>MAX_FILES)break
  }
  const paths=[...refs]
  return {path,title:title(path),paths,missing:paths.filter(p=>!m.byPath.has(p)),valid:paths.length>0&&paths.length<=MAX_FILES}
}

// Une page bornée, même pour une chaîne traversant plusieurs milliers de notes.
export function itinerary(rows,offset=0,size=16){
  const n=Math.max(1,Math.min(32,Math.floor(size)||16))
  const start=Math.floor(Math.max(0,Math.min(rows.length-1,Number(offset)||0))/n)*n
  return {start,items:rows.slice(start,start+n),before:start?start-n:null,after:rows.length>start+n?start+n:null}
}

// Une carte pour découvrir les rapprochements que l’utilisateur n’a pas encore écrits.
import {esc,count} from './pieces.mjs'
import {link,title,nice} from './memory.mjs'
import {suggestions} from './matches.mjs'

const coords=[[105,77],[437,66],[146,239],[469,215],[280,32],[56,162],[332,263],[529,128]]
function network(row, hits, chosen){
  const paths=hits.map(({row:item},i)=>{
    const [x,y]=coords[i]
    const lit=i===chosen
    const radius=lit?7:4
    return `<g data-lit="${lit}">
      <path d="M288 146 Q${Math.round(288+(x-288)*.26)} ${y<146?y+55:y-55} ${x} ${y}" />
      <circle cx="${x}" cy="${y}" r="${radius*2.7}" opacity=".13"/>
      <circle cx="${x}" cy="${y}" r="${radius}"/>
      <text x="${x}" y="${y-14}">${i+1} · ${esc(short(item.title))}</text>
    </g>`
  }).join('')
  return `<svg class="os-relations" viewBox="0 0 576 294" aria-hidden="true">
   <g class="os-rel-orbits" transform="rotate(-12 288 146)"><ellipse cx="288" cy="146" rx="128" ry="76"/><ellipse cx="288" cy="146" rx="224" ry="100"/></g>
   ${paths}<g data-lit="true"><circle cx="288" cy="146" r="44" opacity=".045"/><circle cx="288" cy="146" r="26" opacity=".12"/><circle cx="288" cy="146" r="11"/>
   <path fill="#fff9ee" stroke="none" d="M288 135L290 144L299 146L290 148L288 157L286 148L277 146L286 144Z"/>
   <text x="288" y="185">${esc(short(row.title))}</text></g>
  </svg>`
}
const short=s=>s.length>13?s.slice(0,12)+'…':s
export function mountRelations(os){
  const {show,button:b,icon,actions:a,sheet}=os
  let sequence=0,source=null,results=[],memory,chosen=0
  const get=selector=>sheet.querySelector(selector)
  const rendered=()=>os.panel==='relations'&&get('#os-orbits')
  function display(index){
    if(!rendered())return
    if(memory!==os.memory){a.relations(source.path);return}
    chosen=index
    const hit=results[chosen]
    if(!hit)return
    get('#os-orbits').innerHTML=network(source,results,chosen)
    get('#os-rel-pick').innerHTML=results.map(({row},i)=>b('rel-item',(i+1)+' · '+row.title,'','',i,'aria-pressed="'+(i===chosen)+'"')).join('')
    get('#os-rel-detail').innerHTML=`<div class="os-link-story">
      <small>${esc(hit.row.group)} · ${count(hit.row.degree,'lien')}</small>
      <h3>${esc(hit.row.title)}</h3>
      <p>${esc(nice(hit.row.note.text))}</p>
      <strong>En commun</strong> ${hit.reasons.map(word=>'<span>'+esc(word)+'</span>').join(' ')}
    </div>
    <footer class="os-footer">${b('note','Lire la note','file','',hit.row.path)}${b('rel-duo','Interroger le Duo','split')}${b('rel-bridge','Créer une note-pont','link','os-primary')}</footer>`
  }
  async function explore(path){
    const id=++sequence
    memory=os.memory
    source=memory.byPath.get(path)||memory.byPath.get(os.selected())||memory.byPath.get([...os.selection][0])||memory.recent[0]
    if(!source){
      show('relations','Correspondances','<p>Crée quelques notes pour comparer leurs contenus.</p>'+b('create','Créer une note','plus','os-primary'))
      return
    }
    const start=source.path
    results=[];chosen=0
    show('relations','Correspondances',`<div class="os-rel-origin"><span>${icon('graph')} ${esc(source.title)}</span>${b('rel-choose','Changer de note','search')}</div>
      <p>Ces notes partagent des mots avec celle du départ, sans lien direct dans l’Atlas. Calcul local, sans IA.</p>
      <div id="os-orbits"><progress aria-label="Comparer les textes du coffre"></progress></div>
      <div id="os-rel-pick" class="os-row" role="group" aria-label="Notes rapprochées"></div>
      <div id="os-rel-detail" aria-live="polite"></div>`)
    const stop=()=>id!==sequence||!rendered()||memory!==os.memory
    const hits=await suggestions(memory,start,{stop,progress:(value,max)=>{
      const progress=get('#os-orbits progress')
      if(progress){progress.max=max;progress.value=value}
    }})
    if(id!==sequence||!rendered())return
    if(memory!==os.memory)return explore(start)
    results=hits
    if(!hits.length){
      get('#os-orbits').innerHTML=`<div class="os-callout">${icon('graph')}<div><strong>Pas de rapprochement évident</strong><p>Le texte est trop court, les mots trop courants ou les notes déjà reliées. Essaie une autre note.</p></div></div>`
      return
    }
    display(0)
  }
  function chosenPair(){
    const match=results[chosen]
    if(memory!==os.memory||!match)throw Error('Le coffre a changé. Relance la comparaison.')
    return [source.path,match.row.path]
  }
  Object.assign(a,{
    relations:explore,
    'rel-choose':()=>os.explore('','related'),
    'rel-item':i=>{display(Number(i));get('#os-rel-pick [aria-pressed=true]')?.focus({preventScroll:true})},
    'rel-duo':()=>{
      const [x,y]=chosenPair()
      os.selection=new Set([x,y]);os.draw();os.refresh()
      os.compose('duo','Ces textes partagent les mots « '+results[chosen].reasons.join(' », « ')+' ». Ont-ils vraiment un rapport ? Cite les passages correspondants et signale les fausses pistes.')
    },
    'rel-bridge':()=>{
      const [x,y]=chosenPair()
      os.capture('## Deux points de départ\n\n- '+link(x)+'\n- '+link(y)+'\n\n## Mots à explorer\n\n'+results[chosen].reasons.join(', ')+'\n\n## Mon hypothèse\n\n',title(x)+' et '+title(y),'Mémoire/Passerelles','bridge')
    }
  })
}

export const esc=value=>String(value??'').replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'})[c])
export const count=(n,unit)=>new Intl.NumberFormat('fr').format(n)+' '+unit+(n>1?'s':'')
export const names={claude:'Claude Code',codex:'Codex',duo:'Duo',assistant:'Assistant',local:'Recherche locale'}
export function star(size=30){
  return `<svg class="os-star" width="${size}" height="${size}" viewBox="0 0 40 40" aria-hidden="true">
   <path fill="#fff2d6" d="M20 0C23 15 24 16 40 20C24 23 23 25 20 40C17 25 16 23 0 20C16 16 17 15 20 0Z"/>
   <path fill="#e69b91" d="M20 0L20 20L40 20C24 16 23 15 20 0M0 20L20 20V40C17 25 16 23 0 20Z"/>
   <path fill="#fbceb9" d="M20 20L40 20C24 23 23 25 20 40Z"/><path fill="#fff9ef" d="M20 9L22 18L31 20L22 22L20 31L18 22L9 20L18 18Z"/>
  </svg>`
}
const strokes={
  north:'M12 20V4m-7 7 7-7 7 7',
  down:'m6 9 6 6 6-6',
  apps:'M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z',
  route:'M7 6a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0zm0 0h9.5a3 3 0 0 1 0 6h-9a3 3 0 0 0 0 6H17m5 0a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0z',
  dots:'M5 11a1 1 0 1 0 .001 0M12 11a1 1 0 1 0 .001 0M19 11a1 1 0 1 0 .001 0',
  jewel:'m12 2 9 5v10l-9 5-9-5V7zm0 20V12l9-5M3 7l9 5',
  sliders:'M3 7h3m5 0h10M3 17h10m5 0h3M11 7a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0zm7 10a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0z',
  edit:'M13 5H5a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-8M17 3l4 4-10 10-5 1 1-5z',
  layers:'M2 7l10-5 10 5-10 5zm0 5 10 5 10-5M2 17l10 5 10-5',
  graph:'M9 5a2 2 0 1 0 4 0 2 2 0 1 0-4 0M2 15a2 2 0 1 0 4 0 2 2 0 1 0-4 0M17 12a2 2 0 1 0 4 0 2 2 0 1 0-4 0m-9 7a2 2 0 1 0 4 0 2 2 0 1 0-4 0M5 13l5-6m3 0 4.5 4M6 16l2.5 2M12 18l5.5-5M11 7l-1 10',
  chevronRight:'m9 6 6 6-6 6',
  back:'M20 12H4m7-7-7 7 7 7',
  stop:'M6 6h12v12H6z',
  eye:'M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12zm7 0a3 3 0 1 0 6 0 3 3 0 1 0-6 0',
  lock:'M6 10V7a6 6 0 0 1 12 0v3M5 10h14a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7a2 2 0 0 1 2-2zm7 5v2',
  split:'M3 12h4a5 5 0 0 0 5-5v0a2 2 0 0 1 2-2h6m-4-3 4 3-4 3M7 12a5 5 0 0 1 5 5 2 2 0 0 0 2 2h6m-4-3 4 3-4 3',
  add:'M4 4h16v16H4zM8 12h8m-4-4v8',
  screen:'M3 4h18v13H3zm9 13v4m-5 0h10'
}
export function elements(api){
  const icon=id=>Object.hasOwn(strokes,id)?`<svg aria-hidden="true" class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"><path d="${strokes[id]}"/></svg>`:api.icon(id)
  const button=(act,text,symbol='',className='',value='',attrs='')=>`<button type="button" class="os-btn ${className}" data-os="${esc(act)}" data-arg="${esc(value)}" ${attrs}>${symbol?icon(symbol):''}${text?' <span>'+esc(text)+'</span>':''}</button>`
  const tool=(act,label,symbol,value='',extra='')=>button(act,'',symbol,'os-tool '+extra,value,`title="${esc(label)}" aria-label="${esc(label)}"`)
  return {icon,button,tool}
}
export function stamp(timestamp){
  const date=new Date(timestamp)
  if(Number.isNaN(date.valueOf()))return ''
  const delta=(Date.now()-date)/60000
  if(delta>=0&&delta<60)return delta<2?'À l’instant':'Il y a '+Math.floor(delta)+' min'
  return date.toLocaleDateString('fr',{day:'numeric',month:'short'})
}
export function mapSvg(memory){
  const groups=memory.hubs.slice(0,7)
  const centers=[[.54,.48],[.22,.55],[.72,.24],[.79,.72],[.34,.19],[.42,.84],[.12,.31]]
  const colors=['#ffc28f','#ffdfb4','#f39eaa','#f9b9d1','#bfbded','#f6af87','#a0e3d6']
  const xy=new Map()
  groups.forEach((g,i)=>{
    const rows=[...memory.groups.get(g.name)].sort((a,b)=>b.degree-a.degree).slice(0,20)
    const [x,y]=centers[i]
    rows.forEach((row,n)=>{
      const r=n===0?0:8+Math.sqrt(n)*5.8, a=n*2.4+i*.7
      xy.set(row.path,{x:Math.round(x*274+Math.cos(a)*r*1.23),y:Math.round(y*141+Math.sin(a)*r*.92),c:colors[i],r:n===0?3.5:Math.min(2.4,1+row.degree*.15)})
    })
  })
  let curves='',nodes='',n=0
  for(const [a,b] of memory.edges) {
    const p=xy.get(a),q=xy.get(b)
    if(!p||!q||n>=235)continue
    curves+=`<path d="M${p.x} ${p.y} Q${(p.x+q.x)/2} ${(p.y+q.y)/2-Math.abs(q.x-p.x)*.13} ${q.x} ${q.y}"/>`;n++
  }
  for(const point of xy.values()){
    const {x,y,r,c}=point
    nodes+=`<circle cx="${x}" cy="${y}" r="${r*3}" fill="${c}" opacity=".115"/><circle cx="${x}" cy="${y}" r="${r}" fill="${c}"/>`
  }
  return `<svg class="os-network" aria-hidden="true" viewBox="0 0 274 141"><g fill="none" stroke="#ffe0bf" stroke-opacity=".38" stroke-width=".7">${curves}</g>${nodes}</svg>`
}

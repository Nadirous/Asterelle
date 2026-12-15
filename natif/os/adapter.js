// Adaptateur 0.8.3, ajouté en fin de module par install.mjs. Aucune API sur window.
import { mountDesktop as osMountDesktop } from '../os/desktop.mjs'
var osDesktop
// Les raccourcis réutilisent les commandes, modèles et autorisations de l'application.
const osProvider = Object.freeze({
  state(){
    return {
      view:G.view, key:G.vault?.key, vault:G.vault?.name, demo:!!G.vault?.demo,
      notes:G.notes, edges:G.index.edges, drafts:G.drafts, selection:G.selected, project:G.activeProject,
      atlas:G.atlasSelection, reduced:$.reduced||G.power, agents:UA(Pj.live), isDesktop:ok
    }
  },
  day(){
    const today=E()
    return {today, events:$i(Da(G.vault?.key),today,et(today,7)), tasks:mi(Dj())}
  },
  recent:()=>mM.recentPaths(),
  icon:D,
  notify:Y,
  native:ok?H:null,
  project:path=>L(path),
  readPreference:(name,fallback)=>O.read('os-'+name,fallback),
  setPreference:(name,value)=>O.write('os-'+name,value),
  close:Q,
  action:(name,value)=>{
    if(!Object.hasOwn(kj,name))throw Error('Cette commande n’est pas disponible dans cette vue.')
    return kj[name](value)
  },
  navigate:iA,
  openNote:sA,
  openProject:aA,
  focusNote:path=>{if(G.atlasQuery)zAgQ('');cA(path)},
  atlasQuery:value=>{X('atlas');zAgQ(value)},
  async createNote(key,path,text){
    if(!key||key!==G.vault?.key||J(path)||G.drafts.has(path))throw Error('Le coffre ou le fichier a changé. Vérifie le titre avant de recommencer.')
    if(Pk(text).byteLength>4000000)throw Error('La note est trop longue.')
    await gA(path,text)
    if(key!==G.vault?.key)throw Error('La note a été enregistrée dans le coffre précédent.')
    return path
  },
  async updateNote(key,source,text){
    if(!key||key!==G.vault?.key||!J(source.path)||J(source.path).rev!==source.rev||G.drafts.has(source.path))throw Error('La note a changé. Vérifie sa dernière version.')
    if(Pk(text).byteLength>4000000)throw Error('La note est trop longue.')
    await gA(source.path,text,source.rev)
  },
  async complete(task,key){
    if(G.vault?.key!==key||!J(task.note.path)||J(task.note.path).rev!==task.note.rev||G.drafts.has(task.note.path))throw Error('La tâche a changé. Relis la note avant de la cocher.')
    await Ej(task.note.path,task.index)
  },
  async refreshVault(){return hA()},
  assistant(text){
    if(Ij.prompt?.trim()&&Ij.prompt!==text)throw Error('Un brouillon attend dans l’Assistant. Termine-le avant de préparer un autre message.')
    Ij.prompt=text
    X('assistant')
    const field=B('#ai-prompt')
    if(field){field.value=text;field.focus()}
  },
  mission(goal,path){
    const view=G.view
    const projectPath=Fm(path||'')?.path||(!gk.has(view)?G.activeProject:'')
    X('coworking')
    Pj.prepareMission({view,projectPath,notePath:path||''})
    const field=B('#cowork-mission-goal')
    if(field&&goal){field.value=goal;field.dispatchEvent(new Event('input',{bubbles:true}));field.focus()}
  }
})
osDesktop=osMountDesktop(osProvider)
for(const name of ['bureau','memory','route','duo','accounts','share','personalize']){
  kj['os-'+name]=()=>{Q();osDesktop.run(name)}
}
osDesktop.refresh()

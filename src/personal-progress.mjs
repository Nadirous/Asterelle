import { dayKey, escapeHtml as e } from './model.mjs';

const captions={tasks:'Tâches terminées',notes:'Notes du coffre',projects:'Projets créés'};
const color={tasks:'#7e62be',notes:'#6b9b89',projects:'#bc8075'};
const valid=value=>Number.isSafeInteger(value)&&value>=1&&value<=100000;

export class PersonalProgress {
  constructor({modal,show,context,store,measures}) {Object.assign(this,{modal,show,context,store,measures});}

  open() {
    const vault=this.context(),key='personal-progress:'+vault;
    if(!vault) return;
    const value=this.store.read(key,{}),targets=value.targets||{},day=dayKey(),now=this.measures();
    const history=[...(Array.isArray(value.history)?value.history:[]).filter(row=>row.day!==day),{day,...now}].slice(-30);
    this.store.write(key,{targets,history});
    this.show('personal-progress','Mon suivi','<div class="section-stack" data-personal-progress><form class="section-stack">'+ 
      '<div class="personal-progress-cards">'+Object.entries(captions).map(([id,label])=>{
        const goal=valid(targets[id])?targets[id]:10;
        return '<article><h3>'+e(label)+'</h3><p><strong>'+now[id]+'</strong> sur '+goal+'</p><progress aria-label="'+e(label)+'" max="'+goal+'" value="'+Math.min(goal,now[id])+'" style="--track:'+color[id]+'"></progress>'+ 
          '<label class="field">Mon objectif · '+e(label)+'<input type="number" name="'+id+'" min="1" max="100000" step="1" value="'+goal+'" required></label></article>';
      }).join('')+'</div><button class="button primary" type="submit">Garder mes objectifs</button></form>'+ 
      '<details><summary>Mes repères dans le temps</summary><ul>'+history.slice().reverse().map(row=>'<li>'+e(row.day)+' · '+row.tasks+' tâches · '+row.notes+' notes · '+row.projects+' projets</li>').join('')+'</ul></details>'+ 
      '<p class="small-copy" role="status"></p></div>');
    const root=this.modal.querySelector('[data-personal-progress]');
    root.querySelector('form').addEventListener('submit',event=>{
      event.preventDefault();
      const status=root.querySelector('[role=status]');
      if(vault!==this.context()) {status.textContent='Le coffre actif a changé.';return;}
      const next=Object.fromEntries([...new FormData(event.currentTarget)].map(([key,value])=>[key,Number(value)]));
      if(!Object.values(next).every(valid)) {status.textContent='Vérifie les objectifs.';return;}
      this.store.write(key,{targets:next,history});this.open();
    });
  }
}

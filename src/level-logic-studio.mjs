import { escapeHtml as e } from './model.mjs';
import { position } from './level-runtime.mjs';
import { collectibleFields, freshLogic, itemFields, logicActions, logicComparisons, logicEvents, logicScopes,
  readLogic, ruleFields, switchFields, variableFields, zoneFields } from './level-logic.mjs';

const control=(key,label,value='',style='button')=>'<button class="'+style+'" type="button" data-level-logic="'+key+'" data-value="'+e(value)+'">'+e(label)+'</button>';
const input=(name,label,value='',attrs='')=>'<label class="field">'+e(label)+'<input name="'+name+'" value="'+e(value)+'" '+attrs+'></label>';
const num=(name,label,value,range='')=>input(name,label,value,'type="number" step="any" '+range);
const select=(name,label,rows,value)=>'<label class="field">'+e(label)+'<select name="'+name+'" aria-label="'+e(label)+'">'+
  Object.entries(rows).map(([id,title])=>'<option value="'+e(id)+'"'+(String(value)===id?' selected':'')+'>'+e(title)+'</option>').join('')+'</select></label>';
const fieldsOf=rows=>Object.fromEntries(rows.map(row=>[row.id,row.name]));
const cellName=(level,cell)=>position(level,cell).map(value=>value+1).join(', ');
const categories={variable:'Variable',zone:'Zone',rule:'Règle',switch:'Interrupteur',item:'Objet du sac',collectible:'Cristal conditionnel',bag:'Sac du personnage'};
const lists={variable:'variables',zone:'zones',rule:'rules',switch:'switches',item:'items',collectible:'collectibles'};
const conditionMark=(logic,value={})=>{
  const mode=value.item?'item':value.variable?'variable':'none';
  return select('condition-mode','Condition',{'none':'Aucune','variable':'Valeur d’une variable','item':'Objet dans le sac'},mode)+
    '<div data-condition="variable">'+select('condition-variable','Variable à vérifier',{'':'Choisir…',...fieldsOf(logic.variables)},value.variable||'')+
    select('condition-compare','Comparaison',logicComparisons,value.compare||'gte')+num('condition-value','Valeur attendue',value.value??1)+'</div>'+
    '<div data-condition="item">'+input('condition-item','Nom de l’objet attendu',value.item||'','maxlength="80" placeholder="Ex. Clé lunaire"')+'</div>';
};

export const logicPanel='<details class="level-checks" id="level-logic"><summary>Mécaniques sans code</summary>'+
  '<div class="field-line level-logic-actions">'+control('variable','Ajouter une variable')+
  control('rule','Ajouter une règle')+control('zone-corner','Marquer le début de la zone')+control('zone','Tracer la zone')+
  control('switch','Relier un interrupteur')+control('item','Nommer l’objet du sac')+
  control('collectible','Régler la collecte du cristal')+control('bag','Régler le sac')+'</div><div class="level-logic-list"></div></details>';

export class LevelLogicStudio {
  constructor({root,modal,show,close,notify,context,save}) {
    Object.assign(this,{root,modal,show,close,notify,context,save});
    root.addEventListener('click',event=>{
      const button=event.target.closest('button[data-level-logic]');
      if(!button) return;
      try {this.action(button.dataset.levelLogic,button.dataset.value);}
      catch(error) {this.notify(error.message);}
    });
    modal.addEventListener('change',event=>{
      const form=event.target.form;
      if(form?.matches('[data-level-logic-form]')) this.visibility(form);
    });
    modal.addEventListener('submit',event=>{
      if(!event.target.matches('[data-level-logic-form]')) return;
      event.preventDefault();
      try {this.submit(event.target,event.submitter?.name==='remove');} catch(error) {this.notify(error.message);}
    });
  }

  update(panel,record,index,playing) {
    if(!panel||!record?.level) return;
    const {level}=record,logic=level.logic||freshLogic();
    const available={switch:level.layers.objects[index]==='switch',item:level.layers.objects[index]==='item',
      collectible:level.layers.objects[index]==='crystal'};
    for(const node of panel.querySelectorAll('button[data-level-logic]')) {
      const kind=node.dataset.levelLogic;
      if(!node.closest('.level-logic-actions')) continue;
      node.disabled=!!playing||!!record.conflict||available[kind]===false||kind==='zone'&&this.corner?.path!==record.path;
    }
    const rows=[
      ...logic.variables.map(row=>['variable',row.id,row.name+' · '+logicScopes[row.scope]+' · départ '+row.initial]),
      ...logic.zones.map(row=>['zone',row.id,row.name+' · '+row.min.map(x=>x+1).join(', ')+' à '+row.max.map(x=>x+1).join(', ')]),
      ...logic.rules.map(row=>['rule',row.id,logicEvents[row.trigger]+' → '+logicActions[row.action]]),
      ...logic.switches.map(row=>['switch',row.cell,'Interrupteur '+cellName(level,row.cell)+' → '+row.gates.map(cell=>cellName(level,cell)).join(' / ')]),
      ...logic.items.map(row=>['item',row.cell,row.label+' · case '+cellName(level,row.cell)]),
      ...logic.collectibles.map(row=>['collectible',row.cell,'Cristal conditionnel · case '+cellName(level,row.cell)]),
    ];
    const html=(this.corner?.path===record.path?'<p class="small-copy">Premier coin · '+e(cellName(level,this.corner.index))+
      '. Place le curseur sur le deuxième coin.</p>':'')+(rows.length?'<ul>'+rows.map(([kind,value,name])=>
        '<li><span>'+e(name)+'</span>'+control(kind,'Modifier',value,'text-button')+'</li>').join('')+'</ul>':
      '<p class="small-copy">Place des objets et configure leurs règles. L’outil Sélection permet de tracer une zone sans peindre.</p>');
    const target=panel.querySelector('.level-logic-list');
    if(target.dataset.markup!==html){target.dataset.markup=html;target.innerHTML=html;}
  }

  action(kind,value) {
    const {record,index,playing}=this.context();
    if(playing||!record?.level||record.conflict) return;
    if(kind==='zone-corner') {
      this.corner={path:record.path,index};
      this.update(this.root.querySelector('#level-logic'),record,index,playing);
      return;
    }
    const {level}=record,logic=level.logic||freshLogic();
    const list=logic[lists[kind]];
    const selectedCell=value===''?index:Number(value);
    const row=list?.find(item=>value!==''?String(item.id??item.cell)===value:item.cell===index);
    const gates=Object.fromEntries(level.layers.walls.flatMap((tile,cell)=>tile==='gate'?[[cell,'Porte '+cellName(level,cell)]]:[]));
    let body;
    if(kind==='variable') body=input('name','Nom de la variable',row?.name||'','maxlength="60" required')+
      select('scope','Périmètre',logicScopes,row?.scope||'level')+num('initial','Valeur de départ',row?.initial??0);
    if(kind==='zone') body=input('name','Nom de la zone',row?.name||'','maxlength="90" required')+
      input('prompt','Invitation à interagir',row?.prompt||'','maxlength="110" placeholder="Ex. Parler au guide"')+
      '<p class="small-copy">'+e(row?'Modifie le nom et le texte de la zone.':
        'Coins '+cellName(level,this.corner?.index??index)+' et '+cellName(level,index))+'.</p>';
    if(kind==='switch') body=select('mode','Résultat à chaque passage',{open:'Ouvrir',toggle:'Alterner ouvert et fermé'},row?.mode||'open')+
      '<fieldset class="scene-triple"><legend>Portes liées</legend>'+Object.entries(gates).map(([cell,title])=>
        '<label class="level-check"><input type="checkbox" name="gate" value="'+cell+'"'+(row?.gates.includes(Number(cell))?' checked':'')+'> '+e(title)+'</label>').join('')+'</fieldset>';
    if(kind==='item') body=input('label','Nom de l’objet',row?.label||'','maxlength="80" required');
    if(kind==='collectible') body=conditionMark(logic,row?.condition||{item:''});
    if(kind==='bag') body=num('slots','Nombre de places dans le sac',logic.slots,'min="1" max="8"');
    if(kind==='rule') body=select('trigger','Déclencheur',logicEvents,row?.trigger||'begin')+
      '<div data-trigger="zone">'+select('zone','Zone concernée',{'':'Choisir…',...fieldsOf(logic.zones)},row?.zone||'')+'</div>'+
      select('action','Action de la règle',logicActions,row?.action||'message')+
      '<div data-action-fields="message">'+input('message','Message',row?.message||'','maxlength="180"')+'</div>'+
      '<div data-action-fields="value">'+select('variable','Variable à modifier',{'':'Choisir…',...fieldsOf(logic.variables)},row?.variable||'')+
      num('value','Valeur',row?.value??1)+'</div>'+
      '<div data-action-fields="gate">'+select('destination','Porte de la règle',{'':'Choisir…',...gates},row?.gate??'')+'</div>'+
      '<details><summary>Condition facultative</summary>'+conditionMark(logic,row?.condition)+'</details>';
    if(!body) return;
    this.editing={kind,row,index:selectedCell,path:record.path,text:record.text,first:this.corner?.path===record.path?this.corner.index:index};
    this.show('level-logic-editor',categories[kind],'<form class="section-stack" data-level-logic-form>'+body+
      '<div class="dialog-actions">'+(row?'<button name="remove" class="button ghost" type="submit" formnovalidate>Retirer</button>':'')+
      '<button class="button primary" type="submit">Enregistrer</button></div></form>');
    this.visibility(this.modal.querySelector('[data-level-logic-form]'));
  }

  visibility(form) {
    if(form.elements.trigger) form.querySelector('[data-trigger=zone]').hidden=!['enter','interact'].includes(form.elements.trigger.value);
    for(const node of form.querySelectorAll('[data-action-fields]')) {
      const kind=form.elements.action.value;
      node.hidden=!(node.dataset.actionFields==='message'?kind==='message':node.dataset.actionFields==='value'?
        ['set','add'].includes(kind):['open','close'].includes(kind));
    }
    for(const node of form.querySelectorAll('[data-condition]')) node.hidden=node.dataset.condition!==form.elements['condition-mode'].value;
  }

  submit(form,remove) {
    const edit=this.editing,{record,playing}=this.context();
    if(!edit||playing||!record?.level||record.conflict||record.path!==edit.path||record.text!==edit.text) throw new Error('Rouvre la règle dans le niveau actif.');
    const {kind,row,index}=edit;
    const level={...record.level};
    const logic=structuredClone(level.logic||freshLogic());
    const data=new FormData(form),fields=Object.fromEntries(data);
    const choice=fields['condition-mode'];
    const condition=choice==='item'?{item:fields['condition-item']}:choice==='variable'?
      {variable:fields['condition-variable'],compare:fields['condition-compare'],value:fields['condition-value']}:null;
    const key=lists[kind];
    if(kind==='bag') {
      const slots=Number(fields.slots);
      if(!Number.isInteger(slots)||slots<1||slots>8) throw new Error('Choisis de une à huit places.');
      logic.slots=slots;
    } else if(remove&&row) logic[key]=logic[key].filter(entry=>(entry.id??entry.cell)!==(row.id??row.cell));
    else {
      const cells={...fields,id:row?.id||crypto.randomUUID(),cell:index,condition};
      const next={
        variable:()=>variableFields(cells),
        zone:()=>zoneFields({...cells,first:row?row.min[1]*level.width+row.min[0]:edit.first,last:row?row.max[1]*level.width+row.max[0]:index},level),
        switch:()=>switchFields({...cells,gates:data.getAll('gate')},level),
        item:()=>itemFields(cells,level),
        collectible:()=>collectibleFields(cells,level,logic),
        rule:()=>ruleFields({...cells,gate:fields.destination},level,logic),
      }[kind]();
      logic[key]=row?logic[key].map(entry=>(entry.id??entry.cell)===(row.id??row.cell)?next:entry):[...logic[key],next];
    }
    level.logic=readLogic(logic,level);
    if(kind==='zone') this.corner=null;
    if(this.save(level)) this.notify('Mécaniques enregistrées.');
    this.close();
  }
}

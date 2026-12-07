import { dayKey, escapeHtml as e, fromDay } from './model.mjs';

export const tablesPath='Données/Tables.md';
const block=/^```asterelle-tables\r?\n([\s\S]*?)^\x60{3}[ \t]*(?=\r?$)/m;
export const types={text:'Texte',number:'Nombre',date:'Date',choice:'Choix',check:'Case à cocher',relation:'Lien vers une autre table'};
const id=value=>typeof value==='string'&&/^[a-zA-Z0-9_-]{1,80}$/.test(value);
const clean=(value,max=180)=>String(value??'').trim().slice(0,max);
const list=(value,size)=>Array.isArray(value)?value.slice(0,size):[];
const options=value=>[...new Set(clean(value,2500).split('\n').map(line=>clean(line,90)).filter(Boolean))].slice(0,20);

export function tableField(source,identifier) {
  const name=clean(source.name),type=source.type;
  if(!id(identifier)||!name||!Object.hasOwn(types,type)) throw new Error('Choisis un nom et un type de champ.');
  const extra={};
  if(type==='choice') {
    extra.options=Array.isArray(source.options)?options(source.options.join('\n')):options(source.options);
    if(extra.options.length<2) throw new Error('Renseigne au moins deux valeurs possibles.');
  }
  if(type==='number') {
    extra.min=source.min===''||source.min==null?null:Number(source.min);
    extra.max=source.max===''||source.max==null?null:Number(source.max);
    if((extra.min!==null&&!Number.isFinite(extra.min))||(extra.max!==null&&!Number.isFinite(extra.max))||
      (extra.min!==null&&extra.max!==null&&extra.max<extra.min)) throw new Error('Vérifie le minimum et le maximum.');
  }
  if(type==='relation') {
    extra.target=clean(source.target,80);
    if(!id(extra.target)) throw new Error('Choisis la table liée.');
  }
  return {id:identifier,name,type,required:source.required===true||source.required==='on',...extra};
}

export function tablesFrom(text) {
  const match=block.exec(text);
  if(!match) return [];
  try {
    return list(JSON.parse(match[1]),24).filter(row=>id(row?.id)&&clean(row.name)).map(row=>({id:row.id,name:clean(row.name),
      fields:list(row.fields,32).flatMap(field=>{try {return [tableField(field,field.id)];}catch{return [];}}),
      rows:list(row.rows,500).filter(item=>id(item?.id)&&clean(item.name)&&item.values&&typeof item.values==='object').map(item=>
        ({id:item.id,name:clean(item.name),values:Object.fromEntries(Object.entries(item.values).filter(([key,value])=>id(key)&&
          ['string','boolean','number'].includes(typeof value)))})),
    }));
  } catch {throw new Error('Les tables ne peuvent pas être lues dans le coffre.');}
}

export function writeTables(text,tables) {
  const data='```asterelle-tables\n'+JSON.stringify(tables)+'\n```';
  return block.test(text)?text.replace(block,()=>data):text.trimEnd()+'\n\n'+data+'\n';
}

export function validateValue(field,input,tables) {
  if(field.type==='check') {
    const value=input===true||input==='on';
    if(!value&&field.required) throw new Error('Coche « '+field.name+' ».');
    return value;
  }
  const value=clean(input,1000);
  if(!value) {
    if(field.required) throw new Error('Remplis « '+field.name+' ».');
    return '';
  }
  if(field.type==='number') {
    const next=Number(value.replace(',','.'));
    if(!Number.isFinite(next)||(field.min!=null&&next<field.min)||(field.max!=null&&next>field.max))
      throw new Error('« '+field.name+' » dépasse les limites du champ.');
    return next;
  }
  if(field.type==='date'&&(!/^\d{4}-\d{2}-\d{2}$/.test(value)||dayKey(fromDay(value))!==value)) throw new Error('Vérifie la date de « '+field.name+' ».');
  if(field.type==='choice'&&!field.options.includes(value)) throw new Error('Choisis une valeur pour « '+field.name+' ».');
  if(field.type==='relation'&&!tables.find(row=>row.id===field.target)?.rows.some(row=>row.id===value))
    throw new Error('Sélectionne un enregistrement valide pour « '+field.name+' ».');
  return value;
}

export function tableValues(table,tables,values) {
  return Object.fromEntries(table.fields.map(field=>[field.id,validateValue(field,values[field.id],tables)]));
}

export function makeFieldInput(field,tables,value) {
  const attributes=' name="'+field.id+'" aria-label="'+e(field.name)+'"'+(field.required?' required':'');
  if(field.type==='choice'||field.type==='relation') {
    const list=field.type==='choice'?field.options.map(choice=>[choice,choice]):(tables.find(row=>row.id===field.target)?.rows||[]).map(row=>[row.id,row.name]);
    return '<select'+attributes+'><option value="">Sélectionner</option>'+list.map(([id,label])=>
      '<option value="'+e(id)+'"'+(id===value?' selected':'')+'>'+e(label)+'</option>').join('')+'</select>';
  }
  if(field.type==='check') return '<input type="checkbox"'+attributes+(value?' checked':'')+'>';
  if(field.type==='number') return '<input type="number" step="any"'+attributes+(field.min!=null?' min="'+field.min+'"':'')+
    (field.max!=null?' max="'+field.max+'"':'')+' value="'+e(value)+'">';
  return '<input type="'+(field.type==='date'?'date':'text')+'" maxlength="1000"'+attributes+' value="'+e(value)+'">';
}

export function tableFormFile(table,tables) {
  const scope='asterelle-form:'+table.id;
  const file='<!doctype html><html lang="fr"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">'+
    '<meta http-equiv="Content-Security-Policy" content="default-src \'none\'; style-src \'unsafe-inline\'; script-src \'unsafe-inline\'; form-action \'none\'">'+ 
    '<title>'+e(table.name)+'</title><style>body{font:17px/1.5 system-ui;color:#241834;background:#f3eef8;max-width:45rem;margin:3rem auto;padding:0 1rem}'+
    'form{display:grid;gap:12px;padding:1rem;background:#fff;border-radius:1rem}label{display:grid;gap:.3rem}input,select,button{font:inherit;padding:.45rem;border:1px solid #977aad;border-radius:.4rem}'+
    'button{background:#e2d4f4;color:#311f4b;text-align:left;cursor:pointer}input[type=checkbox]{justify-self:start}</style><h1>'+e(table.name)+'</h1>'+ 
    '<form><label>Intitulé<input name="name" required maxlength="180"></label>'+table.fields.map(field=>'<label>'+e(field.name)+makeFieldInput(field,tables,'')+'</label>').join('')+
    '<button type="submit">Ajouter la réponse</button></form><p id="status" role="status"></p><button id="download" type="button">Télécharger les réponses JSON</button>'+ 
    '<script>const key='+JSON.stringify(scope)+';const status=document.getElementById("status");document.querySelector("form").addEventListener("submit",event=>{'+ 
    'event.preventDefault();const node=event.currentTarget;if(!node.reportValidity())return;try{const fields=Object.fromEntries(new FormData(node));'+ 
    'const name=fields.name.trim();if(!name){status.textContent="Indique un intitulé.";return;}delete fields.name;const records=JSON.parse(localStorage.getItem(key)||"[]");'+ 
    'if(records.length>=500){status.textContent="Le formulaire contient déjà 500 réponses.";return;}records.push({name,values:fields});localStorage.setItem(key,JSON.stringify(records));node.reset();status.textContent=records.length+" réponses conservées sur cet appareil.";}catch{status.textContent="Le navigateur ne permet pas de conserver cette réponse.";}});'+ 
    'document.getElementById("download").addEventListener("click",()=>{const records=JSON.parse(localStorage.getItem(key)||"[]");'+ 
    'const url=URL.createObjectURL(new Blob([JSON.stringify({table:'+JSON.stringify(table.id)+',records},null,2)],{type:"application/json"}));'+ 
    'const link=document.createElement("a");link.href=url;link.download="Reponses.json";link.click();setTimeout(()=>URL.revokeObjectURL(url),2000);});</script>';
  return file;
}

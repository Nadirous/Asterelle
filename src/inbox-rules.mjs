import { escapeHtml as e } from './model.mjs';

const normalized=value=>String(value??'').normalize('NFD').replace(/\p{M}/gu,'').toLocaleLowerCase('fr');
const safeFolder=value=>typeof value==='string'&&value.length<=280&&value.split('/').every(part=>part&&part!=='.'&&part!=='..'&&
  !/^[.]|[ .]$|[<>:"|?*\\\p{Cc}]/u.test(part));
export const cleanRules=rows=>Array.isArray(rows)?rows.slice(0,40).filter(row=>typeof row?.id==='string'&&
  typeof row.terms==='string'&&row.terms.trim()&&row.terms.length<=240&&safeFolder(row.folder)):[];
export const defaultInbox='Boîte de réception';
const terms=value=>normalized(value).split(',').map(word=>word.trim()).filter(Boolean);
export function inboxFolder(rules,text) {
  const content=normalized(text);
  return cleanRules(rules).find(row=>{
    const words=terms(row.terms);
    return words.length&&words.every(word=>content.includes(word));
  })?.folder||defaultInbox;
}

const button=(caption,action,id='')=>'<button type="button" class="button" data-inbox-rule="'+action+'" data-id="'+e(id)+'">'+e(caption)+'</button>';

export class InboxRules {
  constructor({read,write,show,modal,context,folders}) {Object.assign(this,{read,write,show,modal,context,folders});}

  open() {
    const vault=this.context();
    if(!vault) return;
    const rows=cleanRules(this.read(vault));
    const options=[...new Set([defaultInbox,...this.folders()].filter(safeFolder))];
    this.show('inbox-rules','Règles de tri des captures','<div class="section-stack" data-inbox-rules><ol class="inbox-rule-list">'+rows.map((row,index)=>
      '<li><span><strong>'+e(row.terms)+'</strong><small>'+e(row.folder)+'</small></span><div class="field-line">'+
      (index?button('Monter','up',row.id):'')+button('Retirer','remove',row.id)+'</div></li>').join('')+'</ol>'+ 
      '<form class="section-stack" data-sorting-form><div class="field-line"><label class="field">Mots à repérer, séparés par des virgules<input name="terms" maxlength="240" required></label>'+ 
      '<label class="field">Dossier de destination<select name="folder" aria-label="Dossier de destination">'+options.map(folder=>
        '<option value="'+e(folder)+'">'+e(folder)+'</option>').join('')+'</select></label></div>'+ 
      '<button class="button primary" type="submit">Ajouter la règle</button></form><hr>'+ 
      '<label class="field">Essayer avec un exemple<input placeholder="Écris une capture à tester" name="sample"></label><p class="small-copy" role="status">Destination · '+defaultInbox+'</p></div>');
    const panel=this.modal.querySelector('[data-inbox-rules]'),status=panel.querySelector('[role=status]');
    const save=next=>{
      if(vault!==this.context()) {status.textContent='Le coffre actif a changé.';return;}
      this.write(vault,next);this.open();
    };
    panel.querySelector('[data-sorting-form]').addEventListener('submit',event=>{
      event.preventDefault();
      const form=new FormData(event.currentTarget),words=String(form.get('terms')).trim();
      const folder=String(form.get('folder'));
      if(rows.length>=40||!terms(words).length||!options.includes(folder)) {status.textContent='Renseigne une règle avec des mots et un dossier.';return;}
      save([...rows,{id:crypto.randomUUID(),terms:words,folder}]);
    });
    panel.querySelector('[name=sample]').addEventListener('input',event=>status.textContent='Destination · '+inboxFolder(rows,event.target.value));
    panel.addEventListener('click',event=>{
      const target=event.target.closest('button[data-inbox-rule]');
      if(!target) return;
      const index=rows.findIndex(row=>row.id===target.dataset.id);
      if(index<0) return;
      if(target.dataset.inboxRule==='remove') save(rows.filter((_,i)=>i!==index));
      if(target.dataset.inboxRule==='up'&&index>0) {
        const next=[...rows];[next[index-1],next[index]]=[next[index],next[index-1]];save(next);
      }
    });
  }
}

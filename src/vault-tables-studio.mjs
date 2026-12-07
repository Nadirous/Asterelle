import { escapeHtml as e } from './model.mjs';
import { makeFieldInput, tableField, tableFormFile, tablesFrom, tablesPath, tableValues, types, writeTables } from './vault-tables.mjs';

const button=(caption,action,id='')=>'<button class="button" type="button" data-table-tool="'+action+'" data-id="'+e(id)+'">'+e(caption)+'</button>';
const field=(label,inside)=>'<label class="field">'+e(label)+inside+'</label>';
const opt=(value,name,selected)=>'<option value="'+e(value)+'"'+(value===selected?' selected':'')+'>'+e(name)+'</option>';
const input=(label,key,value='',type='text',extra='')=>field(label,'<input type="'+type+'" name="'+key+'" value="'+e(value??'')+'" '+extra+'>');

export class VaultTablesStudio {
  constructor({modal,show,getNote,context,save,exportForm}) {Object.assign(this,{modal,show,getNote,context,save,exportForm});this.selected='';}

  open(preferred=this.selected) {
    this.key=this.context();
    if(!this.key) return;
    this.source=this.getNote(tablesPath);
    this.tables=tablesFrom(this.source?.text||'');
    this.selected=this.tables.some(table=>table.id===preferred)?preferred:this.tables[0]?.id||'';
    this.show('vault-tables','Tables de données','<div class="section-stack" data-vault-tables></div>',false);
    this.root=this.modal.querySelector('[data-vault-tables]');
    this.root.addEventListener('click',event=>{
      const target=event.target.closest('button[data-table-tool]');
      if(target) void this.action(target.dataset.tableTool,target.dataset.id).catch(error=>this.status(error.message));
    });
    this.root.addEventListener('change',event=>{
      if(event.target.name==='table') {this.selected=event.target.value;this.paint();}
    });
    this.paint();
  }

  get table() {return this.tables.find(row=>row.id===this.selected);}
  status(message) {this.root?.querySelector('[role=status]')?.replaceChildren(message);}

  paint() {
    const table=this.table;
    this.root.innerHTML='<div class="field-line">'+field('Table à ouvrir','<select name="table" aria-label="Table à ouvrir">'+this.tables.map(row=>
      opt(row.id,row.name,table?.id)).join('')+'</select>')+button('Nouvelle table','new')+'</div>'+(!table?'<p>Crée une table pour commencer.</p>':
      '<h3>'+e(table.name)+'</h3><div class="field-line">'+button('Ajouter un champ','field')+button('Ajouter une ligne','row')+
      button('Exporter le formulaire HTML','export')+button('Importer les réponses JSON','import')+'</div>'+ 
      '<div class="forecast-table"><table><thead><tr><th>Intitulé</th>'+table.fields.map(field=>'<th scope="col">'+e(field.name)+'<small> · '+e(types[field.type])+'</small></th>').join('')+
      '<th>Actions</th></tr></thead><tbody>'+table.rows.map(row=>'<tr><th scope="row">'+e(row.name)+'</th>'+table.fields.map(field=>'<td>'+this.value(field,row.values[field.id])+'</td>').join('')+
      '<td>'+button('Ouvrir '+row.name,'row',row.id)+'</td></tr>').join('')+'</tbody></table></div>')+ 
      '<p class="small-copy" role="status"></p>';
  }

  value(field,value) {
    if(field.type==='check') return value?'Oui':'—';
    if(field.type==='relation'&&value) {
      const target=this.tables.find(row=>row.id===field.target)?.rows.find(row=>row.id===value);
      return target?button(target.name,'related',field.target+'|'+target.id):'Ligne indisponible';
    }
    return e(value??'');
  }

  form(title,body,caption,submit,remove=false) {
    this.show('vault-tables-form',title,'<form class="section-stack" data-vault-table-form>'+body+'<p class="small-copy" role="status"></p>'+ 
      '<div class="dialog-actions">'+button('Retour aux tables','back')+(remove?'<button name="remove" type="submit" class="button ghost" formnovalidate>Retirer la ligne</button>':'')+
      '<button class="button primary" type="submit">'+e(caption)+'</button></div></form>');
    const root=this.root=this.modal.querySelector('[data-vault-table-form]');
    root.querySelector('[data-table-tool=back]').addEventListener('click',()=>this.open());
    root.addEventListener('submit',async event=>{
      event.preventDefault();
      const control=event.submitter;
      if(control.disabled) return;
      control.disabled=true;
      try {await submit(Object.fromEntries(new FormData(root)),control.name==='remove');}
      catch(error) {if(root.isConnected) this.status(error.message);}
      finally {control.disabled=false;}
    });
    return root;
  }

  async persist(tables,selected=this.selected) {
    if(this.key!==this.context()) throw new Error('Le coffre actif a changé.');
    const root=this.root;
    await this.save(tablesPath,writeTables(this.source?.text||'# Tables de données',tables),this.source?.rev??null);
    if(root.isConnected) this.open(selected);
  }

  update(table) {return this.persist(this.tables.map(row=>row.id===table.id?table:row),table.id);}

  addField() {
    const table=this.table;
    const form=this.form('Ajouter un champ',input('Nom du champ','name','','text','maxlength="180" required')+
      field('Type du champ','<select name="type" aria-label="Type du champ">'+Object.entries(types).map(([id,title])=>opt(id,title,'text')).join('')+'</select>')+
      '<label><input name="required" type="checkbox"> Champ obligatoire</label>'+ 
      '<div class="field-line" data-type="number" hidden>'+input('Minimum facultatif','min','','number','step="any"')+
      input('Maximum facultatif','max','','number','step="any"')+'</div>'+ 
      '<div data-type="choice" hidden>'+field('Choix, un par ligne','<textarea name="options" aria-label="Choix, un par ligne" rows="3" maxlength="2500"></textarea>')+'</div>'+ 
      '<div data-type="relation" hidden>'+field('Table liée','<select name="target" aria-label="Table liée"><option value="">Sélectionner</option>'+this.tables.filter(row=>row.id!==table.id).map(row=>
        opt(row.id,row.name,'')).join('')+'</select>')+'</div>',
      'Enregistrer le champ',async values=>{
        if(table.fields.length>=32) throw new Error('Une table peut contenir 32 champs.');
        const field=tableField(values,crypto.randomUUID());
        await this.update({...table,fields:[...table.fields,field]});
      });
    form.elements.type.addEventListener('change',()=>{
      for(const row of form.querySelectorAll('[data-type]')) row.hidden=row.dataset.type!==form.elements.type.value;
    });
  }

  row(existing) {
    const table=this.table;
    this.form(existing?'Enregistrement '+existing.name:'Ajouter une ligne',input('Intitulé de la ligne','name',existing?.name,'text','maxlength="180" required')+
      table.fields.map(column=>field(column.name,makeFieldInput(column,this.tables,existing?.values[column.id]))).join(''),
      'Enregistrer la ligne',async(values,remove)=>{
        const records=table.rows.filter(row=>row.id!==existing?.id);
        if(remove) {
          const used=this.tables.some(other=>other.fields.some(field=>field.type==='relation'&&field.target===table.id&&
            other.rows.some(row=>row.values[field.id]===existing.id)));
          if(used) throw new Error('Cette ligne est liée depuis une autre table. Retire d’abord le lien.');
        } else {
          const name=String(values.name).trim();
          if(!name||records.length>=500) throw new Error('Renseigne l’intitulé. Une table peut contenir jusqu’à 500 lignes.');
          records.push({id:existing?.id||crypto.randomUUID(),name,values:tableValues(table,this.tables,values)});
        }
        await this.update({...table,rows:records});
      },!!existing);
  }

  import() {
    const {table}=this;
    this.form('Importer les réponses JSON',field('Fichier de réponses','<input type="file" name="file" accept=".json,application/json" required>'),
      'Ajouter les réponses',async values=>{
        const file=values.file;
        if(!file?.size||file.size>2_000_000) throw new Error('Choisis un fichier JSON de moins de 2 Mo.');
        const content=JSON.parse(await file.text());
        if(content.table!==table.id||!Array.isArray(content.records)||table.rows.length+content.records.length>500) throw new Error('Ce fichier correspond à un autre formulaire ou contient trop de réponses.');
        const imported=content.records.map(item=>{
          const name=typeof item.name==='string'?item.name.trim().slice(0,180):'';
          if(!name||!item.values||typeof item.values!=='object') throw new Error('Une réponse est illisible.');
          return {id:crypto.randomUUID(),name,values:tableValues(table,this.tables,item.values)};
        });
        await this.update({...table,rows:[...table.rows,...imported]});
      });
  }

  async action(action,id) {
    if(action==='new') this.form('Nouvelle table',input('Nom de la table','name','','text','maxlength="180" required'),'Créer la table',async values=>{
      const name=String(values.name).trim();
      if(!name||this.tables.length>=24) throw new Error('Indique le nom de la table. Le coffre accepte 24 tables.');
      const row={id:crypto.randomUUID(),name,fields:[],rows:[]};
      await this.persist([...this.tables,row],row.id);
    });
    if(!this.table) return;
    if(action==='field') this.addField();
    if(action==='row') this.row(this.table.rows.find(row=>row.id===id));
    if(action==='related') {
      const [table,item]=id.split('|');
      this.selected=table;this.row(this.table.rows.find(row=>row.id===item));
    }
    if(action==='export') await this.exportForm(this.table.name,tableFormFile(this.table,this.tables));
    if(action==='import') this.import();
  }
}

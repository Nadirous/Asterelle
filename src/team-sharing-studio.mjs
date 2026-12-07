import { escapeHtml as e } from './model.mjs';

const roles={reader:'Lecture',editor:'Modification'};
const when=new Intl.DateTimeFormat('fr',{dateStyle:'medium',timeStyle:'short'});
const button=(caption,action,id='')=>'<button class="button" type="button" data-shared="'+action+'" data-id="'+e(id)+'">'+e(caption)+'</button>';
const formTitle=label=>'<div class="dialog-actions"><button class="button primary" type="submit">'+e(label)+'</button></div>';
const tomorrow=()=>{
  const date=new Date(Date.now()+24*60*60*1000),offset=date.getTimezoneOffset()*60_000;
  return new Date(date.getTime()-offset).toISOString().slice(0,16);
};

export class TeamSharingStudio {
  constructor({modal,show,close,bridge,vault,notify}) {Object.assign(this,{modal,show,close,bridge,vault,notify});}

  async manage(project) {
    if(!this.bridge.shareLocal) {this.show('project-sharing','Invitations de projet','<p>Ouvre l’application de bureau pour inviter une personne sur ton réseau privé.</p>');return;}
    const key=this.vault(),context=await this.bridge.shareLocal(key,project.path);
    if(key!==this.vault()) return;
    const interfaces=context.interfaces,selected=interfaces.find(value=>value!=='127.0.0.1')||interfaces[0];
    const choices=interfaces.map(value=>'<option value="'+e(value)+'"'+(value===selected?' selected':'')+'>'+e(value==='127.0.0.1'?'Cet ordinateur':value)+'</option>');
    this.show('project-sharing','Invitations de projet','<div class="section-stack" data-project-sharing>'+ 
      '<p>Partage les notes du dossier sur le réseau privé. L’invitation fonctionne jusqu’à l’heure choisie, tant qu’Asterelle est ouvert sur cet ordinateur.</p>'+ 
      '<form class="section-stack"><label class="field">Nom de l’invitation<input name="title" maxlength="110" required></label>'+ 
      '<div class="field-line"><label class="field">Droits<select name="role" aria-label="Droits"><option value="reader">Lecture</option><option value="editor">Modification</option></select></label>'+ 
      '<label class="field">Valable jusqu’au<input type="datetime-local" name="expires" value="'+tomorrow()+'" required></label>'+ 
      '<label class="field">Adresse réseau<select name="host" aria-label="Adresse réseau">'+choices.join('')+'</select></label></div>'+ 
      formTitle('Créer le fichier d’invitation')+'</form><div data-share-result></div><p role="status" class="small-copy"></p><ul class="notes-version-list">'+ 
      context.invitations.map(row=>'<li><strong>'+e(row.title)+'</strong><span>'+e(roles[row.role])+' · '+e(when.format(row.expires))+'</span>'+button('Révoquer','revoke',row.id)+'</li>').join('')+'</ul></div>');
    const root=this.modal.querySelector('[data-project-sharing]'),form=root.querySelector('form'),status=root.querySelector('[role=status]');
    let last;
    const exportInvite=()=>this.bridge.exportFile('json','Invitation Asterelle.json',new TextEncoder().encode(JSON.stringify(last,null,2)));
    form.addEventListener('submit',async event=>{
      event.preventDefault();
      const submit=event.submitter;
      if(submit.disabled) return;
      submit.disabled=true;
      try {
        const {invitation}=await this.bridge.shareInvite(key,project.path,Object.fromEntries(new FormData(form)));
        last=invitation;
        if(!root.isConnected) return;
        root.querySelector('[data-share-result]').innerHTML=button('Exporter à nouveau le fichier','export')+' '+button('Actualiser les invitations','refresh');
        const saved=await exportInvite();
        status.textContent=saved?'Fichier exporté. Transmets-le à la personne invitée.':'L’invitation est prête à être exportée.';
      } catch(error) {if(root.isConnected) status.textContent=error.message;}
      finally {submit.disabled=false;}
    });
    root.addEventListener('click',async event=>{
      const target=event.target.closest('button[data-shared]');
      if(!target) return;
      try {
        if(target.dataset.shared==='revoke') {
          await this.bridge.shareRevoke(key,project.path,target.dataset.id);
          if(root.isConnected) await this.manage(project);
        }
        if(target.dataset.shared==='export'&&last) await exportInvite();
        if(target.dataset.shared==='refresh') await this.manage(project);
      } catch(error) {if(root.isConnected) status.textContent=error.message;}
    });
  }

  async join() {
    if(!this.bridge.shareJoin) {this.show('join-sharing','Ouvrir une invitation','<p>Choisis le fichier d’invitation dans l’application de bureau sur le réseau de la personne qui partage le projet.</p>');return;}
    const result=await this.bridge.shareJoin();
    if(result) this.guest(result);
  }

  guest(snapshot) {
    const {handle,role,title}=snapshot;
    this.show('join-sharing',title,'<div class="section-stack" data-shared-guest><p>'+e(roles[role])+' · Accès valable jusqu’au '+e(when.format(snapshot.expires))+'</p>'+ 
      '<ul class="notes-version-list">'+snapshot.notes.map(row=>'<li>'+button(row.path,'read',row.path)+'</li>').join('')+'</ul>'+ 
      '<div data-shared-editor></div><p class="small-copy" role="status"></p></div>',false);
    const root=this.modal.querySelector('[data-shared-guest]'),editor=root.querySelector('[data-shared-editor]'),status=root.querySelector('[role=status]');
    let current=null,busy=false;
    root.addEventListener('click',async event=>{
      const target=event.target.closest('button[data-shared]');
      if(!target||target.disabled||busy) return;
      const action=target.dataset.shared;
      if(action==='read'&&current&&editor.querySelector('textarea').value!==current.text) {
        status.textContent='Enregistre tes modifications avant d’ouvrir une autre note.';return;
      }
      target.disabled=true;busy=true;
      try {
        if(action==='read') current=await this.bridge.shareRemote(handle,'read',{path:target.dataset.id});
        if(action==='save'&&current) current=await this.bridge.shareRemote(handle,'save',{...current,text:editor.querySelector('textarea').value});
        if(!root.isConnected||!current) return;
        editor.innerHTML='<label class="field">'+e(current.path)+'<textarea aria-label="Texte de la note partagée" rows="9"'+
          (role==='reader'?' readonly':'')+'>'+e(current.text)+'</textarea></label>'+(role==='editor'?button('Enregistrer dans le dossier partagé','save'):'');
        status.textContent=action==='save'?'Note partagée enregistrée.':'';
      } catch(error) {if(root.isConnected) status.textContent=error.message;}
      finally {target.disabled=false;busy=false;}
    });
  }
}

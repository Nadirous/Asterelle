import { escapeHtml as e } from './model.mjs';

const when=new Intl.DateTimeFormat('fr',{dateStyle:'medium',timeStyle:'short'});
const button=(caption,action)=>'<button class="button" type="button" data-backup="'+action+'">'+e(caption)+'</button>';
const password=label=>'<label class="field">'+label+'<input type="password" name="password" autocomplete="off" required minlength="10" maxlength="256"></label>';

export class BackupStudio {
  constructor({modal,show,bridge}) {Object.assign(this,{modal,show,bridge});}

  async open(message='') {
    if(!this.bridge.backupStatus) {this.show('encrypted-backups','Sauvegardes chiffrées','<p>Les sauvegardes des coffres sont disponibles dans l’application de bureau.</p>');return;}
    const status=await this.bridge.backupStatus();
    const recent=status.last?'<p>Dernière copie · '+e(when.format(status.last))+'</p>':'';
    this.show('encrypted-backups','Sauvegardes chiffrées','<div class="section-stack" data-backup-studio><p>Une copie chiffrée des notes de ce coffre est créée dans le dossier que tu choisis.</p>'+ 
      (status.enabled?'<p>Active toutes les '+status.hours+' h pendant qu’Asterelle est ouvert.</p>'+recent+'<div class="field-line">'+
        button('Sauvegarder maintenant','now')+button('Mettre la sauvegarde en pause','stop')+'</div>':'')+ 
      (status.available?'<form class="section-stack" data-backup-create>'+password('Phrase secrète de sauvegarde')+ 
        '<label class="field">Fréquence<select name="hours" aria-label="Fréquence"><option value="1">Toutes les heures</option><option value="6">Toutes les 6 heures</option><option value="24" selected>Chaque jour</option></select></label>'+ 
        '<button class="button primary" type="submit">Choisir le dossier et activer</button></form>':'<p class="small-copy">Ce système ne fournit pas de stockage sécurisé pour la clé automatique.</p>')+ 
      '<details><summary>Restaurer une copie</summary><form class="section-stack" data-backup-restore>'+password('Phrase secrète de cette copie')+ 
      '<button class="button" type="submit">Choisir la copie à restaurer</button></form></details><p role="status" class="small-copy">'+e(message)+'</p></div>');
    const root=this.modal.querySelector('[data-backup-studio]'),output=root.querySelector('[role=status]');
    let busy=false;
    const work=async(control,callback)=>{
      if(busy) return;
      busy=true;control.disabled=true;
      try {await callback();}catch(error) {if(root.isConnected) output.textContent=error.message;}
      finally {busy=false;control.disabled=false;}
    };
    root.addEventListener('submit',event=>{
      event.preventDefault();
      const form=event.target,data=new FormData(form);
      void work(event.submitter,async()=>{
        if(form.hasAttribute('data-backup-create')) {
          const created=await this.bridge.backupConfigure(data.get('password'),Number(data.get('hours')));
          form.reset();if(created&&root.isConnected) await this.open('Copie chiffrée créée · '+created.notes+' notes.');
        } else {
          const restored=await this.bridge.backupRestore(data.get('password'));
          form.reset();if(restored&&root.isConnected) output.textContent=restored.notes+' notes restaurées dans '+restored.folder+'.';
        }
      });
    });
    root.addEventListener('click',event=>{
      const target=event.target.closest('button[data-backup]');
      if(!target) return;
      void work(target,async()=>{
        if(target.dataset.backup==='stop') {await this.bridge.backupStop();if(root.isConnected) await this.open('Sauvegarde automatique en pause.');}
        else {
          const created=await this.bridge.backupNow();
          if(created&&root.isConnected) await this.open('Copie chiffrée créée · '+created.notes+' notes.');
        }
      });
    });
  }
}

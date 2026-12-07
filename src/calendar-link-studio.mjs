import { escapeHtml as e } from './model.mjs';
import { calendarEntry, eventsBetween } from './calendar-series.mjs';

const button=(caption,action)=>'<button class="button" type="button" data-calendar-link="'+action+'">'+e(caption)+'</button>';

export class CalendarLinkStudio {
  constructor({bridge,modal,show,context,events,write,changed}) {Object.assign(this,{bridge,modal,show,context,events,write,changed});}

  async open() {
    clearInterval(this.watching);
    if(!this.bridge.calendarStatus) {this.show('calendar-link','Relier Google Agenda','<p>Ouvre l’application de bureau pour autoriser l’accès à ton agenda.</p>');return;}
    const state=await this.bridge.calendarStatus();
    const vault=this.context();
    this.show('calendar-link','Relier Google Agenda','<div class="section-stack" data-calendar-link-panel>'+ 
      '<p>L’accès en lecture se renouvelle lorsque tu consultes ton agenda depuis Asterelle.</p>'+ 
      (state.linked?'<p>Google Agenda est relié.</p><div class="field-line">'+button('Voir les événements du mois','events')+button('Déconnecter Google Agenda','disconnect')+'</div>':
        '<p>Choisis le fichier JSON d’un client OAuth Google de type Application de bureau, puis autorise la lecture dans ton navigateur.</p>'+ 
        (state.available?button('Choisir la configuration OAuth','connect'):'<p>Le coffre de clés du système est indisponible.</p>'))+
      '<div data-calendar-linked-events></div><p role="status" class="small-copy">'+e(state.failure||'')+'</p></div>');
    const root=this.modal.querySelector('[data-calendar-link-panel]'),output=root.querySelector('[role=status]');
    let rows=[],pending=false;
    root.addEventListener('click',async event=>{
      const target=event.target.closest('button[data-calendar-link]');
      if(!target||pending) return;
      pending=true;target.disabled=true;
      try {
        if(target.dataset.calendarLink==='connect') {
          const started=await this.bridge.calendarConnect();
          if(started&&root.isConnected) this.watch(root,output);
        }
        if(target.dataset.calendarLink==='disconnect') {await this.bridge.calendarDisconnect();if(root.isConnected) await this.open();}
        if(target.dataset.calendarLink==='events') {
          rows=await this.bridge.calendarEvents(vault.day);
          if(!root.isConnected) return;
          const preview=eventsBetween(rows,'1900-01-01','2199-12-31');
          root.querySelector('[data-calendar-linked-events]').innerHTML=preview.length?'<ul class="notes-version-list">'+preview.map(row=>
            '<li>'+e(row.day)+' · '+e(row.time)+' · '+e(row.title)+'</li>').join('')+'</ul>'+button('Importer les événements dans le coffre','commit'):
            '<p>Aucun événement dans cette période.</p>';
        }
        if(target.dataset.calendarLink==='commit') {
          if(this.context().key!==vault.key) throw new Error('Le coffre actif a changé.');
          const current=this.events(vault.key),known=new Set(current.map(row=>row.uid));
          const next=[];
          for(const row of rows) if(!known.has(row.uid)) {
            next.push(calendarEntry({...row,id:crypto.randomUUID()}));known.add(row.uid);
          }
          this.write(vault.key,[...current,...next]);this.changed();output.textContent=next.length+' événements importés.';
        }
      } catch(error) {if(root.isConnected) output.textContent=error.message;}
      finally {pending=false;target.disabled=false;}
    });
  }

  watch(root,status) {
    status.textContent='En attente de l’autorisation dans le navigateur…';
    this.watching=setInterval(async()=>{
      if(!root.isConnected||!this.modal.open) {clearInterval(this.watching);return;}
      try {
        const state=await this.bridge.calendarStatus();
        if(state.linked) {clearInterval(this.watching);if(root.isConnected) await this.open();}
        else if(!state.connecting) {clearInterval(this.watching);status.textContent=state.failure||'Autorisation interrompue.';}
      } catch(error) {clearInterval(this.watching);status.textContent=error.message;}
    },1100);
  }
}

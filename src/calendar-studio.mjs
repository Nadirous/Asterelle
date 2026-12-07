import { dayKey, escapeHtml as e, fromDay, shiftDay } from './model.mjs';
import { calendarEntry, eventsBetween, readCalendar, zoneOptions } from './calendar-series.mjs';
import { eventTimeLabel } from './calendar.mjs';

const repeat={none:'Une seule fois',daily:'Chaque jour',weekly:'Chaque semaine',monthly:'Chaque mois'};
const button=(caption,action)=>'<button class="button" type="button" data-calendar-studio="'+action+'">'+e(caption)+'</button>';
const label=(caption,markup)=>'<label class="field">'+e(caption)+markup+'</label>';
const input=(caption,name,type,value,extras='')=>label(caption,'<input type="'+type+'" name="'+name+'" value="'+e(value??'')+'" '+extras+'>');
const select=(caption,name,options,selected)=>label(caption,'<select aria-label="'+e(caption)+'" name="'+name+'">'+options.map(([id,text])=>
  '<option value="'+e(id)+'"'+(id===selected?' selected':'')+'>'+e(text)+'</option>').join('')+'</select>');
const calendarTime=new Intl.DateTimeFormat('fr',{weekday:'short',day:'numeric',month:'short'});

export class CalendarStudio {
  constructor({modal,show,close,selectDay,changed,context,events,write}) {Object.assign(this,{modal,show,close,selectDay,changed,context,events,write});}

  form(title,body,caption,submit) {
    this.show('calendar-studio',title,'<form class="section-stack" data-calendar-form>'+body+'<p class="small-copy" role="status"></p>'+ 
      '<div class="dialog-actions"><button class="button primary" type="submit">'+e(caption)+'</button></div></form>');
    const form=this.modal.querySelector('[data-calendar-form]');
    form.addEventListener('submit',async event=>{
      event.preventDefault();
      const button=event.submitter;
      if(button.disabled) return;
      button.disabled=true;
      try {await submit(new FormData(form),form);}
      catch(error) {if(form.isConnected) this.status(form,error.message);}
      finally {button.disabled=false;}
    });
    return form;
  }

  status(form,message) {form.querySelector('[role=status]').textContent=message;}

  add() {
    const scope=this.context(),today=scope.day;
    const form=this.form('Rendez-vous détaillé',input('Titre du rendez-vous','title','text','','maxlength="160" required')+
      '<div class="field-line">'+input('Date du rendez-vous','day','date',today,'required')+input('Heure de départ','time','time','')+
      input('Durée (min)','duration','number',30,'min="0" max="1440"')+'</div>'+ 
      select('Fuseau horaire','zone',zoneOptions,'')+input('Catégorie','category','text','','maxlength="60"')+
      select('Répétition','frequency',Object.entries(repeat),'none')+
      '<div class="field-line" data-repeat-options hidden>'+input('Toutes les unités','interval','number',1,'min="1" max="52"')+
      input('Date de fin facultative','end','date','')+'</div>',
      'Enregistrer le rendez-vous',values=>{
        this.assertScope(scope);
        const source=Object.fromEntries(values),rule=source.frequency!=='none'?source:null;
        const row=calendarEntry({...source,repeat:rule,id:crypto.randomUUID()});
        this.write(scope.key,[...this.events(scope.key),row]);
        this.finish(row);
      });
    form.elements.frequency.addEventListener('change',()=>form.querySelector('[data-repeat-options]').hidden=form.elements.frequency.value==='none');
  }

  assertScope(scope) {if(this.context().key!==scope.key) throw new Error('Le coffre actif a changé.');}

  finish(row) {
    this.close();
    if(row) {
      const date=eventsBetween([row],shiftDay(row.day,-1),shiftDay(row.day,1))[0]?.day||row.day;
      this.selectDay(date);
    } else this.changed();
  }

  exception(value,cancelled=false) {
    const scope=this.context(),[id,on]=value.split('|'),row=this.events(scope.key).find(item=>item.id===id);
    if(!row?.repeat||!on) return;
    const old=row.exceptions?.find(item=>item.on===on);
    const rows=()=>this.events(scope.key);
    const replace=shifted=>{
      this.assertScope(scope);
      const current=rows().find(item=>item.id===id);
      if(!current?.repeat) throw new Error('Ce rendez-vous a changé.');
      const exceptions=[...(current.exceptions||[]).filter(item=>item.on!==on),shifted];
      const updated=calendarEntry({...current,exceptions});
      this.write(scope.key,rows().map(item=>item.id===id?{...current,...updated}:item));
    };
    if(cancelled) {
      this.form('Annuler cette occurrence','<p>'+e(row.title)+' · '+e(on)+'</p>','Annuler cette date',()=>{
        replace({on,cancelled:true});this.finish();
      });
      return;
    }
    this.form('Décaler cette occurrence','<p>'+e(row.title)+' · '+e(on)+'</p>'+input('Nouvelle date','day','date',old?.day||on,'required')+
      input('Nouvelle heure','time','time',old?.time??row.time),
      'Enregistrer cette exception',values=>{
        const entry=calendarEntry({...row,...Object.fromEntries(values),repeat:null});
        replace({on,day:entry.day,time:entry.time});
        this.finish(entry);
      });
  }

  importer() {
    const scope=this.context();
    let preview=null;
    const form=this.form('Importer un agenda ICS',label('Fichier d’agenda','<input type="file" name="file" accept=".ics,text/calendar">')+
      label('Ou colle le contenu ICS','<textarea name="text" rows="6" maxlength="2000000"></textarea>')+
      '<div data-agenda-preview></div>','Vérifier le fichier',async(values,node)=>{
        this.assertScope(scope);
        const file=values.get('file'),typed=String(values.get('text')||'').trim();
        if(file?.size>2_000_000||(typed&&file?.size)) throw new Error('Choisis un fichier ou un texte ICS de moins de 2 Mo.');
        const source=file?.size?await file.text():typed;
        if(!node.isConnected) return;
        const found=readCalendar(source,this.events(scope.key),()=>crypto.randomUUID());
        if(preview) {
          this.write(scope.key,[...this.events(scope.key),...found.entries]);
          this.finish(found.entries[0]);return;
        }
        node.querySelector('[data-agenda-preview]').innerHTML='<p>'+found.entries.length+' nouveaux rendez-vous · '+found.duplicates+' doublons · '+
          found.skipped+' lignes de rendez-vous ignorées</p><ul>'+found.entries.slice(0,8).map(row=>'<li>'+e(row.day)+' · '+e(row.title)+'</li>').join('')+'</ul>';
        if(found.entries.length) {preview=source;node.querySelector('button[type=submit]').textContent='Importer les rendez-vous';}
      });
    form.addEventListener('input',()=>{preview=null;form.querySelector('[data-agenda-preview]').replaceChildren();form.querySelector('button[type=submit]').textContent='Vérifier le fichier';});
  }

  timetable(start=this.context().day) {
    const {key}=this.context();
    const first=shiftDay(start,-((fromDay(start).getDay()+6)%7)),last=shiftDay(first,6);
    const rows=eventsBetween(this.events(key),first,last);
    const categories=[...new Set(rows.map(row=>row.category||'Sans catégorie'))].sort((a,b)=>a.localeCompare(b,'fr'));
    this.show('calendar-week','Emploi du temps',
      '<div class="section-stack" data-calendar-week><div class="field-line">'+button('Semaine précédente','previous')+ 
      '<strong>'+e(calendarTime.format(fromDay(first)))+' – '+e(calendarTime.format(fromDay(last)))+'</strong>'+button('Semaine suivante','next')+'</div>'+ 
      select('Catégorie affichée','filter',[['','Toutes les catégories'],...categories.map(label=>[label,label])],'')+
      '<div class="calendar-week-grid" data-week-grid></div></div>',false);
    const area=this.modal.querySelector('[data-calendar-week]'),filter=area.querySelector('[name=filter]');
    const render=()=>{
      area.querySelector('[data-week-grid]').innerHTML=Array.from({length:7},(_,i)=>{
        const on=shiftDay(first,i),entries=rows.filter(row=>row.day===on&&(!filter.value||(row.category||'Sans catégorie')===filter.value));
        return '<section><h3>'+e(calendarTime.format(fromDay(on)))+'</h3>'+entries.map(row=>
          '<article><strong>'+e(row.title)+'</strong><small>'+e(eventTimeLabel(row))+' · '+e(row.category||'Sans catégorie')+'</small></article>').join('')+'</section>';
      }).join('');
    };
    filter.addEventListener('change',render);render();
    area.addEventListener('click',event=>{
      const direction=event.target.closest('button')?.dataset.calendarStudio;
      if(direction==='previous'||direction==='next') this.timetable(shiftDay(first,direction==='previous'?-7:7));
    });
  }
}

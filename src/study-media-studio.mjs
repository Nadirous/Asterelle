import { dayKey, escapeHtml as e } from './model.mjs';
import { editCard } from './study.mjs';
import { occlusion, regionStyle, studyAudio, studyImage } from './study-media.mjs';

const axes=['Gauche (%)','Haut (%)','Largeur (%)','Hauteur (%)'];
const field=(label,name,value='',limit=240)=>'<label class="field">'+e(label)+'<input name="'+name+'" maxlength="'+limit+'" value="'+e(value)+'" required></label>';
const button=(caption,name)=>'<button type="button" class="button" data-mask="'+name+'">'+e(caption)+'</button>';

export class StudyMediaStudio {
  constructor(studio) {this.studio=studio;}

  open(kind) {
    const {studio}=this,source=studio.record;
    if(!source?.deck||source.conflict) return;
    const mask=kind==='mask';
    let image='',regions=[];
    studio.show('study-media',mask?'Cartes à image masquée':'Carte audio à deux faces',
      '<form class="section-stack" data-study-media>'+field('Chapitre','chapter',studio.chapter||'Général',80)+
      field(mask?'Question sur le schéma':'Consigne à afficher','prompt',mask?'Que cache cette zone ?':'Écoute, puis écris le mot.')+
      (mask?'<label class="field">Schéma<input type="file" name="image" accept="image/png,image/webp,image/jpeg" required></label>'+
        '<div data-mask-preview></div><div class="field-line">'+axes.map((name,index)=>'<label class="field">'+e(name)+
        '<input type="number" name="axis'+index+'" min="0" max="100" step=".01" value="'+[20,20,25,20][index]+'"></label>').join('')+'</div>'+
        '<p class="small-copy">Fais glisser sur le schéma ou renseigne les coordonnées, puis nomme la zone.</p><div class="field-line">'+
        '<label class="field">Réponse pour cette zone<input name="label" maxlength="160"></label>'+button('Garder cette zone','add')+'</div><ol data-mask-list></ol>':
        field('Orthographe à retrouver','answer')+'<label class="field">Fichier de prononciation<input type="file" name="audio" accept="audio/*" required></label>')+
      '<p class="small-copy" role="status"></p><div class="dialog-actions"><button class="button primary" type="submit">'+
      (mask?'Créer les cartes du schéma':'Créer la carte audio')+'</button></div></form>');
    const form=document.querySelector('[data-study-media]');
    const status=form.querySelector('[role=status]');
    const current=source=>source?.path===studio.record?.path&&source.text===studio.record?.text&&!studio.record.conflict;
    let serial=0;
    if(mask) {
      const preview=form.querySelector('[data-mask-preview]'),list=form.querySelector('[data-mask-list]');
      const read=()=>occlusion(axes.map((_title,index)=>form.elements['axis'+index].valueAsNumber));
      const paint=()=>{
        const active=read(),cover=preview.querySelector('[data-live-mask]');
        if(cover) {
          cover.hidden=!active;
          if(active) cover.setAttribute('style',regionStyle(active));
        }
        list.innerHTML=regions.map((row,index)=>'<li>'+e(row.answer)+' · '+row.region[0]+' %, '+row.region[1]+' % '+
          '<button class="text-button" type="button" data-remove-mask="'+index+'" aria-label="Retirer '+e(row.answer)+'">Retirer</button></li>').join('');
      };
      preview.addEventListener('pointerdown',event=>{
        const target=event.target.closest('.study-mask');
        if(!target||event.button!==0) return;
        event.preventDefault();
        const bounds=target.getBoundingClientRect();
        if(!bounds.width||!bounds.height) return;
        const point=event=>[Math.max(0,Math.min(100,(event.clientX-bounds.left)/bounds.width*100)),
          Math.max(0,Math.min(100,(event.clientY-bounds.top)/bounds.height*100))];
        const start=point(event),pointer=event.pointerId;
        target.setPointerCapture(pointer);
        const drag=event=>{
          if(event.pointerId!==pointer) return;
          const to=point(event),values=[Math.min(start[0],to[0]),Math.min(start[1],to[1]),Math.abs(start[0]-to[0]),Math.abs(start[1]-to[1])];
          for(const [index,value] of values.entries()) form.elements['axis'+index].value=(Math.floor(value*100)/100).toFixed(2);
          paint();
        };
        const stop=()=>target.removeEventListener('pointermove',drag);
        target.addEventListener('pointermove',drag);
        target.addEventListener('lostpointercapture',stop,{once:true});
      });
      form.elements.image.addEventListener('change',async()=>{
        const request=++serial;
        image='';regions=[];preview.replaceChildren();paint();
        try {
          const next=await studyImage(form.elements.image.files[0]);
          if(!form.isConnected||request!==serial) return;
          image=next;
          preview.innerHTML='<figure class="study-mask mask-author"><img alt="Schéma pour placer les masques" draggable="false" src="'+e(image)+'">'+
            '<span class="study-cover" data-live-mask aria-hidden="true"></span></figure>';
          status.textContent='';paint();
        } catch(error) {if(request===serial) status.textContent=error.message;}
      });
      form.addEventListener('input',event=>{if(event.target.name.startsWith('axis')) paint();});
      form.addEventListener('click',event=>{
        const target=event.target.closest('button');
        if(!target) return;
        if(target.dataset.removeMask!==undefined) {regions.splice(Number(target.dataset.removeMask),1);paint();}
        if(target.dataset.mask!=='add') return;
        const region=read(),answer=form.elements.label.value.trim();
        if(!image||!region||!answer||regions.length>=12) {status.textContent='Choisis une image, une zone et une réponse. Tu peux garder jusqu’à 12 zones.';return;}
        regions.push({answer,region});form.elements.label.value='';status.textContent='';paint();
      });
    }
    let pending=false;
    form.addEventListener('submit',async event=>{
      event.preventDefault();
      if(pending||studio.busy) return;
      pending=true;event.submitter.disabled=true;
      try {
        if(mask&&(!image||!regions.length)) throw new Error('Garde au moins une zone du schéma.');
        const formData=new FormData(form);
        const mediaData=mask?image:await studyAudio(formData.get('audio'));
        if(!form.isConnected||!current(source)) throw new Error('Le paquet de révisions a changé.');
        const prompt=String(formData.get('prompt')).trim(),chapter=String(formData.get('chapter')).trim()||'Général';
        const rows=mask?regions:[{answer:String(formData.get('answer')).trim()}];
        if(!prompt||rows.some(row=>!row.answer)) throw new Error('Indique la question et la réponse.');
        const asset=crypto.randomUUID(),deck=source.deck;
        const cards=rows.map(({answer,region})=>editCard({kind:'qa',prompt,answer,chapter,hints:[],
          media:mask?{type:'mask',asset,region}:{type:'audio',asset}},dayKey(),null,crypto.randomUUID()));
        await studio.persist({...deck,media:{...deck.media,[asset]:mediaData},cards:[...deck.cards,...cards]});
        if(form.isConnected) studio.close();
        studio.notify(cards.length>1?cards.length+' cartes créées.':'Carte créée.');
      } catch(error) {status.textContent=error.message;}
      finally {pending=false;event.submitter.disabled=false;}
    });
  }
}

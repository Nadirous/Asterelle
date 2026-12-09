import {dayKey,escapeHtml as e,markdown,titleOf} from './model.mjs';
import {store} from './storage.mjs';
import {cardQueue,defaultIntervals,rateCard} from './study.mjs';

const progressKey='course-review-progress';
const courseTitle=path=>titleOf(path).replace(/ · Révisions$/,'');

export function courseCards(text) {
  const section=/^## Cartes mémoire[ \t]*\r?\n([\s\S]*?)(?=^##[^#]|$(?![\s\S]))/m.exec(text)?.[1];
  if(!section) return [];
  return [...section.matchAll(/^### ([^\r\n]+)\r?\n([\s\S]*?)(?=^### |$(?![\s\S]))/gm)]
    .map(([,label,answer])=>({label:label.trim(),answer:answer.trim()})).filter(card=>card.label&&card.answer);
}

export function courseReminders(date) {
  const progress=store.read(progressKey,{});
  return Object.entries(progress).flatMap(([path,grades])=>{
    const count=Object.values(grades).filter(grade=>grade.due&&(date===dayKey()?grade.due<=date:grade.due===date)).length;
    return count?[{path,title:courseTitle(path),count}]:[];
  }).sort((a,b)=>a.title.localeCompare(b.title,'fr'));
}

export function reviewCourse({note,show,modal,close,notify=()=>{},scheduledFor}) {
  const today=dayKey();
  const saved=store.read(progressKey,{})[note.path]??{};
  const cards=courseCards(note.text).map((card,index)=>{
    const id=JSON.stringify([index,card.label]);
    const grade=Object.hasOwn(saved,id)?saved[id]:null;
    return {...card,id,due:grade?.due??'',interval:grade?.interval??0};
  });
  if(!cards.length) return;
  const queue=scheduledFor?cards.filter(card=>card.due&&(scheduledFor===today?card.due<=today:card.due===scheduledFor)):cards;
  let batch=cardQueue(queue,{today:scheduledFor??today}), step=0, known=0, retry=[],practice=false;
  const grades=Object.fromEntries(cards.filter(card=>card.due).map(({id,due,interval})=>[id,{due,interval}]));
  const assess=(card,rating)=>{
    if(practice) return;
    const {due,interval}=rateCard({...card,interval:grades[card.id]?.interval??card.interval},rating,defaultIntervals,today);
    grades[card.id]={due,interval};
    try {store.write(progressKey,{...store.read(progressKey,{}),[note.path]:grades});}
    catch {notify('La séance continue. Les échéances n’ont pas pu être enregistrées.');}
  };
  const control=(value,label,primary=false)=>'<button type="button" class="button'+(primary?' primary':'')+'" data-course-card="'+value+'">'+label+'</button>';
  const title='Réviser · '+courseTitle(note.path);
  const render=()=>{
    const card=batch[step];
    show('course-cards',title,card?
      '<section class="section-stack" data-course-card-session><p class="small-copy">Carte '+(step+1)+' sur '+batch.length+'</p>'+
      '<progress value="'+step+'" max="'+batch.length+'" aria-label="Progression des révisions"></progress><h3>'+e(card.label)+'</h3>'+
      '<div>'+control('reveal','Voir la réponse',true)+'</div><div class="section-stack" data-course-answer hidden>'+
      '<div class="note-body">'+markdown(card.answer)+'</div><div class="field-line">'+control('retry','À revoir')+control('known','Je savais',true)+'</div></div></section>':
      '<section class="section-stack" data-course-card-session><h3>'+(batch.length?'Séance terminée':'Tu es à jour')+'</h3><p>'+
      (batch.length?known+' carte'+(known===1?' retenue':'s retenues')+' sur '+batch.length+'.':'Les prochaines cartes à revoir apparaîtront dans ton agenda.')+'</p><div class="field-line">'+
      (retry.length?control('restart','Revoir les cartes oubliées',true):'')+control('practice','Relire toutes les cartes')+control('close','Terminer')+'</div></section>');
    const session=modal.querySelector('[data-course-card-session]');
    session.addEventListener('click',event=>{
      const button=event.target.closest('[data-course-card]');
      if(!button) return;
      switch(button.dataset.courseCard) {
        case 'reveal':
          button.hidden=true;
          session.querySelector('[data-course-answer]').hidden=false;
          session.querySelector('[data-course-card=retry]').focus();
          break;
        case 'retry': assess(card,'again');retry.push(card);step++;render();break;
        case 'known': assess(card,'known');known++;step++;render();break;
        case 'restart': batch=retry;retry=[];step=known=0;practice=true;render();break;
        case 'practice': batch=cards;retry=[];step=known=0;practice=true;render();break;
        case 'close': close();break;
      }
    });
    session.querySelector('button').focus();
  };
  render();
}

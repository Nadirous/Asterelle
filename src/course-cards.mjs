import {escapeHtml as e,markdown,titleOf} from './model.mjs';

export function courseCards(text) {
  const section=/^## Cartes mémoire[ \t]*\r?\n([\s\S]*?)(?=^##[^#]|$(?![\s\S]))/m.exec(text)?.[1];
  if(!section) return [];
  return [...section.matchAll(/^### ([^\r\n]+)\r?\n([\s\S]*?)(?=^### |$(?![\s\S]))/gm)]
    .map(([,label,answer])=>({label:label.trim(),answer:answer.trim()})).filter(card=>card.label&&card.answer);
}

export function reviewCourse({note,show,modal,close}) {
  let batch=courseCards(note.text), step=0, known=0, retry=[];
  if(!batch.length) return;
  const control=(value,label,primary=false)=>'<button type="button" class="button'+(primary?' primary':'')+'" data-course-card="'+value+'">'+label+'</button>';
  const title='Réviser · '+titleOf(note.path).replace(/ · Révisions$/,'');
  const render=()=>{
    const card=batch[step];
    show('course-cards',title,card?
      '<section class="section-stack" data-course-card-session><p class="small-copy">Carte '+(step+1)+' sur '+batch.length+'</p>'+
      '<progress value="'+step+'" max="'+batch.length+'" aria-label="Progression des révisions"></progress><h3>'+e(card.label)+'</h3>'+
      '<div>'+control('reveal','Voir la réponse',true)+'</div><div class="section-stack" data-course-answer hidden>'+
      '<div class="note-body">'+markdown(card.answer)+'</div><div class="field-line">'+control('retry','À revoir')+control('known','Je savais',true)+'</div></div></section>':
      '<section class="section-stack" data-course-card-session><h3>Séance terminée</h3><p>'+
      known+' carte'+(known===1?' retenue':'s retenues')+' sur '+batch.length+'.</p><div class="field-line">'+
      (retry.length?control('restart','Revoir les cartes oubliées',true):'')+control('close','Terminer')+'</div></section>');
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
        case 'retry': retry.push(card);step++;render();break;
        case 'known': known++;step++;render();break;
        case 'restart': batch=retry;retry=[];step=known=0;render();break;
        case 'close': close();break;
      }
    });
    session.querySelector('button').focus();
  };
  render();
}

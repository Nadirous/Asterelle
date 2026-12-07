const segment=text=>{
  const sentences=typeof Intl.Segmenter==='function'?[...new Intl.Segmenter('fr',{granularity:'sentence'}).segment(text)].map(row=>row.segment):[text];
  return sentences.flatMap(line=>{
    const words=line.trim().split(/\s+/),output=[];
    let current='';
    for(const word of words) {
      if(current.length+word.length>520) {output.push(current);current='';}
      current+=(current?' ':'')+word;
    }
    if(current) output.push(current);
    return output;
  });
};

export class NoteSpeech {
  stop() {
    if(!this.active) return;
    this.active=null;
    this.marked?.classList.remove('spoken-paragraph');this.marked=null;
    speechSynthesis.cancel();
    if(this.status?.isConnected) this.status.textContent='Lecture arrêtée.';
  }

  mount(controls,sections,select) {
    if(!globalThis.speechSynthesis||!globalThis.SpeechSynthesisUtterance) return;
    const control=document.createElement('details');
    control.className='reading-speech';
    control.innerHTML='<summary>Écouter la note</summary><div class="field-line"><button class="button" type="button" data-read="start">Lire la note</button>'+ 
      '<button class="button" type="button" data-read="pause">Mettre la lecture en pause</button><button class="button" type="button" data-read="stop">Arrêter la lecture</button>'+ 
      '<label class="field">Vitesse de lecture audio<input type="range" min="0.6" max="1.5" step="0.1" value="1"></label></div>'+ 
      '<p class="small-copy" role="status"></p>';
    controls.append(control);
    const steps=sections.flatMap(({element},index)=>[...element.querySelectorAll('h1,h2,h3,h4,h5,h6,p,blockquote,li')].flatMap(node=>{
      if(node.closest('li')!==node&&node.closest('li')) return [];
      return segment(node.textContent.trim()).map(text=>({node,index,text}));
    }));
    this.status=control.querySelector('[role=status]');
    const pause=control.querySelector('[data-read=pause]');
    control.addEventListener('click',event=>{
      const action=event.target.closest('button')?.dataset.read;
      if(action==='start') {
        this.stop();
        if(!steps.length) {this.status.textContent='Il n’y a aucun paragraphe à lire.';return;}
        const voice=speechSynthesis.getVoices().find(voice=>voice.localService&&voice.lang.toLowerCase().startsWith('fr'))||
          speechSynthesis.getVoices().find(voice=>voice.localService);
        this.active={control,steps,select,index:0,voice};pause.textContent='Mettre la lecture en pause';this.next();
      }
      if(action==='pause'&&this.active?.control===control) {
        if(speechSynthesis.paused) {speechSynthesis.resume();pause.textContent='Mettre la lecture en pause';}
        else {speechSynthesis.pause();pause.textContent='Reprendre la lecture';}
      }
      if(action==='stop') this.stop();
    });
  }

  next() {
    const active=this.active,step=active?.steps[active.index];
    if(!active?.control.isConnected) {this.stop();return;}
    if(!step) {this.stop();this.status.textContent='Fin de la note.';return;}
    if(this.marked!==step.node) {
      this.marked?.classList.remove('spoken-paragraph');this.marked=step.node;
      active.select(step.index,false);step.node.classList.add('spoken-paragraph');step.node.scrollIntoView({block:'nearest'});
    }
    const utterance=new SpeechSynthesisUtterance(step.text);
    utterance.lang=active.voice?.lang||'fr-FR';
    if(active.voice) utterance.voice=active.voice;
    utterance.rate=active.control.querySelector('[type=range]').valueAsNumber;
    utterance.onend=()=>{if(this.active===active) {active.index++;this.next();}};
    utterance.onerror=()=>{if(this.active===active) {this.stop();this.status.textContent='La voix de lecture du système est indisponible.';}};
    this.status.textContent='Lecture en cours.';
    speechSynthesis.speak(utterance);
  }
}

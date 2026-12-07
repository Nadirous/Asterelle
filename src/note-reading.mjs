import { escapeHtml as e } from './model.mjs';
import { icon } from './icons.mjs';
import { store } from './storage.mjs';
import { readingPlan, wordOffsets } from './reading-plan.mjs';
import { NoteSpeech } from './note-speech.mjs';

export const visionFilters='<svg class="pref-filters" aria-hidden="true" focusable="false" xmlns="http://www.w3.org/2000/svg"><defs>'+
  Object.entries({
    deuter:'.3673 .8606 -.228 0 0 .2801 .673 .047 0 0 -.012 .043 .969 0 0 0 0 0 1 0',
    protan:'.1523 1.0526 -.2049 0 0 .1145 .7863 .0992 0 0 -.0039 -.0481 1.052 0 0 0 0 0 1 0',
    tritan:'1.2555 -.0767 -.1788 0 0 -.0784 .9308 .1476 0 0 .0047 .6914 .3039 0 0 0 0 0 1 0',
  }).map(([id,matrix])=>'<filter id="pref-'+id+'" color-interpolation-filters="linearRGB"><feColorMatrix type="matrix" values="'+matrix+'"/></filter>').join('')+'</defs></svg>';

export class NoteReader {
  constructor() {this.locations=new Map();this.audio=new NoteSpeech();}

  closeFocus() {
    this.audio.stop();
    this.focusKey=null;
    document.querySelector('#app')?.classList.remove('reading-focus');
    const control=document.querySelector('[data-reading-focus]');
    if(control) {control.textContent='Lire sans distractions';control.setAttribute('aria-pressed','false');}
  }

  mount(article,key,preferences) {
    if(!article) return;
    this.audio.stop();
    const sections=[];
    let section;
    for(const node of [...article.children]) {
      if(!section||node.matches('h1,h2,h3,h4,h5,h6')) {
        const element=document.createElement('section');
        element.className='reading-section';
        element.tabIndex=-1;
        element.id='reading-section-'+sections.length;
        const hasHeading=node.matches('h1,h2,h3,h4,h5,h6');
        if(hasHeading) {
          node.id=node.id||element.id+'-heading';
          element.setAttribute('aria-labelledby',node.id);
        }
        const heading=hasHeading?node.textContent:'Introduction';
        section={element,heading};
        sections.push(section);
      }
      section.element.append(node);
    }
    const lane=document.createElement('div');
    lane.className='reading-lane';
    const panels=sections.map(item=>item.element);
    lane.append(...panels);
    article.replaceChildren(lane);
    const state=this.locations.get(key)||{page:0,line:45,guide:preferences.guide};
    if(state.prefGuide!==preferences.guide) {
      state.guide=preferences.guide;
      state.prefGuide=preferences.guide;
    }
    if(state.page>=panels.length) state.page=0;
    this.locations.set(key,state);
    const controls=document.createElement('div');
    controls.className='reading-navigation';
    const focusMode=document.createElement('button');
    focusMode.type='button';focusMode.className='button';focusMode.dataset.readingFocus='';
    const setFocus=active=>{
      this.focusKey=active?key:null;
      document.querySelector('#app')?.classList.toggle('reading-focus',active);
      focusMode.textContent=active?'Quitter la lecture sans distractions':'Lire sans distractions';
      focusMode.setAttribute('aria-pressed',String(active));
    };
    focusMode.addEventListener('click',()=>setFocus(this.focusKey!==key));
    setFocus(this.focusKey===key);
    controls.append(focusMode);
    const paged=preferences.pages==='section'&&panels.length>1;
    const overview=preferences.sections&&panels.length>1;
    let pages;
    if(overview) {
      const details=document.createElement('details');
      details.className='reading-overview';
      details.innerHTML='<summary>Aperçu des sections ('+panels.length+')</summary><ol>'+
        sections.map(({heading,element},index)=>{
          const excerpt=(element.querySelector('p,li,blockquote')?.textContent||'').trim().replace(/\s+/g,' ');
          return '<li><button class="text-button" type="button" data-reading-page="'+index+'">'+e(heading)+'</button>'+
            (excerpt?'<span>'+e(excerpt.length>100?excerpt.slice(0,97).trimEnd()+'…':excerpt)+'</span>':'')+'</li>';
        }).join('')+'</ol>';
      controls.append(details);
    }
    if(paged) {
      pages=document.createElement('div');
      pages.className='reading-pages';
      pages.innerHTML='<button type="button" class="button" data-reading-step="-1">Section précédente</button>'+
        '<span class="small-copy" role="status"></span><button type="button" class="button" data-reading-step="1">Section suivante</button>';
      controls.append(pages);
    }
    if(preferences.guide) {
      const guide=document.createElement('div');
      guide.className='field-line reading-guide';
      guide.innerHTML='<button class="button" type="button" aria-pressed="'+state.guide+'">'+icon('menu')+' Ligne-guide</button>'+
        '<label class="field">Position de la ligne-guide<input type="range" min="0" max="94" value="'+state.line+'"></label>';
      const button=guide.querySelector('button'),slider=guide.querySelector('input');
      const setGuide=()=>{lane.dataset.guide=String(state.guide);lane.style.setProperty('--guide-line',state.line+'%');
        button.setAttribute('aria-pressed',String(state.guide));slider.disabled=!state.guide;};
      slider.addEventListener('input',()=>{state.line=Number(slider.value);setGuide();});
      button.addEventListener('click',()=>{state.guide=!state.guide;setGuide();});
      setGuide();
      controls.append(guide);
    }
    this.planning(controls,sections,key,state,select);
    this.audio.mount(controls,sections,select);
    function select(index,focus) {
      if(!panels[index]) return;
      state.page=index;
      if(paged) {
        panels.forEach((element,i)=>{element.hidden=i!==index;});
        const [back,next]=pages.querySelectorAll('button');
        back.disabled=index===0;
        next.disabled=index===panels.length-1;
        pages.querySelector('[role=status]').textContent=(index+1)+' sur '+panels.length+' · '+sections[index].heading;
      }
      if(focus) {
        panels[index].focus({preventScroll:true});
        panels[index].scrollIntoView({block:'nearest'});
      }
    }
    controls.addEventListener('click',event=>{
      const button=event.target.closest('button');
      if(!button) return;
      if(button.dataset.readingStep) select(state.page+Number(button.dataset.readingStep),false);
      if(button.dataset.readingPage) select(Number(button.dataset.readingPage),true);
    });
    if(controls.children.length) article.prepend(controls);
    select(state.page,false);
  }

  planning(controls,sections,key,state,select) {
    if(!sections.length) return;
    const options=new Map(sections.map(({heading},index)=>[index,heading]));
    const profile=store.read('reading-pace',{rate:190,minutes:10});
    const plan=document.createElement('details');
    plan.className='reading-workplan';
    plan.innerHTML='<summary>Planifier la lecture</summary><form class="field-line">'+
      '<label class="field">Mots par minute<input type="number" name="pace" min="80" max="550" value="'+Number(profile.rate||190)+'" required></label>'+
      '<label class="field">Minutes par créneau<input type="number" name="minutes" min="1" max="120" value="'+Number(profile.minutes||10)+'" required></label>'+
      '<button class="button" type="submit">Répartir la lecture</button></form><div class="section-stack" data-reading-intervals role="status"></div>';
    controls.append(plan);
    const output=plan.querySelector('[data-reading-intervals]');
    const wordMap=sections.map(({element})=>{
      const walker=document.createTreeWalker(element,NodeFilter.SHOW_TEXT),chunks=[];
      let node,count=0;
      while((node=walker.nextNode())) {
        const offsets=wordOffsets(node.textContent);
        if(!offsets.length) continue;
        chunks.push({node,offsets,start:count});count+=offsets.length;
      }
      return {chunks,count};
    });
    const scrollTo=(index,word)=>{
      select(index,true);
      const location=wordMap[index].chunks.findLast(item=>item.start<=word);
      if(!location) return;
      const range=new Range(),offset=location.offsets[Math.min(location.offsets.length-1,word-location.start)];
      range.setStart(location.node,offset);range.setEnd(location.node,Math.min(location.node.length,offset+1));
      const line=range.getBoundingClientRect(),scroll=sections[index].element.closest('#content-view');
      if(scroll&&scroll.scrollHeight>scroll.clientHeight) scroll.scrollTop+=line.top-scroll.getBoundingClientRect().top-50;
      else if(line.top<0||line.top>window.innerHeight) location.node.parentElement.scrollIntoView({block:'center'});
    };
    let segments=[];
    plan.querySelector('form').addEventListener('submit',event=>{
      event.preventDefault();
      const values=new FormData(event.currentTarget);
      try {
        const rate=Number(values.get('pace')),minutes=Number(values.get('minutes'));
        segments=readingPlan(wordMap,rate,minutes);
        store.write('reading-pace',{rate,minutes});
        output.innerHTML=segments.length?'<ol>'+segments.map((row,index)=>'<li><button class="text-button" type="button" data-reading-segment="'+index+'">'+
          'Créneau '+(index+1)+' · '+row.minutes+' min · '+e(options.get(row.index))+'</button><small> · '+row.count+' mots</small></li>').join('')+'</ol>':'<p>Aucun texte à répartir.</p>';
      } catch(error) {output.textContent=error.message;}
    });
    output.addEventListener('click',event=>{
      const target=event.target.closest('button[data-reading-segment]'),item=target&&segments[Number(target.dataset.readingSegment)];
      if(item) scrollTo(item.index,item.word);
    });
    const keyMarks='reading-stops:'+key;
    const bookmarks=document.createElement('details');
    bookmarks.className='reading-bookmarks';
    bookmarks.innerHTML='<summary>Arrêts de lecture</summary><form class="field-line">'+
      '<label class="field">Annotation de l’arrêt<input name="note" maxlength="180" required></label>'+
      '<button class="button" type="submit">Marquer cet arrêt</button></form><div data-reading-stops role="status"></div>';
    controls.append(bookmarks);
    const list=bookmarks.querySelector('[data-reading-stops]');
    const read=()=>{const marks=store.read(keyMarks,[]);return Array.isArray(marks)?marks.slice(0,12):[];};
    const paint=()=>{
      const marks=read();
      list.innerHTML=marks.length?'<ul>'+marks.map((mark,index)=>'<li><button class="text-button" type="button" data-reading-stop="'+index+'">'+
        e(mark.note)+'</button><small> · '+e(mark.heading)+'</small></li>').join('')+'</ul>':'';
    };
    paint();
    bookmarks.querySelector('form').addEventListener('submit',event=>{
      event.preventDefault();
      const note=String(new FormData(event.currentTarget).get('note')).trim().slice(0,180);
      if(!note) return;
      const scroll=sections[0].element.closest('#content-view');
      const lane=sections.findIndex(({element})=>!element.hidden&&element.getBoundingClientRect().bottom>(scroll?.getBoundingClientRect().top||0)+55);
      const page=sections.some(row=>row.element.hidden)?state.page:Math.max(0,lane);
      const word=wordMap[page].chunks.find(row=>row.node.parentElement.getBoundingClientRect().bottom>(scroll?.getBoundingClientRect().top||0)+55)?.start||0;
      try {
        store.write(keyMarks,[{heading:options.get(page),note,page,word},...read()].slice(0,12));
        event.currentTarget.reset();paint();
      } catch(error) {list.textContent=error.message;}
    });
    list.addEventListener('click',event=>{
      const control=event.target.closest('button[data-reading-stop]'),mark=control&&read()[Number(control.dataset.readingStop)];
      if(!mark) return;
      const found=sections.findIndex(row=>row.heading===mark.heading);
      const page=found>=0?found:Math.min(mark.page,sections.length-1);
      scrollTo(page,mark.word);
    });
  }
}

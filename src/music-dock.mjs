import {icon} from './icons.mjs';
import {escapeHtml as e} from './model.mjs';
import {musicLink,musicProviders} from './music-links.mjs';
import './music-dock.css';

const storageKey='music-favorites';
const kinds={track:'Morceau',song:'Morceau',album:'Album',playlist:'Playlist'};

export class MusicDock {
  constructor(root,trigger,store,openLink) {
    Object.assign(this,{root,trigger,store,openLink});
    const saved=store.read(storageKey,[]);
    this.items=Array.isArray(saved)?saved.flatMap(item=>{
      const link=musicLink(item?.url);
      return link&&typeof item.title==='string'?[{...link,title:item.title.slice(0,100)}]:[];
    }):[];
    this.list=root.querySelector('.music-favorites');
    this.status=root.querySelector('.music-status');
    this.player=root.querySelector('.music-player');
    this.form=root.querySelector('form');
    this.form.addEventListener('submit',event=>{
      event.preventDefault();
      const data=new FormData(this.form);
      const link=musicLink(data.get('url'));
      if(!link) {
        this.message('Copie l’adresse complète d’un morceau, d’un album ou d’une playlist. Si le lien est raccourci, ouvre-le dans ton navigateur et copie l’adresse finale.');
        this.form.elements.url.focus();return;
      }
      if(this.items.some(item=>item.url===link.url)) {
        this.message('Ce lien figure déjà dans tes favoris.');return;
      }
      const title=String(data.get('title')).trim()||kinds[link.type]+' · '+musicProviders[link.service];
      if(!this.save([{...link,title},...this.items])) return;
      this.form.reset();this.message('Favori ajouté.');this.renderList();
      this.list.querySelector('button').focus();
    });
    root.addEventListener('click',event=>this.click(event));
    root.addEventListener('keydown',event=>{
      if(event.key==='Escape') {event.stopPropagation();this.hide();}
    });
    this.renderList();
  }

  message(text) {this.status.textContent=text;}

  save(items) {
    try {this.store.write(storageKey,items.map(({url,title})=>({url,title})));}
    catch {this.message('Impossible d’enregistrer les favoris sur cet appareil.');return false;}
    this.items=items;return true;
  }

  toggle() {
    if(!this.root.hidden) {this.hide();return;}
    this.root.hidden=false;this.trigger.setAttribute('aria-expanded','true');
    this.root.querySelector('h2').focus();
  }

  hide(restoreFocus=true) {
    this.root.hidden=true;this.trigger.setAttribute('aria-expanded','false');
    if(restoreFocus) this.trigger.focus();
  }

  renderList() {
    this.list.innerHTML=this.items.length?this.items.map((item,index)=>
      '<li><button type="button" class="music-favorite" data-music="play" data-index="'+index+'" aria-pressed="'+(this.playing?.url===item.url)+'">'+icon('play')+
      '<span><strong>'+e(item.title)+'</strong><small>'+musicProviders[item.service]+'</small></span></button>'+
      '<button type="button" class="icon-button" data-music="remove" data-index="'+index+'" aria-label="'+e('Retirer '+item.title)+'" title="Retirer le favori">'+icon('trash')+'</button></li>'
    ).join(''):'<li class="music-placeholder">Tes favoris apparaîtront ici.</li>';
  }

  play(item) {
    this.playing=item;
    this.trigger.classList.add('music-loaded');
    const frame=document.createElement('iframe');
    frame.title='Lecteur '+musicProviders[item.service]+' · '+item.title;
    frame.height=String(item.height);
    frame.allow='autoplay; encrypted-media; fullscreen';
    frame.setAttribute('allowfullscreen','');
    frame.setAttribute('sandbox','allow-scripts allow-same-origin allow-presentation');
    frame.referrerPolicy='no-referrer';
    frame.src=item.embed;
    this.player.replaceChildren(frame);
    this.player.closest('.music-now').hidden=false;
    this.root.querySelector('[data-music=external]').textContent='Ouvrir dans '+musicProviders[item.service];
    this.markPlaying();
    this.message('Lecteur '+musicProviders[item.service]+' · '+item.title);
    this.player.closest('.music-now').scrollIntoView({block:'nearest'});
  }

  stop() {
    this.playing=null;this.player.replaceChildren();this.player.closest('.music-now').hidden=true;
    this.trigger.classList.remove('music-loaded');
    this.markPlaying();
    this.message('Lecteur arrêté.');
  }

  markPlaying() {
    for(const entry of this.list.querySelectorAll('[data-music=play]')) {
      entry.setAttribute('aria-pressed',String(this.items[Number(entry.dataset.index)]?.url===this.playing?.url));
    }
  }

  async click(event) {
    const button=event.target.closest('button[data-music]');
    if(!button) return;
    const action=button.dataset.music;
    if(action==='hide') this.hide();
    if(action==='stop') {this.stop();this.root.querySelector('h2').focus();}
    if(action==='external'&&this.playing) {
      try {await this.openLink(this.playing.url);}
      catch {this.message('Impossible d’ouvrir le service dans le navigateur.');}
    }
    const item=this.items[Number(button.dataset.index)];
    if(!item) return;
    if(action==='play'&&this.playing?.url!==item.url) this.play(item);
    if(action==='remove'&&this.save(this.items.filter(entry=>entry!==item))) {
      if(this.playing?.url===item.url) this.stop();
      this.renderList();this.message('Favori retiré.');
      (this.list.querySelector('button')||this.form.elements.url).focus();
    }
  }
}

import { icon } from './icons.mjs';

export const floorWidth=1536;
export const floorHeight=1024;
const zoomLevels=[1,1.35,1.75,2.4,3.2];
const zones=[
  {label:'Bureaux',center:[606,320]},
  {label:'Réunion',center:[1291,160]},
  {label:'Studio',center:[1320,415]},
  {label:'Jardin',center:[265,779]},
  {label:'Accueil',center:[721,772]},
  {label:'Salon',center:[1260,778]},
];

export function officeControls() {
  const control=(name,label,symbol)=>'<button type="button" class="button ghost cowork-camera-btn" data-cowork-camera="'+name+
    '" aria-label="'+label+'" title="'+label+'">'+icon(symbol)+'</button>';
  return '<div class="cowork-camera-bar"><div class="cowork-zones" role="group" aria-label="Espaces du bureau">'+
    zones.map(({label},i)=>'<button type="button" class="cowork-zone" data-cowork-zone="'+i+'">'+label+'</button>').join('')+
    '</div><div class="cowork-camera-buttons" role="group" aria-label="Cadrage du bureau">'+
    control('out','Dézoomer','minus')+'<output class="cowork-zoom-value" aria-label="Niveau de zoom">100 %</output>'+
    control('in','Zoomer','plus')+control('fit','Vue d’ensemble','target')+control('fullscreen','Plein écran','expand')+
    '</div></div>';
}

export class OfficeCamera {
  constructor(panel) {
    this.panel=panel;
    this.viewport=panel.querySelector('#cowork-floor');
    this.scene=panel.querySelector('.cowork-scene');
    this.level=0;
    this.anchor=[.5,.5];
    this.abort=new AbortController();
    const on=(target,type,listener,options={})=>target.addEventListener(type,listener,{...options,signal:this.abort.signal});
    on(panel,'click',event=>{
      const zone=event.target.closest('[data-cowork-zone]');
      if(zone) {
        this.level=this.viewport.clientWidth<600?4:3;
        this.center(zones[Number(zone.dataset.coworkZone)].center);
        return;
      }
      const button=event.target.closest('[data-cowork-camera]');
      if(button) this.act(button.dataset.coworkCamera);
    });
    on(this.viewport,'scroll',()=>{this.anchor=this.pointAtCenter();},{passive:true});
    on(this.viewport,'wheel',event=>{
      if(!event.ctrlKey||!event.deltaY) return;
      event.preventDefault();
      this.act(event.deltaY<0?'in':'out');
    },{passive:false});
    on(this.viewport,'keydown',event=>{
      if(event.target!==this.viewport||event.ctrlKey||event.metaKey||event.altKey) return;
      const keys={'+':'in','=':'in','-':'out','0':'fit'};
      if(!Object.hasOwn(keys,event.key)) return;
      event.preventDefault();
      this.act(keys[event.key]);
    });
    on(this.viewport,'pointerdown',event=>{
      if(event.pointerType!=='mouse'||event.button!==0||this.level===0||event.target.closest('button')) return;
      this.drag={id:event.pointerId,x:event.clientX,y:event.clientY,left:this.viewport.scrollLeft,top:this.viewport.scrollTop};
      this.viewport.setPointerCapture(event.pointerId);
      this.viewport.classList.add('is-dragging');
    });
    on(this.viewport,'pointermove',event=>{
      if(this.drag?.id!==event.pointerId) return;
      this.viewport.scrollTo(this.drag.left+this.drag.x-event.clientX,this.drag.top+this.drag.y-event.clientY);
    });
    on(this.viewport,'lostpointercapture',()=>{
      this.drag=null;
      this.viewport.classList.remove('is-dragging');
    });
    this.fullscreenButton=panel.querySelector('[data-cowork-camera="fullscreen"]');
    this.fullscreenButton.hidden=!document.fullscreenEnabled;
    on(document,'fullscreenchange',()=>{
      const label=document.fullscreenElement===panel?'Quitter le plein écran':'Plein écran';
      this.fullscreenButton.title=label;
      this.fullscreenButton.setAttribute('aria-label',label);
      this.fullscreenButton.innerHTML=icon(document.fullscreenElement===panel?'collapse':'expand');
    });
    this.resize=new ResizeObserver(()=>this.render());
    this.resize.observe(this.viewport);
    this.render();
  }

  pointAtCenter() {
    const frame=this.viewport.getBoundingClientRect();
    const image=this.scene.getBoundingClientRect();
    if(!image.width||!frame.width) return this.anchor;
    return [(frame.x+frame.width/2-image.x)/image.width,(frame.y+frame.height/2-image.y)/image.height];
  }

  center([x,y]) {
    this.anchor=[x/floorWidth,y/floorHeight];
    this.render();
  }

  act(name) {
    if(name==='fullscreen') {
      const change=document.fullscreenElement===this.panel?document.exitFullscreen():this.panel.requestFullscreen();
      void change.catch(()=>{this.fullscreenButton.hidden=true;});
      return;
    }
    if(name==='fit') {
      this.level=0;
      this.anchor=[.5,.5];
    } else {
      this.anchor=this.pointAtCenter();
      this.level=Math.max(0,Math.min(zoomLevels.length-1,this.level+(name==='in'?1:-1)));
    }
    this.render();
  }

  render() {
    const {clientWidth,clientHeight}=this.viewport;
    if(!clientWidth||!clientHeight) return;
    const [x,y]=this.anchor;
    const zoom=zoomLevels[this.level];
    const width=Math.floor(Math.min(clientWidth,clientHeight*floorWidth/floorHeight)*zoom);
    const height=width*floorHeight/floorWidth;
    this.scene.style.width=width+'px';
    this.viewport.scrollTo(x*width-clientWidth/2,y*height-clientHeight/2);
    this.viewport.classList.toggle('is-zoomed',this.level>0);
    this.panel.querySelector('.cowork-zoom-value').textContent=Math.round(zoom*100)+' %';
    this.panel.querySelector('[data-cowork-camera="out"]').setAttribute('aria-disabled',String(this.level===0));
    this.panel.querySelector('[data-cowork-camera="in"]').setAttribute('aria-disabled',String(this.level===zoomLevels.length-1));
  }

  destroy() {
    this.abort.abort();
    this.resize.disconnect();
    if(document.fullscreenElement===this.panel) void document.exitFullscreen().catch(()=>{});
  }
}

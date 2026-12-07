import * as T from 'three';
import {icon} from './icons.mjs';
import {atlasMotion,easeFocus,galaxyModel,nearestStar,orbitPoint,screenTree,smooth,vector} from './galaxy-model.mjs';
import {ambientStars,filaments,openingAt,orbit,pointLayer,retarget,retargetFilaments,veil} from './galaxy-layers.mjs';
import {galaxyPost} from './galaxy-post.mjs';
import {GalaxyComets} from './galaxy-comets.mjs';
import {atlasCloud,atlasSky} from './galaxy-sky.mjs';

const clamp=(value,min=0,max=1)=>Math.min(max,Math.max(min,value));
const duration=atlasMotion;
const clear=(root)=>{
  root.traverse(node=>{node.geometry?.dispose();node.material?.dispose();node.userData.baked?.dispose();});
  root.clear();
};

export class GalaxyAtlas {
  constructor(canvas,labels,events,{flat=false}={}) {
    this.canvas=canvas;this.labels=labels;this.events=events;
    this.mode='galaxy';this.quality=0;this.visible=true;this.active=true;this.lastInteraction=performance.now();
    this.scene=new T.Scene();
    this.sky=atlasSky();
    this.camera=new T.PerspectiveCamera(38,1,.1,95);
    this.world=new T.Group();this.scene.add(this.world);
    this.graph=new T.Group();this.world.add(this.graph);
    this.ambient=new T.Group();this.scene.add(this.ambient);
    if(flat) {
      this.context=canvas.getContext('2d',{alpha:false});
      if(!this.context) throw Error('Canvas 2D indisponible');
      canvas.dataset.renderer='canvas2d';
    } else {
      const context=canvas.getContext('webgl2',{antialias:false,depth:false,stencil:false,powerPreference:'high-performance',alpha:false});
      if(!context) throw Error('WebGL 2 indisponible');
      this.renderer=new T.WebGLRenderer({canvas,context,antialias:false,powerPreference:'high-performance',alpha:false});
      canvas.dataset.renderer='webgl2';
      const gl=this.renderer.getContext(),info=gl.getExtension('WEBGL_debug_renderer_info');
      this.software=!!info&&/swiftshader|llvmpipe|software/i.test(gl.getParameter(info.UNMASKED_RENDERER_WEBGL));
      canvas.dataset.gpu=this.software?'logiciel':'webgl';
      this.renderer.outputColorSpace=T.SRGBColorSpace;
      this.renderer.toneMapping=T.ACESFilmicToneMapping;
      this.skyTexture=new T.CanvasTexture(this.sky);
      this.skyTexture.colorSpace=T.SRGBColorSpace;
      this.scene.background=this.skyTexture;
      this.effects=galaxyPost(this.renderer,this.scene,this.camera);
      this.background=ambientStars();this.ambient.add(...this.background);
      this.ring=orbit();this.world.add(this.ring);
      this.comets=new GalaxyComets(this.world);
    }
    this.reset();
    this.observer=new ResizeObserver(()=>this.resize()); this.observer.observe(canvas);
    this.controller=new AbortController();
    this.bindInput();
    this.resize();
    this.loop=now=>{this.handle=requestAnimationFrame(this.loop);this.renderFrame(now);};
    this.handle=requestAnimationFrame(this.loop);
  }

  configure(notes,index,theme,extras={}) {
    clear(this.graph);
    if(this.software&&notes.length>=1000) this.quality=3;
    this.model=galaxyModel(notes,index,theme,{...extras,flat:!!this.context});
    this.limit=notes.length;this.morph=1;this.morphStart=0;this.focused=null;this.hovered=null;this.tree=null;
    if(this.renderer) {
      const {records,dust,hubs,edges,groups}=this.model;
      this.dust=pointLayer(dust,this.mode,{dust:true});this.dust.renderOrder=3;
      this.hubLayer=pointLayer(hubs.map((hub,i)=>({position:hub.position,color:hub.color,size:14,brightness:.9,phase:(i%11)/11})),this.mode);
      this.hubLayer.renderOrder=5;
      this.cores=pointLayer(groups.map((group,index)=>({positions:group.positions,color:group.color,
        size:18*group.scale+4,brightness:.95,phase:(index%9)/9,group})),this.mode);
      this.cores.renderOrder=5;
      this.stars=pointLayer(records,this.mode,{instances:true});this.stars.renderOrder=6;
      this.filaments=filaments(edges.filter(edge=>!edge.arc),this.mode,false);this.filaments.renderOrder=4;
      this.arcs=filaments(edges.filter(edge=>edge.arc),this.mode,true);this.arcs.renderOrder=4;
      this.hubStems=filaments(hubs.map(hub=>({arc:false,a:{color:hub.color,rank:-1,phase:0,positions:{galaxy:hub.position,space:hub.position,brain:hub.position}},
        b:{color:hub.color,rank:-1,phase:0,positions:hub.group.positions}})),'galaxy',false);
      this.hubStems.renderOrder=2;
      this.veils=[veil(this.renderer,'#8463c4',vector(0,0,-1),7.4,8.2,.28),...groups.slice(0,5).map((group,i)=>{
        const nebula=veil(this.renderer,group.color,group.positions[this.mode],group.scale*2.85,i*5.2,.39);
        nebula.userData.group=group;return nebula;
      })];
      this.graph.add(...this.veils,this.filaments,this.arcs,this.hubStems,this.dust,this.cores,this.stars,this.hubLayer);
      this.updateDensity();
    } else for(const group of this.model.groups.slice(0,24)) group.cloud=atlasCloud(group.color,group.name);
    this.setupLabels();this.key='';this.dirty=true;this.resize();
    this.events.timeline?.(notes.length,this.model.order.at(-1));
  }

  setupLabels() {
    const {groups,hubs}=this.model;
    const notePool=Array.from({length:12},()=>this.label('map-note-label'));
    const folderLabels=groups.slice(0,24).map(group=>{
      const label=this.label('map-label');label.textContent=group.name;
      label.style.setProperty('--cluster',group.color);group.element=label;return label;
    });
    const hubLabels=hubs.map(hub=>{
      const label=this.label('map-hub-label');
      label.style.setProperty('--cluster',hub.color);
      const glyph=document.createElement('span');glyph.className='map-hub-glyph';
      glyph.innerHTML=icon({folder:'folder',project:'box',agent:'agents'}[hub.kind]);
      const legend=document.createElement('span');legend.className='map-hub-copy';
      const name=document.createElement('strong');name.textContent=hub.name.split('/').at(-1);
      const meta=document.createElement('small');meta.textContent=hub.label;
      legend.append(name,meta);label.append(glyph,legend);hub.element=label;return label;
    });
    this.noteLabels=notePool;
    this.labels.replaceChildren(...folderLabels,...hubLabels,...notePool);
  }

  label(name) {const node=document.createElement('span');node.className=name;node.hidden=true;return node;}

  updateDensity() {
    if(!this.dust||!this.model.dust.length) return;
    const count=this.power||this.quality>0?20_000:60_000;
    if(!this.dust.geometry.index) {
      const index=new Uint32Array(this.model.dust.length);
      // Draw the same fraction of each cluster at every quality level.
      let end=0;
      for(let offset=0;offset<3;offset++) for(let i=offset;i<index.length;i+=3) index[end++]=i;
      this.dust.geometry.setIndex(new T.BufferAttribute(index,1));
    }
    this.dust.geometry.setDrawRange(0,Math.min(count,this.model.dust.length));
    this.arcs.visible=this.quality<3;
    this.canvas.dataset.quality=String(this.quality);
  }

  resize() {
    const width=this.canvas.clientWidth,height=this.canvas.clientHeight;
    if(!width||!height) return;
    const maxRatio=this.software?(this.quality>=3?.48:.64):this.quality>=3?1:2;
    const ratio=Math.min(devicePixelRatio||1,maxRatio);
    if(this.width===width&&this.height===height&&this.ratio===ratio) return;
    this.width=width;this.height=height;this.ratio=ratio;
    if(this.renderer) {this.renderer.setPixelRatio(ratio);this.renderer.setSize(width,height,false);}
    else {this.canvas.width=Math.round(width*ratio);this.canvas.height=Math.round(height*ratio);}
    this.camera.aspect=width/height;
    this.baseDistance=19.8*Math.max(1,1.14/this.camera.aspect);
    this.camera.updateProjectionMatrix();this.effects?.resize(width,height,ratio,this.quality);this.dirty=true;
  }

  bindInput() {
    const {signal}=this.controller, {canvas}=this;
    canvas.addEventListener('pointerdown',event=>{
      if(event.button!==0&&event.button!==2) return;
      this.interact();this.drag={x:event.clientX,y:event.clientY,moved:false,pan:event.shiftKey||event.button===2};
      if(canvas.hasPointerCapture?.(event.pointerId)===false) canvas.setPointerCapture(event.pointerId);
    },{signal});
    canvas.addEventListener('pointermove',event=>{
      if(!this.drag) {this.hover(event);return;}
      this.interact();
      const dx=event.clientX-this.drag.x,dy=event.clientY-this.drag.y;
      if(Math.abs(dx)+Math.abs(dy)>2) this.drag.moved=true;
      if(this.drag.pan) {this.pan.x+=dx*.021/this.zoom;this.pan.y-=dy*.021/this.zoom;}
      else {this.rotation.y+=dx*.005;this.rotation.x=clamp(this.rotation.x+dy*.005,-1.2,1.2);}
      this.drag.x=event.clientX;this.drag.y=event.clientY;this.dirty=true;
    },{signal});
    canvas.addEventListener('pointerup',event=>{
      if(this.drag&&!this.drag.moved&&event.button===0) {
        const row=this.pick(event)?.row;
        if(row) this.events.select?.(row.note.path);
      }
      this.drag=null;
    },{signal});
    canvas.addEventListener('dblclick',event=>{
      const row=this.pick(event)?.row;
      if(row) this.events.open?.(row.note.path);
    },{signal});
    canvas.addEventListener('pointercancel',()=>{this.drag=null;},{signal});
    canvas.addEventListener('pointerleave',()=>this.leaveHover(),{signal});
    canvas.addEventListener('contextmenu',event=>event.preventDefault(),{signal});
    canvas.addEventListener('wheel',event=>{event.preventDefault();this.magnify(Math.exp(-event.deltaY*.0012));},{passive:false,signal});
  }

  interact() {this.lastInteraction=performance.now();this.flight=null;}

  hover(event) {
    const item=this.pick(event),row=item?.row||null;
    if(this.hovered===row) return;
    this.hovered=row;this.canvas.title=row?.title||'';this.canvas.style.cursor=row?'pointer':'grab';
    this.events.hover?.(row,item);this.dirty=true;
  }

  leaveHover() {if(this.hovered){this.hovered=null;this.canvas.title='';this.events.hover?.(null);this.dirty=true;}}

  pick(event) {
    if(!this.model||!this.width||this.cinema) return null;
    const now=performance.now();
    if(!this.tree||this.treeDirty&&now-this.treeAt>100) {
      this.tree=screenTree(this.model.records.filter(row=>row.rank<this.visibleCount&&(!this.filter||row.group.name===this.filter))
        .map(row=>({...this.project(this.position(row)),row})).filter(item=>Math.abs(item.z)<1));
      this.treeAt=now;this.treeDirty=false;
    }
    const area=this.canvas.getBoundingClientRect();
    return nearestStar(this.tree,event.clientX-area.left,event.clientY-area.top);
  }

  position(row,stamp=this.morph) {
    if(this.stars) {
      const {position,destination,phase}=this.stars.geometry.attributes;
      return vector().fromBufferAttribute(position,row.index).lerp(vector().fromBufferAttribute(destination,row.index),smooth(clamp((stamp-phase.getX(row.index)*.12)/.88)))
        .multiplyScalar(.48+.52*smooth(clamp((this.opening-.06)/.62)));
    }
    return row.positions[this.previousMode||this.mode].clone().lerp(row.positions[this.mode],smooth(stamp));
  }

  project(position) {
    const p=position.clone().applyMatrix4(this.world.matrixWorld).project(this.camera);
    return {x:(p.x+1)*this.width*.5,y:(1-p.y)*this.height*.5,z:p.z};
  }

  magnify(factor) {this.interact();this.zoom=clamp(this.zoom*factor,.48,3.8);this.dirty=true;}

  reset() {
    this.interact();this.rotation={x:0,y:0};this.pan=vector();this.zoom=1;
    this.focused=null;this.dirty=true;this.tree=null;
  }

  setMode(mode) {
    if(mode===this.mode) return;
    this.interact();this.previousMode=this.mode;this.mode=mode;
    if(this.stars) {
      retarget(this.stars,mode,this.morph);retarget(this.dust,mode,this.morph);retarget(this.cores,mode,this.morph);
      retargetFilaments(this.filaments,mode,this.morph);retargetFilaments(this.arcs,mode,this.morph);
    }
    this.morph=this.reducedMotion?1:0;this.morphStart=performance.now();this.dirty=true;this.tree=null;
  }

  play() {
    this.interact();this.setTimeline(this.model?.records.length??0);
    this.intro=this.reducedMotion?0:performance.now();this.dirty=true;
  }

  comet(path) {
    if(!this.comets||this.reducedMotion||this.power||this.mode!=='galaxy') return;
    const row=this.model?.byPath.get(path)||this.model?.byPath.get(this.selected)||this.model?.records.find(item=>item.color==='#f5b860')||this.model?.records[0];
    if(!row)return;
    const hub=this.model.hubs.find(item=>item.group===row.group);
    if(hub) this.comets.send(hub.position,row.positions.galaxy);
  }

  setTimeline(value) {this.limit=value;this.events.timeline?.(value,this.model?.order[value-1]);this.dirty=true;this.tree=null;}

  setTitles(value) {this.hideTitles=value;this.labels.hidden=value;this.dirty=true;}

  reduceMotion(value) {
    if(value===this.reducedMotion) return;
    this.reducedMotion=value;this.dirty=true;
    if(value) {this.intro=0;this.morph=1;this.comets?.clear();}
  }

  setCinema(value) {this.cinema=value;this.leaveHover();this.interact();this.dirty=true;}

  focus(path) {
    const row=this.model?.byPath.get(path);
    if(!row) return;
    this.interact();this.focused=row;this.selected=path;
    this.flight={start:performance.now(),from:this.pan.clone(),zoom:this.zoom,to:row};
    this.dirty=true;
  }

  adjacent(path,direction) {
    const records=this.model?.records;
    if(!records?.length) return null;
    const row=this.model.byPath.get(path);
    const linked=row?[...row.linked].map(path=>this.model.byPath.get(path)).filter(Boolean):[];
    const options=linked.length?linked:records.filter(other=>!this.filter||other.group.name===this.filter);
    if(!options.length) return null;
    this.keyboardIndex=(this.keyboardIndex??(direction<0?0:-1))+direction;
    return options[((this.keyboardIndex%options.length)+options.length)%options.length].note.path;
  }

  frameState(now,elapsed) {
    const opening=openingAt(now,this.intro);
    this.opening=opening;this.visibleCount=Math.min(this.limit??0,Math.ceil((this.model?.records.length??0)*smooth(clamp((opening-.10)/.56))));
    if(this.intro&&opening>=1) {this.intro=0;this.events.introFinished?.();}
    if(this.morph<1) this.morph=this.reducedMotion?1:clamp((now-this.morphStart)/duration.morph);
    if(this.flight) {
      const move=this.flight;
      const u=this.reducedMotion?1:clamp((now-move.start)/duration.focus);
      const at=this.position(move.to).applyEuler(new T.Euler(this.rotation.x,this.rotation.y,0));
      this.pan.copy(move.from).lerp(at.multiplyScalar(-1),easeFocus(u));
      this.zoom=T.MathUtils.lerp(move.zoom,1.66,easeFocus(u));
      if(u===1) this.flight=null;
    }
    if(!this.reducedMotion&&!this.power&&(this.cinema||!this.focused&&now-this.lastInteraction>duration.resume)) {
      this.rotation.y+=elapsed*duration.orbit;
    }
    this.world.rotation.set(this.rotation.x,this.rotation.y,0);
    this.world.position.copy(this.pan);
    this.camera.position.z=this.baseDistance/this.zoom;
    this.scene.updateMatrixWorld();this.camera.updateMatrixWorld();
    this.treeDirty=true;
  }

  updateLabels(elapsed) {
    if(this.hideTitles||this.cinema||!this.model) return;
    if(this.lastLabels!==undefined&&elapsed-this.lastLabels<45) return;
    this.lastLabels=elapsed;
    const {groups,hubs,byPath}=this.model;
    const occupied=[];
    const far=this.zoom<1.17&&this.mode==='galaxy';
    const close=this.zoom>1.43;
    const place=(el,point,weight,style)=>{
      if(!el)return;
      const {x,y,z}=point,w=style==='hub'?126:style==='note'?107:100;
      const Y=style==='hub'?y:y-20;
      const left=style==='hub'&&x>this.width*.48;
      const offset=style==='hub'?(left?31-w:-15):-w*.5;
      const box={x:x+offset,y:Y-16,w,h:32};
      const collision=occupied.some(other=>box.x<other.x+other.w&&box.x+box.w>other.x&&box.y<other.y+other.h&&box.y+box.h>other.y);
      const show=!collision&&weight>.13&&box.x>=9&&box.x+w<=this.width-9&&Y>88&&Y<this.height-78&&Math.abs(z)<1;
      el.hidden=!show;
      if(!show)return;
      if(style==='hub') el.dataset.side=left?'left':'right';
      const anchor=style==='hub'?(left?'calc(15px - 100%)':'-15px'):'-50%';
      el.style.transform=`translate(${Math.round(x)}px,${Math.round(Y)}px) translate(${anchor},-50%)`;
      el.style.opacity=String(weight);occupied.push(box);
    };
    for(const [i,hub] of hubs.entries()) {
      if(!far) {hub.element.hidden=true;continue;}
      const birth=clamp((this.opening-.64-i*.025)/.16);
      place(hub.element,this.project(hub.position),birth*(this.filter&&this.filter!==hub.group.name?.32:.93),'hub');
    }
    for(const group of groups) {
      if(this.mode==='galaxy'&&this.zoom<.82) {if(group.element) group.element.hidden=true;continue;}
      if(far&&hubs.some(hub=>hub.group===group&&hub.kind==='folder'&&!hub.element.hidden)) {
        if(group.element) group.element.hidden=true;
        continue;
      }
      const center=group.positions[this.previousMode||this.mode].clone().lerp(group.positions[this.mode],smooth(this.morph));
      place(group.element,this.project(center),(this.filter&&this.filter!==group.name?.30:far?.76:1)*smooth(this.opening),'folder');
    }
    const selection=byPath.get(this.selected);
    const detail=close?(selection?[selection,...[...selection.linked].map(path=>byPath.get(path)).filter(Boolean)]:this.model.records.slice(0,12)):[];
    for(const [i,label] of this.noteLabels.entries()) {
      const row=detail[i];label.hidden=true;
      if(!row||row.rank>=this.visibleCount) continue;
      label.textContent=row.title;
      place(label,this.project(this.position(row)),row===selection?1:.75,'note');
    }
  }

  amplify() {
    const key=[this.filter,this.selected,this.hovered?.note.path,this.focused?.note.path,this.highlight].join('|');
    if(key===this.key&&this.highlight===this.lastHighlight) return;
    this.key=key;this.lastHighlight=this.highlight;
    const hit=this.hovered||this.focused||this.model.byPath.get(this.selected);
    const brightness=row=>row===hit?2:row.note.path===this.selected?1.5:
      this.highlight?(this.highlight.has(row.note.path)?1.35:.20):this.filter&&row.group.name!==this.filter?.14:
      hit?(hit.linked.has(row.note.path)?1.24:.25):1;
    for(const row of this.model.records) this.stars.geometry.attributes.emphasis.setX(row.index,brightness(row));
    this.stars.geometry.attributes.emphasis.needsUpdate=true;
    const cores=this.cores.geometry.attributes.emphasis;
    this.cores.userData.items.forEach(({group},i)=>cores.setX(i,this.filter&&this.filter!==group.name||hit&&hit.group!==group?.23:1));
    cores.needsUpdate=true;
    const a=this.dust.geometry.attributes.emphasis;
    this.model.dust.forEach((row,i)=>a.setX(i,this.filter&&row.group.name!==this.filter?.16:hit&&row.group!==hit.group?.25:1));
    a.needsUpdate=true;
    for(const layer of [this.filaments,this.arcs]) {
      const {rows,segments}=layer.userData,a=layer.geometry.attributes.emphasis;
      rows.forEach((edge,i)=>{
        const weight=hit&&(edge.a===hit||edge.b===hit)?4.2:Math.min(brightness(edge.a),brightness(edge.b));
        for(let j=0;j<segments*2;j++) a.setX(i*segments*2+j,weight);
      });
      a.needsUpdate=true;
    }
  }

  renderWebGL(now) {
    this.amplify();
    for(const layer of [...this.background,this.stars,this.dust,this.hubLayer,this.cores]) {
      const u=layer.material.uniforms;
      u.clock.value=now/1000;u.morph.value=this.morph;u.ratio.value=this.ratio;
      u.motion.value=this.reducedMotion?0:1;u.limit.value=this.visibleCount;
      u.opening.value=this.opening;
    }
    for(const layer of this.background) {
      layer.position.x=this.rotation.y*layer.userData.parallax*1.7;
      layer.position.y=-this.rotation.x*layer.userData.parallax;
    }
    for(const layer of [this.filaments,this.arcs,this.hubStems]) {
      const u=layer.material.uniforms;
      u.morph.value=this.morph;u.limit.value=this.visibleCount;u.opening.value=this.opening;
    }
    this.ring.visible=this.mode!=='brain';
    this.ring.geometry.setDrawRange(0,Math.ceil(this.ring.userData.segments*smooth(clamp((this.opening-.40)/.38)))*2);
    this.hubStems.visible=this.hubLayer.visible=this.mode==='galaxy';
    this.hubLayer.material.uniforms.opening.value=.68*smooth(clamp((this.opening-.62)/.30));
    for(const mesh of this.veils) {
      const group=mesh.userData.group;
      if(group) {
        mesh.position.copy(group.positions[this.previousMode||this.mode]).lerp(group.positions[this.mode],smooth(this.morph));
        mesh.position.z-=1.1;
      }
      const focus=this.hovered||this.focused||this.model.byPath.get(this.selected);
      const dim=group&&(this.filter&&group.name!==this.filter||focus&&group!==focus.group);
      mesh.material.uniforms.opening.value=smooth(clamp(this.opening/.43))*(dim?.25:1);
    }
    this.comets.update(now,this.ratio,this.camera.aspect);
    if(this.power||this.software&&this.quality>=3) this.renderer.render(this.scene,this.camera);
    else this.effects.render(now,this.reducedMotion,false);
  }

  renderCanvas() {
    const g=this.context,{width,height,ratio}=this;
    g.setTransform(ratio,0,0,ratio,0,0);g.drawImage(this.sky,0,0,width,height);
    const hit=this.hovered||this.focused||this.model.byPath.get(this.selected);
    const groupWeight=group=>(this.filter&&this.filter!==group.name||hit&&hit.group!==group) ? .23 : 1;
    const step=smooth(clamp((this.opening-.40)/.38));
    if(this.mode!=='brain'&&step>0) {
      g.beginPath();
      for(let i=0;i<=Math.ceil(144*step);i++) {
        const p=this.project(orbitPoint(i/144*Math.PI*2));
        if(i===0) g.moveTo(p.x,p.y);else g.lineTo(p.x,p.y);
      }
      g.strokeStyle='#c2a8eb79';g.setLineDash([2,4]);g.stroke();g.setLineDash([]);
    }
    for(const group of this.model.groups) {
      if(!group.cloud) continue;
      const center=group.positions[this.previousMode||this.mode].clone().lerp(group.positions[this.mode],smooth(this.morph));
      const p=this.project(center);
      const size=Math.max(40,group.scale*height*.43*this.zoom);
      g.globalAlpha=groupWeight(group)*smooth(clamp(this.opening/.43));
      g.drawImage(group.cloud,p.x-size*.5,p.y-size*.326,size,size*.652);
    }
    g.globalAlpha=1;
    if(this.mode==='galaxy'&&this.opening>.64) for(const hub of this.model.hubs) {
      const p=this.project(hub.position),q=this.project(hub.group.positions.galaxy);
      g.globalAlpha=groupWeight(hub.group)*smooth(clamp((this.opening-.64)/.36));
      g.strokeStyle=hub.color+'59';g.beginPath();g.moveTo(p.x,p.y);g.lineTo(q.x,q.y);g.stroke();
    }
    g.globalAlpha=1;
    for(const edge of this.model.edges) {
      if(edge.a.rank>=this.visibleCount||edge.b.rank>=this.visibleCount) continue;
      if(this.filter&&edge.a.group.name!==this.filter&&edge.b.group.name!==this.filter) continue;
      const a=this.project(this.position(edge.a)),b=this.project(this.position(edge.b));
      const active=hit&&(edge.a===hit||edge.b===hit);
      g.strokeStyle=edge.a.color+(active?'b8':edge.arc?'21':'47');
      g.globalAlpha=active||!hit?1:.27;g.beginPath();g.moveTo(a.x,a.y);
      if(edge.arc) g.quadraticCurveTo((a.x+b.x)*.5,Math.min(a.y,b.y)-16,b.x,b.y);else g.lineTo(b.x,b.y);
      g.stroke();
    }
    for(const row of this.model.records) {
      if(row.rank>=this.visibleCount) continue;
      const {x,y}=this.project(this.position(row));
      const active=row===hit;
      g.globalAlpha=active||hit?.linked.has(row.note.path)?1:groupWeight(row.group);
      g.fillStyle=row.color+'30';g.beginPath();g.arc(x,y,active?8:4,0,2*Math.PI);g.fill();
      g.fillStyle=active?'#fff5ff':row.color;
      g.beginPath();g.arc(x,y,active?3:1.6,0,2*Math.PI);g.fill();
    }
    g.globalAlpha=1;
  }

  renderFrame(now,force=false) {
    if(!this.active||!this.visible||document.hidden||!this.width||!this.model) return;
    if(this.reducedMotion&&!this.dirty&&!force) return;
    if(this.power&&!force&&now-(this.last||0)<31) return;
    const start=performance.now();
    const elapsed=Math.min(.09,(now-(this.last??now))/1000);this.last=now;
    this.frameState(now,elapsed);
    if(this.renderer) this.renderWebGL(now);else this.renderCanvas();
    this.updateLabels(now);this.dirty=false;
    this.sampleFrame(now,performance.now()-start);
  }

  sampleFrame(now,work) {
    this.sampleStart??=now;this.samples=(this.samples??0)+1;this.work=(this.work??0)+work;
    const span=now-this.sampleStart;
    if(span<1000) return;
    this.rate=Math.round(this.samples*1000/span);
    this.canvas.dataset.frameMs=(this.work/this.samples).toFixed(2);
    this.events.rate?.(this.rate);this.sampleStart=now;this.samples=0;this.work=0;
    if(this.power||this.reducedMotion||!this.renderer) return;
    this.slow=this.rate<45?(this.slow??0)+span:0;
    this.fast=this.rate>=55?(this.fast??0)+span:0;
    const quality=clamp(this.quality+(this.slow>=2000?1:this.fast>=3300?-1:0),0,3);
    if(quality===this.quality)return;
    this.quality=quality;this.slow=this.fast=0;
    this.updateDensity();this.resize();
    this.effects.resize(this.width,this.height,this.ratio,this.quality);
  }

  captureViewport() {
    this.renderFrame(performance.now(),true);
    return this.canvas.toDataURL('image/png');
  }

  dispose() {
    this.active=false;
    cancelAnimationFrame(this.handle);this.observer.disconnect();this.controller.abort();
    this.effects?.dispose();
    this.comets?.clear();
    clear(this.scene);this.skyTexture?.dispose();this.renderer?.dispose();this.renderer?.forceContextLoss();
    this.labels.replaceChildren();this.events.hover?.(null);this.events.rate?.(0);
  }
}

import {Matrix4} from 'three';
import {morphFraction,orbitPoint,seeded,smooth} from './galaxy-model.mjs';
import {atlasCloud,atlasSky} from './galaxy-sky.mjs';

const orbit=Array.from({length:145},(_,i)=>orbitPoint(i*Math.PI/72));
const clamp=value=>Math.max(0,Math.min(1,value));
const warm='#f5b860';

function colorGroups(items,color) {
  const groups=new Map();
  for(const item of items) {
    const tint=color(item);
    if(!groups.has(tint)) groups.set(tint,[]);
    groups.get(tint).push(item);
  }
  return groups;
}

function flare(tint) {
  const sprite=document.createElement('canvas');
  sprite.width=sprite.height=40;
  const g=sprite.getContext('2d');
  const glow=g.createRadialGradient(20,20,.5,20,20,20);
  glow.addColorStop(0,'#fffaf5');
  glow.addColorStop(.12,tint+'e8');
  glow.addColorStop(.30,tint+'75');
  glow.addColorStop(.65,tint+'1c');
  glow.addColorStop(1,tint+'00');
  g.fillStyle=glow;
  g.fillRect(0,0,40,40);
  return sprite;
}

export class AtlasCanvas {
  constructor(context) {
    this.context=context;
    this.sky=atlasSky();
    this.view=new Matrix4();
    this.shots=[];
  }

  configure(model) {
    this.coords=new Float32Array(model.records.length*3);
    this.stars=colorGroups(model.records,row=>row.color);
    this.lines=colorGroups(model.edges,edge=>edge.a.group.color);
    this.dust=colorGroups(model.dust,point=>point.color);
    this.clouds=new Map(model.groups.slice(0,24).map(group=>[group,atlasCloud(group.color,group.name)]));
    this.flares=new Map([...new Set([...this.stars.keys(),...model.hubs.map(hub=>hub.color),warm])].map(tint=>[tint,flare(tint)]));
  }

  send(from,to) {
    if(this.shots.length>=3) return;
    const start=performance.now();
    this.shots.push({a:from.clone(),b:to.clone(),start,life:1400+seeded(String(start))()*800});
  }

  clear() {this.shots.length=0;}

  project(point) {
    const m=this.view.elements,{x,y,z}=point;
    const w=1/(m[3]*x+m[7]*y+m[11]*z+m[15]);
    return {x:(1+(m[0]*x+m[4]*y+m[8]*z+m[12])*w)*this.halfWidth,
      y:(1-(m[1]*x+m[5]*y+m[9]*z+m[13])*w)*this.halfHeight};
  }

  projectNotes(atlas) {
    const m=this.view.elements,points=this.coords,scale=atlas.openingScale;
    const morph=atlas.morph<1;
    for (const row of atlas.model.records) {
      const end=row.positions[atlas.mode],from=morph&&row.morphFrom||end;
      const u=morph?morphFraction(atlas.morph,row.phase):1;
      const x=(from.x+(end.x-from.x)*u)*scale;
      const y=(from.y+(end.y-from.y)*u)*scale;
      const z=(from.z+(end.z-from.z)*u)*scale;
      const w=m[3]*x+m[7]*y+m[11]*z+m[15],i=row.index*3;
      points[i]=(1+(m[0]*x+m[4]*y+m[8]*z+m[12])/w)*this.halfWidth;
      points[i+1]=(1-(m[1]*x+m[5]*y+m[9]*z+m[13])/w)*this.halfHeight;
      points[i+2]=w;
    }
  }

  drawOrbit(opening,mode) {
    if(mode==='brain') return;
    const end=Math.floor((orbit.length-1)*smooth(clamp((opening-.36)/.42)));
    if(end<1) return;
    const g=this.context;
    g.beginPath();
    for(let i=0;i<=end;i++){
      const p=this.project(orbit[i]);
      if(i===0) g.moveTo(p.x,p.y);else g.lineTo(p.x,p.y);
    }
    g.strokeStyle='#c2a8eb79';
    g.setLineDash([2,4]);g.stroke();g.setLineDash([]);
  }

  drawClouds(atlas,active) {
    const g=this.context;
    const opening=smooth(clamp(atlas.opening/.43));
    const shape=atlas.mode==='brain'?1-smooth(atlas.morph):atlas.previousMode==='brain'?smooth(atlas.morph):1;
    for(const [group,cloud] of this.clouds) {
      const p=this.project(atlas.groupPosition(group));
      const diameter=Math.max(40,group.scale*this.halfHeight*.98*atlas.zoom);
      const dim=atlas.filter&&atlas.filter!==group.name||active&&active.group!==group;
      g.globalAlpha=opening*shape*(dim ? .19 : .93);
      g.drawImage(cloud,p.x-diameter*.5,p.y-diameter*.326,diameter,diameter*.652);
    }
    if(atlas.mode==='brain'||atlas.previousMode==='brain'&&atlas.morph<1) {
      g.globalAlpha=opening*(atlas.mode==='brain'?smooth(atlas.morph):1-smooth(atlas.morph))*.69;
      for(const [tint,items] of this.dust) {
        g.fillStyle=tint;
        g.beginPath();
        for(const row of items) {
          if(atlas.filter&&atlas.filter!==row.group.name) continue;
          const p=this.project(atlas.position(row));
          g.rect(p.x,p.y,row.size*.75,row.size*.75);
        }
        g.fill();
      }
    }
    g.globalAlpha=1;
  }

  drawLinks(atlas,active) {
    const g=this.context,coords=this.coords;
    const dense=atlas.model.records.length>1500;
    const passes=active?[false,true]:[false];
    for(const focused of passes) {
      g.lineWidth=focused?1.35:.8;
      for(const [color,edges] of this.lines) {
        g.beginPath();
        let drawn=0;
        const step=focused||atlas.filter?1:Math.max(1,Math.ceil(edges.length/(dense?170:360)));
        for(let i=0;i<edges.length;i++){
          const {a,b,arc}=edges[i];
          const connected=!!active&&(a===active||b===active);
          if(connected!==focused||(!focused&&i%step)) continue;
          if(a.rank>=atlas.visibleCount||b.rank>=atlas.visibleCount) continue;
          if(atlas.filter&&a.group.name!==atlas.filter&&b.group.name!==atlas.filter) continue;
          const p=a.index*3,q=b.index*3;
          if(coords[p+2]<.1||coords[q+2]<.1) continue;
          const x=coords[p],y=coords[p+1],tx=coords[q],ty=coords[q+1];
          g.moveTo(x,y);
          if(arc&&!dense) g.quadraticCurveTo((x+tx)*.5,Math.min(y,ty)-Math.min(46,Math.abs(tx-x)*.12),tx,ty);
          else g.lineTo(tx,ty);
          drawn++;
        }
        if(!drawn) continue;
        g.strokeStyle=color+(focused?'cf':active?'1c':atlas.filter?'4c':'32');
        g.stroke();
      }
    }
  }

  drawStars(atlas,active,now) {
    const g=this.context,coords=this.coords;
    const motion=atlas.reducedMotion||atlas.power?0:now/740;
    const detailed=atlas.model.records.length<=1800;
    for(const [tint,rows] of this.stars) {
      g.fillStyle=tint;
      const sprite=this.flares.get(tint);
      for(const row of rows) {
        if(row.rank>=atlas.visibleCount) continue;
        const i=row.index*3,x=coords[i],y=coords[i+1],w=coords[i+2];
        if(w<.1||x<-20||y<-20||x>2*this.halfWidth+20||y>2*this.halfHeight+20) continue;
        const linked=active?.linked.has(row.note.path);
        const dim=atlas.filter&&row.group.name!==atlas.filter||active&&row!==active&&!linked;
        const neighborhood=atlas.highlight&&!atlas.highlight.has(row.note.path);
        if(!detailed&&row!==active&&!linked) {
          const opacity=dim||neighborhood ? .21 : .79;
          if(g.globalAlpha!==opacity) g.globalAlpha=opacity;
          const size=w<14 ? 1.8 : 1.24;
          g.fillRect(x-size*.5,y-size*.5,size,size);
          continue;
        }
        g.globalAlpha=(dim||neighborhood ? .21 : .96)*(.87+.13*Math.cos(motion+row.phase*10));
        const size=Math.max(5,Math.min(28,row.size*23/w+(row===active ? 8 : 0)));
        g.drawImage(sprite,x-size*.5,y-size*.5,size,size);
      }
    }
    g.globalAlpha=1;
  }

  drawHubs(atlas) {
    if(atlas.mode!=='galaxy'||atlas.opening<.58) return;
    const g=this.context;
    for(const hub of atlas.model.hubs) {
      const p=this.project(hub.position),q=this.project(atlas.groupPosition(hub.group));
      g.globalAlpha=smooth(clamp((atlas.opening-.58)/.42))*(atlas.filter&&atlas.filter!==hub.group.name ? .22 : 1);
      g.strokeStyle=hub.color+'59';
      g.beginPath();g.moveTo(p.x,p.y);g.lineTo(q.x,q.y);g.stroke();
      g.drawImage(this.flares.get(hub.color),p.x-10,p.y-10,20,20);
    }
    g.globalAlpha=1;
  }

  drawComets(now) {
    const g=this.context;
    for(let i=this.shots.length-1;i>=0;i--){
      const shot=this.shots[i],progress=(now-shot.start)/shot.life;
      if(progress>1.3){this.shots.splice(i,1);continue;}
      const a=this.project(shot.a),b=this.project(shot.b);
      if(progress>=1){
        const burst=(progress-1)/.3,r=5+burst*26;
        g.globalAlpha=(1-burst)**2;
        g.strokeStyle=warm;g.beginPath();g.arc(b.x,b.y,r,0,Math.PI*2);g.stroke();
        g.drawImage(this.flares.get(warm),b.x-14,b.y-14,28,28);
        continue;
      }
      const point=t=>({x:a.x+(b.x-a.x)*t,y:a.y+(b.y-a.y)*t-76*t*(1-t)*4});
      const head=point(progress);
      let previous=head;
      for(let j=1;j<=16;j++){
        const t=progress-j*.017;
        if(t<0) break;
        const p=point(t);
        g.globalAlpha=(1-j/17)**1.5;
        g.lineWidth=1+3*(1-j/17);
        g.strokeStyle=j<4?'#ffe9bd':warm;
        g.beginPath();g.moveTo(previous.x,previous.y);g.lineTo(p.x,p.y);g.stroke();
        previous=p;
      }
      g.globalAlpha=1;
      g.drawImage(this.flares.get(warm),head.x-15,head.y-15,30,30);
    }
    g.lineWidth=1;
    g.globalAlpha=1;
  }

  draw(atlas,now) {
    const {width,height,ratio,camera,world}=atlas;
    const g=this.context;
    this.halfWidth=width/2;this.halfHeight=height/2;
    this.view.multiplyMatrices(camera.projectionMatrix,camera.matrixWorldInverse).multiply(world.matrixWorld);
    this.projectNotes(atlas);
    g.setTransform(ratio,0,0,ratio,0,0);
    g.drawImage(this.sky,0,0,width,height);
    const active=atlas.hovered||atlas.focused||atlas.model.byPath.get(atlas.selected);
    this.drawClouds(atlas,active);
    this.drawOrbit(atlas.opening,atlas.mode);
    this.drawLinks(atlas,active);
    this.drawStars(atlas,active,now);
    this.drawHubs(atlas);
    this.drawComets(now);
  }
}

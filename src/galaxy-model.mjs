import {Vector3} from 'three';
import {collections,palettes} from './atlas.mjs';
import {titleOf} from './model.mjs';

export const projections=['galaxy','space','brain'];
const turn=2*Math.PI;
const legacyCenters=[[-4.6,2.1,.4],[3.7,2.55,-.2],[.85,-.15,.6],[-3.6,-2.25,.1],[4.5,-2.3,-.5]];
const spiralCenters=[[-4.44,-1.32,.42],[-3.05,1.86,-.52],[.08,.14,.95],[3.17,-1.68,-.08],[4.38,1.54,.02]];
const folderAngles=[3.56,2.25,1.36,5.28,.17];
export const atlasMotion={morph:1200,intro:2400,focus:900,resume:8000,orbit:.02};
export const smooth=(value)=>value*value*(3-2*value);
export const morphFraction=(blend,phase=0)=>smooth(Math.max(0,Math.min(1,(blend-phase*.12)/.88)));
export const easeFocus=(value)=>value<.5?4*value**3:1-(-2*value+2)**3/2;
export const vector=(x=0,y=0,z=0)=>new Vector3(x,y,z);

export function orbitPoint(angle,scale=1) {
  const x=6.9*Math.cos(angle)*scale,y=3.12*Math.sin(angle)*scale,tilt=Math.PI/12;
  return vector(x*Math.cos(tilt)-y*Math.sin(tilt),x*Math.sin(tilt)+y*Math.cos(tilt),.8+.65*Math.sin(angle));
}

export function seeded(text) {
  let value=2166136261;
  for(const char of text) value=Math.imul(value^char.charCodeAt(0),16777619);
  return ()=>((value=Math.imul(value,1664525)+1013904223>>>0)/4294967296);
}

function positionFor(index,total,mode) {
  if(mode==='brain') {
    const angle=(total===5?[2.6,1.25,0,3.8,5.08][index]:turn*index/total+.33);
    return vector(3.75*Math.cos(angle),2.02*Math.sin(angle)+.13,Math.sin(index*3.1)*.52);
  }
  if(total<=5) return vector(...(mode==='galaxy'?spiralCenters:legacyCenters)[index]);
  const angle=turn*index/total+.75;
  if(mode==='space') return vector(5.15*Math.cos(angle),2.85*Math.sin(angle),Math.sin(index)*.8);
  const arm=index%2;
  const rank=Math.floor(index/2);
  const radius=1.15+4.4*(rank+1)/Math.ceil(total/2);
  const theta=arm*Math.PI+radius*.48-.96;
  return vector(radius*Math.cos(theta),radius*.52*Math.sin(theta),.4*Math.cos(theta));
}

function particlePositions(group,index,count,random,dust) {
  const radius=(dust?Math.min(3,Math.sqrt(-2*Math.log(Math.max(.001,random()))))*.68:
    Math.sqrt((index+.35)/Math.max(count,1))*1.56)*group.scale;
  const angle=2.399963*index+(random()-.5)*.8;
  const phi=(index%2)*Math.PI+radius*1.29+(random()-.5)*(dust?2.45:2.1);
  const depth=(random()-.5)*group.scale;
  const galaxy=group.positions.galaxy.clone().add(vector(radius*Math.cos(phi)*1.25,radius*Math.sin(phi)*.66,depth));
  const space=group.positions.space.clone().add(vector(radius*Math.cos(angle)*1.18,radius*Math.sin(angle)*.64,depth));
  const theta=group.brainAngle+(random()-.5)*Math.min(1.7,7.8/group.total);
  const surface=.31+.69*Math.sqrt(random());
  const folds=1+.040*Math.sin(13*theta+surface*14)+.026*Math.cos(23*theta-surface*9);
  const brainX=5.0*Math.cos(theta)*surface*folds;
  const brainY=3.36*Math.sin(theta)*surface*folds+.17-Math.max(0,brainX)*.10;
  const brain=vector(brainX,brainY,Math.sin(angle)*(.20+2.10*Math.sqrt(1-surface*surface)));
  return {galaxy,space,brain};
}

export function galaxyModel(notes,index,theme,extras={}) {
  const groups=collections(notes);
  const palette=palettes[theme]||palettes.Spectrum;
  const order=[...notes].sort((a,b)=>a.created-b.created||a.path.localeCompare(b.path,'fr'));
  const ranks=new Map(order.map((note,index)=>[note.path,index]));
  const records=[], dust=[], hubs=[], byPath=new Map();
  const now=extras.now??Date.now();
  const dustCount=groups.length?(extras.flat?Math.min(3600,groups.length*400):60_000):0;
  groups.forEach((group,i)=>{
    const {name}=group;
    group.color=extras.groupColors?.get(name)||palette[i%palette.length];
    group.total=groups.length;
    group.brainAngle=groups.length===5?[2.6,1.25,0,3.8,5.08][i]:turn*i/groups.length+.33;
    group.positions=Object.fromEntries(projections.map(mode=>[mode,positionFor(i,groups.length,mode)]));
    group.scale=Math.min(1.05,Math.max(.23,5.7/groups.length));
    group.dustStart=dust.length;
    const random=seeded(name+' poussière');
    const length=Math.floor(dustCount/groups.length)+(i<dustCount%groups.length?1:0);
    for(let k=0;k<length;k++) {
      const positions=particlePositions(group,k,length,random,true);
      dust.push({positions,group,color:group.color,size:.82+random()**6*4,brightness:.038+random()**4*.38,phase:random()});
    }
    group.notes.forEach((note,k)=>{
      const local=seeded(note.path);
      const linked=new Set([...(index.links.get(note.path)||[]).map(link=>link.to?.path).filter(Boolean),...(index.incoming.get(note.path)||[]).map(link=>link.path)]);
      const activity=Math.max(0,1-(now-note.modified)/604_800_000);
      const color=note.path===extras.rediscover||activity>.78?'#f5b860':group.color;
      const row={index:records.length,note,title:titleOf(note.path),group,linked,color,phase:local(),rank:ranks.get(note.path),
        brightness:.72+.08*(k%5),size:5.6+Math.min(6,Math.log2(1+linked.size)*1.5)+activity*1.1,
        positions:particlePositions(group,k,group.notes.length,local,false)};
      byPath.set(note.path,row); records.push(row);
    });
    if(i<14) hubs.push({kind:'folder',name,color:group.color,group,position:vector(),label:group.notes.length+' notes'});
  });
  for(const project of (extras.projects||[]).slice(0,5)) {
    const row=byPath.get(project.path);
    if(row) hubs.push({kind:'project',name:project.title,color:row.group.color,group:row.group,position:vector(),path:row.note.path,label:'Projet'});
  }
  for(const agent of (extras.agents||[]).slice(0,4)) {
    if(groups.length) hubs.push({kind:'agent',name:agent.name,color:'#f5b860',group:groups[0],position:vector(),label:agent.phase==='done'?'Terminé':'Coworking'});
  }
  hubs.forEach((hub,index)=>{
    const folder=hub.kind==='folder'&&groups.length===5;
    const angle=folder?folderAngles[index]:turn*(index+.18)/hubs.length;
    hub.position.copy(orbitPoint(angle));
  });
  const edges=[];
  for(const [from,to] of index.edges) {
    const a=byPath.get(from),b=byPath.get(to);
    if(a&&b&&a!==b) edges.push({a,b,arc:a.group!==b.group});
  }
  return {groups,records,dust,hubs,edges,order,byPath};
}

export function screenTree(items) {
  if(!items.length) return null;
  let minX=Infinity,minY=Infinity,maxX=-Infinity,maxY=-Infinity;
  for(const {x,y} of items) {minX=Math.min(minX,x);minY=Math.min(minY,y);maxX=Math.max(maxX,x);maxY=Math.max(maxY,y);}
  const bounds={minX,minY,maxX,maxY};
  if(items.length<=10) return {...bounds,items};
  const key=maxX-minX>maxY-minY?'x':'y';
  items.sort((a,b)=>a[key]-b[key]);
  const split=Math.floor(items.length/2);
  return {...bounds,left:screenTree(items.slice(0,split)),right:screenTree(items.slice(split))};
}

export function nearestStar(tree,x,y) {
  let closest=null,distance=14**2;
  const test=node=>{
    if(!node) return;
    const dx=Math.max(0,node.minX-x,x-node.maxX),dy=Math.max(0,node.minY-y,y-node.maxY);
    if(dx*dx+dy*dy>distance) return;
    if(node.items) for(const item of node.items) {
      const d=(item.x-x)**2+(item.y-y)**2;
      if(d<distance) {distance=d;closest=item;}
    } else {test(node.left);test(node.right);}
  };
  test(tree);
  return closest;
}

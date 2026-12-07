export const meshGrid=17;
export const seasons={spring:'Printemps',summer:'Été',autumn:'Automne',winter:'Hiver'};
const num=(value,fallback,min,max)=>{
  const converted=Number(value??fallback);
  if(!Number.isFinite(converted)||converted<min||converted>max) throw new Error('Choisis une valeur entre '+min+' et '+max+'.');
  return converted;
};
const string=(value,max)=>typeof value==='string'?value.trim().slice(0,max):'';
const color=(value,fallback)=>typeof value==='string'&&/^#[a-f0-9]{6}$/i.test(value)?value:fallback;
export const newTerrain=()=>({size:24,x:0,z:0,base:0,heights:Array(meshGrid**2).fill(0),
  grass:'#6c9259',stone:'#867d85',angle:28,markers:[],routes:[],plant:null,seasons:{},season:'summer'});
const coordinates=row=>[num(row.x,0,-200,200),num(row.z,0,-200,200)];

export function terrainFields(value,objects) {
  const clean=newTerrain();
  const [x,z]=coordinates(value);
  const height=value.heights??clean.heights;
  if(!Array.isArray(height)||height.length!==meshGrid**2) throw new Error('La grille de relief est illisible.');
  const markers=value.markers??[],routes=value.routes??[];
  if(!Array.isArray(markers)||markers.length>32||!Array.isArray(routes)||routes.length>8) {
    throw new Error('La scène peut contenir 32 repères de relief et huit routes.');
  }
  const plant=value.plant?{
    type:value.plant.type==='shrub'?'shrub':'pine',density:Math.round(num(value.plant.density,35,0,180)),
    seed:Math.round(num(value.plant.seed,12,0,999999)),slope:num(value.plant.slope,30,5,85),
  }:null;
  const variants={};
  for(const key of Object.keys(seasons)) {
    const row=value.seasons?.[key];
    if(!row) continue;
    if(!Array.isArray(row.hide)) throw new Error('La liste des objets de saison est illisible.');
    variants[key]={grass:color(row.grass,clean.grass),stone:color(row.stone,clean.stone),
      plant:color(row.plant,'#597e52'),hide:[...new Set(row.hide.filter(id=>objects.some(object=>object.id===id)))]};
  }
  return {x,z,size:num(value.size,24,4,120),base:num(value.base,0,-20,20),
    heights:height.map(n=>num(n,0,-12,28)),grass:color(value.grass,clean.grass),stone:color(value.stone,clean.stone),
    angle:num(value.angle,28,5,80),plant,seasons:variants,season:Object.hasOwn(seasons,value.season)?value.season:'summer',
    markers:markers.map(row=>({name:string(row.name,80)||'Repère',x:num(row.x,0,-200,200),z:num(row.z,0,-200,200)})),
    routes:routes.map(row=>{
      if(!Array.isArray(row.points)||row.points.length<2||row.points.length>20) throw new Error('Choisis de deux à vingt points pour une route.');
      return {id:string(row.id,64),name:string(row.name,80)||'Route',width:num(row.width,1.3,.3,12),
        points:row.points.map(point=>({x:num(point.x,0,-200,200),z:num(point.z,0,-200,200),angle:num(point.angle,0,-360,360)}))};
    })};
}

export function terrainHeight(terrain,x,z) {
  if(!terrain) return null;
  const extent=meshGrid-1,a=(x-terrain.x)/terrain.size*extent+extent/2,b=(z-terrain.z)/terrain.size*extent+extent/2;
  if(a<0||b<0||a>extent||b>extent) return null;
  const c=Math.min(extent-1,Math.floor(a)),d=Math.min(extent-1,Math.floor(b));
  const u=a-c,v=b-d,z0=d*meshGrid+c;
  const heights=terrain.heights;
  const left=heights[z0]+(heights[z0+meshGrid]-heights[z0])*v;
  const right=heights[z0+1]+(heights[z0+meshGrid+1]-heights[z0+1])*v;
  return terrain.base+left+(right-left)*u;
}

export function terrainPoint(terrain,col,row) {
  const divisor=meshGrid-1;
  return {x:terrain.x+(col/divisor-.5)*terrain.size,z:terrain.z+(row/divisor-.5)*terrain.size};
}

export function shapeTerrain(terrain,col,row,radius,strength) {
  const heights=terrain.heights.map((height,i)=>{
    const dist=Math.hypot(i%meshGrid-col,Math.floor(i/meshGrid)-row);
    return dist<radius?Math.round(Math.max(-12,Math.min(28,height+strength*(1-dist/radius)))*100)/100:height;
  });
  return {...terrain,heights};
}

export function terrainSlope(terrain,x,z) {
  const gap=terrain.size/(meshGrid-1)*.5;
  const h=terrainHeight(terrain,x,z);
  if(h===null) return 90;
  const west=terrainHeight(terrain,x-gap,z)??h,east=terrainHeight(terrain,x+gap,z)??h;
  const north=terrainHeight(terrain,x,z-gap)??h,south=terrainHeight(terrain,x,z+gap)??h;
  return Math.atan(Math.hypot(east-west,south-north)/(gap*2))*180/Math.PI;
}

export function vegetationPoints(terrain) {
  const {plant}=terrain;
  if(!plant) return [];
  let seed=plant.seed||1;
  const rand=()=>{
    seed=(Math.imul(seed,1664525)+1013904223)|0;
    return (seed>>>0)/4294967296;
  };
  const points=[];
  for(let tries=0;points.length<plant.density&&tries<plant.density*12;tries++) {
    const x=terrain.x+(rand()-.5)*terrain.size*.95,z=terrain.z+(rand()-.5)*terrain.size*.95;
    if(terrainSlope(terrain,x,z)>plant.slope) continue;
    points.push({x,z,y:terrainHeight(terrain,x,z),scale:.45+rand()*.65,turn:rand()*Math.PI*2});
  }
  return points;
}

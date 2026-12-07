import * as THREE from 'three';

export async function makeTextureAtlas(files) {
  const count=files.length;
  if(!count||count>12) throw new Error('Choisis de une à douze images.');
  const tile=192,gap=3,columns=Math.min(4,count),rows=Math.ceil(count/columns);
  const canvas=document.createElement('canvas');
  canvas.width=columns*(tile+2*gap);canvas.height=rows*(tile+2*gap);
  const context=canvas.getContext('2d'),regions=[];
  for(const [index,file] of files.entries()) {
    if(!['image/png','image/webp','image/jpeg'].includes(file.type)||file.size>2_000_000) {
      throw new Error('Choisis des textures PNG, JPEG ou WebP de moins de 2 Mo.');
    }
    const image=await createImageBitmap(file).catch(()=>{throw new Error('Le fichier '+file.name+' ne peut pas être utilisé comme texture.');});
    try {
      const x=index%columns*(tile+2*gap)+gap,y=Math.floor(index/columns)*(tile+2*gap)+gap;
      context.drawImage(image,x-gap,y-gap,tile+2*gap,tile+2*gap);
      context.drawImage(image,x,y,tile,tile);
      regions.push({id:crypto.randomUUID(),name:file.name,x,y,width:tile,height:tile});
    } finally {image.close();}
  }
  return {data:canvas.toDataURL('image/png'),width:canvas.width,height:canvas.height,regions};
}

export function nodeCanvas(node,atlasImage,region) {
  const canvas=document.createElement('canvas');
  canvas.width=canvas.height=128;
  const ctx=canvas.getContext('2d');
  ctx.fillStyle=node.color;ctx.fillRect(0,0,128,128);
  if(node.pattern==='atlas'&&atlasImage&&region) {
    ctx.drawImage(atlasImage,region.x,region.y,region.width,region.height,0,0,128,128);
    ctx.globalCompositeOperation='multiply';
    ctx.fillRect(0,0,128,128);
    ctx.globalCompositeOperation='source-over';
  }
  ctx.fillStyle=node.accent;
  if(node.pattern==='grid') {
    for(let i=0;i<8;i++){ctx.fillRect(i*16,0,1,128);ctx.fillRect(0,i*16,128,1);}
  } else if(node.pattern==='grain') {
    for(let i=0;i<420;i++) {
      ctx.globalAlpha=.1+(i%9)*.08;
      ctx.fillRect((i*i*3+i*37)%128,(i*i+i*9)%128,1+i%3,1+i%2);
    }
    ctx.globalAlpha=1;
  } else if(node.pattern==='stripes') {
    for(let i=0;i<8;i++) ctx.fillRect(i*16+3,0,3,128);
  }
  if(node.mask!=='none') {
    ctx.globalCompositeOperation='destination-in';
    const gradient=node.mask==='fade'?ctx.createLinearGradient(0,0,0,128):ctx.createRadialGradient(64,64,32,64,64,90);
    gradient.addColorStop(0,'rgba(255,255,255,1)');
    gradient.addColorStop(.58,'rgba(255,255,255,1)');
    gradient.addColorStop(1,'rgba(255,255,255,0)');
    ctx.fillStyle=gradient;ctx.fillRect(0,0,128,128);
    ctx.globalCompositeOperation='source-over';
  }
  return canvas;
}

function applyUvs(original,atlas,region) {
  const geometry=original.clone(),uv=geometry.getAttribute('uv');
  for(let i=0;i<uv.count;i++) {
    const u=THREE.MathUtils.clamp(uv.getX(i),0,1),v=THREE.MathUtils.clamp(uv.getY(i),0,1);
    uv.setXY(i,(region.x+u*region.width)/atlas.width,1-(region.y+(1-v)*region.height)/atlas.height);
  }
  uv.needsUpdate=true;
  return geometry;
}

export class SceneMaterialView {
  constructor() {
    this.textures=new Set();
    this.materials=new Map();
    this.patches=[];
  }

  update(book,objects,atlasImage) {
    this.clear();
    const settings=book.materials;
    if(!settings) return;
    let shared=null;
    for(const node of settings.nodes) {
      const region=settings.atlas?.regions.find(row=>row.id===node.region);
      if(node.pattern==='atlas'&&region&&node.mask==='none'&&!shared) {
        shared=new THREE.Texture(atlasImage);
        shared.colorSpace=THREE.SRGBColorSpace;shared.needsUpdate=true;
        this.textures.add(shared);
      }
      const direct=node.pattern==='atlas'&&region&&node.mask==='none';
      const material=new THREE.MeshStandardMaterial({name:node.name,color:direct?node.color:'#ffffff',
        roughness:node.roughness,metalness:node.metalness,transparent:node.mask!=='none',side:THREE.DoubleSide});
      const texture=direct?shared:new THREE.CanvasTexture(nodeCanvas(node,atlasImage,region));
      texture.colorSpace=THREE.SRGBColorSpace;
      material.map=texture;
      this.textures.add(texture);
      this.materials.set(node.id,{material,region:direct?region:null});
    }
    for(const [id,object] of objects) {
      const link=this.materials.get(settings.links[id]);
      if(!link) continue;
      object.traverse(node=>{
        if(!node.isMesh) return;
        const {geometry,material}=node;
        const applied=link.region&&geometry.hasAttribute('uv')?applyUvs(geometry,settings.atlas,link.region):null;
        if(applied) node.geometry=applied;
        node.material=link.material;
        this.patches.push({node,geometry,material,applied});
      });
    }
  }

  clear() {
    for(const {node,geometry,material,applied} of this.patches) {
      node.geometry=geometry;node.material=material;applied?.dispose();
    }
    this.patches=[];
    for(const {material} of this.materials.values()) material.dispose();
    this.materials.clear();
    for(const texture of this.textures) texture.dispose();
    this.textures.clear();
  }
}

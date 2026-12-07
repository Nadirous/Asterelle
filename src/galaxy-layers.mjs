import * as T from 'three';
import {atlasMotion,orbitPoint,seeded,vector} from './galaxy-model.mjs';

const layoutVertex=`
  attribute vec3 destination;
  attribute float phase;
  uniform float morph;
  vec3 mixedPosition() {
    float a=smoothstep(0.0,1.0,clamp((morph-phase*.12)/.88,0.0,1.0));
    return mix(position,destination,a);
  }
`;

function pointMaterial(dust=false) {
  return new T.ShaderMaterial({
    uniforms:{morph:{value:1},clock:{value:0},ratio:{value:1},limit:{value:1e6},opening:{value:1},motion:{value:1}},
    blending:T.AdditiveBlending,transparent:true,depthWrite:false,depthTest:false,
    vertexShader:layoutVertex+`
      attribute vec3 shade;
      attribute float radius, brightness, rank, emphasis;
      uniform float clock, ratio, limit, opening, motion;
      varying vec3 hue;
      varying float glow;
      void main(){
        vec3 p=mixedPosition()*mix(.48,1.,smoothstep(.06,.68,opening));
        vec4 mv=modelViewMatrix*vec4(p,1.);
        gl_Position=projectionMatrix*mv;
        gl_PointSize=clamp(radius*ratio*19./max(4.,-mv.z),1.,78.);
        float flicker=1.+motion*(sin(clock*(1.+phase*2.)+phase*91.)*.13+sin(clock*.7+phase*38.)*.08);
        hue=shade;
        glow=brightness*emphasis*flicker*(1.-step(limit,rank))*smoothstep(0.,.24,opening);
      }`,
    fragmentShader:`
      varying vec3 hue;
      varying float glow;
      void main(){
        vec2 p=gl_PointCoord*2.-1.;
        float d=dot(p,p);
        if(d>1.||glow<.0001) discard;
        float halo=exp(-d*4.2)*(1.-smoothstep(.54,1.,d));
        float nucleus=exp(-d*37.);
        float diffraction=(exp(-abs(p.x)*31.)+exp(-abs(p.y)*31.))*exp(-sqrt(d)*5.5);
        float strength=${dust?'halo*.70+nucleus*.27':'halo*.27+nucleus*1.25+diffraction*.30'};
        gl_FragColor=vec4(mix(hue,vec3(1.,.96,.97),nucleus*.83),glow*strength);
        #include <colorspace_fragment>
      }`,
  });
}

function attributes(geometry,fields,count) {
  const Attribute=geometry.isInstancedBufferGeometry?T.InstancedBufferAttribute:T.BufferAttribute;
  for(const [name,size] of Object.entries(fields)) geometry.setAttribute(name,new Attribute(new Float32Array(count*size),size));
  return geometry.attributes;
}

export function pointLayer(items,mode,{dust=false,ratio=1,instances=false}={}) {
  const geometry=instances?new T.InstancedBufferGeometry():new T.BufferGeometry();
  const a=attributes(geometry,{position:3,destination:3,shade:3,radius:1,brightness:1,rank:1,phase:1,emphasis:1},items.length);
  if(instances) {geometry.instanceCount=items.length;geometry.setDrawRange(0,1);}
  const pigment=new T.Color();
  items.forEach((row,i)=>{
    const at=row.positions?.[mode]||row.position;
    a.position.setXYZ(i,at.x,at.y,at.z);a.destination.setXYZ(i,at.x,at.y,at.z);
    pigment.set(row.color);a.shade.setXYZ(i,pigment.r,pigment.g,pigment.b);
    a.radius.setX(i,row.size);a.brightness.setX(i,row.brightness);a.phase.setX(i,row.phase);
    a.rank.setX(i,row.rank??-1);a.emphasis.setX(i,1);
  });
  const dots=new T.Points(geometry,pointMaterial(dust));
  dots.frustumCulled=false;
  dots.material.uniforms.ratio.value=ratio;
  if(!dust) dots.layers.enable(1);
  dots.userData.items=items;
  return dots;
}

export function retarget(layer,mode,blend) {
  const {position,destination,phase}=layer.geometry.attributes;
  const point=vector(),next=vector();
  layer.userData.items.forEach((item,index)=>{
    const u=Math.max(0,Math.min(1,(blend-phase.getX(index)*.12)/.88));
    point.fromBufferAttribute(position,index).lerp(next.fromBufferAttribute(destination,index),u*u*(3-2*u));
    position.setXYZ(index,point.x,point.y,point.z);
    const at=item.positions?.[mode]||item.position;
    destination.setXYZ(index,at.x,at.y,at.z);
  });
  position.needsUpdate=destination.needsUpdate=true;
}

export function ambientStars() {
  const layers=[];
  for(const [i,parallax] of [.2,.5,.8].entries()) {
    const random=seeded('Atlas · couche '+i);
    const items=Array.from({length:380},(_,index)=>({position:vector((random()-.5)*53,(random()-.5)*35,-13-i*7),
      color:['#cad8f3','#b898e8','#e5b3ba'][index%3],size:1+4*random()**3,brightness:.23+random()*.36,phase:random()}));
    const layer=pointLayer(items,'galaxy',{dust:true});
    layer.userData.parallax=parallax;
    layers.push(layer);
  }
  return layers;
}

export function veil(renderer,tint,center,radius,point,opacity=.29) {
  const geometry=new T.PlaneGeometry(radius*2.7,radius*1.56);
  const baking=new T.ShaderMaterial({depthTest:false,depthWrite:false,
    uniforms:{tint:{value:new T.Color(tint)},salt:{value:point},opening:{value:1},alpha:{value:opacity}},
    vertexShader:`varying vec2 uv0; void main(){uv0=uv;gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.);}`,
    fragmentShader:`
      varying vec2 uv0;
      uniform vec3 tint;uniform float salt,opening,alpha;
      float hash(vec2 p){p=fract(p*vec2(123.83,75.31));p+=dot(p,p+19.19+salt);return fract(p.x*p.y);}
      float noise(vec2 p){vec2 i=floor(p),f=fract(p),w=f*f*(3.-2.*f); return mix(mix(hash(i),hash(i+vec2(1.,0.)),w.x),mix(hash(i+vec2(0.,1.)),hash(i+1.),w.x),w.y);}
      float fbm(vec2 p){float v=0.,a=.53;for(int k=0;k<4;k++){v+=a*noise(p);p=mat2(1.7,-1.15,1.15,1.7)*p+5.4;a*=.49;}return v;}
      void main(){
        vec2 p=uv0*2.-1.;
        float twist=fbm(p*2.7+vec2(2.6,salt));
        float folds=fbm(p*5.2+vec2(twist*2.7,salt+twist*1.6));
        float knots=fbm(p*12.+vec2(salt,folds));
        float d=dot(p,p);
        float rim=(1.-smoothstep(.06,1.,d))*(folds*.69+knots*.31);
        float distance=(p.y+.26*p.x+.32*(twist-.5))*13.;
        float lane=1.-.55*exp(-distance*distance);
        float core=exp(-d*11.)*(.30+folds*.75);
        gl_FragColor=vec4(mix(tint,vec3(.78,.68,.91),core*.33),alpha*opening*(rim*lane*.71+core));
        #include <colorspace_fragment>
      }`,
  });
  // Bake the four-octave fog once. Camera movement only samples the small texture.
  const canvas=new T.Scene(),screen=new T.OrthographicCamera(-1,1,1,-1,0,2);
  screen.position.z=1;
  const quad=new T.Mesh(new T.PlaneGeometry(2,2),baking);canvas.add(quad);
  const target=new T.WebGLRenderTarget(160,96,{depthBuffer:false});
  const old=renderer.getRenderTarget();
  renderer.setRenderTarget(target);renderer.render(canvas,screen);renderer.setRenderTarget(old);
  quad.geometry.dispose();baking.dispose();
  const material=new T.ShaderMaterial({transparent:true,depthTest:false,depthWrite:false,blending:T.AdditiveBlending,
    uniforms:{mist:{value:target.texture},opening:{value:1}},
    vertexShader:`varying vec2 uv0; void main(){uv0=uv;gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.);}`,
    fragmentShader:`varying vec2 uv0; uniform sampler2D mist; uniform float opening;
      void main(){gl_FragColor=texture2D(mist,uv0);gl_FragColor.a*=opening;
        #include <colorspace_fragment>
      }`,
  });
  const mesh=new T.Mesh(geometry,material);
  mesh.userData.baked=target;
  mesh.position.copy(center);mesh.position.z-=1.1;mesh.renderOrder=1;
  return mesh;
}

export function orbit() {
  const segments=192;
  const positions=new Float32Array(segments*6);
  const colors=new Float32Array(segments*6);
  const color=new T.Color('#c7a6fa');
  for(let i=0;i<segments;i++) {
    const tick=i%12===0;
    const light=.37+.46*(.5+.5*Math.sin(i/segments*Math.PI*4+.75))+(tick?.17:0);
    for(let j=0;j<2;j++) {
      const angle=Math.PI*2*(i+(tick?0:j*.53))/segments;
      orbitPoint(angle,tick?1+j*.024:1).toArray(positions,i*6+j*3);
      colors.set([color.r*light,color.g*light,color.b*light],i*6+j*3);
    }
  }
  const geometry=new T.BufferGeometry();
  geometry.setAttribute('position',new T.BufferAttribute(positions,3));
  geometry.setAttribute('color',new T.BufferAttribute(colors,3));
  const ring=new T.LineSegments(geometry,new T.LineBasicMaterial({vertexColors:true,transparent:true,opacity:.59,depthWrite:false}));
  ring.renderOrder=2;
  ring.userData.segments=segments;
  return ring;
}

function edgeMaterial() {
  return new T.ShaderMaterial({
    transparent:true,depthWrite:false,depthTest:false,blending:T.AdditiveBlending,
    uniforms:{morph:{value:1},limit:{value:1e6},opening:{value:1}},
    vertexShader:layoutVertex+`
      attribute vec3 shade;attribute float rank,emphasis,alpha;
      uniform float limit,opening;
      varying vec3 tint;varying float strength;
      void main(){tint=shade;strength=alpha*emphasis*(1.-step(limit,rank))*smoothstep(.25,.8,opening);gl_Position=projectionMatrix*modelViewMatrix*vec4(mixedPosition(),1.);}`,
    fragmentShader:`varying vec3 tint; varying float strength;
      void main(){gl_FragColor=vec4(tint,strength);
        #include <colorspace_fragment>
      }`,
  });
}

function linePoint(edge,mode,t) {
  const a=edge.a.positions[mode], b=edge.b.positions[mode];
  const point=a.clone().lerp(b,t);
  if(edge.arc) {
    const arch=t*(1-t)*a.distanceTo(b);
    point.y+=arch*.53;point.z+=arch*.42;
  }
  return point;
}

export function filaments(rows,mode,arc) {
  const segments=arc?5:1;
  const geometry=new T.BufferGeometry();
  const a=attributes(geometry,{position:3,destination:3,shade:3,rank:1,phase:1,alpha:1,emphasis:1},rows.length*segments*2);
  const first=new T.Color(),last=new T.Color(),color=new T.Color();
  rows.forEach((edge,i)=>{
    first.set(edge.a.color);last.set(edge.b.color);
    const d=edge.a.positions[mode].distanceTo(edge.b.positions[mode]);
    for(let j=0;j<segments*2;j++) {
      const t=(Math.floor(j/2)+j%2)/segments,index=i*segments*2+j;
      const point=linePoint(edge,mode,t);
      a.position.setXYZ(index,point.x,point.y,point.z);a.destination.setXYZ(index,point.x,point.y,point.z);
      color.copy(first).lerp(last,t);a.shade.setXYZ(index,color.r,color.g,color.b);
      a.rank.setX(index,Math.max(edge.a.rank,edge.b.rank));a.phase.setX(index,(edge.a.phase+edge.b.phase)*.5);
      a.alpha.setX(index,arc?.066:.23/(1+d*.41));a.emphasis.setX(index,1);
    }
  });
  const layer=new T.LineSegments(geometry,edgeMaterial());
  layer.frustumCulled=false;
  layer.userData={rows,segments};
  return layer;
}

export function retargetFilaments(layer,mode,blend) {
  const {position,destination,phase}=layer.geometry.attributes;
  const {rows,segments}=layer.userData;
  const source=vector(),previous=vector();
  rows.forEach((edge,i)=>{
    for(let j=0;j<segments*2;j++) {
      const index=i*segments*2+j;
      const u=Math.max(0,Math.min(1,(blend-phase.getX(index)*.12)/.88));
      source.fromBufferAttribute(position,index).lerp(previous.fromBufferAttribute(destination,index),u*u*(3-2*u));
      const target=linePoint(edge,mode,(Math.floor(j/2)+j%2)/segments);
      position.setXYZ(index,source.x,source.y,source.z);destination.setXYZ(index,target.x,target.y,target.z);
    }
  });
  position.needsUpdate=destination.needsUpdate=true;
}

export function openingAt(now,intro) {return intro?Math.min(1,(now-intro)/atlasMotion.intro):1;}

import * as T from 'three';
import {seeded} from './galaxy-model.mjs';

const ribbonWidth=64;
const trajectory=`
  uniform vec3 start,end;
  vec3 curve(float s){
    vec3 bend=(start+end)*.5+vec3(0.,2.1,1.3);
    float r=1.-s;
    return start*r*r+bend*2.*r*s+end*s*s;
  }
`;

function trail(uniforms) {
  const vertices=new Float32Array((ribbonWidth+1)*6);
  const coordinates=new Float32Array((ribbonWidth+1)*4);
  const triangles=[];
  for(let i=0;i<=ribbonWidth;i++) {
    coordinates.set([i/ribbonWidth,-1,i/ribbonWidth,1],i*4);
    if(i<ribbonWidth) {const a=i*2;triangles.push(a,a+2,a+1,a+1,a+2,a+3);}
  }
  const geometry=new T.BufferGeometry();
  geometry.setAttribute('position',new T.BufferAttribute(vertices,3));
  geometry.setAttribute('ribbon',new T.BufferAttribute(coordinates,2));
  geometry.setIndex(triangles);
  const material=new T.ShaderMaterial({uniforms,transparent:true,side:T.DoubleSide,depthTest:false,depthWrite:false,blending:T.AdditiveBlending,
    vertexShader:trajectory+`
      attribute vec2 ribbon;uniform float head,aspect;
      varying vec2 band;varying float visibleTail;
      void main(){
        float phase=head-(1.-ribbon.x)*.38;
        vec4 a=projectionMatrix*modelViewMatrix*vec4(curve(clamp(phase,0.,1.)),1.);
        vec4 b=projectionMatrix*modelViewMatrix*vec4(curve(clamp(phase+.008,0.,1.02)),1.);
        vec2 d=(b.xy/b.w-a.xy/a.w)*vec2(aspect,1.);
        vec2 n=normalize(vec2(-d.y,d.x)+vec2(.0001));
        a.xy+=n*vec2(1./aspect,1.)*ribbon.y*mix(.0004,.018,pow(ribbon.x,2.4))*a.w;
        gl_Position=a;band=ribbon;visibleTail=step(0.,phase)*(1.-step(1.02,head));
      }`,
    fragmentShader:`varying vec2 band;varying float visibleTail;
      void main(){float core=exp(-abs(band.y)*8.);float head=smoothstep(.88,1.,band.x);float power=pow(band.x,1.45)*(1.-abs(band.y));
        gl_FragColor=vec4(mix(vec3(.91,.48,.12),vec3(1.,.98,.93),head*core),visibleTail*power*(.35+core*.59+head*.55));
        #include <colorspace_fragment>
      }`,
  });
  const mesh=new T.Mesh(geometry,material);mesh.frustumCulled=false;return mesh;
}

function particles(uniforms,seed) {
  const count=51, random=seeded(seed);
  const directions=new Float32Array(count*3),ranks=new Float32Array(count);
  for(let i=0;i<count;i++) {
    const angle=Math.PI*2*random(),speed=.1+random()*.83;
    directions.set([Math.cos(angle)*speed,Math.sin(angle)*speed,(random()-.5)*speed],i*3);
    ranks[i]=i/count;
  }
  const geometry=new T.BufferGeometry();
  geometry.setAttribute('position',new T.BufferAttribute(directions,3));
  geometry.setAttribute('rank',new T.BufferAttribute(ranks,1));
  const material=new T.ShaderMaterial({uniforms,transparent:true,depthTest:false,depthWrite:false,blending:T.AdditiveBlending,
    vertexShader:trajectory+`
      uniform float head,ratio;attribute float rank;
      varying float strength,kind,blast;
      void main(){
        blast=max(0.,(head-1.)*3.); kind=rank;
        vec3 p=curve(clamp(head-rank*.32,0.,1.))+position*rank*.22;
        strength=(1.-rank)*step(rank*.32,head);
        if(head>=1.) {p=end+position*blast*1.6;strength=(1.-min(1.,blast))*.88;}
        gl_Position=projectionMatrix*modelViewMatrix*vec4(p,1.);
        gl_PointSize=(rank<.02?(head<1.?31.:28.+94.*blast):2.+4.*(1.-rank))*ratio;
      }`,
    fragmentShader:`varying float strength,kind,blast;void main(){
        vec2 p=gl_PointCoord*2.-1.;float d=length(p);
        float core=exp(-d*d*32.),halo=exp(-d*d*4.5)*(1.-smoothstep(.72,1.,d));
        float light=core+halo*.30;
        if(kind<.02&&blast>0.) light=exp(-pow((d-.7)*26.,2.))*.45+core*(1.-blast);
        gl_FragColor=vec4(mix(vec3(.92,.48,.11),vec3(1.,.99,.91),core*.91),strength*light);
        #include <colorspace_fragment>
      }`,
  });
  const stars=new T.Points(geometry,material);stars.frustumCulled=false;return stars;
}

export class GalaxyComets {
  constructor(parent) {this.root=new T.Group();this.shots=[];parent.add(this.root);}
  send(from,to) {
    if(this.shots.length>=3) return;
    const seed=String(performance.now());
    const uniforms={start:{value:from.clone()},end:{value:to.clone()},head:{value:0},ratio:{value:1},aspect:{value:1}};
    const nodes=[trail(uniforms),particles(uniforms,seed)];
    for(const node of nodes) {node.layers.enable(1);node.renderOrder=10;this.root.add(node);}
    this.shots.push({nodes,uniforms,started:performance.now(),duration:1400+seeded(seed)()*800});
  }
  update(now,ratio,aspect) {
    for(let i=this.shots.length-1;i>=0;i--) {
      const shot=this.shots[i],progress=(now-shot.started)/shot.duration;
      if(progress>1.34) {this.remove(i);continue;}
      shot.uniforms.head.value=progress;shot.uniforms.ratio.value=ratio;shot.uniforms.aspect.value=aspect;
    }
  }
  remove(index) {
    for(const node of this.shots[index].nodes) {
      this.root.remove(node);node.geometry.dispose();node.material.dispose();
    }
    this.shots.splice(index,1);
  }
  clear() {while(this.shots.length) this.remove(this.shots.length-1);}
}

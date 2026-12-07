import {Color,Vector2,WebGLRenderTarget} from 'three';
import {EffectComposer} from 'three/addons/postprocessing/EffectComposer.js';
import {RenderPass} from 'three/addons/postprocessing/RenderPass.js';
import {ShaderPass} from 'three/addons/postprocessing/ShaderPass.js';

export const atlasEffects={ bloom:.68,bloomScale:.42,grain:.008,vignette:.22,chromatic:.0008,exposure:1.05 };

export function galaxyPost(renderer,scene,camera,config=atlasEffects) {
  const target=new WebGLRenderTarget(1,1,{depthBuffer:false});
  const composer=new EffectComposer(renderer,new WebGLRenderTarget(1,1,{depthBuffer:false}));
  const base=new RenderPass(scene,camera);
  const originalClear=new Color();
  const output=new ShaderPass({
    uniforms:{tDiffuse:{value:null},lights:{value:null},texel:{value:new Vector2(1,1)},
      bloom:{value:config.bloom},grain:{value:config.grain},vignette:{value:config.vignette},
      chromatic:{value:config.chromatic},clock:{value:0}},
    vertexShader:`varying vec2 uv0; void main(){uv0=uv;gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.);}`,
    fragmentShader:`
      varying vec2 uv0;
      uniform sampler2D tDiffuse,lights;
      uniform vec2 texel;
      uniform float bloom,grain,vignette,chromatic,clock;
      float hash(vec2 p){return fract(sin(dot(p,vec2(12.9898,78.233)))*43758.5453);}
      void main(){
        vec2 p=uv0-.5;
        vec2 shift=p*chromatic*smoothstep(.22,.62,length(p));
        vec3 base=vec3(texture2D(tDiffuse,uv0+shift).r,texture2D(tDiffuse,uv0).g,texture2D(tDiffuse,uv0-shift).b);
        vec3 glow=texture2D(lights,uv0).rgb*.23;
        vec2 x=vec2(texel.x*2.,0.),y=vec2(0.,texel.y*2.);
        glow+=(texture2D(lights,uv0+x).rgb+texture2D(lights,uv0-x).rgb+texture2D(lights,uv0+y).rgb+texture2D(lights,uv0-y).rgb)*.14;
        glow+=(texture2D(lights,uv0+x+y).rgb+texture2D(lights,uv0-x-y).rgb)*.105;
        base=(base+max(vec3(0.),glow-.025)*bloom)*(1.-vignette*smoothstep(.22,.73,length(p)));
        gl_FragColor=vec4(base,1.);
        #include <tonemapping_fragment>
        #include <colorspace_fragment>
        gl_FragColor.rgb+=grain*(hash(gl_FragCoord.xy+floor(clock*18.)*7.)-.5);
      }`,
  });
  output.uniforms.lights.value=target.texture;
  composer.addPass(base);composer.addPass(output);
  renderer.toneMappingExposure=config.exposure;
  return {
    resize(width,height,ratio,quality) {
      composer.setPixelRatio(quality>=3?Math.min(ratio,1):ratio);
      composer.setSize(width,height);
      const scale=config.bloomScale*(quality>=2?.5:1);
      const x=Math.max(2,Math.round(width*ratio*scale)),y=Math.max(2,Math.round(height*ratio*scale));
      target.setSize(x,y);output.uniforms.texel.value.set(1/x,1/y);
    },
    render(now,reduced,lowPower) {
      const background=scene.background,layerMask=camera.layers.mask;
      renderer.getClearColor(originalClear);
      const clearAlpha=renderer.getClearAlpha(),originalTarget=renderer.getRenderTarget();
      if(!lowPower) {
        camera.layers.set(1);scene.background=null;
        renderer.setClearColor(0,0);renderer.setRenderTarget(target);renderer.clear();
        renderer.render(scene,camera);
        camera.layers.mask=layerMask;scene.background=background;
        renderer.setClearColor(originalClear,clearAlpha);renderer.setRenderTarget(originalTarget);
      }
      output.uniforms.bloom.value=lowPower?0:config.bloom;
      output.uniforms.clock.value=reduced?0:now/1000;
      composer.render();
    },
    dispose() {base.dispose();output.dispose();composer.dispose();target.dispose();},
  };
}

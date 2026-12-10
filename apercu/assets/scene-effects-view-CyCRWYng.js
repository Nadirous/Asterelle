import{B as e,F as t,Nt as n,St as r,Ut as i,Vt as a,Xt as o,_t as s,b as c,gn as l,gt as u,h as d,it as f,mn as p,t as m,u as h,vn as g,vt as _,w as v,y,z as b}from"./atlas-3d-CWWMzKDb.js";import{A as x,D as S,E as C,O as w,k as T,s as E}from"./index-3vl61-1Y.js";var D={name:`BokehShader`,defines:{DEPTH_PACKING:1,PERSPECTIVE_CAMERA:1},uniforms:{tColor:{value:null},tDepth:{value:null},focus:{value:1},aspect:{value:1},aperture:{value:.025},maxblur:{value:.01},nearClip:{value:1},farClip:{value:1e3}},vertexShader:`

		varying vec2 vUv;

		void main() {

			vUv = uv;
			gl_Position = projectionMatrix * modelViewMatrix * vec4( position, 1.0 );

		}`,fragmentShader:`

		#include <common>

		varying vec2 vUv;

		uniform sampler2D tColor;
		uniform sampler2D tDepth;

		uniform float maxblur; // max blur amount
		uniform float aperture; // aperture - bigger values for shallower depth of field

		uniform float nearClip;
		uniform float farClip;

		uniform float focus;
		uniform float aspect;

		#include <packing>

		float getDepth( const in vec2 screenPosition ) {
			#if DEPTH_PACKING == 1
			return unpackRGBAToDepth( texture2D( tDepth, screenPosition ) );
			#else
			return texture2D( tDepth, screenPosition ).x;
			#endif
		}

		float getViewZ( const in float depth ) {
			#if PERSPECTIVE_CAMERA == 1
			return perspectiveDepthToViewZ( depth, nearClip, farClip );
			#else
			return orthographicDepthToViewZ( depth, nearClip, farClip );
			#endif
		}


		void main() {

			vec2 aspectcorrect = vec2( 1.0, aspect );

			float viewZ = getViewZ( getDepth( vUv ) );

			float factor = ( focus + viewZ ); // viewZ is <= 0, so this is a difference equation

			vec2 dofblur = vec2 ( clamp( factor * aperture, -maxblur, maxblur ) );

			vec2 dofblur9 = dofblur * 0.9;
			vec2 dofblur7 = dofblur * 0.7;
			vec2 dofblur4 = dofblur * 0.4;

			vec4 col = vec4( 0.0 );

			col += texture2D( tColor, vUv.xy );
			col += texture2D( tColor, vUv.xy + ( vec2(  0.0,   0.4  ) * aspectcorrect ) * dofblur );
			col += texture2D( tColor, vUv.xy + ( vec2(  0.15,  0.37 ) * aspectcorrect ) * dofblur );
			col += texture2D( tColor, vUv.xy + ( vec2(  0.29,  0.29 ) * aspectcorrect ) * dofblur );
			col += texture2D( tColor, vUv.xy + ( vec2( -0.37,  0.15 ) * aspectcorrect ) * dofblur );
			col += texture2D( tColor, vUv.xy + ( vec2(  0.40,  0.0  ) * aspectcorrect ) * dofblur );
			col += texture2D( tColor, vUv.xy + ( vec2(  0.37, -0.15 ) * aspectcorrect ) * dofblur );
			col += texture2D( tColor, vUv.xy + ( vec2(  0.29, -0.29 ) * aspectcorrect ) * dofblur );
			col += texture2D( tColor, vUv.xy + ( vec2( -0.15, -0.37 ) * aspectcorrect ) * dofblur );
			col += texture2D( tColor, vUv.xy + ( vec2(  0.0,  -0.4  ) * aspectcorrect ) * dofblur );
			col += texture2D( tColor, vUv.xy + ( vec2( -0.15,  0.37 ) * aspectcorrect ) * dofblur );
			col += texture2D( tColor, vUv.xy + ( vec2( -0.29,  0.29 ) * aspectcorrect ) * dofblur );
			col += texture2D( tColor, vUv.xy + ( vec2(  0.37,  0.15 ) * aspectcorrect ) * dofblur );
			col += texture2D( tColor, vUv.xy + ( vec2( -0.4,   0.0  ) * aspectcorrect ) * dofblur );
			col += texture2D( tColor, vUv.xy + ( vec2( -0.37, -0.15 ) * aspectcorrect ) * dofblur );
			col += texture2D( tColor, vUv.xy + ( vec2( -0.29, -0.29 ) * aspectcorrect ) * dofblur );
			col += texture2D( tColor, vUv.xy + ( vec2(  0.15, -0.37 ) * aspectcorrect ) * dofblur );

			col += texture2D( tColor, vUv.xy + ( vec2(  0.15,  0.37 ) * aspectcorrect ) * dofblur9 );
			col += texture2D( tColor, vUv.xy + ( vec2( -0.37,  0.15 ) * aspectcorrect ) * dofblur9 );
			col += texture2D( tColor, vUv.xy + ( vec2(  0.37, -0.15 ) * aspectcorrect ) * dofblur9 );
			col += texture2D( tColor, vUv.xy + ( vec2( -0.15, -0.37 ) * aspectcorrect ) * dofblur9 );
			col += texture2D( tColor, vUv.xy + ( vec2( -0.15,  0.37 ) * aspectcorrect ) * dofblur9 );
			col += texture2D( tColor, vUv.xy + ( vec2(  0.37,  0.15 ) * aspectcorrect ) * dofblur9 );
			col += texture2D( tColor, vUv.xy + ( vec2( -0.37, -0.15 ) * aspectcorrect ) * dofblur9 );
			col += texture2D( tColor, vUv.xy + ( vec2(  0.15, -0.37 ) * aspectcorrect ) * dofblur9 );

			col += texture2D( tColor, vUv.xy + ( vec2(  0.29,  0.29 ) * aspectcorrect ) * dofblur7 );
			col += texture2D( tColor, vUv.xy + ( vec2(  0.40,  0.0  ) * aspectcorrect ) * dofblur7 );
			col += texture2D( tColor, vUv.xy + ( vec2(  0.29, -0.29 ) * aspectcorrect ) * dofblur7 );
			col += texture2D( tColor, vUv.xy + ( vec2(  0.0,  -0.4  ) * aspectcorrect ) * dofblur7 );
			col += texture2D( tColor, vUv.xy + ( vec2( -0.29,  0.29 ) * aspectcorrect ) * dofblur7 );
			col += texture2D( tColor, vUv.xy + ( vec2( -0.4,   0.0  ) * aspectcorrect ) * dofblur7 );
			col += texture2D( tColor, vUv.xy + ( vec2( -0.29, -0.29 ) * aspectcorrect ) * dofblur7 );
			col += texture2D( tColor, vUv.xy + ( vec2(  0.0,   0.4  ) * aspectcorrect ) * dofblur7 );

			col += texture2D( tColor, vUv.xy + ( vec2(  0.29,  0.29 ) * aspectcorrect ) * dofblur4 );
			col += texture2D( tColor, vUv.xy + ( vec2(  0.4,   0.0  ) * aspectcorrect ) * dofblur4 );
			col += texture2D( tColor, vUv.xy + ( vec2(  0.29, -0.29 ) * aspectcorrect ) * dofblur4 );
			col += texture2D( tColor, vUv.xy + ( vec2(  0.0,  -0.4  ) * aspectcorrect ) * dofblur4 );
			col += texture2D( tColor, vUv.xy + ( vec2( -0.29,  0.29 ) * aspectcorrect ) * dofblur4 );
			col += texture2D( tColor, vUv.xy + ( vec2( -0.4,   0.0  ) * aspectcorrect ) * dofblur4 );
			col += texture2D( tColor, vUv.xy + ( vec2( -0.29, -0.29 ) * aspectcorrect ) * dofblur4 );
			col += texture2D( tColor, vUv.xy + ( vec2(  0.0,   0.4  ) * aspectcorrect ) * dofblur4 );

			gl_FragColor = col / 41.0;
			gl_FragColor.a = 1.0;

		}`},O=class extends x{constructor(t,n,i){super(),this.scene=t,this.camera=n;let s=i.focus===void 0?1:i.focus,c=i.aperture===void 0?.025:i.aperture,l=i.maxblur===void 0?1:i.maxblur;this._renderTargetDepth=new g(1,1,{minFilter:r,magFilter:r,type:e}),this._renderTargetDepth.texture.name=`BokehPass.depth`,this._materialDepth=new _,this._materialDepth.depthPacking=a,this._materialDepth.blending=0;let u=p.clone(D.uniforms);u.tDepth.value=this._renderTargetDepth.texture,u.focus.value=s,u.aspect.value=n.aspect,u.aperture.value=c,u.maxblur.value=l,u.nearClip.value=n.near,u.farClip.value=n.far,this.materialBokeh=new o({defines:Object.assign({},D.defines),uniforms:u,vertexShader:D.vertexShader,fragmentShader:D.fragmentShader}),this.uniforms=u,this._fsQuad=new T(this.materialBokeh),this._oldClearColor=new y}render(e,t,n){this.scene.overrideMaterial=this._materialDepth,e.getClearColor(this._oldClearColor);let r=e.getClearAlpha(),i=e.autoClear;e.autoClear=!1,e.setClearColor(0xffffff),e.setClearAlpha(1),e.setRenderTarget(this._renderTargetDepth),e.clear(),e.render(this.scene,this.camera),this.uniforms.tColor.value=n.texture,this.uniforms.nearClip.value=this.camera.near,this.uniforms.farClip.value=this.camera.far,this.renderToScreen?(e.setRenderTarget(null),this._fsQuad.render(e)):(e.setRenderTarget(t),e.clear(),this._fsQuad.render(e)),this.scene.overrideMaterial=null,e.setClearColor(this._oldClearColor),e.setClearAlpha(r),e.autoClear=i}setSize(e,t){this.materialBokeh.uniforms.aspect.value=e/t,this._renderTargetDepth.setSize(e,t)}dispose(){this._renderTargetDepth.dispose(),this._materialDepth.dispose(),this.materialBokeh.dispose(),this._fsQuad.dispose()}},k={name:`OutputShader`,uniforms:{tDiffuse:{value:null},toneMappingExposure:{value:1}},vertexShader:`
		precision highp float;

		uniform mat4 modelViewMatrix;
		uniform mat4 projectionMatrix;

		attribute vec3 position;
		attribute vec2 uv;

		varying vec2 vUv;

		void main() {

			vUv = uv;
			gl_Position = projectionMatrix * modelViewMatrix * vec4( position, 1.0 );

		}`,fragmentShader:`

		precision highp float;

		uniform sampler2D tDiffuse;

		#include <tonemapping_pars_fragment>
		#include <colorspace_pars_fragment>

		varying vec2 vUv;

		void main() {

			gl_FragColor = texture2D( tDiffuse, vUv );

			// tone mapping

			#ifdef LINEAR_TONE_MAPPING

				gl_FragColor.rgb = LinearToneMapping( gl_FragColor.rgb );

			#elif defined( REINHARD_TONE_MAPPING )

				gl_FragColor.rgb = ReinhardToneMapping( gl_FragColor.rgb );

			#elif defined( CINEON_TONE_MAPPING )

				gl_FragColor.rgb = CineonToneMapping( gl_FragColor.rgb );

			#elif defined( ACES_FILMIC_TONE_MAPPING )

				gl_FragColor.rgb = ACESFilmicToneMapping( gl_FragColor.rgb );

			#elif defined( AGX_TONE_MAPPING )

				gl_FragColor.rgb = AgXToneMapping( gl_FragColor.rgb );

			#elif defined( NEUTRAL_TONE_MAPPING )

				gl_FragColor.rgb = NeutralToneMapping( gl_FragColor.rgb );

			#elif defined( CUSTOM_TONE_MAPPING )

				gl_FragColor.rgb = CustomToneMapping( gl_FragColor.rgb );

			#endif

			// color space

			#ifdef SRGB_TRANSFER

				gl_FragColor = sRGBTransferOETF( gl_FragColor );

			#endif

		}`},A=class extends x{constructor(){super(),this.isOutputPass=!0,this.uniforms=p.clone(k.uniforms),this.material=new i({name:k.name,uniforms:this.uniforms,vertexShader:k.vertexShader,fragmentShader:k.fragmentShader}),this._fsQuad=new T(this.material),this._outputColorSpace=null,this._toneMapping=null}render(e,t,n){this.uniforms.tDiffuse.value=n.texture,this.uniforms.toneMappingExposure.value=e.toneMappingExposure,(this._outputColorSpace!==e.outputColorSpace||this._toneMapping!==e.toneMapping)&&(this._outputColorSpace=e.outputColorSpace,this._toneMapping=e.toneMapping,this.material.defines={},c.getTransfer(this._outputColorSpace)===`srgb`&&(this.material.defines.SRGB_TRANSFER=``),this._toneMapping===1?this.material.defines.LINEAR_TONE_MAPPING=``:this._toneMapping===2?this.material.defines.REINHARD_TONE_MAPPING=``:this._toneMapping===3?this.material.defines.CINEON_TONE_MAPPING=``:this._toneMapping===4?this.material.defines.ACES_FILMIC_TONE_MAPPING=``:this._toneMapping===6?this.material.defines.AGX_TONE_MAPPING=``:this._toneMapping===7?this.material.defines.NEUTRAL_TONE_MAPPING=``:this._toneMapping===5&&(this.material.defines.CUSTOM_TONE_MAPPING=``),this.material.needsUpdate=!0),this.renderToScreen===!0?(e.setRenderTarget(null),this._fsQuad.render(e)):(e.setRenderTarget(t),this.clear&&e.clear(e.autoClearColor,e.autoClearDepth,e.autoClearStencil),this._fsQuad.render(e))}dispose(){this.material.dispose(),this._fsQuad.dispose()}},j={name:`BrightnessContrastShader`,uniforms:{tDiffuse:{value:null},brightness:{value:0},contrast:{value:0}},vertexShader:`

		varying vec2 vUv;

		void main() {

			vUv = uv;

			gl_Position = projectionMatrix * modelViewMatrix * vec4( position, 1.0 );

		}`,fragmentShader:`

		uniform sampler2D tDiffuse;
		uniform float brightness;
		uniform float contrast;

		varying vec2 vUv;

		void main() {

			gl_FragColor = texture2D( tDiffuse, vUv );

			gl_FragColor.rgb += brightness;

			if (contrast > 0.0) {
				gl_FragColor.rgb = (gl_FragColor.rgb - 0.5) / (1.0 - contrast) + 0.5;
			} else {
				gl_FragColor.rgb = (gl_FragColor.rgb - 0.5) * (1.0 + contrast) + 0.5;
			}

		}`},M=class{constructor(e){this.view=e,this.shadowLayer=new b,e.scene.add(this.shadowLayer)}update(e){this.clear();let n=e.effects;if(this.settings=n,!n)return;let{view:r}=this;n.fog&&(r.scene.fog=new t(n.fogColor,n.fogNear,n.fogFar)),(n.contrast||n.depth)&&(this.composer=new S(r.renderer),this.picture=new C(r.scene,r.orbit),this.composer.addPass(this.picture),n.depth&&(this.depth=new O(r.scene,r.orbit,{focus:n.focus,aperture:n.blur,maxblur:.018}),this.composer.addPass(this.depth)),this.contrast=new w(j),this.contrast.uniforms.contrast.value=n.contrast,this.composer.addPass(this.contrast),this.output=new A,this.composer.addPass(this.output),this.resize()),n.shadows&&this.makeShadows(e),this.pendingProbe=n.probe.object}resize(){this.composer?.setSize(this.view.width,this.view.height)}makeShadows(e){let t=document.createElement(`canvas`);t.width=t.height=96;let r=t.getContext(`2d`),i=r.createRadialGradient(48,48,3,48,48,47);i.addColorStop(0,`rgba(24,16,39,.63)`),i.addColorStop(.58,`rgba(24,16,39,.31)`),i.addColorStop(1,`rgba(24,16,39,0)`),r.fillStyle=i,r.fillRect(0,0,96,96),this.shadowTexture=new d(t),this.shadowGeometry=new n(1,1);let a=new h,o=new l,c=new l;this.shadows=[];let f=[...this.view.objects.values()].filter(e=>e.visible).slice(0,65);for(let t of f){a.setFromObject(t),a.getCenter(o),a.getSize(c);let n=E(e.terrain,o.x,o.z)??0,r=a.min.y-n;if(r>2.3||a.max.y<n-.04)continue;let i=new s({map:this.shadowTexture,transparent:!0,opacity:Math.max(.15,1-Math.max(0,r)*.38),depthWrite:!1,polygonOffset:!0,polygonOffsetFactor:-2}),l=new u(this.shadowGeometry,i);l.rotation.x=-Math.PI/2,l.position.set(o.x,n+.012,o.z);let d=Math.max(.4,Math.min(3,this.settings.shadowSize));l.scale.set(Math.max(.45,c.x*1.7*d),Math.max(.45,c.z*1.7*d),1),this.shadowLayer.add(l),this.shadows.push({shadow:l,mesh:t,start:t.position.clone(),base:l.position.clone()})}}probe(t){let{view:n}=this,r=n.objects.get(t);if(!this.settings||!r)return;this.clearProbe();let i=n.renderer;this.cubeTarget=new m(128,{type:e,generateMipmaps:!0,minFilter:f}),this.cubeCamera=new v(.08,85,this.cubeTarget),new h().setFromObject(r).getCenter(this.cubeCamera.position);let a=r.visible,o=[n.grid,n.selection,n.markers,n.walk?.layer,n.display?.layer,n.terrain?.notes].filter(Boolean).map(e=>[e,e.visible]),s=n.scene.fog;r.visible=!1;for(let[e]of o)e.visible=!1;n.scene.fog=null;try{this.cubeCamera.update(i,n.scene)}finally{r.visible=a;for(let[e,t]of o)e.visible=t;n.scene.fog=s}this.probeMaterials=[],r.traverse(e=>{if(!e.isMesh)return;let t=e.material,n=e=>{let t=e.clone();return t.isMeshStandardMaterial&&(t.envMap=this.cubeTarget.texture,t.envMapIntensity=this.settings.probe.power,t.roughness=Math.min(t.roughness||.32,.34),t.metalness=Math.max(t.metalness||0,.25),t.needsUpdate=!0),t};e.material=Array.isArray(t)?t.map(n):n(t),this.probeMaterials.push({node:e,original:t,modified:e.material})})}render(e,t=!0){this.pendingProbe&&=(this.probe(this.pendingProbe),``);for(let e of this.shadows||[])e.shadow.visible=e.mesh.visible,e.shadow.position.copy(e.base).addScaledVector(e.mesh.position,1).sub(e.start);!this.composer||!t?this.view.renderer.render(this.view.scene,e):(this.picture.camera=e,this.depth&&(this.depth.enabled=e.isPerspectiveCamera,this.depth.camera=e),this.composer.render())}clearProbe(){for(let{node:e,original:t,modified:n}of this.probeMaterials||[]){e.material=t;for(let e of Array.isArray(n)?n:[n])e.dispose()}this.probeMaterials=[],this.cubeTarget?.dispose(),this.cubeTarget=null}clear(){this.pendingProbe=``,this.clearProbe(),this.view.scene.fog=null,this.composer?.dispose(),this.composer=null,this.depth?.dispose(),this.depth=null,this.contrast?.dispose(),this.contrast=null,this.output?.dispose(),this.output=null;for(let e of this.shadowLayer.children)e.material.dispose();this.shadowLayer.clear(),this.shadowTexture?.dispose(),this.shadowTexture=null,this.shadowGeometry?.dispose(),this.shadowGeometry=null,this.shadows=[]}close(){this.clear(),this.view.scene.remove(this.shadowLayer)}};export{M as SceneEffectsView};
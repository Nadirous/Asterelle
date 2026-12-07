import { escapeHtml as e } from './model.mjs';
import { color } from './drawing.mjs';
import { DrawingRenderer } from './drawing-render.mjs';
import { dominantColors, nearestTone, paletteHarmony, pigmentMix, swatchFile } from './drawing-palette.mjs';
import { store } from './storage.mjs';

const toneButton=tone=>'<button class="drawing-swatch" type="button" data-palette-color="'+tone+'" style="--swatch:'+tone+'" aria-label="Utiliser '+tone+'" title="'+tone+'"></button>';
const ribbon=tones=>'<div class="drawing-palette">'+tones.map(toneButton).join('')+'</div>';
const button=(caption,action)=>'<button class="button" type="button" data-palette="'+action+'">'+e(caption)+'</button>';

export class DrawingColorStudio {
  constructor(studio,{exportAsset}) {this.studio=studio;this.exportAsset=exportAsset;this.renderer=new DrawingRenderer();}

  open() {
    const {studio}=this;
    const scene=studio.scene;
    const initial=studio.element('#drawing-color').value;
    studio.show('drawing-color-workshop','Atelier des couleurs','<div class="section-stack" data-palette-studio>'+ 
      '<label class="field">Image de référence<input name="image" type="file" accept="image/png,image/jpeg,image/webp"></label>'+ 
      '<div class="field-line"><label class="field">Couleur de départ<input name="base" type="color" value="'+initial+'"></label>'+ 
      '<label class="field">Harmonie<select name="harmony" aria-label="Harmonie"><option value="neighbors">Couleurs voisines</option>'+ 
      '<option value="opposite">Couleur complémentaire</option><option value="triad">Trois teintes</option></select></label>'+ 
      button('Explorer l’harmonie','generate')+'</div>'+ 
      '<div class="color-compare"><section><h3>Palette de référence</h3><div data-colors="reference"></div><canvas aria-label="Toile avec palette de référence"></canvas></section>'+ 
      '<section><h3>Autre ambiance</h3><div data-colors="variant"></div><canvas aria-label="Toile avec une autre palette"></canvas></section></div>'+ 
      '<div class="field-line"><label class="field">Nom du nuancier<input name="name" value="'+e(studio.record.title)+'" maxlength="80"></label>'+ 
      button('Garder la palette de référence','save-reference')+button('Garder l’autre palette','save-variant')+button('Exporter le nuancier ASE','ase')+'</div>'+ 
      '<details><summary>Mélange de pigments</summary><div class="field-line"><label class="field">Premier pigment<input type="color" name="first" value="'+initial+'"></label>'+ 
      '<label class="field">Deuxième pigment<input type="color" name="second" value="#e4a344"></label>'+ 
      '<label class="field">Dose du deuxième pigment<input type="range" name="mix" min="0" max="100" value="50"></label></div>'+ 
      '<canvas width="440" height="70" aria-label="Essai du mélange" data-palette-mix></canvas><div data-colors="pigments"></div>'+ 
      button('Garder la teinte mélangée','mix')+'</details><p role="status" class="small-copy"></p></div>',false);
    const area=document.querySelector('[data-palette-studio]'),field=name=>area.querySelector('[name='+name+']');
    const output=name=>area.querySelector('[data-colors='+name+']');
    const status=area.querySelector('[role=status]');
    let source=[...new Set(scene.layers.flatMap(layer=>layer.strokes.map(stroke=>stroke.color).filter(color)))].slice(0,5);
    if(!source.length) source=paletteHarmony(initial,'neighbors');
    let variant=paletteHarmony(initial,'opposite'),mix='',request=0;
    const selected=()=>variant.length?variant:source;
    const render=()=>{
      output('reference').innerHTML=ribbon(source);output('variant').innerHTML=ribbon(variant);
      const recolor=strokes=>strokes.map(stroke=>color(stroke.color)?{...stroke,color:variant[nearestTone(stroke.color,source)%variant.length]}:stroke);
      this.renderer.compose(area.querySelector('.color-compare section:first-child canvas'),scene);
      this.renderer.compose(area.querySelector('.color-compare section:last-child canvas'),{...scene,layers:
        scene.layers.map(layer=>({...layer,strokes:recolor(layer.strokes)}))});
    };
    const pigments=()=>{
      const ratio=Number(field('mix').value)/100,a=field('first').value,b=field('second').value;
      mix=pigmentMix(a,b,ratio);
      const canvas=area.querySelector('[data-palette-mix]'),ctx=canvas.getContext('2d');
      const tones=[a,pigmentMix(a,b,ratio*.5),mix,pigmentMix(a,b,(1+ratio)*.5),b];
      for(const [i,tone] of tones.entries()) {ctx.fillStyle=tone;ctx.fillRect(i*88,0,88,70);}
      output('pigments').innerHTML=ribbon(tones);
    };
    const remember=tones=>{
      studio.colors=[...new Set([...studio.colors,...tones])].slice(-60);
      store.write('drawing-colors',studio.colors);studio.palette();
      studio.element('#drawing-color').value=tones[0];
      status.textContent=tones.length>1?'Palette ajoutée aux couleurs de l’atelier.':'Couleur ajoutée à l’atelier.';
    };
    field('image').addEventListener('change',async()=>{
      const attempt=++request,file=field('image').files[0];
      if(!file) return;
      if(file.size>15_000_000) {status.textContent='Choisis une image de moins de 15 Mo.';return;}
      let image;
      try {
        image=await createImageBitmap(file,{resizeWidth:128,resizeHeight:128,resizeQuality:'medium'});
        if(!area.isConnected||request!==attempt) return;
        const sample=document.createElement('canvas');sample.width=image.width;sample.height=image.height;
        const ctx=sample.getContext('2d');ctx.drawImage(image,0,0);
        const tones=dominantColors(ctx.getImageData(0,0,sample.width,sample.height).data);
        if(!tones.length) throw new Error('L’image est transparente ou illisible.');
        source=tones;field('base').value=tones[0];variant=paletteHarmony(tones[0],field('harmony').value);
        render();status.textContent=tones.length+' couleurs prélevées.';
      } catch(error) {if(request===attempt) status.textContent=error.message;}
      finally {image?.close();}
    });
    area.addEventListener('input',event=>{if(['first','second','mix'].includes(event.target.name)) pigments();});
    area.addEventListener('click',async event=>{
      const target=event.target.closest('button');
      if(!target) return;
      const {palette:action,paletteColor:tone}=target.dataset;
      if(tone) {studio.element('#drawing-color').value=tone;status.textContent='Couleur de la brosse · '+tone;}
      if(action==='generate') {variant=paletteHarmony(field('base').value,field('harmony').value);render();}
      if(action==='save-reference') remember(source);
      if(action==='save-variant') remember(selected());
      if(action==='mix') remember([mix]);
      if(action==='ase') {
        target.disabled=true;
        try {
          const title=field('name').value.trim()||'Nuancier';
          await this.exportAsset('ase',title,swatchFile(title,selected()));
        } catch(error) {status.textContent=error.message;}
        finally {target.disabled=false;}
      }
    });
    render();pigments();
  }
}

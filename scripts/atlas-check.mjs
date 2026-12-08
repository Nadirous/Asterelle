import assert from 'node:assert/strict';
import {chromium} from 'playwright-core';

const url=process.argv[2]||'http://127.0.0.1:3082/index.html';
const rendererMode=process.env.ASTERELLE_WEBGL;
const software=rendererMode==='software'||rendererMode==='force-webgl';
const options={executablePath:process.env.CHROMIUM_BIN||'/usr/bin/chromium',args:['--no-sandbox',
  ...(rendererMode==='cpu'?['--disable-gpu','--disable-webgl']:[]),
  ...(software?['--use-angle=swiftshader','--enable-unsafe-swiftshader']:[])]};
const mode=process.argv[3]||'parcours';
const errors=[];
async function open(browser, count=0) {
  const page=await browser.newPage({viewport:{width:1440,height:900},reducedMotion:mode==='parcours'?'reduce':'no-preference'});
  page.setDefaultTimeout(30_000);
  page.on('pageerror',error=>errors.push(error.message));
  page.on('console',message=>{if(message.type()==='error')errors.push(message.text());});
  if(rendererMode==='force-webgl') await page.addInitScript(()=>{
    const extension=WebGL2RenderingContext.prototype.getExtension;
    WebGL2RenderingContext.prototype.getExtension=function(name) {
      return name==='WEBGL_debug_renderer_info'?null:extension.call(this,name);
    };
  });
  if(count) await page.addInitScript(count=>{
    const folders=['Études','Alternance','Création','Montage','Journal'];
    const revision=new Date(2026,11,4).getTime();
    const notes=Array.from({length:count},(_,i)=>({path:folders[i%5]+'/Étoile '+i+'.md',
      text:'# Étoile '+i+'\n\n[[Étoile '+((i+1)%count)+']] et [[Étoile '+((i+5)%count)+']].',
      rev:String(i),created:revision-(i%28)*86400000,modified:revision}));
    localStorage.setItem('asterelle:demo',JSON.stringify(notes));
  },count);
  await page.goto(url);await page.locator('#start-overlay').waitFor({state:'hidden'});
  return page;
}
const button=(page,name)=>page.getByRole('button',{name,exact:true});
const visit=(page,view)=>page.locator('.station-rail .tabs [data-view='+view+']').click();

const browser=await chromium.launch(options);
try {
  if(mode==='releves') {
    for(const count of [2000,10000]) {
      const page=await open(browser,count);
      await page.locator('.station-rail .tabs [data-view=atlas]').dispatchEvent('click',{},{timeout:90_000});
      await page.locator('#map[data-quality]').waitFor({timeout:90_000});
      assert.equal(Number((await page.locator('#map-count strong').first().textContent()).replace(/\s/g,'')),count);
      await page.waitForTimeout(15_000);
      const measurements=[];
      for(let i=0;i<4;i++) {
        measurements.push(await page.locator('#map').evaluate(canvas=>({fps:parseFloat(document.querySelector('#status-fps').textContent)||0,
          frameMs:+canvas.dataset.frameMs||null,quality:+canvas.dataset.quality,gpu:canvas.dataset.gpu})));
        await page.waitForTimeout(1050);
      }
      console.log(JSON.stringify({notes:count,viewport:'1440×900',measurements}));
      await page.close();
    }
  } else {
    const page=await open(browser);
    await visit(page,'atlas');
    const map=page.locator('#map');
    await page.locator('#map[data-renderer]').waitFor();
    assert.equal(await button(page,'Galaxie').getAttribute('aria-pressed'),'true');
    const renderer=await map.getAttribute('data-renderer');
    if(rendererMode==='software'||rendererMode==='cpu') assert.equal(renderer,'canvas2d');
    if(rendererMode==='force-webgl') assert.equal(renderer,'webgl2');
    await map.focus();
    for(const [key,name] of [['2','Univers'],['3','Cerveau'],['1','Galaxie']]) {
      await page.keyboard.press(key);
      assert.equal(await button(page,name).getAttribute('aria-pressed'),'true');
    }
    await page.keyboard.press('t');assert.equal(await page.locator('#map-labels').isHidden(),true);
    await page.keyboard.press('t');assert.equal(await page.locator('#map-labels').isHidden(),false);
    const hub=page.getByRole('button',{name:'Filtrer la constellation Études',exact:true});
    await hub.click();
    assert.equal(await page.locator('.legend-row').first().getAttribute('aria-pressed'),'true');
    await page.locator('.legend-row').first().click();
    await map.focus();
    await page.keyboard.press('ArrowRight');await page.locator('.atlas-note-preview h3').waitFor();
    await page.keyboard.press('f');await page.keyboard.press('Escape');
    assert.equal(await page.locator('.atlas-note-preview').count(),0);
    await page.keyboard.press('c');await button(page,'Quitter le mode cinéma Échap').waitFor();
    await page.keyboard.press('Escape');assert.equal(await page.locator('#atlas-exit-cinema').isHidden(),true);
    const filter=page.locator('.legend-row').first();await filter.click();assert.equal(await filter.getAttribute('aria-pressed'),'true');await filter.click();
    await button(page,'Loupe de l’atlas').click();
    const screenshot=page.locator('.map-detail-frame img');
    await screenshot.waitFor();assert.ok((await screenshot.getAttribute('src')).startsWith('data:image/png;base64,'));
    await button(page,'Trouver et centrer une note').click();
    await page.locator('#query').fill('Optique');
    const result=page.getByRole('option').filter({hasText:'Optique'}).first();await result.click();
    await page.locator('.atlas-note-preview').getByRole('heading',{name:'Optique',exact:true}).waitFor();
    assert.match(await page.locator('#atlas-breadcrumb').textContent(),/Galaxie \/ Études \/ Optique/);
    const montage=page.locator('.legend-row').filter({hasText:'Montage'});
    await montage.click();
    assert.equal(await page.locator('.atlas-note-preview').count(),0);
    assert.equal(await page.locator('#atlas-breadcrumb').textContent(),'Galaxie / Montage');
    await button(page,'Trouver une note dans l’Atlas').click();
    await page.locator('#query').fill('Optique');
    await page.getByRole('option').filter({hasText:'Optique'}).first().click();
    assert.equal(await montage.getAttribute('aria-pressed'),'false');
    await page.locator('#atlas-time').evaluate(control=>{control.value='0';control.dispatchEvent(new Event('input',{bubbles:true}));});
    assert.equal(await page.locator('#atlas-time').inputValue(),'0');
    assert.equal(await page.locator('.atlas-note-preview').count(),0);
    assert.equal(await page.locator('#atlas-time-empty').isVisible(),true);
    await button(page,'Loupe de l’atlas').click();
    await button(page,'Trouver et centrer une note').click();
    await page.locator('#query').fill('Optique');
    await page.getByRole('option').filter({hasText:'Optique'}).first().click();
    assert.ok(Number(await page.locator('#atlas-time').inputValue())>0);
    await map.focus();await page.keyboard.press('g');
    assert.ok(Number(await page.locator('#atlas-time').inputValue())>0);
    for(let i=0;i<20;i++) {
      const retired=await map.elementHandle();
      await visit(page,'home');
      assert.equal(await retired.evaluate(node=>node.isConnected),false);
      if(renderer==='webgl2') assert.equal(await retired.evaluate(node=>node.getContext('webgl2').isContextLost()),true);
      else assert.equal(await retired.evaluate(node=>node.width),0);
      await retired.dispose();
      await visit(page,'atlas');await page.locator('#map[data-renderer]').waitFor();
    }
    if(renderer==='webgl2') {
      await button(page,'Cerveau').click();
      await map.focus();
      const time=page.locator('#atlas-time');
      const limit=Math.floor(Number(await time.getAttribute('max'))/2);
      await time.evaluate((control,next)=>{
        control.value=String(next);control.dispatchEvent(new Event('input',{bubbles:true}));
      },limit);
      await map.evaluate(canvas=>canvas.getContext('webgl2').getExtension('WEBGL_lose_context').loseContext());
      await page.locator('#map[data-renderer=canvas2d]').waitFor();
      assert.equal(await button(page,'Cerveau').getAttribute('aria-pressed'),'true');
      assert.equal(Number(await time.inputValue()),limit);
      assert.equal(await map.evaluate(node=>document.activeElement===node),true);
      await page.keyboard.press('ArrowRight');
      await page.locator('.atlas-note-preview h3').waitFor();
    }
    await page.locator('.atlas-prompt input').fill('Décris Optique');
    await button(page,'Préparer le message dans l’assistant').click();
    assert.equal(await page.locator('#ai-prompt').inputValue(),'Décris Optique');
    await visit(page,'atlas');
    await page.locator('.atlas-prompt input').fill('Prépare un scénario');
    await button(page,'Préparer une mission Claude Code depuis l’Atlas').click();
    assert.equal(await page.locator('#cowork-mission-goal').inputValue(),'Prépare un scénario');
    await page.close();
    const flat=await chromium.launch({...options,args:['--no-sandbox','--disable-gpu','--disable-webgl']});
    try {
      const page=await open(flat);await visit(page,'atlas');await page.locator('#map[data-renderer]').waitFor();
      assert.equal(await page.locator('#map').getAttribute('data-renderer'),'canvas2d');
      await page.locator('#map').focus();await page.keyboard.press('ArrowRight');
      await page.locator('.atlas-note-preview h3').waitFor();
      await page.keyboard.press('Enter');await page.locator('.note-header h1').waitFor();
    } finally {await flat.close();}
    console.log('OK projection, recherche centrée, loupe, clavier, chronologie, cinéma, Assistant, Coworking, 20 sorties et repli 2D');
  }
  assert.deepEqual(errors,[]);
} finally {await browser.close();}

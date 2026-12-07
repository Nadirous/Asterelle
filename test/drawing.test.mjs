import test from 'node:test';
import assert from 'node:assert/strict';
import { crc32 } from 'node:zlib';
import { addEdit, baseGroup, baseLayer, drawingNote, drawingState, makeDrawing, readDrawing, smoothPoint, stylusPressure, writeDrawing } from '../src/drawing.mjs';
import { pngWithDpi } from '../src/drawing-png.mjs';

const line={type:'stroke',id:baseLayer,tool:'brush',brush:'pixel',color:'#112233',size:5,
  opacity:1,alphaLock:false,symmetry:'none',axis:0.5,points:[[3,5,0.2],[15,9,1]]};
const layer={type:'layer',id:'sky',name:'Ciel',group:'background',visible:true,opacity:0.6,blend:'multiply',alphaLock:true};

test('Un document de dessin conserve le Markdown qui entoure son bloc et contrôle ses dimensions',()=>{
  let model=makeDrawing(128,96,144);
  const beginning='# Dunes\r\n\r\nUne note conservée.\r\n';
  const after='\r\n- Croquis d’origine\r\n';
  const text=writeDrawing(beginning,model)+after;
  model=addEdit(model,line);
  const edited=writeDrawing(text,model);
  assert.ok(edited.startsWith(beginning));
  assert.ok(edited.endsWith(after));
  assert.equal(edited.replaceAll('\r\n','').includes('\n'),false);
  assert.deepEqual(readDrawing(edited),model);
  assert.equal(drawingNote({folder:'Dunes'},{path:'Dunes/Toiles/Le soir.md',text:edited}),true);
  assert.equal(drawingNote({folder:'Dunes'},{path:'Dunes/Le soir.md',text:edited}),false);
  assert.equal(readDrawing(edited.replace('"width":128','"width":5000')),null);
  assert.equal(readDrawing(edited.replace('[[3,5,0.2]','[[3,5,3]')),null);
  assert.throws(()=>makeDrawing(10,96,144),/dimensions/);
  assert.throws(()=>makeDrawing(128,96,0),/résolution/);
});

test('Le journal des gestes permet de comparer, réordonner et rétablir les calques',()=>{
  const model=[line,{type:'group',id:'background',name:'Arrière-plan',visible:true},layer,
    {type:'order',id:layer.id,delta:-1},{type:'remove',id:baseLayer}].reduce(addEdit,makeDrawing(64,48,96));
  const undone=drawingState(model,4);
  assert.deepEqual(undone.layers.map(item=>item.id),[layer.id,baseLayer]);
  assert.equal(undone.layers[0].blend,'multiply');
  assert.equal(undone.layers[0].alphaLock,true);
  assert.deepEqual(undone.layers[1].strokes,[line]);
  assert.deepEqual(drawingState(model).layers.map(item=>item.id),[layer.id]);
  assert.equal(drawingState(model,0).groups.get(baseGroup).name,'Illustration');
  const branched=addEdit({...model,cursor:1},{...line,tool:'erase'});
  assert.equal(branched.edits.length,2);
  assert.equal(drawingState(branched).groups.has('background'),false);
  assert.throws(()=>addEdit(model,{...line,points:[[10,10,NaN]]}),/invalide/);
});

test('La pression est bornée et la stabilisation conserve celle du point suivant',()=>{
  assert.equal(stylusPressure({pointerType:'pen',pressure:0.27}),0.27);
  assert.equal(stylusPressure({pointerType:'pen',pressure:0}),0.05);
  assert.equal(stylusPressure({pointerType:'pen',pressure:3}),1);
  assert.equal(stylusPressure({pointerType:'mouse',pressure:0.5}),1);
  assert.deepEqual(smoothPoint([3,5,1],[9,17,0.2],75),[4.5,8,0.2]);
  assert.deepEqual(smoothPoint([3,5,1],[9,17,0.2],0),[9,17,0.2]);
});

test('L’export transporte une seule résolution pHYs et une somme de contrôle PNG valable',()=>{
  const original=Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jRuoAAAAASUVORK5CYII=','base64');
  const result=Buffer.from(pngWithDpi(pngWithDpi(original,72),144));
  assert.equal(result.subarray(0,8).compare(original.subarray(0,8)),0);
  assert.equal(result.indexOf('pHYs')+4,41);
  assert.equal(result.indexOf('pHYs'),result.lastIndexOf('pHYs'));
  assert.equal(result.readUInt32BE(41),Math.round(144/0.0254));
  assert.equal(result.readUInt32BE(45),Math.round(144/0.0254));
  assert.equal(result[49],1);
  assert.equal(result.readUInt32BE(50),crc32(result.subarray(37,50)));
  assert.equal(result.subarray(54).compare(original.subarray(33)),0);
  assert.throws(()=>pngWithDpi(original.subarray(0,-1),72),/tronquée/);
});

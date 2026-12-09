import {readFile} from 'node:fs/promises';
import {parentPort,workerData} from 'node:worker_threads';

const {instance}=await WebAssembly.instantiate(await readFile(workerData.wasm));
const {memory,reserve_input,build_index,match_notes,result_pointer}=instance.exports;
const encoder=new TextEncoder();
let active=null;

function input(text) {
  const bytes=encoder.encode(text);
  const pointer=reserve_input(bytes.length);
  new Uint8Array(memory.buffer,pointer,bytes.length).set(bytes);
}

parentPort.on('message',({id,revision,notes,query})=>{
  if(notes) {
    active=null;
    try {
      input(JSON.stringify(notes.map(({path,text})=>({path,text}))));
      if(build_index()) active=revision;
    } catch { /* The renderer can search the same snapshot locally. */ }
    return;
  }
  if(revision!==active) {parentPort.postMessage({id,hits:null});return;}
  try {
    input(query);
    const length=match_notes();
    const hits=new Uint32Array(memory.buffer,result_pointer(),length).slice();
    parentPort.postMessage({id,hits},[hits.buffer]);
  } catch {parentPort.postMessage({id,hits:null});}
});

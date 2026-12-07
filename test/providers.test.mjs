import test from 'node:test';
import assert from 'node:assert/strict';
import { readConnector,streamChat,testProvider } from '../desktop/providers.mjs';

const payloads = {
  openai:'data: {"choices":[{"delta":{"content":"Étoile"}}]}\r\n\r\ndata: [DONE]\n\n',
  anthropic:'event: content_block_delta\ndata: {"type":"content_block_delta","delta":{"text":"Étoile"}}\n\n',
  gemini:'data: {"candidates":[{"content":{"parts":[{"text":"Étoile"}]}}]}\n\n',
  ollama:'{"message":{"content":"Étoile"},"done":false}\n{"done":true}\n',
};
for(const [id,payload] of Object.entries(payloads)) test('Flux '+id+' simulé avec UTF-8 et évènements fractionnés',async()=>{
  const fetcher=async(url,request)=>{
    assert.match(url,/^https:\/\/|^http:\/\/127\.0\.0\.1:/);
    assert.equal(request.method,'POST');
    const body=new TextEncoder().encode(payload);
    return new Response(new ReadableStream({start(controller){for(let i=0;i<body.length;i++)controller.enqueue(body.slice(i,i+1));controller.close();}}));
  };
  const chunks=[];
  await streamChat({id,model:'fixture',messages:[{role:'user',content:'Bonjour'}],key:'fake',onText:text=>chunks.push(text)},fetcher);
  assert.equal(chunks.join(''),'Étoile');
});

test('HTTP 429 et interruption de flux donnent une erreur lisible',async()=>{
  const args={id:'openai',model:'fixture',messages:[{role:'user',content:'Bonjour'}],key:'fake',onText:()=>{}};
  await assert.rejects(streamChat(args,async()=>new Response('',{status:429})),/429/);
  await assert.rejects(streamChat(args,async()=>new Response('data: {"error":"mock"}\n\n')),/interrompu/);
});

test('Annulation du réseau et liste de modèles simulées',async()=>{
  const control=new AbortController();
  const result=streamChat({id:'ollama',model:'fixture',messages:[{role:'user',content:'Bonjour'}],key:'',signal:control.signal,onText:()=>{}},async(_,{signal})=>new Promise((resolve,reject)=>signal.addEventListener('abort',()=>reject(signal.reason),{once:true})));
  control.abort();
  await assert.rejects(result,{name:'AbortError'});
  assert.deepEqual(await testProvider('gemini','fake',async()=>Response.json({models:[{name:'models/fixture'}]})),['fixture']);
});

test('Connecteurs en lecture seule simulés avec jetons de test',async()=>{
  for(const [id,sample,title] of [
    ['gmail',{messages:[{id:'m'}]},'Test'],
    ['calendar',{items:[{summary:'Réunion'}]},'Réunion'],
    ['drive',{files:[{name:'Document'}]},'Document'],
    ['notion',{results:[{title:[{plain_text:'Page'}]}]},'Page'],
  ]) {
    const rows=await readConnector(id,'fake',async(url,options)=>{
      assert.equal(options.headers.Authorization,'Bearer fake');
      if(url.includes('/messages/m?')) return Response.json({payload:{headers:[{name:'Subject',value:'Test'}]}});
      return Response.json(sample);
    });
    assert.equal(rows[0].title,title);
  }
  await assert.rejects(readConnector('gmail',''),/non configuré/);
});

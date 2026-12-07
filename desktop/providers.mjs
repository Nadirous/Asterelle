export const providers = Object.freeze({
  openai: { label:'OpenAI', models:'https://api.openai.com/v1/models' },
  anthropic: { label:'Anthropic', models:'https://api.anthropic.com/v1/models' },
  gemini: { label:'Google Gemini', models:'https://generativelanguage.googleapis.com/v1beta/models' },
  ollama: { label:'Ollama', models:'http://127.0.0.1:11434/api/tags' },
});

function headersFor(id,key) {
  if (id==='anthropic') return {'x-api-key':key,'anthropic-version':'2023-06-01'};
  if (id==='gemini') return {'x-goog-api-key':key};
  return id==='openai' ? {Authorization:'Bearer '+key} : {};
}

async function request(fetcher,url,init) {
  const response = await fetcher(url,{...init,redirect:'error'});
  if (!response.ok) throw new Error('Le service a répondu avec le code HTTP '+response.status+'. Vérifiez les accès, le modèle et les quotas.');
  return response;
}

export async function testProvider(id,key,fetcher = fetch) {
  if (!Object.hasOwn(providers,id)) throw new Error('Fournisseur inconnu.');
  const result = await request(fetcher,providers[id].models,{headers:headersFor(id,key),signal:AbortSignal.timeout(12_000)});
  const data = await result.json();
  return (data.data || data.models || []).slice(0,100).map(row=>(row.id || row.name || '').replace(/^models\//,'')).filter(Boolean);
}

function chatRequest(id,model,messages,maxTokens) {
  switch (id) {
    case 'openai': return ['https://api.openai.com/v1/chat/completions',{model,messages,stream:true,...(maxTokens&&{max_completion_tokens:maxTokens})}];
    case 'anthropic': return ['https://api.anthropic.com/v1/messages',{model,messages,max_tokens:maxTokens||2048,stream:true}];
    case 'gemini': return ['https://generativelanguage.googleapis.com/v1beta/models/'+encodeURIComponent(model)+':streamGenerateContent?alt=sse',{
      contents:messages.map(({role,content})=>({role:role==='assistant'?'model':'user',parts:[{text:content}]})),
      ...(maxTokens&&{generationConfig:{maxOutputTokens:maxTokens}}),
    }];
    case 'ollama': return ['http://127.0.0.1:11434/api/chat',{model,messages,stream:true,...(maxTokens&&{options:{num_predict:maxTokens}})}];
    default: throw new Error('Fournisseur inconnu.');
  }
}

function delta(id,obj) {
  if (obj.error || obj.type==='error') throw new Error('Le fournisseur a interrompu le flux.');
  if (id==='openai') return obj.choices?.[0]?.delta?.content;
  if (id==='anthropic') return obj.type==='content_block_delta' ? obj.delta?.text : null;
  if (id==='gemini') return obj.candidates?.[0]?.content?.parts?.map(p=>p.text||'').join('');
  return obj.message?.content;
}

export async function streamChat({id,model,messages,key,signal,onText,maxTokens},fetcher = fetch) {
  if (typeof model!=='string' || !model.trim() || model.length>250 || !Array.isArray(messages) || !messages.length || messages.length>50 || messages.some(m=>!['user','assistant'].includes(m?.role) || typeof m.content!=='string') || messages.reduce((total,m)=>total+m.content.length,0)>240_000) {
    throw new Error('Sélectionnez un modèle. Limite de contexte de 240 000 caractères et 50 messages.');
  }
  if(maxTokens!==undefined&&(!Number.isInteger(maxTokens)||maxTokens<64||maxTokens>2048)) throw new Error('Choisis une longueur de réponse valide.');
  const [url,body] = chatRequest(id,model.trim(),messages,maxTokens);
  const response = await request(fetcher,url,{method:'POST',headers:{...headersFor(id,key),'Content-Type':'application/json'},body:JSON.stringify(body),signal});
  const decoder = new TextDecoder();
  let remainder = '';
  let events = [];
  let received = false;
  const consume = raw => {
    if (!raw.trim() || raw==='[DONE]') return;
    const value = delta(id,JSON.parse(raw));
    if (typeof value==='string' && value) { received = true; onText(value); }
  };
  const line = value => {
    value = value.replace(/\r$/,'');
    if (id==='ollama') { consume(value); return; }
    if (value.startsWith('data:')) events.push(value.slice(5).trimStart());
    if (!value && events.length) { consume(events.join('\n')); events = []; }
  };
  for await (const chunk of response.body) {
    remainder += decoder.decode(chunk,{stream:true});
    const lines = remainder.split('\n');
    remainder = lines.pop();
    for (const part of lines) line(part);
    if (remainder.length>1_000_000 || events.join('').length>1_000_000) throw new Error('Réponse trop volumineuse.');
  }
  line(remainder+decoder.decode());
  line('');
  if (!received) throw new Error('Le fournisseur a renvoyé une réponse vide.');
}

const readOnly = {
  gmail: ['https://gmail.googleapis.com/gmail/v1/users/me/messages?maxResults=8', data=>(data.messages||[]).map(row=>({title:'Message '+row.id,detail:row.id}))],
  calendar: ['https://www.googleapis.com/calendar/v3/calendars/primary/events?maxResults=15&singleEvents=true&orderBy=startTime',data=>(data.items||[]).map(row=>({title:row.summary || 'Événement',detail:row.start?.dateTime || row.start?.date || ''}))],
  drive: ['https://www.googleapis.com/drive/v3/files?pageSize=15&fields=files(id,name,mimeType,modifiedTime)&orderBy=modifiedTime%20desc',data=>(data.files||[]).map(row=>({title:row.name,detail:row.mimeType}))],
  notion: ['https://api.notion.com/v1/search',data=>(data.results||[]).map(row=>({title:(row.title || row.properties?.title?.title || row.properties?.Name?.title || []).map(p=>p.plain_text).join('') || 'Page Notion',detail:row.last_edited_time || ''}))],
};

export async function readConnector(id,key,fetcher = fetch) {
  if (!Object.hasOwn(readOnly,id) || !key) throw new Error('Connecteur non configuré.');
  const [url,parse] = readOnly[id];
  const signal = AbortSignal.timeout(15_000);
  const headers = {Authorization:'Bearer '+key};
  const options = id==='notion' ? {method:'POST',body:'{"page_size":15}',headers:{...headers,'Notion-Version':'2022-06-28','Content-Type':'application/json'},signal} : {headers,signal};
  const data = await (await request(fetcher,url,options)).json();
  if (id==='gmail') {
    return Promise.all((data.messages||[]).slice(0,8).map(async row=>{
      const target = 'https://gmail.googleapis.com/gmail/v1/users/me/messages/'+encodeURIComponent(row.id)+'?format=metadata&metadataHeaders=Subject&metadataHeaders=From';
      const message = await (await request(fetcher,target,{headers,signal})).json();
      const fields = message.payload?.headers || [];
      return {
        title:fields.find(field=>field.name.toLowerCase()==='subject')?.value || 'Sans objet',
        detail:fields.find(field=>field.name.toLowerCase()==='from')?.value || '',
      };
    }));
  }
  return parse(data);
}

import { escapeHtml, titleOf } from './model.mjs';
import { icon } from './icons.mjs';
import { store } from './storage.mjs';
import { wavPCM } from './wave.mjs';
import { answerCase, checkAnswer } from './assistant-checks.mjs';
import workletPath from './pcm-worklet.mjs?url&no-inline';

const e=escapeHtml;
const names={openai:'OpenAI',anthropic:'Anthropic',gemini:'Google Gemini',ollama:'Ollama local'};
export const serviceNames={...names,gmail:'Gmail',calendar:'Google Calendar',drive:'Google Drive',notion:'Notion'};
const connectors=['gmail','calendar','drive','notion'];
const providerOptions = current => Object.entries(names).map(([id,label])=>'<option value="'+id+'" '+(current===id?'selected':'')+'>'+label+'</option>').join('');
const lengths={auto:'Libre',short:'Courte',normal:'Intermédiaire',long:'Détaillée'};
const tokenLimit={short:320,normal:900,long:1600};
const choiceMap=(rows,current)=>Object.entries(rows).map(([id,label])=>'<option value="'+e(id)+'"'+(current===id?' selected':'')+'>'+e(label)+'</option>').join('');
const historyContext=()=>({notes:new Set(),facts:new Set(),history:false});
const provenanceText=entry=>{
  if(!entry) return '';
  return [entry.model,entry.length&&lengths[entry.length],entry.project,entry.historyCount?entry.historyCount+' messages précédents':'',
    ...(entry.notes||[]),...(entry.files||[]),entry.factCount?entry.factCount+' faits choisis':''].filter(Boolean).join(' · ');
};
const button=(action,label,symbol='',more='')=>'<button type="button" class="button" data-assistant="'+action+'" '+more+'>'+ (symbol?icon(symbol):'')+e(label)+'</button>';

export class Assistant {
  constructor({bridge,toast,refresh,notes,projects=()=>[],vault=()=>'',settings,root}) {
    Object.assign(this,{bridge,toast,refresh,notes,projects,vault,settings,root});
    this.history=store.read('conversation',[]);
    this.cases=store.read('conversation:checks',[]);
    this.conversationKey='conversation';
    this.project='';
    this.sessionDrafts=new Map();
    this.facts=store.read('facts',[]);
    this.params=store.read('models',{provider:'ollama',models:{}});
    this.choices=historyContext();
    this.attachments=[];
    this.connectorResults={};
    this.query='';
    this.prompt='';
    this.voice='repos';
    this.latest='';
    bridge.onChunk?.(({id,text})=>{
      if(id!==this.job) return;
      this.latest+=text;
      const bubble=this.jobScope===this.conversationKey?this.root.querySelector('#stream-text'):null;
      if (bubble) bubble.textContent=this.latest;
      const messages=this.root.querySelector('.messages');
      if (messages) messages.scrollTop=messages.scrollHeight;
    });
  }

  switchConversation(path) {
    const project=this.projects().find(row=>row.path===path);
    const next=project?'project-conversation:'+JSON.stringify([this.vault(),project.path]):'conversation';
    this.project=project?.path||'';
    if(next===this.conversationKey) return;
    this.sessionDrafts.set(this.conversationKey,{prompt:this.prompt,choices:this.choices,attachments:this.attachments});
    this.conversationKey=next;
    const restored=this.sessionDrafts.get(next);
    this.prompt=restored?.prompt||'';
    this.choices=restored?.choices||historyContext();
    this.attachments=restored?.attachments||[];
    this.history=store.read(next,[]);
    this.cases=store.read(next+':checks',[]);
    this.audit=null;
    this.query='';
  }

  contextNotes() {
    const project=this.projects().find(row=>row.path===this.project);
    return project?this.notes().filter(note=>note.path.startsWith(project.folder+'/')):this.notes();
  }

  page() {
    this.switchConversation(this.project);
    const {provider,models}=this.params;
    const available=this.settings();
    const results=this.history.filter(item=>item.text.toLocaleLowerCase().includes(this.query.toLocaleLowerCase()));
    const contexts=this.contextNotes(),inScope=this.job&&this.jobScope===this.conversationKey;
    const compare=this.compare&&this.compare!==provider?this.compare:'';
    const projectOptions={'':'Conversation générale',...Object.fromEntries(this.projects().map(row=>[row.path,row.title]))};
    const otherProviders={'':'Une seule réponse',...Object.fromEntries(Object.entries(names).filter(([id])=>id!==provider))};
    return '<div class="assistant"><header class="assistant-heading workspace-hero" data-surface="assistant"><span>'+icon('sparkles')+'</span><div><h1>Assistant</h1><p>'+e(projectOptions[this.project]||projectOptions[''])+'</p></div></header><div class="assistant-layout">'+
      '<section class="card assistant-chat" aria-label="Conversation"><div class="field-line"><label class="field">Conversation<select id="ai-conversation" aria-label="Conversation"'+
      (this.job?' disabled':'')+'>'+choiceMap(projectOptions,this.project)+'</select></label></div>'+
      '<details class="assistant-config"'+(this.configOpen?' open':'')+'><summary>Modèle et connexion · '+e(names[provider])+'</summary>'+
      '<div class="field-line"><label class="field">Fournisseur<select id="ai-provider">'+providerOptions(provider)+'</select></label><label class="field">Modèle<input id="ai-model" value="'+e(models[provider]||'')+'" placeholder="Identifiant du modèle" list="ai-models"></label><datalist id="ai-models"></datalist>'+
      button('test','Tester')+button('settings','Clés')+'</div><p class="small-copy" id="ai-network">'+(provider==='ollama'?'Ollama sur 127.0.0.1:11434.':'Le bouton Envoyer transmet votre message et le contexte sélectionné à '+names[provider]+'. L’API peut être facturée séparément.')+'</p></details>'+
      '<div class="field-line" style="margin-top:11px"><input class="control" id="chat-search" value="'+e(this.query)+'" placeholder="Rechercher dans l’historique" aria-label="Rechercher dans l’historique">'+button('export','Markdown','download')+'</div>'+
      '<div class="messages" role="log" aria-label="Conversation">'+(results.length?results.map(item=>'<div class="message '+item.role+'"><strong>'+e(item.role==='user'?'VOUS':item.provider||'ASSISTANT')+'</strong>'+e(item.text)+
        (item.provenance?'<details><summary>Origine de la réponse</summary><p class="small-copy">'+e(provenanceText(item.provenance))+'</p></details>':'')+'</div>').join(''):
        this.query?'<p class="small-copy">Aucun message ne correspond à cette recherche.</p>':
        '<section class="workbench-start"><h2>Commencer une conversation</h2><p>Écris ta question ci-dessous. Pour confier un travail sur un projet, prépare une mission dans le Coworking.</p>'+
        '<button class="button" type="button" data-action="claude-mission">'+icon('agents')+' Préparer une mission</button></section>')+
      (inScope?'<div class="message"><strong>'+e(names[this.jobProvider]||names[provider])+'</strong><span id="stream-text">'+e(this.latest || 'En attente…')+'</span></div>':'')+'</div>'+
      '<details '+(this.contextOpen?'open':'')+' id="ai-context"><summary>Contexte à envoyer ('+(this.choices.notes.size+this.choices.facts.size+(this.choices.history?1:0))+')</summary><div class="section-stack" style="padding:10px 0">'+
      '<label><input id="include-history" type="checkbox" '+(this.choices.history?'checked':'')+'> Inclure les 20 derniers messages</label>'+
      '<label class="field">Ajouter une note<select id="context-note"><option value="">Choisir une note</option>'+contexts.filter(note=>!this.choices.notes.has(note.path)).map(note=>'<option value="'+e(note.path)+'">'+e(note.path)+'</option>').join('')+'</select></label>'+
      [...this.choices.notes].map(path=>button('remove-note',titleOf(path),'close','data-value="'+e(path)+'"')).join('')+
      this.facts.map(fact=>'<label><input type="checkbox" data-context-fact="'+fact.id+'" '+(this.choices.facts.has(fact.id)?'checked':'')+'> '+e(fact.text)+'</label>').join('')+
      '</div></details><form data-form="chat" class="section-stack" style="margin-top:11px"><label class="field">Message<textarea id="ai-prompt" rows="3" placeholder="Écrivez votre message…">'+e(this.prompt)+'</textarea></label>'+
      '<div class="field-line"><label class="field">Longueur de la réponse<select id="ai-length" aria-label="Longueur de la réponse">'+
      choiceMap(lengths,this.params.length||'auto')+'</select></label><label class="field">Comparer avec<select id="ai-compare" aria-label="Comparer avec">'+
      choiceMap(otherProviders,compare)+'</select></label></div>'+
      (compare?'<p class="small-copy">La comparaison envoie le même message et les mêmes éléments choisis aux deux fournisseurs.</p>':'')+
      '<div class="field-line">'+this.attachments.map((file,i)=>button('remove-file',file.name,'close','data-value="'+i+'"')).join('')+'</div>'+
      '<div class="field-line">'+button('attachment','Joindre un texte','paperclip',this.bridge.attachment?'':'disabled')+
      (this.job?button('cancel','Annuler la réponse','close'):'<button type="submit" class="button primary" '+(this.bridge.send?'':'disabled')+'>'+icon('send')+
      (compare?' Envoyer à '+e(names[provider]+' et '+names[compare]):' Envoyer à '+e(names[provider]))+'</button>')+'</div></form>'+
      (!this.bridge.send?'<p class="small-copy">La connexion aux fournisseurs est disponible dans l’application Windows.</p>':'')+
      this.checksPanel()+'</section><aside class="assistant-tools" aria-label="Voix, faits et connecteurs"><section class="card section-stack"><div class="voice"><span class="orb" data-state="'+this.voice+'"></span><div><h3>Voix · <span id="voice-state">'+this.voice+'</span></h3><p class="small-copy">Micro à la demande. Transcription et voix locales selon les composants installés.</p></div></div><div class="field-line">'+
      button('speak-input','Maintenir pour parler','mic','id="voice-input"')+button('read','Lire la dernière réponse','volume')+button('stop-voice','Arrêter')+
      '</div></section><section class="card section-stack"><h2>Faits enregistrés</h2>'+
      this.facts.map(fact=>'<form data-form="fact" data-id="'+fact.id+'" class="field-line"><input class="control" aria-label="Modifier le fait" name="fact" value="'+e(fact.text)+'" required maxlength="2000"><button class="button" type="submit">Modifier</button>'+button('delete-fact','Supprimer','close','data-value="'+fact.id+'"')+'</form>').join('')+
      '<form data-form="fact" class="field-line"><input class="control" aria-label="Nouveau fait" name="fact" required maxlength="2000" placeholder="Un fait à garder localement"><button type="submit" class="button">Enregistrer le fait</button></form></section>'+
      '<section class="card section-stack"><h2>Connecteurs en lecture seule</h2>'+connectors.map(id=>'<div class="connector"><div class="field-line"><strong>'+serviceNames[id]+'</strong><span class="small-copy">'+(!this.bridge.connector?'Indisponible':available.tokens.includes(id)?'Configuré':'Non configuré')+'</span>'+
      button('connector','Consulter','arrow','data-value="'+id+'" '+(available.tokens.includes(id)?'':'disabled'))+'</div>'+
      (this.connectorResults[id]?.length?this.connectorResults[id].map(row=>'<div class="event-row">'+e(row.title)+'<small>'+e(row.detail)+'</small></div>').join(''):'')+'</div>').join('')+
      '</section></aside></div></div>';
  }

  checksPanel() {
    const answers=this.history.flatMap((row,index)=>row.role==='assistant'?[[index,row.provider+' · '+row.text.trim().slice(0,75)]]:[]).slice(-16);
    const results=this.audit;
    return '<details id="assistant-checks"'+(this.checksOpen?' open':'')+'><summary>Vérifier une réponse IA</summary><div class="section-stack">'+
      '<form class="section-stack" data-form="assistant-case"><label class="field">Nom du cas<input name="name" maxlength="80" required></label>'+
      '<div class="field-line"><label class="field">Phrases à trouver, une par ligne<textarea name="must" rows="2" maxlength="1800"></textarea></label>'+
      '<label class="field">Phrases à éviter, une par ligne<textarea name="avoid" rows="2" maxlength="1800"></textarea></label></div>'+
      '<button class="button" type="submit">Enregistrer le cas</button></form>'+
      (this.cases.length?'<ul class="assistant-cases">'+this.cases.map(row=>'<li><span>'+e(row.name)+'</span>'+
        button('remove-case','Retirer','','data-value="'+e(row.id)+'"')+'</li>').join('')+'</ul>'+
        '<form class="field-line" data-form="assistant-audit"><label class="field">Réponse à vérifier<select name="answer" required>'+
        answers.map(([id,label])=>'<option value="'+id+'"'+(results?.index===id?' selected':'')+'>'+e(label)+'</option>').join('')+
        '</select></label><button class="button primary" type="submit"'+(answers.length?'':' disabled')+'>Vérifier les cas</button></form>':'')+
      (results?'<div role="status"><p>'+results.passed+' vérifications réussies sur '+results.total+'</p>'+
        results.cases.map(row=>'<details><summary>'+e(row.name)+'</summary><ul>'+row.checks.map(test=>'<li>'+
        (test.passed?'Réussi':'Échec')+' · '+e(test.value)+' · '+test.expected+'</li>').join('')+'</ul></details>').join('')+'</div>':'')+
      '</div></details>';
  }

  bind() {
    const root=this.root;
    root.querySelector('.assistant-config')?.addEventListener('toggle',event=>{ this.configOpen=event.currentTarget.open; });
    root.querySelector('#ai-context')?.addEventListener('toggle',event=>{ this.contextOpen=event.currentTarget.open; });
    root.querySelector('#assistant-checks')?.addEventListener('toggle',event=>{ this.checksOpen=event.currentTarget.open; });
    const input=root.querySelector('#voice-input');
    if (!input) return;
    input.addEventListener('pointerdown',event=>{
      input.setPointerCapture(event.pointerId);
      void this.micStart();
    });
    input.addEventListener('pointerup',()=>this.micStop());
    input.addEventListener('pointercancel',()=>this.micStop());
    input.addEventListener('keydown',event=>{if([' ','Enter'].includes(event.key)&&!event.repeat){event.preventDefault();void this.micStart();}});
    input.addEventListener('keyup',event=>{if([' ','Enter'].includes(event.key)){event.preventDefault();this.micStop();}});
    const messages=root.querySelector('.messages');
    if(messages&&!this.query) messages.scrollTop=messages.scrollHeight;
  }

  input(target) {
    if(target.id==='ai-prompt') this.prompt=target.value;
    if(target.id==='ai-model') {
      this.params.models[this.params.provider]=target.value;
      store.write('models',this.params);
    }
    if(target.id==='chat-search') {
      this.query=target.value;
      this.refresh();
      const next=this.root.querySelector('#chat-search');
      next?.focus();
      next?.setSelectionRange(this.query.length,this.query.length);
    }
  }

  change(target) {
    if(target.id==='ai-provider') {
      this.params.provider=target.value;
      store.write('models',this.params);
    } else if(target.id==='ai-conversation'&&!this.job) this.switchConversation(target.value);
    else if(target.id==='ai-length') {this.params.length=target.value;store.write('models',this.params);}
    else if(target.id==='ai-compare') this.compare=target.value;
    else if(target.id==='include-history') this.choices.history=target.checked;
    else if(target.id==='context-note' && target.value) this.choices.notes.add(target.value);
    else if(target.dataset.contextFact) {
      if(target.checked) this.choices.facts.add(target.dataset.contextFact);
      else this.choices.facts.delete(target.dataset.contextFact);
    } else return;
    this.refresh();
  }

  async submit(form) {
    if(form.dataset.form==='assistant-case') {
      if(this.cases.length>=20) throw new Error('Cette conversation contient déjà vingt cas de vérification.');
      this.cases.push(answerCase({...Object.fromEntries(new FormData(form)),id:crypto.randomUUID()}));
      store.write(this.conversationKey+':checks',this.cases);
      this.audit=null;
      this.checksOpen=true;
      this.refresh();
      return;
    }
    if(form.dataset.form==='assistant-audit') {
      const index=Number(new FormData(form).get('answer')),item=this.history[index];
      if(!item||item.role!=='assistant'||!this.cases.length) throw new Error('Choisis une réponse et enregistre au moins un cas.');
      const cases=checkAnswer(item.text,this.cases),checks=cases.flatMap(row=>row.checks);
      this.audit={index,cases,total:checks.length,passed:checks.filter(row=>row.passed).length};
      this.checksOpen=true;
      this.refresh();
      return;
    }
    if (form.dataset.form==='fact') {
      const text=String(new FormData(form).get('fact')).trim();
      if(!text) return;
      const index=this.facts.findIndex(fact=>fact.id===form.dataset.id);
      if(index===-1) this.facts.push({id:crypto.randomUUID(),text}); else this.facts[index].text=text;
      store.write('facts',this.facts);
      this.refresh();
      return;
    }
    if (!this.prompt.trim() || this.job) return;
    const {provider,models,length='auto'}=this.params;
    if(!this.bridge.send) throw new Error('Fournisseurs disponibles dans l’application Windows.');
    const chosen=this.compare&&this.compare!==provider?[provider,this.compare]:[provider];
    for(const id of chosen) {
      if(!Object.hasOwn(names,id)) throw new Error('Choisissez un fournisseur.');
      if(id!=='ollama'&&!this.settings().tokens.includes(id)) throw new Error('Ajoutez la clé de '+names[id]+' dans les réglages.');
      if(!models[id]?.trim()) throw new Error('Indiquez le modèle à utiliser pour '+names[id]+'.');
    }
    const picked=this.contextNotes().filter(note=>this.choices.notes.has(note.path));
    const facts=this.facts.filter(fact=>this.choices.facts.has(fact.id));
    const context=[...picked.map(note=>'NOTE '+note.path+'\n'+note.text),...facts.map(fact=>'FAIT\n'+fact.text),...this.attachments.map(file=>'PIÈCE JOINTE '+file.name+'\n'+file.text)];
    const prompt=this.prompt.trim();
    const content=prompt+(context.length?'\n\nContexte sélectionné par l’utilisateur\n\n'+context.join('\n\n'):'');
    const messages=[...(this.choices.history?this.history.slice(-20)
      .map(item=>({role:item.role,content:item.text})):[]),{role:'user',content}];
    if(messages.reduce((n,item)=>n+item.content.length,0)>240_000) throw new Error('Le contexte dépasse 240 000 caractères.');
    const key=this.conversationKey,history=this.history;
    const used={length,project:this.projects().find(row=>row.path===this.project)?.title||'',historyCount:messages.length-1,
      notes:picked.map(row=>row.path),files:this.attachments.map(file=>file.name),factCount:facts.length};
    const requests=chosen.map(id=>({id,model:models[id].trim()}));
    this.jobScope=key;
    this.cancelRequested=false;
    this.latest='';
    this.prompt='';
    this.attachments=[];
    history.push({role:'user',text:prompt,date:Date.now()});
    try {
      this.persistHistory(key,history);
      const failures=[];
      for(const {id,model} of requests) {
        if(this.cancelRequested) break;
        this.job=crypto.randomUUID();
        this.jobProvider=id;
        this.latest='';
        this.voice='réflexion';
        this.refresh();
        let interrupted=false;
        try {
          const result=await this.bridge.send(this.job,id,model,messages,tokenLimit[length]);
          interrupted=result.cancelled;
          if(interrupted) this.cancelRequested=true;
        } catch(error) {
          interrupted=true;
          failures.push(names[id]+' · '+error.message);
        }
        if(this.latest) {
          history.push({role:'assistant',text:this.latest,provider:names[id]+(interrupted?' · réponse interrompue':''),
            date:Date.now(),provenance:{...used,model}});
          this.persistHistory(key,history);
        }
      }
      this.voice=failures.length?'erreur':'repos';
      if(this.cancelRequested) this.toast('Réponse interrompue.');
      if(failures.length) throw new Error(failures.join(' / '));
    } finally {
      this.job=null;
      this.latest='';
      this.refresh();
    }
  }

  persistHistory(key=this.conversationKey,history=this.history) {
    if(history.length>400) history.splice(0,history.length-400);
    while(history.length>1&&JSON.stringify(history).length>2_200_000) history.shift();
    store.write(key,history);
  }

  async action(action,value,showSettings) {
    if(action==='settings') { await showSettings(); return; }
    if(action==='attachment') {
      const file=await this.bridge.attachment?.();
      if(file) { this.attachments.push(file);this.refresh(); }
    }
    if(action==='remove-note') {this.choices.notes.delete(value);this.refresh();}
    if(action==='remove-file') {this.attachments.splice(+value,1);this.refresh();}
    if(action==='remove-case') {
      this.cases=this.cases.filter(row=>row.id!==value);
      store.write(this.conversationKey+':checks',this.cases);
      this.audit=null;
      this.refresh();
    }
    if(action==='delete-fact') {
      this.facts=this.facts.filter(fact=>fact.id!==value);this.choices.facts.delete(value);
      store.write('facts',this.facts);this.refresh();
    }
    if(action==='cancel') {this.cancelRequested=true;await this.bridge.cancel?.(this.job);}
    if(action==='connector') {
      this.connectorResults[value]=await this.bridge.connector(value);
      this.refresh();
      if(!this.connectorResults[value].length) this.toast('Aucun résultat pour ce connecteur.');
    }
    if(action==='test') {
      if(!this.bridge.test) throw new Error('Test de connexion disponible dans l’application Windows.');
      const models=await this.bridge.test(this.params.provider);
      const list=this.root.querySelector('#ai-models');
      if(list) list.innerHTML=models.map(model=>'<option value="'+e(model)+'"></option>').join('');
      this.toast('Connexion établie · '+models.length+' modèle(s) trouvé(s).');
    }
    if(action==='export') {
      const content='# Conversation Asterelle\n\n'+this.history.map(item=>'## '+(item.role==='user'?'Vous':item.provider||'Assistant')+
        '\n\n'+item.text+(item.provenance?'\n\nOrigine · '+provenanceText(item.provenance):'')).join('\n\n');
      if(await this.bridge.exportFile('md','Conversation Asterelle.md',new TextEncoder().encode(content))) this.toast('Conversation exportée.');
    }
    if(action==='read') {
      const last=this.history.findLast(item=>item.role==='assistant');
      if(!last) throw new Error('Aucune réponse à lire.');
      const voice=window.speechSynthesis?.getVoices().find(voice=>voice.localService && voice.lang.startsWith('fr'));
      if(!voice) throw new Error('Aucune voix française locale détectée. Installez une voix française dans Windows.');
      const speech=new SpeechSynthesisUtterance(last.text);
      speech.voice=voice;
      speech.onstart=()=>this.setVoice('parole');
      speech.onend=()=>this.setVoice('repos');
      speech.onerror=()=>this.setVoice('erreur');
      this.speech=speech;
      window.speechSynthesis.speak(speech);
    }
    if(action==='stop-voice') { this.micStop(false);window.speechSynthesis?.cancel();this.setVoice('repos'); }
  }

  setVoice(state) {
    this.voice=state;
    const orb=this.root.querySelector('.orb');
    const label=this.root.querySelector('#voice-state');
    if(orb) orb.dataset.state=state;
    if(label) label.textContent=state;
  }

  async micStart() {
    if(this.holding||this.transcribing) return;
    this.holding=true;
    if(this.settings().voiceNative) {await this.windowsMicStart();return;}
    const Recognition=window.SpeechRecognition||window.webkitSpeechRecognition;
    try {
      if(!Recognition?.available || await Recognition.available({langs:['fr-FR'],processLocally:true})!=='available') throw new Error('Le moteur de transcription française locale est indisponible sur cet appareil.');
      if(!this.holding) return;
      const recognizer=new Recognition();
      recognizer.lang='fr-FR';
      recognizer.processLocally=true;
      recognizer.onstart=()=>this.setVoice('écoute');
      recognizer.onend=()=>{this.holding=false;this.recognizer=null;if(this.voice!=='erreur') this.setVoice('repos');};
      recognizer.onerror=()=>{this.setVoice('erreur');this.toast('La transcription locale a échoué. Vérifiez le microphone.');};
      recognizer.onresult=event=>{
        this.addTranscript(event.results[0][0].transcript);
      };
      this.recognizer=recognizer;
      recognizer.start();
    } catch(error) {
      this.holding=false;
      this.setVoice('erreur');
      this.toast(error.message);
    }
  }

  addTranscript(text) {
    this.prompt+=(this.prompt?' ':'')+text;
    const field=this.root.querySelector('#ai-prompt');
    if(field) field.value=this.prompt;
  }

  async windowsMicStart() {
    try {
      const stream=await navigator.mediaDevices.getUserMedia({audio:{channelCount:1},video:false});
      if(!this.holding) {stream.getTracks().forEach(track=>track.stop());return;}
      const context=new AudioContext({sampleRate:16_000});
      this.recording={stream,context,blocks:[],length:0};
      await context.audioWorklet.addModule(workletPath);
      if(!this.holding || !this.recording) return;
      const source=context.createMediaStreamSource(stream);
      const processor=new AudioWorkletNode(context,'asterelle-capture');
      const mute=context.createGain();
      mute.gain.value=0;
      source.connect(processor).connect(mute).connect(context.destination);
      processor.port.onmessage=({data})=>{
        if(!this.recording || this.recording.context!==context) return;
        this.recording.blocks.push(data);
        this.recording.length+=data.length;
        if(this.recording.length>=context.sampleRate*20) this.micStop();
      };
      this.recording.processor=processor;
      await context.resume();
      if(this.holding) this.setVoice('écoute');
    } catch (error) {
      if(!this.holding) return;
      this.micStop(false);
      this.setVoice('erreur');
      this.toast('Impossible d’activer le micro local. Vérifiez son accès dans Windows.');
    }
  }

  async finishRecording(recording) {
    const {stream,context,blocks,processor}=recording;
    stream.getTracks().forEach(track=>track.stop());
    processor?.disconnect();
    await context.close().catch(()=>{});
    if(!blocks.length || recording.cancelled) {this.setVoice('repos');return;}
    this.transcribing=true;
    this.setVoice('réflexion');
    try {
      this.addTranscript(await this.bridge.transcribe(wavPCM(blocks,context.sampleRate)));
      this.setVoice('repos');
    } catch(error) {
      this.setVoice('erreur'); this.toast(error.message);
    } finally {this.transcribing=false;}
  }

  micStop(send=true) {
    this.holding=false;
    if(this.recording) {
      const recording=this.recording;
      this.recording=null;
      recording.cancelled=!send;
      void this.finishRecording(recording);
    }
    try { this.recognizer?.stop(); } catch { /* arrêt déjà demandé */ }
  }
}

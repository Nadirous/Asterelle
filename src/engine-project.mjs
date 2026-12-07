import { zipSync } from 'three/addons/libs/fflate.module.js';
import { exportEngineScene } from './game-scene-view.mjs';
import { escapeHtml as e } from './model.mjs';
import unityLevel from './engines/unity/AsterelleLevel.cs?raw';
import unityWalk from './engines/unity/AsterelleWalk.cs?raw';
import unityImport from './engines/unity/AsterelleImport.cs?raw';
import unrealBuild from './engines/unreal/AsterelleGame.Build.cs?raw';
import unrealGame from './engines/unreal/AsterelleGame.Target.cs?raw';
import unrealEditor from './engines/unreal/AsterelleGameEditor.Target.cs?raw';
import unrealHeader from './engines/unreal/AsterelleGameMode.h?raw';
import unrealCode from './engines/unreal/AsterelleGameMode.cpp?raw';
import unrealImport from './engines/unreal/import_asterelle.py?raw';

const encoder=new TextEncoder();
const encode=value=>typeof value==='string'?encoder.encode(value):value;
const json=value=>JSON.stringify(value,null,2)+'\n';
const names={unity:'Unity',unreal:'Unreal Engine'};
const prettyMode={level:'Niveaux 2D',scene:'Scène 3D'};
const engineVersion={unity:'Unity 6 LTS',unreal:'Unreal Engine 5.6'};
const fileName=(title,engine)=>title.normalize('NFKD').replace(/\p{M}/gu,'').replace(/[^a-zA-Z0-9]+/g,'-').replace(/^-+|-+$/g,'').slice(0,68)+
  '-'+(engine==='unity'?'Unity':'Unreal');

function projectData(title,levels,scene) {
  const light=scene?.lights.find(entry=>entry.id===scene.light);
  return {title,scene:scene?{...scene.player,...light}:null,levels:levels.map(({title,level})=>{
    const spawn=level.layers.objects.indexOf('spawn');
    return {title,id:level.id,width:level.width,height:level.height,spawn:Math.max(0,spawn),...level.layers,timer:level.timer,
      score:level.score,exits:Object.entries(level.links).map(([cell,link])=>({cell:Number(cell),...link})),switches:level.logic?.switches||[]};
  })};
}

function help(title,engine,data) {
  const start=engine==='unity'?
    ['1. Installe Unity 6 LTS dans Unity Hub.',
      '2. Dans Unity Hub, clique sur Ajouter puis Ajouter un projet depuis le disque. Choisis le dossier contenant Assets et ProjectSettings.',
      '3. Attends l’import puis ouvre Assets/Asterelle/Jeu.unity. Si la scène est encore absente, utilise le menu Asterelle, puis Préparer la scène.',
      '4. Clique sur Play. Pour créer un jeu autonome, choisis File puis Build Profiles.']:
    ['1. Installe Unreal Engine 5.6 et les outils de compilation C++ pour Unreal Engine.',
      '2. Ouvre AsterelleGame.uproject, puis clique sur Oui pour compiler le module si Unreal le demande.',
      '3. Attends l’import. La carte Jeu apparaît dans Content/Asterelle et s’ouvre automatiquement au premier import.',
      '4. Clique sur Play. Pour une version autonome, utilise Platforms puis Package Project.'];
  const controls=data.scene?['Scène 3D : entre dans le jeu pour parcourir le décor à la souris et au clavier.']:
    ['Niveaux 2D : utilise les flèches, E pour agir sur un interrupteur, Retour arrière pour retrouver un repère et R pour recommencer.',
      'Les règles avancées, les sprites personnalisés, les plateformes et les effets d’Asterelle restent dans le fichier Source Asterelle.json, à adapter dans le moteur.'];
  return [title,'Projet pour '+names[engine],'',...start,'',...controls].join('\r\n')+'\r\n';
}

function unityFiles(project,model) {
  const modules=['physics','imgui','audio','uielements','jsonserialize'];
  const dependencies=Object.fromEntries(modules.map(module=>['com.unity.modules.'+module,'1.0.0']));
  if(model) dependencies['com.unity.cloud.gltfast']='6.10.3';
  return {
    'ProjectSettings/ProjectVersion.txt':'m_EditorVersion: 6000.0.23f1\n',
    'Packages/manifest.json':json({dependencies}),
    'Assets/Asterelle/Projet.json':json(project),
    'Assets/Asterelle/AsterelleLevel.cs':unityLevel,
    'Assets/Asterelle/AsterelleWalk.cs':unityWalk,
    'Assets/Editor/AsterelleImport.cs':unityImport,
    ...(model?{'Assets/Asterelle/Decor.glb':model}:{}),
  };
}

function unrealFiles(project,model) {
  return {
    'AsterelleGame.uproject':json({FileVersion:3,EngineAssociation:'5.6',Category:'Jeu',Description:project.title,
      Modules:[{Name:'AsterelleGame',Type:'Runtime',LoadingPhase:'Default'}],
      Plugins:[{Name:'PythonScriptPlugin',Enabled:true},{Name:'EditorScriptingUtilities',Enabled:true},
        ...(model?[{Name:'Interchange',Enabled:true}]:[])]}),
    'Config/DefaultEngine.ini':'[/Script/EngineSettings.GameMapsSettings]\nEditorStartupMap=/Game/Asterelle/Jeu\nGameDefaultMap=/Game/Asterelle/Jeu\nGlobalDefaultGameMode=/Script/AsterelleGame.AsterelleGameMode\n'+
      '\n[/Script/UnrealEd.ProjectPackagingSettings]\n+DirectoriesToAlwaysStageAsUFS=(Path="AsterelleData")\n',
    'Source/AsterelleGame.Target.cs':unrealGame,
    'Source/AsterelleGameEditor.Target.cs':unrealEditor,
    'Source/AsterelleGame/AsterelleGame.Build.cs':unrealBuild,
    'Source/AsterelleGame/AsterelleGameMode.h':unrealHeader,
    'Source/AsterelleGame/AsterelleGameMode.cpp':unrealCode,
    'Content/Python/init_unreal.py':unrealImport,
    'Content/AsterelleData/Projet.json':json(project),
    ...(model?{'Content/AsterelleData/Decor.glb':model}:{}),
  };
}

export async function makeEngineProject(engine,title,levels,scene) {
  if(!Object.hasOwn(names,engine)) throw new Error('Choisis Unity ou Unreal Engine.');
  if(!levels.length&&!scene) throw new Error('Ajoute un niveau ou une scène à exporter.');
  const model=scene?await exportEngineScene(scene,{bakeTransforms:engine==='unreal'}):null;
  const data=projectData(title,levels,scene),files=engine==='unity'?unityFiles(data,model):unrealFiles(data,model);
  files['Lisez-moi.txt']='\ufeff'+help(title,engine,data);
  files['Source Asterelle.json']=json({title,levels,scene});
  return {name:fileName(title,engine),files:Object.fromEntries(Object.entries(files).map(([name,value])=>[name,encode(value)]))};
}

export class EngineProjectStudio {
  constructor({modal,show,bridge,get,notify}) {Object.assign(this,{modal,show,bridge,get,notify});}

  open(project) {
    const record=this.get(project);
    const hasLevels=record.levels.length>0,hasScene=!!record.scene;
    if(!hasLevels&&!hasScene) {
      this.show('engine-project','Ouvrir dans un moteur de jeu','<p>Crée un niveau dans l’Atelier 2D ou ajoute un décor dans Scène 3D pour préparer un projet.</p>',false);
      return;
    }
    this.show('engine-project','Ouvrir dans un moteur de jeu','<form data-engine-project class="section-stack"><p>Choisis le moteur et le contenu du projet '+e(project.title)+'.</p>'+
      '<fieldset class="engine-choices"><legend>Moteur du jeu</legend>'+Object.entries(names).map(([key,title],index)=>
        '<label><input type="radio" name="engine" value="'+key+'"'+(index===0?' checked':'')+'> <strong>'+e(title)+'</strong><small>'+e(engineVersion[key])+'</small></label>').join('')+'</fieldset>'+
      '<label class="field">Contenu<select name="content" aria-label="Contenu">'+
      (hasLevels?'<option value="level">'+prettyMode.level+' · '+record.levels.length+'</option>':'')+(hasScene?'<option value="scene">'+prettyMode.scene+'</option>':'')+'</select></label>'+
      '<p class="small-copy" data-engine-info></p><p class="small-copy" role="status"></p><div class="dialog-actions">'+
      '<button class="button '+(this.bridge.openEngineProject?'':'primary')+'" type="submit" value="zip">Télécharger le projet ZIP</button>'+
      (this.bridge.openEngineProject?'<button class="button primary" type="submit" value="open">Créer et ouvrir le projet</button>':'')+'</div></form>');
    const form=this.modal.querySelector('[data-engine-project]');
    const update=()=>{
      const engine=form.elements.engine.value;
      form.querySelector('[data-engine-info]').textContent=(engine==='unity'?'Ouvre le dossier exporté dans Unity Hub.':'Ouvre AsterelleGame.uproject avec Unreal Engine et le compilateur C++ installé.')+
        (form.elements.content.value==='level'?' Les déplacements, les obstacles, les interrupteurs, les cristaux et les sorties sont prêts à reprendre.':' Le décor, le point de départ et l’éclairage sont repris pour explorer la scène.');
    };
    form.addEventListener('change',update);update();
    form.addEventListener('submit',async event=>{
      event.preventDefault();
      if(this.busy) return;
      const {engine,content}=Object.fromEntries(new FormData(form)),target=event.submitter.value;
      const buttons=[...form.querySelectorAll('button[type=submit]')],status=form.querySelector('[role=status]');
      this.busy=true;buttons.forEach(button=>button.disabled=true);
      status.textContent='Préparation du projet '+names[engine]+'…';
      try {
        const source=this.get(project);
        const pack=await makeEngineProject(engine,project.title,content==='level'?source.levels:[],content==='scene'?source.scene:null);
        if(!form.isConnected) return;
        if(target==='open') {
          const result=await this.bridge.openEngineProject(record.vault,project.path,engine,pack.name,pack.files);
          status.textContent=result?(result.opened?'Projet créé. Le moteur s’ouvre.':'Projet créé dans '+result.path+'. Ajoute-le depuis le moteur.'):'Choix du dossier annulé.';
        } else {
          const archive=zipSync(Object.fromEntries(Object.entries(pack.files).map(([file,bytes])=>[pack.name+'/'+file,bytes])),{level:5});
          const saved=await this.bridge.exportFile('zip',pack.name+'.zip',archive);
          status.textContent=saved?'Le ZIP du projet est prêt.':'Export annulé.';
        }
      } catch(error) {if(form.isConnected) status.textContent=error.message;}
      finally {this.busy=false;buttons.forEach(button=>button.disabled=false);}
    });
  }
}

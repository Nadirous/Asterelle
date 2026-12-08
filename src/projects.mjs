import { icon } from './icons.mjs';
import { dayKey, escapeHtml, fromDay, titleOf } from './model.mjs';
import { tasksIn } from './productivity.mjs';
import { levelNote } from './levels.mjs';
import { studyPath } from './study.mjs';
import { drawingNote } from './drawing.mjs';
import { taskSuffix } from './tasks.mjs';

const e=escapeHtml;
export const projectStyle={
  game:['play','violet'],roblox:['play','violet'],study:['book','mint'],art:['panel','coral'],business:['target','peach'],
  planning:['calendar','ice'],video:['play','coral'],blank:['file','violet'],
};
const gameTools=[
  ['Concevoir',[['design','Conception du jeu','target'],['story','Récit du jeu','book'],['progression','Progression du jeu','target']]],
  ['Construire',[['assets','Ressources du jeu','box'],['screens','Interfaces du jeu','panel']]],
  ['Tester et partager',[['tests','Essais du jeu','check'],['guide','Guide du jeu','book'],['versions','Versions du projet','clock'],['release','Sortie du jeu','box']]],
];

export const projectTemplates = Object.freeze({
  game: {
    name: 'Jeu', path: 'Jeux',
    body: '## Idée du jeu\n\n## Ce que fait le joueur\n\n## Première version jouable\n\n- [ ] Décrire une mécanique\n- [ ] Préparer un prototype\n- [ ] Faire un premier test\n\n## Visuels et sons',
  },
  roblox: {
    name: 'Jeu Roblox', path: 'Jeux Roblox',
    body: '## Idée du jeu\n\n## Ce que fait le joueur\n\n## Place de test\n\n- [ ] Choisir une place dans Roblox Studio\n- [ ] Préparer un premier module\n- [ ] Tester le parcours du joueur\n\n## Résultats à revoir',
  },
  study: {
    name: 'Révisions', path: 'Révisions',
    body: '## Objectif de révision\n\n## Notions à comprendre\n\n## Questions pour me tester\n\n## Exercices\n\n- [ ] Relire le cours\n- [ ] Répondre aux questions sans aide\n- [ ] Reprendre les erreurs',
  },
  art: {
    name: 'Dessin', path: 'Dessin',
    body: '## Sujet et intention\n\n## Références\n\n## Cadrage et couleurs\n\n- [ ] Faire quelques croquis\n- [ ] Choisir une composition\n- [ ] Préparer le dessin final',
  },
  business: {
    name: 'Business', path: 'Business',
    body: '## Le besoin\n\n## À qui s’adresse le projet\n\n## Ce que je propose\n\n## Budget et hypothèses\n\n- [ ] Vérifier le besoin\n- [ ] Estimer les coûts\n- [ ] Choisir la prochaine action',
  },
  planning: {
    name: 'Organisation', path: 'Organisation',
    body: '## Résultat attendu\n\n## Dates à retenir\n\n## À faire\n\n- [ ] Fixer les priorités\n- [ ] Estimer le temps nécessaire\n- [ ] Décider du prochain point',
  },
  video: {
    name: 'Montage vidéo', path: 'Montage vidéo',
    body: '## Idée de la vidéo\n\n## Plans à tourner\n\n## Points à revoir\n\n- [ ] Préparer les plans\n- [ ] Poser des repères de montage\n- [ ] Exporter les chapitres',
  },
  blank: {name: 'Libre', path: 'Libre', body: '## Objectif\n\n## À faire'},
});

const templatesByFolder=new Map(Object.entries(projectTemplates).map(([id,template])=>[template.path,{id,...template}]));

export function projectFromPath(path='') {
  const [root,type,title,file,...nested]=path.split('/');
  const template=templatesByFolder.get(type);
  if(root!=='Projets' || !template || !title || file!==title+'.md' || nested.length) return null;
  return {path,title,label:template.name,type:template.id,folder:'Projets/'+type+'/'+title};
}

export function projectContaining(path) {
  const [root,type,title,file]=path.split('/');
  return title && file ? projectFromPath([root,type,title,title+'.md'].join('/')) : null;
}

export function addProjectTask(text,title,due,meta) {
  const newline=text.includes('\r\n')?'\r\n':'\n';
  const prefix=text.match(/^(?:---[ \t]*\r?\n(?:[^\r\n]*\r?\n)*?---[ \t]*\r?\n)?(?:#[ \t]+[^\r\n]+(?:\r?\n|$))?(?:[ \t]*\r?\n)*/)[0];
  const rest=text.slice(prefix.length);
  const separator=prefix && !prefix.endsWith(newline+newline) ? (prefix.endsWith(newline)?newline:newline+newline) : '';
  return prefix+separator+'- [ ] '+title+(due?' @'+due:'')+taskSuffix(meta)+newline+
    (/^[-*+] +\[[ xX]\] /.test(rest)?'':newline)+rest;
}

const projectEntrances={
  game:['project-levels','Atelier 2D','panel'],
  roblox:['project-roblox','Atelier Roblox Studio','play'],
  study:['project-study','Cartes de révision','book'],
  art:['project-drawing','Atelier de dessin','panel'],
  business:['project-business','Tester mon idée','book'],
  planning:['project-portfolio','Portefeuille de projets','target'],
  video:['project-montage','Ouvrir le montage','play'],
};

export function projectPage(project,notes,drafts,{focus=false,index=0,brief=false,excluded=new Set(),recent=[]}={}) {
  const back='<button class="text-button project-back" data-view="home">'+icon('chevron')+' Mon atelier</button>';
  if(!project || !notes.some(note=>note.path===project.path)) {
    return '<div class="project-page">'+back+'<h1>Projet indisponible</h1><p>Le fichier principal est introuvable dans ce coffre.</p></div>';
  }

  const related=notes.filter(note=>note.path.startsWith(project.folder+'/'));
  const tasks=tasksIn(related.map(note=>({...note,text:drafts.get(note.path)?.text??note.text})));
  const finished=tasks.filter(task=>task.done);
  const pending=tasks.filter(task=>!task.done).sort((a,b)=>(a.due||'9999-99-99').localeCompare(b.due||'9999-99-99'));
  const active=Math.min(Math.max(0,index),Math.max(0,pending.length-1));
  const visible=focus?pending.slice(active,active+1):pending;
  const today=dayKey();
  const dateFormat=new Intl.DateTimeFormat('fr-FR',{day:'numeric',month:'short',year:'numeric'});

  function taskRow(task) {
    const date=task.due && fromDay(task.due);
    const validDate=date && !Number.isNaN(date.getTime()) && dayKey(date)===task.due;
    const label=validDate?task.title.replace(/(?:📅 |@)\d{4}-\d{2}-\d{2}(?!\d)/,'').trim():task.title;
    const overdue=validDate && task.due<today && !task.done;
    return '<li class="project-task"><button type="button" class="tick '+(task.done?'done':'')+'"'+
      ' data-task="'+task.index+'" data-task-path="'+e(task.note.path)+'" aria-pressed="'+task.done+'" aria-label="'+
      e((task.done?'Remettre à faire : ':'Terminer : ')+label)+'">'+(task.done?'✓':'')+'</button>'+
      '<span><strong>'+e(label)+'</strong>'+(validDate?'<time datetime="'+task.due+'"'+(overdue?' class="overdue"':'')+'>'+
      (overdue?'En retard · ':'')+e(dateFormat.format(date))+'</time>':'')+'</span>'+
      (task.note.path===project.path?'':'<button type="button" class="text-button" data-note="'+e(task.note.path)+'">'+e(titleOf(task.note.path))+'</button>')+'</li>';
  }

  const notesList=related.filter(note=>note.path!==project.path && !excluded.has(note.path) && (project.type!=='game'||!levelNote(project,note))
    && (project.type!=='study'||note.path!==studyPath(project)) && (project.type!=='art'||!drawingNote(project,note)))
    .sort((a,b)=>b.modified-a.modified || a.path.localeCompare(b.path,'fr'));
  const lastNote=recent.find(path=>notesList.some(note=>note.path===path));
  const entrance=projectEntrances[project.type];
  const next=pending[0];
  const [symbol,tone]=projectStyle[project.type];
  return '<div class="project-page" data-tone="'+tone+'">'+back+
    '<header class="project-heading"><span class="project-emblem">'+icon(symbol)+'</span><div><p>'+e(project.label)+'</p><h1>'+e(project.title)+'</h1></div></header>'+
    '<section class="project-resume" aria-label="Reprendre le projet"><div><h2>Reprendre le projet</h2>'+
    (next?'<p>À faire ensuite <strong>'+e(next.label)+'</strong></p>':'<p>'+(tasks.length?'Toutes les tâches sont terminées.':'Choisis la première action à faire.')+'</p>')+'</div>'+
    '<div class="field-line">'+(lastNote?'<button type="button" class="button primary" data-note="'+e(lastNote)+'">'+icon('file')+' Reprendre '+e(titleOf(lastNote))+'</button>':'')+
    (entrance?'<button class="button'+(lastNote?'':' primary')+'" data-action="'+entrance[0]+'">'+icon(entrance[2])+' '+entrance[1]+'</button>':'')+
    (!entrance&&!lastNote?'<button class="button primary" data-note="'+e(project.path)+'">'+icon('book')+' Ouvrir la fiche du projet</button>':'')+
    '<button class="button" data-action="project-files">'+icon('folder')+' Fichiers</button>'+
    '<button class="button" data-action="project-mission">'+icon('agents')+' Préparer une mission</button></div></section>'+
    '<details class="project-more-tools"><summary>Autres outils du projet</summary><nav class="project-actions" aria-label="Outils du projet">'+
    (project.type==='game'?'<button class="button" data-action="project-engine">'+icon('play')+' Ouvrir dans un moteur de jeu</button>':'')+
    (['game','roblox'].includes(project.type)?'<button class="button" data-action="project-scene3d">'+icon('box')+' Ouvrir la scène 3D</button>':'')+
    (project.type==='study'?'<button class="button" data-action="project-homework">'+icon('file')+' Suivre les devoirs</button>':'')+
    (project.type==='art'?'<button class="button" data-action="project-layout">'+icon('file')+' Mise en page</button>':'')+
    (project.type==='business'?'<button class="button" data-action="project-stock">'+icon('box')+' Gérer les stocks</button>':'')+
    '<button class="button" data-action="project-budget">'+icon('file')+' Ouvrir le budget</button>'+
    '<button class="button" data-action="project-forecast">'+icon('target')+' Prévoir le projet</button>'+
    '<button class="button" data-action="project-taskboard">'+icon('check')+' Tableau des tâches</button>'+
    '<button class="button" data-action="project-agenda">'+icon('calendar')+' Voir dans l’agenda</button>'+
    '<button class="button" data-action="project-assistant">'+icon('sparkles')+' Conversation du projet</button>'+
    '<button class="button" data-action="project-team">'+icon('agents')+' Travail d’équipe</button>'+
    '<button class="button" data-action="project-share">'+icon('link')+' Inviter dans ce projet</button>'+
    '</nav>'+
    (['game','roblox'].includes(project.type)?'<nav class="project-game-tools" aria-label="Outils du jeu">'+gameTools.map(([title,rows])=>
      '<section class="project-game-group"><h2>'+e(title)+'</h2>'+rows.map(([id,label,symbol])=>
        '<button class="text-button project-game-tool" data-action="project-'+id+'">'+icon(symbol)+'<span>'+e(label)+'</span>'+icon('chevron')+'</button>').join('')+'</section>').join('')+'</nav>':'')+'</details>'+
    '<div class="project-columns'+(focus?' project-focus':'')+'"><section class="project-card" aria-labelledby="project-tasks-title"><div class="project-card-head">'+
    '<h2 id="project-tasks-title">Tâches</h2><div class="field-line">'+
    '<button class="text-button" data-action="project-focus" aria-pressed="'+focus+'">Une tâche à la fois</button>'+
    '<button class="text-button" data-action="project-detail">'+(brief?'Présentation détaillée':'Présentation courte')+'</button>'+
    (!focus?'<button class="button" data-action="project-directions">Découper une consigne</button>'+
      '<button class="button primary" data-action="project-task">'+icon('plus')+' Ajouter une tâche</button>':'')+'</div></div>'+
    (tasks.length?'<div class="project-progress"><progress aria-label="Tâches terminées" max="'+tasks.length+'" value="'+finished.length+'"></progress>'+
    '<span>'+finished.length+' sur '+tasks.length+' terminée'+(finished.length===1?'':'s')+'</span></div>':'')+
    (visible.length?'<ul class="project-task-list" aria-label="À faire">'+visible.map(taskRow).join('')+'</ul>':
    '<p class="muted project-empty">'+(tasks.length?'Toutes les tâches sont terminées.':'Ajoute la première action à faire.')+'</p>')+
    (focus&&pending.length>1?'<div class="project-focus-controls field-line">'+
      '<button class="button" data-action="project-focus-step" data-value="'+(active-1)+'" '+(active===0?'disabled':'')+'>Tâche précédente</button>'+
      '<span role="status">'+(active+1)+' sur '+pending.length+' à faire</span>'+
      '<button class="button" data-action="project-focus-step" data-value="'+(active+1)+'" '+(active+1===pending.length?'disabled':'')+'>Tâche suivante</button></div>':'')+
    (!focus&&!brief&&finished.length?'<details id="project-finished"><summary>Terminées ('+finished.length+')</summary><ul class="project-task-list">'+finished.map(taskRow).join('')+'</ul></details>':'')+
    '</section>'+(focus?'':'<section class="project-card" aria-labelledby="project-files-title"><div class="project-card-head"><h2 id="project-files-title">Notes du projet</h2>'+
    '<button class="button" data-action="project-note">'+icon('plus')+' Ajouter une note</button></div>'+
    '<button class="workshop-row project-note" data-note="'+e(project.path)+'">'+icon('book')+'<span><strong>Fiche du projet</strong><small>Objectif, idées et points à tester</small></span>'+icon('arrow')+'</button>'+
    (brief?'':notesList.map(note=>'<button class="workshop-row project-note" data-note="'+e(note.path)+'">'+icon('file')+'<span><strong>'+e(titleOf(note.path))+'</strong></span>'+icon('arrow')+'</button>').join(''))+
    '</section>')+'</div></div>';
}

import { escapeHtml as e } from './model.mjs';
import { icon } from './icons.mjs';

// Change this identifier when a release ships a new first-launch guide.
const edition='0.7.2';
const seenKey='update-guide-seen';
const steps=[
  {icon:'home',title:'Retrouve ton atelier',copy:'Sur l’accueil, reprends le dernier projet ou crée ta première note. Le menu du coffre te permet d’ouvrir un dossier existant et de retrouver tes fichiers.',tip:'Tu peux essayer la démo avant de choisir ton propre dossier.',action:'vault-menu',label:'Choisir mon dossier'},
  {icon:'play',title:'Crée un jeu ou une expérience Roblox',copy:'Choisis Jeu Roblox pour ouvrir l’atelier Studio. Relie une place de test, prépare ton module puis lance un scénario dans Studio.',tip:'Pour Unity ou Unreal, ouvre Autres outils du projet depuis une fiche de jeu.',action:'new-project',label:'Créer un projet'},
  {icon:'orbit',title:'Relie tes notes dans la galaxie',copy:'Dans une note, clique sur Lier une note et choisis celle qui complète ton idée. Voir dans l’Atlas te mène à son étoile.',tip:'Dans la galaxie, sélectionne l’étoile et ouvre sa note pour poursuivre la lecture.',action:'note-index',label:'Aller aux notes'},
  {icon:'agents',title:'Prépare et suis une mission',copy:'Dans le Coworking, connecte ton propre compte Claude Code, choisis un projet et écris l’objectif de la mission. Tu peux suivre son activité, répondre aux demandes et lire les résultats.',tip:'Vérifie le dossier et les limites de la mission avant de la lancer.',action:'claude-mission',label:'Préparer une mission'},
  {icon:'settings',title:'Protège ton travail',copy:'Tes notes sont des fichiers Markdown dans le dossier du coffre. Tu peux retrouver un brouillon depuis Réglages, puis Récupérer le travail en cours. Les sauvegardes chiffrées sont disponibles dans l’application Windows.',tip:'Les fichiers retirés vont dans la corbeille. Le bouton ? te ramène à ce guide.'},
];

export class UpdateGuide {
  constructor({modal,show,close,storage}) {Object.assign(this,{modal,show,close,storage});}

  firstLaunch() {
    if(this.modal.open||this.storage.read(seenKey,'')===edition) return;
    this.open();
  }

  open() {
    try {this.storage.write(seenKey,edition);} catch { /* Le guide reste disponible depuis l’aide. */ }
    this.page(0);
  }

  page(index) {
    const step=steps[index],last=index===steps.length-1;
    this.show('update-guide','Découvrir la mise à jour','<div class="update-guide" data-update-guide>'+ 
      '<p class="update-guide-progress">Étape '+(index+1)+' sur '+steps.length+'</p>'+ 
      '<progress value="'+(index+1)+'" max="'+steps.length+'" aria-label="Avancement du guide"></progress>'+ 
      '<div class="update-guide-step"><span class="update-guide-symbol" aria-hidden="true">'+icon(step.icon)+'</span>'+ 
      '<div><h3 tabindex="-1">'+e(step.title)+'</h3><p>'+e(step.copy)+'</p><p class="update-guide-tip">'+e(step.tip)+'</p>'+
      (step.action?'<button class="button" type="button" data-tour="start">'+e(step.label)+'</button>':'')+'</div></div>'+
      '<div class="update-guide-actions"><button class="text-button" type="button" data-tour="skip">Passer le guide</button>'+ 
      '<div class="field-line">'+(index?'<button class="button" type="button" data-tour="previous">Précédent</button>':'')+ 
      '<button class="button primary" type="button" data-tour="next">'+(last?'Terminer':'Suivant')+'</button></div></div></div>',false);
    const root=this.modal.querySelector('[data-update-guide]');
    root.querySelector('h3').focus({preventScroll:true});
    root.addEventListener('click',event=>{
      const action=event.target.closest('button')?.dataset.tour;
      if(action==='previous') this.page(index-1);
      if(action==='next'&&!last) this.page(index+1);
      if(action==='skip'||(action==='next'&&last)) this.close();
      if(action==='start') {
        event.stopPropagation();
        this.close();
        this.modal.dispatchEvent(new CustomEvent('guide-action',{detail:step.action}));
      }
    });
  }
}

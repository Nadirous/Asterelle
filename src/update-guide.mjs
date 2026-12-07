import { escapeHtml as e } from './model.mjs';
import { icon } from './icons.mjs';

// Change this identifier when a release ships a new first-launch guide.
const edition='0.7.0';
const seenKey='update-guide-seen';
const steps=[
  {icon:'home',title:'Retrouve ton atelier',copy:'Tes projets apparaissent sur l’accueil. L’espace Notes te permet de retrouver tes documents et le menu du coffre te montre le dossier où ils sont stockés.',tip:'Pour commencer, clique sur Nouveau projet et choisis ce que tu veux faire.'},
  {icon:'orbit',title:'Crée un jeu ou une expérience Roblox',copy:'Dans un projet Jeu, crée ton niveau ou ton décor puis ouvre-le dans Unity ou Unreal Engine. Dans un projet Jeu Roblox, ouvre l’Atelier Roblox Studio pour associer ta place.',tip:'Le bouton Ouvrir dans un moteur de jeu se trouve sur la fiche du projet Jeu.'},
  {icon:'book',title:'Choisis tes outils par projet',copy:'Un projet de révisions rassemble les cartes et les devoirs. Les projets de dessin et de vidéo ouvrent leur propre atelier. Tu peux aussi garder tes PDF dans Documents de référence, depuis Notes.',tip:'Ouvre un projet et regarde les boutons sous son nom pour trouver ses outils.'},
  {icon:'agents',title:'Connecte ta propre IA dans le Coworking',copy:'Pour lancer de vraies missions, ouvre le Coworking, clique sur Configurer Claude Code et connecte ton propre compte. Tu pourras ensuite écrire la consigne et choisir le projet.',tip:'Relis le dossier sélectionné et les limites de la mission avant de l’envoyer.'},
  {icon:'settings',title:'Mets l’atelier à ta façon',copy:'Dans Personnaliser Asterelle, règle les couleurs, la lisibilité et les espaces épinglés. Pour retirer un projet, utilise la corbeille dans Fichiers. Pour retirer une note, utilise sa barre d’outils.',tip:'Retrouve ce guide quand tu veux avec le bouton ? en haut de l’app.'},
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
      '<div><h3 tabindex="-1">'+e(step.title)+'</h3><p>'+e(step.copy)+'</p><p class="update-guide-tip">'+e(step.tip)+'</p></div></div>'+ 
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
    });
  }
}

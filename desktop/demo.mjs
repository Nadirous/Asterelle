const groups = {
  Études: ['Optique','Interférences','Spectrométrie','Trigonométrie','Cartes mémoire','Révisions','Projet photonique','Lecture scientifique','Méthode Feynman','Bibliographie'],
  Alternance: ['Point hebdomadaire','Veille technique','Protocole de test','Retour utilisateur','Carnet de bord','Plan de formation','Architecture','Présentation','Objectifs du mois'],
  Création: ['Atelier lumière','Nuanciers','Studio sonore','Direction artistique','Constellations','Ambiance nocturne','Carnet de croquis','Palette minérale','Poésie visuelle','Prises de vue','Voix et rythme'],
  Montage: ['Montage nocturne','Storyboard','Plans de coupe','Piste sonore','Dérushage','Étalonnage','Transitions','Sous-titrage','Export final'],
  Journal: ['Boussole','Notes du matin','Rituel du soir','Balade nocturne','À relire','Idées au réveil','Semaine lente','Ce qui avance','Prochain pas']
};
const leads = {
  'Atelier lumière': 'Une étude de la lumière diffuse et des ombres colorées. Relier les observations de Spectrométrie aux idées du Montage nocturne.',
  'Optique': 'Expérimenter avec une source ponctuelle et deux surfaces réfléchissantes. Relever les variations de couleur selon la distance.',
  'Montage nocturne': 'Monter une séquence de trente secondes où le rythme laisse le temps de voir les changements de lumière.',
  'Boussole': 'Garder du temps pour les projets longs et consigner une observation utile chaque jour.',
  'Point hebdomadaire': 'Faire le point sur le protocole, les retours du terrain et les prochaines étapes.'
};
export const demoNotes = Object.entries(groups).flatMap(([folder,names], group) => names.map((name,i) => {
  const links = [...new Set([names[(i+1)%names.length], names[(i+3)%names.length], ...(i%3===0 ? [Object.values(groups)[(group+1)%5][i%8]]:[])])];
  const next = i===0 ? '\n## À faire\n\n- [ ] Préparer la prochaine séance\n- [x] Consigner les premières idées\n' : '';
  return { path: folder+'/'+name+'.md', text: '# '+name+'\n\n'+(leads[name]||'Piste de travail pour '+name.toLocaleLowerCase('fr')+'. Reprendre les observations à la prochaine séance et compléter les liens utiles.')+'\n\n## Pistes liées\n\n'+links.map(link=>'- [['+link+']]').join('\n')+'\n'+next, created: Date.UTC(2025,9,3+group*3+i), modified: Date.UTC(2025,9,3+group*3+i), rev: 'demo' };
}));

import test from 'node:test';
import assert from 'node:assert/strict';
import { brokenNoteLinks, indexNotes, noteTags, relatedNotes, searchFolders, searchNotes, searchTags } from '../src/model.mjs';

const note=(path,text,modified='2027-01-08T12:00:00')=>({path,text,modified:new Date(modified).getTime()});
const names=matches=>matches.map(({note})=>note.path);
const samples=[
  note('Phare/Plan.md','---\r\ntags: [optique, "#Érable"] # Précision\r\n---\r\nUn faisceau bleu éclaire la jetée.','2027-01-06T00:00:00'),
  note('Phare/Junon/Essai.md','---\ntags:\n  - "#érable"\n  - optique\n---\nJe vérifie le faisceau\nbleu.','2027-01-07T23:59:59'),
  note('Phare/Ancien.md','Un faisceau bleu. #optique #érable','2027-01-08T00:00:00'),
  note('Phare/Ébauche.md','Un faisceau bleu. #érable'),
  note('Phare/Prisme.md','Un faisceau de lumière bleuâtre. #optique #érable'),
  note('Phare voisin/Report.md','Un faisceau bleu. #optique #érable'),
  note('Racine.md','Un faisceau bleu. #optique #érable'),
];

test('La recherche combine date locale, sous-dossier, tags et expression exacte',()=>{
  const criteria={folder:'Phare',from:'2027-01-06',to:'2027-01-07',tags:['optique','érable'],exact:true};
  assert.deepEqual(names(searchNotes(samples,'faisceau bleu',criteria)),['Phare/Junon/Essai.md','Phare/Plan.md']);
  assert.deepEqual(names(searchNotes(samples,'faisceau bleu',{...criteria,from:'2027-01-07',to:'2027-01-06'})),[]);
  assert.deepEqual(names(searchNotes(samples,'',{folder:'/'})),['Racine.md']);
  assert.deepEqual(searchFolders(samples),['Phare','Phare voisin','Phare/Junon'].sort((a,b)=>a.localeCompare(b,'fr')));
  assert.ok(names(searchNotes(samples,'faisceau bleu')).includes('Phare/Prisme.md'));
  assert.ok(!names(searchNotes(samples,'faisceau bleu',{exact:true})).includes('Phare/Prisme.md'));
  assert.equal(searchNotes([note('Plan.md','étude du prisme')],'etude du prisme',{exact:true}).length,0);
  assert.equal(searchNotes([note('Plan.md','Ce phare bleuâtre')],'phare bleu',{exact:true}).length,0);
  assert.equal(searchNotes([note('Plan.md','Avec une lentille (focale + marge).')],'(focale + marge)',{exact:true}).length,1);
});

test('Les tags Markdown excluent les commentaires, le code et les fragments des liens',()=>{
  const content='---\ntags: [optique/cap, "#Érable"] # Note privée\n---\n# Titre\nTexte #hiver et #Optique/Cap.\n'+
    '[Détail](./source.md#section) [[Plan#chapitre]] \x60#programme\x60 <!-- #masqué -->\n\x60\x60\x60\n#parole\n\x60\x60\x60';
  assert.deepEqual(noteTags(content),['optique/cap','érable','hiver']);
  assert.deepEqual(noteTags('---\ntags: # Commentaire\n  - ciel # Choisir cette couleur\n---\n#reste'),['ciel','reste']);
  assert.deepEqual(noteTags('#E\u0301rable et #optique/cap'),['érable','optique/cap']);
  assert.deepEqual(searchTags('#ÉRABLE, optique/cap, érable',{strict:true}),['érable','optique/cap']);
  assert.equal(searchTags('atlas, @incorrect',{strict:true}),null);
});

test('La dernière lecture passe avant la dernière modification',()=>{
  const notes=[note('Essai.md','Matériel bleu','2027-02-01T14:00:00'),note('Notes.md','Matériel bleu','2027-01-01T22:00:00')];
  assert.deepEqual(names(searchNotes(notes,'matériel bleu')),['Essai.md','Notes.md']);
  assert.deepEqual(names(searchNotes(notes,'matériel bleu',{order:'recent',opened:['Notes.md']})),['Notes.md','Essai.md']);
});

test('La recherche retrouve une note modifiée et exclut la note source du sélecteur',()=>{
  const original=note('Plan.md','Un faisceau bleu.');
  const unchanged=note('Mesures.md','Un faisceau bleu.');
  const notes=[original,unchanged];
  assert.equal(searchNotes(notes,'faisceau bleu').length,2);
  assert.equal(searchNotes(notes,'faisceau bleu',{exact:true}).length,2);
  const updated=[{...original,text:'Un rayon violet.'},{...unchanged}];
  assert.deepEqual(names(searchNotes(updated,'faisceau bleu')),['Mesures.md']);
  assert.deepEqual(names(searchNotes(updated,'rayon violet',{exact:true})),['Plan.md']);
  assert.deepEqual(searchNotes(updated,'rayon violet',{exclude:'Plan.md'}),[]);
});

test('Les liens brisés visent des notes du coffre, y compris les ambiguïtés',()=>{
  const source=note('Plan/Atelier.md','[[Cible#Fin|Sa fin]] [[Inconnue]] [[Inconnue]] [Introuvable](../Autre/Manque.md)\n'+
    '[[Homonyme]] ![[Vue.png]] [Photo](./plan.svg) [Contact](mailto:a@example.com) [[https://example.com]]\n'+
    '[Dans la page](#Feuille) \x60[[Code absent]]\x60\n\x60\x60\x60\n[[Copie supprimée]]\n\x60\x60\x60');
  const notes=[source,note('Plan/Cible.md',''),note('A/Homonyme.md',''),note('B/Homonyme.md','')];
  assert.deepEqual(brokenNoteLinks(indexNotes(notes)),[{path:source.path,targets:['Inconnue','../Autre/Manque.md','Homonyme']}]);
  assert.ok(!brokenNoteLinks(indexNotes([...notes,note('Plan/Inconnue.md','')]))[0].targets.includes('Inconnue'));
  const moved=notes.map(item=>item.path==='Plan/Cible.md'?{...item,path:'Plan/Cible déplacée.md'}:item);
  assert.ok(brokenNoteLinks(indexNotes(moved))[0].targets.includes('Cible'));
});

test('Les suggestions du coffre privilégient le sujet partagé et omettent les notes sans rapport',()=>{
  const source=note('Observatoire.md','Une lentille filtre la diffusion lumineuse du phare.\n#optique/cap');
  const tagged=note('Prisme de nuit.md','Une expérience au nord. #optique/cap');
  const shared=note('Essai.md','La lentille réduit la diffusion lumineuse.');
  const other=note('Marché.md','Liste des fraises et des bulbes.');
  assert.deepEqual(relatedNotes(source,[other,shared,source,tagged]).map(note=>note.path),[tagged.path,shared.path]);
  assert.deepEqual(relatedNotes(note('Tout autre sujet.md','Une page.'),[source]),[]);
});

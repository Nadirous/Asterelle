import test from 'node:test';
import assert from 'node:assert/strict';
import catalog from '../desktop/smartuniv.json' with {type:'json'};
import {courseCards} from '../src/course-cards.mjs';

test('Les fiches de cours fournissent leurs cartes sans prendre les autres sections',()=>{
  const revisions=catalog.notes.filter(note=>note.path.endsWith(' · Révisions.md'));
  assert.equal(revisions.length,7);
  assert.ok(revisions.every(note=>courseCards(note.text).length>=10));
  assert.deepEqual(courseCards('## Cartes mémoire\r\n\r\n### Première question\r\n\r\nUne réponse\r\n## Autre\r\n### Hors fiche\r\nInterdit'),[
    {label:'Première question',answer:'Une réponse'},
  ]);
  assert.deepEqual(courseCards('# Note ordinaire\n\n### Une question\nUne réponse'),[]);
});

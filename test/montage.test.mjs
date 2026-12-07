import assert from 'node:assert/strict';
import test from 'node:test';
import { chapterFile, montageEntry, readMontage, timeLabel, toMilliseconds, writeMontage } from '../src/montage.mjs';

test('Le carnet de montage conserve les plans et les marques sans toucher au Markdown',()=>{
  const source='# Montage\r\n\r\nIdée originale.\r\n';
  const book={version:1,shots:[montageEntry({id:'a',title:'Arrivée',length:toMilliseconds('2.5')},'shots')],
    markers:[montageEntry({id:'b',title:'Plan large',at:toMilliseconds('1.25')},'markers')]};
  const saved=writeMontage(source,book);
  assert.ok(saved.startsWith(source));
  assert.deepEqual(readMontage(saved),book);
  assert.equal(writeMontage(saved,book),saved);
  assert.throws(()=>toMilliseconds(''),/temps en secondes/);
  assert.throws(()=>montageEntry({id:'c',title:'Plan',length:0},'shots'),/invalide/);
});

test('Les chapitres WebVTT respectent l’ordre, la fin du média et les caractères du titre',()=>{
  const markers=[{at:1200,title:'Transition --> <suite>'},{at:0,title:'Intro'}];
  assert.equal(timeLabel(3_720_015),'01:02:00.015');
  assert.equal(chapterFile(markers,2000),'WEBVTT\n\n00:00:00.000 --> 00:00:01.200\nIntro\n\n00:00:01.200 --> 00:00:02.000\nTransition --&gt; &lt;suite&gt;\n');
  assert.throws(()=>chapterFile(markers,1200),/avant la fin/);
});

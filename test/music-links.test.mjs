import {test} from 'node:test';
import assert from 'node:assert/strict';
import {musicLink} from '../src/music-links.mjs';

test('la musique garde les URL officielles et retire les paramètres de partage',()=>{
  const spotify=musicLink('https://open.spotify.com/intl-fr/track/11dFghVXANMlKmJXsNCbNl?si=test');
  assert.equal(spotify.url,'https://open.spotify.com/track/11dFghVXANMlKmJXsNCbNl');
  assert.equal(spotify.embed,'https://open.spotify.com/embed/track/11dFghVXANMlKmJXsNCbNl');
  const apple=musicLink('https://music.apple.com/fr/album/discovery/697194953?i=697195811&l=fr');
  assert.equal(apple.embed,'https://embed.music.apple.com/fr/album/697194953?i=697195811');
  const deezer=musicLink('https://www.deezer.com/fr/playlist/3135558?utm_source=share');
  assert.equal(deezer.embed,'https://widget.deezer.com/widget/dark/playlist/3135558');
});

test('la musique refuse les URL ambiguës et les sources inconnues',()=>{
  for(const url of ['https://open.spotify.com.attacker.test/track/11dFghVXANMlKmJXsNCbNl',
    'https://fake@open.spotify.com/track/11dFghVXANMlKmJXsNCbNl','javascript:alert(1)',
    'http://www.deezer.com/track/3135558','https://music.apple.com:123/fr/album/697194953',
    'https://www.deezer.com/fr/artist/27']) assert.equal(musicLink(url),null);
});

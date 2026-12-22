// Régénère drawing-raster-0.8.2.json : le vrai moteur de dessin de la 0.8.2, exécuté dans Chromium.
// npm run natif:prepare, puis : node rust/crates/asterelle-studios/tests/fixtures/drawing-raster-0.8.2.cjs
const fs = require('fs');
const path = require('path');
const zlib = require('zlib');
const { chromium } = require('playwright');
const root = path.join(__dirname, '../../../../..');
const s = fs.readFileSync(path.join(root, 'natif/.work/app-0.8.2/dist/assets/index-3vl61-1Y.js'), 'utf8');
const cut = (from, to) => { const a = s.indexOf(from); if (a < 0) throw Error(from); const b = s.indexOf(to, a); if (b < 0) throw Error(to); return s.slice(a, b); };
const code = 'var Ay=50331648;' + cut('var Wp=', 'var Sm=') + cut('function jy(', 'var qy=');

const W = 96, H = 72;
const stroke = (id, extra) => ({ type: 'stroke', id, tool: 'brush', brush: 'round', color: '#25243a', size: 14, opacity: 1, alphaLock: false, symmetry: 'none', axis: 0.5, points: [[10, 12, 1], [60, 50, 1], [84, 20, 0.4]], ...extra });
const layer = (id, extra) => ({ type: 'layer', id, name: id, group: 'illustration', visible: true, opacity: 1, blend: 'source-over', alphaLock: false, clip: '', ...extra });
const doc = (...edits) => ({ version: 1, width: W, height: H, dpi: 72, cursor: edits.length, edits });
const base = stroke('first-layer', { color: '#f0b495', size: 40, points: [[24, 36, 1], [72, 36, 1]] });
const raw = Buffer.alloc(20 * 10 * 4);
for (let i = 0; i < 200; i++) raw.set([i, 255 - i, 90, i % 3 ? 255 : 120], i * 4);
const data = zlib.deflateRawSync(raw).toString('base64');
const path1 = [[20, 10], [80, 14], [70, 60], [16, 50]];
const scenes = {
  ronde: doc(stroke('first-layer')),
  point: doc(stroke('first-layer', { size: 31, points: [[40.5, 30.25, 1]] })),
  transparente: doc(stroke('first-layer', { opacity: 0.2, size: 20 })),
  grain: doc(stroke('first-layer', { brush: 'grain', size: 24 })),
  pixel: doc(stroke('first-layer', { brush: 'pixel', size: 5 })),
  trame: doc(stroke('first-layer', { brush: 'dither', size: 16 })),
  verticale: doc(stroke('first-layer', { symmetry: 'vertical', axis: 0.4 })),
  horizontale: doc(stroke('first-layer', { symmetry: 'horizontal', brush: 'pixel', size: 4, axis: 0.6 })),
  gomme: doc(base, stroke('first-layer', { tool: 'erase', size: 12, opacity: 0.5 })),
  verrou: doc(base, stroke('first-layer', { alphaLock: true, color: '#6b7baa' }), stroke('first-layer', { alphaLock: true, tool: 'erase' })),
  copie: doc(base, { type: 'bitmap', id: 'first-layer', x: 30, y: 20, w: 20, h: 10, data }),
  maillage: doc(stroke('first-layer', { color: '#83a99b', size: 30 }), { type: 'warp', id: 'first-layer', path: path1, x: 0.3, y: 0.7 }),
  ecretage: doc(base, layer('b', { clip: 'first-layer', opacity: 0.8 }), stroke('b', { color: '#b490c5' })),
  calques: doc(base, layer('b', { visible: false }), stroke('b'), layer('c'), stroke('c', { size: 4 }), { type: 'order', id: 'c', delta: -1 }, layer('d'), { type: 'remove', id: 'd' }),
};
for (const blend of ['multiply', 'screen', 'overlay', 'darken', 'lighten']) scenes['fusion-' + blend] = doc(base, layer('b', { blend, opacity: 0.7 }), stroke('b', { color: '#83a99b', size: 30, opacity: 0.4 }));

(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage();
  const out = await page.evaluate(({ code, scenes, raw, data }) => {
    const bytes = Uint8Array.from(atob(raw), (c) => c.charCodeAt(0));
    // `inflateSync` et `deflateSync` de fflate : seul le bloc du témoin est décompressé ici.
    const Jf = (n, o) => { o.out.set(bytes); return o.out; };
    let last = null;
    const Wf = (b) => { last = b.slice(); return new Uint8Array([1]); };
    const D = new Function('Jf', 'Wf', code + '\nreturn {Py,vm,Zp,Kp,xm,By,Uy,Wy,Gy,Ky};')(Jf, Wf);
    const b64 = (u) => { let t = ''; for (let i = 0; i < u.length; i += 8192) t += String.fromCharCode(...u.subarray(i, i + 8192)); return btoa(t); };
    const res = { raster: {}, scenes };
    for (const [name, d] of Object.entries(scenes)) {
      const c = document.createElement('canvas');
      new D.Py().compose(c, D.vm(d));
      res.raster[name] = c.toDataURL('image/png').split(',')[1];
    }
    const src = document.createElement('canvas');
    new D.Py().compose(src, D.vm(scenes.ronde));
    res.mirror = {};
    for (const axis of ['x', 'y']) {
      const m = D.Zp(src, [[20, 10], [80.5, 14], [70, 60], [16, 50]], axis);
      const c = document.createElement('canvas');
      c.width = m.w; c.height = m.h;
      c.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(last), m.w, m.h), 0, 0);
      res.mirror[axis] = { x: m.x, y: m.y, w: m.w, h: m.h, png: c.toDataURL('image/png').split(',')[1] };
    }
    res.smooth = [[[10, 20, 1], [30, 60, 0.5], 0], [[10, 20, 1], [30, 60, 0.5], 80], [[10.55, 20.1, 1], [31.7, 60, 0.5], 95]].map((a) => [a, D.xm(...a)]);
    res.harmony = ['#83a99b', '#25243a', '#ffffff', '#000000', '#e4a344', '#ff0000'].flatMap((c) => ['neighbors', 'opposite', 'triad'].map((h) => [c, h, D.Uy(c, h)]));
    res.mix = [['#25243a', '#e4a344', 0.5], ['#ffffff', '#000000', 0.3], ['#6b7baa', '#f0b495', 0.85], ['#123456', '#654321', 0], ['#123456', '#654321', 1]].map((a) => [a, D.Wy(...a)]);
    res.nearest = [['#83a99a', ['#25243a', '#83a99b', '#ffffff']], ['#808080', ['#000000', '#ffffff']]].map((a) => [a, D.Gy(...a)]);
    const px = [];
    for (let i = 0; i < 400; i++) px.push(...(i % 7 ? (i % 3 ? [200, 60 + (i % 4), 40, 255] : [30, 40, 90, 255]) : [240, 240, 230, i % 2 ? 255 : 60]));
    res.colors = { pixels: b64(Uint8Array.from(px)), out: D.By(Uint8Array.from(px)) };
    res.ase = { name: 'Nuancier d’été', colors: ['#25243a', '#e4a344'], out: b64(D.Ky('Nuancier d’été', ['#25243a', '#e4a344'])) };
    return res;
  }, { code, scenes, raw: raw.toString('base64'), data });
  await browser.close();
  fs.writeFileSync(path.join(__dirname, 'drawing-raster-0.8.2.json'), JSON.stringify(out));
  console.log(Object.keys(out.raster).length, 'scènes', JSON.stringify(out).length, 'octets', out.colors.out, out.harmony[0], out.mix[0]);
})();

import {execFileSync} from 'node:child_process';
import {copyFileSync,mkdirSync} from 'node:fs';
import {fileURLToPath} from 'node:url';

const root=new URL('../',import.meta.url);
const target=new URL('native/search/target/',root);
const output=new URL('dist/native/',root);
try {
  execFileSync(process.env.ASTERELLE_CARGO||'cargo',[
    'build','--locked','--release','--lib','--target','wasm32-unknown-unknown',
    '--manifest-path','native/search/Cargo.toml','--target-dir',fileURLToPath(target),
  ],{cwd:root,stdio:'inherit'});
} catch {
  process.stderr.write('Le build bureau nécessite Cargo et la cible Rust wasm32-unknown-unknown. Lance rustup target add wasm32-unknown-unknown.\n');
  process.exit(1);
}
mkdirSync(output,{recursive:true});
copyFileSync(new URL('wasm32-unknown-unknown/release/asterelle_search.wasm',target),
  new URL('asterelle-search.wasm',output));

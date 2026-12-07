import assert from 'node:assert/strict';
import { mkdir,mkdtemp,rm,symlink,writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { previewAsset,scanAssets,searchCreatorStore } from '../desktop/project-assets.mjs';
import { Vault } from '../desktop/vault.mjs';
import { assetNameMatches,cleanAsset,freshAssets,readAssets,writeAssets } from '../src/game-assets.mjs';

test('La bibliothèque garde les ressources, leur fiche et la convention dans la note du projet',()=>{
  const text='# Ressources\n\nUne note conservée.\n';
  const sound=cleanAsset({id:'cave',title:'Son de la grotte',path:'Médias/Son grotte.ogg',type:'sound',stage:'review',
    scene:'Grotte',author:'Nina',rights:'Crédit obligatoire',proof:'https://example.org/licence',cue:'Ouverture de la grille'});
  const book={...freshAssets(),scheme:'snake',items:[sound]};
  assert.equal(assetNameMatches(sound,book),false);
  assert.equal(assetNameMatches({...sound,path:'Médias/son_grotte.ogg'},book),true);
  assert.deepEqual(readAssets(writeAssets(text,book)),book);
  assert.match(writeAssets(writeAssets(text,book),book),/^# Ressources\n\nUne note conservée\./);
  assert.throws(()=>cleanAsset({...sound,proof:'javascript:alert(1)'}),/HTTPS/);
});

test('Les aperçus et la recherche locale restent confinés au projet choisi',async()=>{
  const workspace=await mkdtemp(join(tmpdir(),'asterelle-fichiers-jeu-'));
  try {
    const vault=await Vault.open(workspace,workspace);
    const folder='Projets/Jeux Roblox/Forêt';
    const project=await vault.securePath(folder+'/Forêt.md',true);
    await writeFile(project,'# Forêt');
    await mkdir(join(workspace,folder,'Médias'));
    await writeFile(join(workspace,folder,'Médias','hibou.wav'),'exemple');
    await writeFile(join(workspace,folder,'image.png'),'image');
    await writeFile(join(workspace,folder,'arbre.fbx'),'model');
    await writeFile(join(workspace,'extérieur.wav'),'son hors du projet');
    if(process.platform!=='win32') {
      await symlink(join(workspace,'extérieur.wav'),join(workspace,folder,'lien.wav'));
      await assert.rejects(previewAsset(vault,folder,folder+'/lien.wav'));
    }
    const assets=await scanAssets(vault,project);
    assert.deepEqual(assets.map(row=>row.type),['model','image','sound']);
    assert.equal((await previewAsset(vault,folder,folder+'/Médias/hibou.wav')).mime,'audio/wav');
    await assert.rejects(previewAsset(vault,folder,'extérieur.wav'));
    await assert.rejects(previewAsset(vault,folder,folder+'/arbre.fbx'));
  } finally {await rm(workspace,{force:true,recursive:true});}
});

test('La recherche Creator Store traite la validation du service et conserve l’identifiant et l’auteur',async()=>{
  let requests=0;
  const request=async(url,options)=>{
    requests++;
    assert.equal(url,'https://apis.roblox.com/toolbox-service/v2/assets:search');
    assert.equal(options.credentials,'omit');
    assert.equal(JSON.parse(options.body).searchCategoryType,'Audio');
    if(requests===1) return new Response(null,{status:403,headers:{'X-CSRF-Token':'test-roblox'}});
    assert.equal(options.headers['X-CSRF-Token'],'test-roblox');
    return Response.json({creatorStoreAssets:[{asset:{id:123,name:'Ambiance de pluie'},creator:{name:'Nina'}}],nextPageToken:'suite'});
  };
  const result=await searchCreatorStore('sound','pluie','',request);
  assert.equal(requests,2);
  assert.deepEqual(result,{rows:[{id:'123',title:'Ambiance de pluie',author:'Nina',type:'sound',summary:'',
    url:'https://create.roblox.com/store/asset/123',hasScripts:false}],after:'suite'});
});

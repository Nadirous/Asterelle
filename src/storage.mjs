import { demoNotes } from '../desktop/demo.mjs';
import courseLibrary from '../desktop/smartuniv.json' with {type:'json'};

const namespace=import.meta.env?.VITE_STORAGE_NAMESPACE||'asterelle:';
export const store = {
  read(key,fallback) {
    try { return JSON.parse(localStorage.getItem(namespace+key)) ?? fallback; } catch { return fallback; }
  },
  write(key,value) {
    localStorage.setItem(namespace+key,JSON.stringify(value));
  },
};
const bundledVaults={
  demo:{name:'Démonstration',notes:demoNotes},
  courses:courseLibrary,
};
export function browserBridge() {
  let vault=store.read('browser-vault','demo')==='courses'?'courses':'demo';
  const vaultKey=()=> 'browser-'+vault;
  const records=()=>store.read(vault,bundledVaults[vault].notes);
  const snapshot=()=>({name:bundledVaults[vault].name,key:vaultKey(),demo:vault==='demo',courses:vault==='courses',
    notes:records().filter(note=>!note.trashed),warnings:[],daily:{folder:'Journal'}});
  const select=name=>{
    store.write('browser-vault',name);
    vault=name;
    return snapshot();
  };
  function trashNote(key,path,rev,project=false) {
    const saved=records();
    const item=saved.find(note=>!note.trashed&&note.path===path);
    if(key!==vaultKey()||!item||item.rev!==rev) throw new Error('Ce fichier a changé.');
    const trashed={id:crypto.randomUUID(),label:path.split('/').at(-1).replace(/\.md$/i,'')};
    const prefix=path.slice(0,path.lastIndexOf('/')+1);
    store.write(vault,saved.map(note=>!note.trashed&&(note.path===path||project&&note.path.startsWith(prefix))?{...note,trashed}:note));
  }
  return {
    read:async()=>snapshot(),
    demo:async()=>select('demo'),
    courses:async()=>select('courses'),
    returnCourses:async()=>select('demo'),
    choose:async()=>{throw new Error('L’ouverture d’un dossier Markdown est disponible dans l’application Windows.');},
    settings:async()=>({shortcut:'',secure:false,tokens:[]}),
    trash:async(key,path,rev)=>trashNote(key,path,rev),
    trashProject:async(key,path,rev)=>trashNote(key,path,rev,true),
    trashEntries:()=>[...new Map(records().filter(note=>note.trashed).map(({trashed})=>[trashed.id,trashed])).values()].reverse(),
    restoreTrash(id) {
      const saved=records();
      const active=new Set(saved.filter(note=>!note.trashed).map(note=>note.path.toLowerCase()));
      const affected=saved.filter(note=>note.trashed?.id===id);
      if(!affected.length) throw new Error('Cet élément n’est plus dans la corbeille.');
      if(affected.some(note=>active.has(note.path.toLowerCase()))) throw new Error('Un fichier a déjà ce nom. Renomme-le avant de restaurer celui-ci.');
      store.write(vault,saved.map(note=>{
        if(note.trashed?.id!==id) return note;
        const {trashed,...restored}=note;
        return restored;
      }));
    },
    async save(key,path,text,rev) {
      const current = snapshot();
      const existing = current.notes.find(note=>note.path===path);
      if (key!==current.key||(existing?.rev ?? null)!==rev) return {conflict:true,backup:'Brouillon du navigateur'};
      const next = {path,text,rev:crypto.randomUUID(),created:existing?.created ?? Date.now(),modified:Date.now()};
      store.write(vault,[...records().filter(note=>note.trashed||note.path!==path),next]);
      return {rev:next.rev};
    },
    async exportFile(kind,name,bytes) {
      const types={webm:'video/webm',md:'text/markdown',json:'application/json',ics:'text/calendar',html:'text/html',png:'image/png',zip:'application/zip',
        csv:'text/csv',vtt:'text/vtt',glb:'model/gltf-binary',wav:'audio/wav',epub:'application/epub+zip',docx:'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
        ase:'application/octet-stream',pdf:'application/pdf',svg:'image/svg+xml'};
      const url = URL.createObjectURL(new Blob([bytes],{type:types[kind]||'application/octet-stream'}));
      const link = document.createElement('a');
      link.href=url; link.download=name; link.click();
      setTimeout(()=>URL.revokeObjectURL(url),30_000);
      return true;
    },
  };
}

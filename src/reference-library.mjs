let opening;
function database() {
  if(opening) return opening;
  opening=new Promise((resolve,reject)=>{
    const task=indexedDB.open('asterelle-documents',1);
    task.onupgradeneeded=()=>{
      const files=task.result.createObjectStore('documents',{keyPath:'id'});
      files.createIndex('vault','vault');
    };
    task.onsuccess=()=>resolve(task.result);
    task.onerror=()=>reject(task.error||new Error('La bibliothèque locale est indisponible.'));
  }).catch(error=>{opening=null;throw error;});
  return opening;
}

export async function listDocuments(vault) {
  const db=await database();
  return new Promise((resolve,reject)=>{
    const query=db.transaction('documents','readonly').objectStore('documents').index('vault').getAll(vault);
    query.onsuccess=()=>resolve(query.result.sort((a,b)=>a.title.localeCompare(b.title,'fr')));
    query.onerror=()=>reject(query.error);
  });
}

export async function putDocument(record) {
  const db=await database();
  return new Promise((resolve,reject)=>{
    const tx=db.transaction('documents','readwrite');
    tx.objectStore('documents').put(record);
    tx.oncomplete=()=>resolve(record);
    tx.onerror=tx.onabort=()=>reject(tx.error||new Error('Le document n’a pas pu être enregistré.'));
  });
}

const fold=value=>String(value??'').normalize('NFD').replace(/\p{M}/gu,'').toLocaleLowerCase('fr');
export const documentMatches=(row,query)=>fold(query.trim()).split(/\s+/).filter(Boolean).every(word=>
  fold([row.title,row.name,row.tags,...row.pages.map(page=>page.text)].join(' ')).includes(word));

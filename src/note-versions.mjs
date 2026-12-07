let database;
let pending=Promise.resolve();
function open() {
  if(database) return database;
  database=new Promise((resolve,reject)=>{
    const request=indexedDB.open('asterelle-note-versions',1);
    request.onupgradeneeded=()=>{
      const entries=request.result.createObjectStore('versions',{keyPath:['vault','path','rev']});
      entries.createIndex('byNote',['vault','path']);
    };
    request.onsuccess=()=>resolve(request.result);
    request.onerror=()=>reject(request.error);
  }).catch(error=>{database=null;throw error;});
  return database;
}

async function write(vault,notes) {
  const db=await open();
  await new Promise((resolve,reject)=>{
    const tx=db.transaction('versions','readwrite'),table=tx.objectStore('versions');
    const now=Date.now();
    for(const entry of notes) {
      const {path,rev,text}=entry;
      if(!path||!rev||typeof text!=='string'||text.length>4_000_000) continue;
      const changed=Number(entry.modified)||now;
      table.put({vault,path,rev,text,changed,recorded:now});
      const query=table.index('byNote').getAll([vault,path]);
      query.onsuccess=()=>{
        const history=query.result.sort((a,b)=>a.recorded===b.recorded?b.changed-a.changed:b.recorded-a.recorded);
        for(const row of history.slice(12)) table.delete([vault,path,row.rev]);
      };
    }
    tx.oncomplete=resolve;
    tx.onerror=tx.onabort=()=>reject(tx.error);
  });
}

export function rememberVersions(vault,notes) {
  if(!vault||!notes.length) return pending;
  const next=pending.then(()=>write(vault,notes));
  pending=next.catch(()=>{});
  return next;
}

export async function savedVersions(vault,path) {
  await pending;
  const db=await open();
  return new Promise((resolve,reject)=>{
    const query=db.transaction('versions').objectStore('versions').index('byNote').getAll([vault,path]);
    query.onsuccess=()=>resolve(query.result.sort((a,b)=>b.recorded-a.recorded||b.changed-a.changed));
    query.onerror=()=>reject(query.error);
  });
}

import {Worker} from 'node:worker_threads';
import {fileURLToPath} from 'node:url';

export class RustCore {
  constructor(entry,wasm) {
    this.entry=entry;
    this.wasm=wasm instanceof URL?fileURLToPath(wasm):wasm;
    this.waiting=new Map();
    this.next=0;
  }

  start() {
    const worker=this.worker=new Worker(this.entry,{workerData:{wasm:this.wasm}});
    worker.on('message',({id,hits,graph})=>this.waiting.get(id)?.(hits??graph??null));
    const failed=()=>{
      if(this.worker!==worker) return;
      this.disabled=true;
      this.reset();
    };
    worker.on('error',failed);
    worker.on('exit',failed);
    return worker;
  }

  search(snapshot,query) {
    if(this.disabled||this.waiting.size>=16) return null;
    if(snapshot.revision!==this.revision) {
      let size=0;
      for(const note of snapshot.notes) {
        size+=note.path.length+note.text.length;
        if(size>24_000_000) return null;
      }
    }
    const worker=this.worker||this.start();
    const {revision,notes}=snapshot;
    if(revision!==this.revision) {
      worker.postMessage({revision,notes});
      this.revision=revision;
    }
    return this.request(worker,{revision,query});
  }

  graph(notes) {
    if(this.disabled||this.waiting.size>=16) return null;
    return this.request(this.worker||this.start(),{graph:notes});
  }

  request(worker,message) {
    return new Promise(resolve=>{
      const id=++this.next;
      const finish=hits=>{
        clearTimeout(timer);
        this.waiting.delete(id);
        resolve(hits);
      };
      const timer=setTimeout(()=>finish(null),4000);
      this.waiting.set(id,finish);
      try { worker.postMessage({...message,id}); }
      catch { finish(null); }
    });
  }

  reset() {
    const worker=this.worker;
    this.worker=null;
    this.revision=null;
    for(const finish of this.waiting.values()) finish(null);
    void worker?.terminate();
  }
}

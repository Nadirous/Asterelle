import { createWorker } from 'tesseract.js';
import workerPath from 'tesseract.js/dist/worker.min.js?url&no-inline';
import corePath from 'tesseract.js-core/tesseract-core-lstm.wasm.js?url&no-inline';

export async function recognizePage(canvas,language,logger=()=>{}) {
  const worker=await createWorker(language,1,{
    workerPath:new URL(workerPath,location.href).href,
    corePath:new URL(corePath,location.href).href,
    langPath:new URL(import.meta.env.BASE_URL+'ocr/',location.href).href.replace(/\/$/,''),
    workerBlobURL:false,cacheMethod:'none',gzip:true,logger,
  });
  try {
    await worker.setParameters({user_defined_dpi:'160'});
    const result=await worker.recognize(canvas);
    return result.data.text.trim();
  } finally {await worker.terminate();}
}

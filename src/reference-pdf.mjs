import { getDocument, GlobalWorkerOptions } from 'pdfjs-dist';
import worker from 'pdfjs-dist/build/pdf.worker.min.mjs?url&no-inline';

if(!GlobalWorkerOptions.workerSrc) GlobalWorkerOptions.workerSrc=worker;

export async function openPdf(file,password='') {
  const data=new Uint8Array(await file.arrayBuffer());
  const task=getDocument({data,password,isEvalSupported:false,useSystemFonts:true,disableFontFace:true});
  try {return {document:await task.promise,destroy:()=>task.destroy()};}
  catch(error) {await task.destroy().catch(()=>{});throw error;}
}

export async function pdfText(doc,pageNumber) {
  const page=await doc.getPage(pageNumber);
  const items=await page.getTextContent();
  return items.items.map(item=>'str' in item?item.str+(item.hasEOL?'\n':' '):'').join('').trim();
}

export async function renderPdfPage(doc,pageNumber,canvas,max=1080) {
  const page=await doc.getPage(pageNumber),original=page.getViewport({scale:1});
  const viewport=page.getViewport({scale:Math.min(3,max/Math.max(original.width,original.height))});
  canvas.width=Math.ceil(viewport.width);
  canvas.height=Math.ceil(viewport.height);
  await page.render({canvasContext:canvas.getContext('2d'),viewport,canvas}).promise;
}

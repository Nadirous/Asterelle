const pngHeader=[137,80,78,71,13,10,26,10];
const tag=[112,72,89,115];

function crc32(bytes) {
  let crc=-1;
  for(const byte of bytes){
    crc^=byte;
    for(let bit=0;bit<8;bit++) crc=(crc>>>1)^((crc&1)?0xedb88320:0);
  }
  return (crc^-1)>>>0;
}

export function pngWithDpi(bytes,dpi) {
  if(!pngHeader.every((byte,index)=>byte===bytes[index])) throw new Error('Image PNG invalide.');
  const view=new DataView(bytes.buffer,bytes.byteOffset,bytes.byteLength);
  const chunks=[bytes.subarray(0,8)];
  const physical=new Uint8Array(21),header=new DataView(physical.buffer);
  header.setUint32(0,9);
  physical.set(tag,4);
  const ppm=Math.round(dpi/0.0254);
  header.setUint32(8,ppm);
  header.setUint32(12,ppm);
  physical[16]=1;
  header.setUint32(17,crc32(physical.subarray(4,17)));
  for(let offset=8;offset<bytes.length;) {
    if(offset+12>bytes.length) throw new Error('Image PNG tronquée.');
    const end=offset+12+view.getUint32(offset);
    if(end>bytes.length) throw new Error('Image PNG tronquée.');
    const type=String.fromCharCode(...bytes.subarray(offset+4,offset+8));
    if(type!=='pHYs') chunks.push(bytes.subarray(offset,end));
    if(type==='IHDR') chunks.push(physical);
    offset=end;
  }
  const result=new Uint8Array(chunks.reduce((sum,chunk)=>sum+chunk.length,0));
  let offset=0;
  for(const chunk of chunks) {result.set(chunk,offset);offset+=chunk.length;}
  return result;
}

export async function drawingPng(canvas,dpi) {
  const blob=await new Promise(resolve=>canvas.toBlob(resolve,'image/png'));
  if(!blob) throw new Error('L’export de la toile a échoué.');
  return pngWithDpi(new Uint8Array(await blob.arrayBuffer()),dpi);
}

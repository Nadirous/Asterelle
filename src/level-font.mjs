const maxBytes=500_000;
const extensionMagic={ttf:['00010000','74727565'],otf:['4f54544f'],woff:['774f4646'],woff2:['774f4632']};
const magic=buffer=>[...buffer.slice(0,4)].map(byte=>byte.toString(16).padStart(2,'0')).join('');

export function levelFont(value) {
  const size=Number(value.size),spacing=Number(value.spacing),name=typeof value.name==='string'?value.name.trim().slice(0,90):'';
  if(!name||!Number.isInteger(size)||size<11||size>28||!Number.isFinite(spacing)||spacing<0||spacing>5||
    typeof value.data!=='string'||value.data.length>Math.ceil(maxBytes/3)*4||value.data.length%4||!/^[a-z0-9+/]+={0,2}$/i.test(value.data)||
    !Object.hasOwn(extensionMagic,value.format)) throw new Error('Choisis une police de 500 Ko maximum, une taille de 11 à 28 et un espacement de 0 à 5 pixels.');
  const header=Uint8Array.from(atob(value.data.slice(0,8)),char=>char.charCodeAt(0));
  if(!extensionMagic[value.format].includes(magic(header))) throw new Error('Le fichier de police est illisible.');
  return {name,format:value.format,size,spacing,data:value.data};
}

export async function fontFromFile(file,fields) {
  if(file.size<12||file.size>maxBytes) throw new Error('Choisis une police TTF, OTF, WOFF ou WOFF2 de moins de 500 Ko.');
  const buffer=new Uint8Array(await file.arrayBuffer());
  let raw='';
  for(let offset=0;offset<buffer.length;offset+=8192) raw+=String.fromCharCode(...buffer.subarray(offset,offset+8192));
  const result=levelFont({...fields,name:file.name,format:file.name.split('.').at(-1).toLowerCase(),data:btoa(raw)});
  try {await new FontFace('StatutPoliceAsterelle',buffer).load();}
  catch {throw new Error('Ce fichier ne peut pas être utilisé comme police.');}
  return result;
}

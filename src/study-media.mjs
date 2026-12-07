import { escapeHtml as e } from './model.mjs';

const sourceId=value=>typeof value==='string'&&/^[a-zA-Z0-9_-]{1,80}$/.test(value);
const sourcePattern=/^data:(image\/(?:png|webp|jpeg)|audio\/(?:wav|mpeg|ogg|mp4|webm|aac));base64,[A-Za-z0-9+/]+={0,2}$/;
const maxBytes=1_000_000;

export function mediaItems(value) {
  if(!value||typeof value!=='object'||Array.isArray(value)) return {};
  return Object.fromEntries(Object.entries(value).slice(0,200).filter(([id,data])=>
    sourceId(id)&&typeof data==='string'&&data.length<=maxBytes&&sourcePattern.test(data)));
}

export function occlusion(value) {
  if(!Array.isArray(value)||value.length!==4||!value.every(Number.isFinite)) return null;
  const [x,y,w,h]=value;
  if(x<0||y<0||w<2||h<2||x+w>100||y+h>100) return null;
  return value.map(value=>Math.round(value*100)/100);
}

export function cardMedia(card,assets) {
  if(card.kind!=='qa'||!sourceId(card.media?.asset)) return null;
  const {asset,type,region}=card.media;
  const source=Object.hasOwn(assets,asset)?assets[asset]:'';
  if(type==='audio'&&source.startsWith('data:audio/')) return {type,asset};
  const shape=occlusion(region);
  return type==='mask'&&shape&&source.startsWith('data:image/')?{type,asset,region:shape}:null;
}

export const regionStyle=([x,y,w,h])=>'--x:'+x+'%;--y:'+y+'%;--w:'+w+'%;--h:'+h+'%';

export function studyMediaView(card,assets,reverse,revealed) {
  const media=cardMedia(card,assets||{});
  if(!media) return '';
  const source=assets[media.asset];
  if(media.type==='audio') return !reverse||revealed?
    '<audio class="study-card-audio" controls preload="metadata" aria-label="Prononciation enregistrée" src="'+e(source)+'"></audio>':'';
  return '<figure class="study-mask"><img alt="Schéma à réviser" src="'+e(source)+'">'+
    (!revealed?'<span class="study-cover" style="'+regionStyle(media.region)+'" aria-label="Zone masquée"></span>':'')+'</figure>';
}

export async function studyImage(file) {
  if(!file?.size||file.size>12_000_000||!['image/png','image/webp','image/jpeg'].includes(file.type)) throw new Error('Choisis une image PNG, WebP ou JPEG de moins de 12 Mo.');
  const image=await createImageBitmap(file).catch(()=>{throw new Error('L’image est illisible.');});
  try {
    const scale=Math.min(1,1100/Math.max(image.width,image.height));
    const canvas=document.createElement('canvas');canvas.width=Math.max(1,Math.round(image.width*scale));canvas.height=Math.max(1,Math.round(image.height*scale));
    canvas.getContext('2d').drawImage(image,0,0,canvas.width,canvas.height);
    const url=canvas.toDataURL('image/webp',.85);
    if(url.length>maxBytes) throw new Error('L’image est encore trop lourde après compression.');
    return url;
  } finally {image.close();}
}

export async function studyAudio(file) {
  if(!file?.size||file.size>720_000) throw new Error('Choisis une courte prononciation de moins de 720 Ko.');
  const mime=file.type==='audio/x-wav'?'audio/wav':file.type;
  if(!/^audio\/(?:wav|mpeg|ogg|mp4|webm|aac)$/.test(mime)) throw new Error('Choisis un fichier audio WAV, MP3, OGG, M4A, AAC ou WebM.');
  const bytes=new Uint8Array(await file.arrayBuffer());
  let raw='';
  for(let offset=0;offset<bytes.length;offset+=8192) raw+=String.fromCharCode(...bytes.subarray(offset,offset+8192));
  return 'data:'+mime+';base64,'+btoa(raw);
}

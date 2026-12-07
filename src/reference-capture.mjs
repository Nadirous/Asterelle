const heading=/^h[1-6]$/i;
const compact=value=>value.trim().replace(/\s+/gu,' ');
const url=value=>{
  try {
    const parsed=new URL(value);
    if(['http:','https:'].includes(parsed.protocol)&&!parsed.username&&!parsed.password) return parsed.href;
  } catch { /* Le formulaire indique le format d’URL attendu. */ }
  throw new Error('Choisis le lien HTTP ou HTTPS de l’article.');
};
function articleText(parsed) {
  const page=parsed.querySelector('article,main,[role=main]')||parsed;
  page.querySelectorAll('script,style,svg,noscript,nav,header,footer,aside,form,button,iframe,canvas,figure').forEach(node=>node.remove());
  const blocks=[];
  const walk=node=>{
    if(node.nodeType===3) {
      const value=compact(node.textContent);
      if(value) blocks.push(value);
      return;
    }
    const tag=node.tagName?.toLowerCase();
    const text=compact(node.textContent||'');
    if(!text) return;
    if(heading.test(tag)) blocks.push('#'.repeat(Number(tag[1]))+' '+text);
    else if(tag==='li') blocks.push('- '+text);
    else if(tag==='blockquote') blocks.push('> '+text);
    else if(tag==='pre') blocks.push('```\n'+node.textContent.replace(/```/g,'``')+'\n```');
    else if(tag==='p'||tag==='dt'||tag==='dd') blocks.push(text);
    else [...node.childNodes].forEach(walk);
  };
  [...page.childNodes].forEach(walk);
  return blocks.join('\n\n');
}

export function offlineReference({title,source,body,html=false,day}) {
  const origin=url(source.trim()),name=compact(title).slice(0,130);
  if(!name||!body.trim()||body.length>400_000) throw new Error('Indique le titre et un article de 400 000 caractères maximum.');
  let content=body.trim();
  if(html) {
    const template=document.createElement('template');
    template.innerHTML=content;
    content=articleText(template.content);
  }
  if(!content) throw new Error('Le fichier ne contient pas de texte lisible à garder.');
  return '# '+name+'\n\nSource · <'+origin+'>\nCapturé le '+day+'\n\n'+content+'\n';
}

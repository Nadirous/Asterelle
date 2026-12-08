export const musicProviders={spotify:'Spotify',apple:'Apple Music',deezer:'Deezer'};

export function musicLink(input) {
  if(typeof input!=='string'||input.length>500) return null;
  let url;
  try {url=new URL(input.trim());} catch {return null;}
  if(url.protocol!=='https:'||url.port||url.username||url.password) return null;
  const path=url.pathname.replace(/\/$/,'');
  if(url.hostname==='open.spotify.com') {
    const match=path.match(/^\/(?:intl-[a-z]{2}(?:-[a-z]{2})?\/)?(?:embed\/)?(track|album|playlist)\/([a-zA-Z0-9]{22})$/);
    if(!match) return null;
    const [,type,id]=match;
    return {service:'spotify',type,url:'https://open.spotify.com/'+type+'/'+id,
      embed:'https://open.spotify.com/embed/'+type+'/'+id,height:type==='track'?152:352};
  }
  if(['music.apple.com','embed.music.apple.com'].includes(url.hostname)) {
    const match=path.match(/^\/([a-z]{2})\/(album|song|playlist)\/(?:[a-zA-Z0-9%._~-]+\/)?(\d{1,20}|pl\.[a-zA-Z0-9-]+)$/);
    if(!match) return null;
    const [,region,type,id]=match;
    const track=url.searchParams.get('i');
    const detail='/'+region+'/'+type+'/'+id+(type==='album'&&/^\d{1,20}$/.test(track||'')?'?i='+track:'');
    return {service:'apple',type,url:'https://music.apple.com'+detail,
      embed:'https://embed.music.apple.com'+detail,height:type==='song'||detail.includes('?i=')?175:390};
  }
  if(['www.deezer.com','deezer.com'].includes(url.hostname)) {
    const match=path.match(/^\/(?:[a-z]{2}\/)?(track|album|playlist)\/(\d{1,20})$/);
    if(!match) return null;
    const [,type,id]=match;
    return {service:'deezer',type,url:'https://www.deezer.com/'+type+'/'+id,
      embed:'https://widget.deezer.com/widget/dark/'+type+'/'+id,height:type==='track'?150:320};
  }
  return null;
}

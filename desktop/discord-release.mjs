const webhookPath=/^\/api(?:\/v10)?\/webhooks\/([1-9]\d{16,20})\/(?:[A-Za-z0-9_-]{45,160})$/;
const snowflake=/^[1-9]\d{16,20}$/;

export function discordWebhook(value) {
  try {
    if(typeof value!=='string'||value.length>240) throw new Error();
    const url=new URL(value.trim());
    if(url.origin!=='https://discord.com'||url.username||url.password||url.search||url.hash||!webhookPath.test(url.pathname)) throw new Error();
    return url;
  } catch {throw new Error('Colle l’URL d’un webhook du salon Discord choisi.');}
}

export async function inspectWebhook(value,request=fetch) {
  const url=discordWebhook(value);
  let profile;
  try {
    const response=await request(url.href,{redirect:'error',credentials:'omit',signal:AbortSignal.timeout(8000)});
    if(!response.ok) throw new Error();
    profile=await response.json();
  } catch {throw new Error('Discord n’a pas pu lire ce webhook. Vérifie le salon et son URL.');}
  if(!snowflake.test(profile?.channel_id)||typeof profile?.name!=='string') throw new Error('Discord n’a pas indiqué le salon de ce webhook.');
  return {url,name:profile.name.slice(0,80),channel:profile.channel_id};
}

export async function sendDiscord(webhook,message,request=fetch) {
  if(typeof message!=='string'||!message.trim()||message.length>2000) throw new Error('Écris une annonce de 2 000 caractères maximum.');
  const url=discordWebhook(webhook.url.href);
  url.searchParams.set('wait','true');
  let response;
  try {
    response=await request(url.href,{method:'POST',redirect:'error',credentials:'omit',
      headers:{'Content-Type':'application/json'},signal:AbortSignal.timeout(8000),
      body:JSON.stringify({content:message.trim(),allowed_mentions:{parse:[]}})});
  } catch {throw new Error('Discord n’a pas confirmé l’envoi. Vérifie le salon avant de réessayer.');}
  if(!response.ok) throw new Error('Discord a refusé la publication. Vérifie le webhook et les droits du salon.');
  const receipt=await response.json().catch(()=>null);
  if(!snowflake.test(receipt?.id)||receipt.channel_id!==webhook.channel) throw new Error('Vérifie le message dans le salon. Discord n’a pas renvoyé la confirmation attendue.');
  return {url:'https://discord.com/channels/'+(snowflake.test(receipt.guild_id)?receipt.guild_id:'@me')+
    '/'+receipt.channel_id+'/'+receipt.id};
}

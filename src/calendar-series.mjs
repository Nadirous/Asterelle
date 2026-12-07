import { dayKey, fromDay, shiftDay } from './model.mjs';

const clock=/^(?:[01]\d|2[0-3]):[0-5]\d$/;
const uuid=value=>typeof value==='string'&&/^[a-zA-Z0-9._-]{1,120}$/.test(value);
const clean=(value,max=160)=>String(value??'').trim().slice(0,max);
const day=(value)=>typeof value==='string'&&/^\d{4}-\d{2}-\d{2}$/.test(value)&&dayKey(fromDay(value))===value;
const week=604800000,one=86400000;
const calendarDay=value=>Date.parse(value+'T00:00:00Z');
const days=['SU','MO','TU','WE','TH','FR','SA'];
const allowed=new Set(['daily','weekly','monthly']);
const formatters=new Map();
const browserZone=()=>Intl.DateTimeFormat().resolvedOptions().timeZone||'UTC';

export const zoneOptions=[['','Fuseau de cet appareil'],['Europe/Paris','Paris'],['Europe/London','Londres'],['Europe/Brussels','Bruxelles'],
  ['America/Toronto','Toronto'],['America/New_York','New York'],['America/Los_Angeles','Los Angeles'],['Africa/Casablanca','Casablanca'],
  ['Asia/Tokyo','Tokyo'],['Indian/Reunion','La Réunion'],['UTC','UTC']];

export function knownZone(value) {
  try {return !!value&&typeof value==='string'&&value.length<=80&&new Intl.DateTimeFormat('fr',{timeZone:value}).resolvedOptions().timeZone;}
  catch {return false;}
}

function splitInstant(timestamp,zone) {
  if(!formatters.has(zone)) formatters.set(zone,new Intl.DateTimeFormat('fr-CA',{timeZone:zone,year:'numeric',month:'2-digit',day:'2-digit',
    hour:'2-digit',minute:'2-digit',hourCycle:'h23'}));
  const values=Object.fromEntries(formatters.get(zone).formatToParts(new Date(timestamp)).map(row=>[row.type,row.value]));
  return {day:values.year+'-'+values.month+'-'+values.day,time:values.hour+':'+values.minute};
}

export function zoneInstant(value,time,zone) {
  const intended=Date.parse(value+'T'+time+':00Z');
  if(!Number.isFinite(intended)||!knownZone(zone)) return null;
  let instant=intended;
  for(let i=0;i<4;i++) {
    const local=splitInstant(instant,zone);
    if(local.day===value&&local.time===time) return instant;
    const estimate=Date.parse(local.day+'T'+local.time+':00Z');
    instant+=intended-estimate;
  }
  return null;
}

export function calendarRepeat(value,start) {
  if(!value||!allowed.has(value.frequency)) return null;
  const interval=Number(value.interval)||1,count=Number(value.count)||0;
  if(!Number.isInteger(interval)||interval<1||interval>52||!Number.isInteger(count)||count<0||count>1000) throw new Error('Vérifie le rythme de répétition.');
  const end=clean(value.end,10);
  if(end&&(!day(end)||end<start)) throw new Error('La fin de répétition précède le début.');
  const by=Array.isArray(value.by)?[...new Set(value.by.filter(item=>days.includes(item)))]:[];
  return {frequency:value.frequency,interval,end,count,by};
}

export function calendarEntry(values) {
  const on=clean(values.day,10),time=clean(values.time,5),title=clean(values.title),zone=clean(values.zone,80),duration=Number(values.duration)||0;
  if(!title||!day(on)||time&&!clock.test(time)||zone&&!knownZone(zone)||!Number.isInteger(duration)||duration<0||duration>1440) throw new Error('Vérifie le titre, la date et l’heure.');
  if(zone&&time&&zoneInstant(on,time,zone)===null) throw new Error('Cette heure n’existe pas ce jour-là dans le fuseau choisi.');
  const repeat=calendarRepeat(values.repeat,on);
  const exceptions=Array.isArray(values.exceptions)?values.exceptions.slice(0,200).flatMap(row=>{
    const at=clean(row?.on,10);
    if(!day(at)||at<on) return [];
    if(row.cancelled) return [{on:at,cancelled:true}];
    const next=clean(row.day,10),when=clean(row.time,5);
    return day(next)&&(!when||clock.test(when))?[{on:at,day:next,time:when}]:[];
  }):[];
  return {id:uuid(values.id)?values.id:undefined,title,time,day:on,zone,category:clean(values.category,60),duration,
    ...(repeat&&{repeat}),...(exceptions.length&&{exceptions}),...(values.uid&&{uid:clean(values.uid,240)})};
}

function matches(repeat,start,serial) {
  if(repeat.frequency==='daily') return ((serial-start)/one)%repeat.interval===0;
  const current=new Date(serial),base=new Date(start);
  if(repeat.frequency==='monthly') {
    const elapsed=(current.getUTCFullYear()-base.getUTCFullYear())*12+current.getUTCMonth()-base.getUTCMonth();
    return elapsed%repeat.interval===0&&current.getUTCDate()===base.getUTCDate();
  }
  const startOfWeek=start-((base.getUTCDay()+6)%7)*one;
  const allowed=repeat.by.length?repeat.by:[days[base.getUTCDay()]];
  return Math.floor((serial-startOfWeek)/week)%repeat.interval===0&&allowed.includes(days[current.getUTCDay()]);
}

function display(row,target) {
  if(!row.zone||!row.time||row.zone===target) return row;
  const instant=zoneInstant(row.day,row.time,row.zone);
  if(instant===null) return null;
  return {...row,originalDay:row.day,originalTime:row.time,...splitInstant(instant,target)};
}

export function eventsBetween(events,from,to,target=browserZone()) {
  if(!day(from)||!day(to)||from>to) return [];
  const expanded=[],beginning=shiftDay(from,-2),ending=shiftDay(to,2);
  for(const event of events) {
    if(!day(event?.day)) continue;
    if(!event.repeat) {
      if(event.day<beginning||event.day>ending) continue;
      const shown=display(event,target);
      if(shown&&shown.day>=from&&shown.day<=to) expanded.push(shown);
      continue;
    }
    let rule;
    try {rule=calendarRepeat(event.repeat,event.day);} catch {continue;}
    if(!rule) continue;
    const original=calendarDay(event.day),edge=calendarDay(ending),changes=new Map((event.exceptions||[]).map(row=>[row.on,row]));
    const add=(on,update)=>{
      if(update?.cancelled) return;
      const shown=display({...event,...(update&&{day:update.day,time:update.time}),id:event.id+'|'+on,baseId:event.id,occurrence:on,
        ...(!update&&{day:on})},target);
      if(shown&&shown.day>=from&&shown.day<=to) expanded.push(shown);
    };
    const smallestMove=Math.min(...[...changes.keys()].filter(day).map(calendarDay),Number.POSITIVE_INFINITY);
    const lower=Math.min(calendarDay(beginning),smallestMove),start=rule.count?original:Math.max(original,lower);
    const last=Math.max(edge,...[...changes.keys()].filter(day).map(calendarDay));
    const finish=rule.end?Math.min(calendarDay(rule.end),last):last;
    let yielded=0;
    for(let serial=start;serial<=finish;serial+=one) {
      if(serial!==original&&!matches(rule,original,serial)) continue;
      yielded++;
      if(rule.count&&yielded>rule.count) break;
      const on=new Date(serial).toISOString().slice(0,10),change=changes.get(on);
      if(on>=beginning&&on<=ending||change) add(on,change);
    }
  }
  return expanded.sort((a,b)=>a.day.localeCompare(b.day)||String(a.time||'').localeCompare(b.time||''));
}

const icsText=value=>value.replace(/\\([nN,;\\])/g,(_match,char)=>char.toLowerCase()==='n'?'\n':char);
const digits=/^(\d{4})(\d{2})(\d{2})(?:T(\d{2})(\d{2})(\d{2})?(Z)?)?$/i;
const unfold=text=>String(text).replace(/\r\n|\r/g,'\n').replace(/\n[\t ]/g,'');

function icsTime(value,zone='') {
  const match=digits.exec(value);
  if(!match) return null;
  const parsed={day:match[1]+'-'+match[2]+'-'+match[3],time:match[4]?match[4]+':'+match[5]:'',zone:match[7]?'UTC':zone};
  return day(parsed.day)&&(!parsed.time||clock.test(parsed.time))&&(!parsed.zone||knownZone(parsed.zone))?parsed:null;
}

export function readCalendar(text,existing,makeId) {
  if(typeof text!=='string'||text.length>2_000_000||!/BEGIN:VCALENDAR/i.test(text)) throw new Error('Choisis un agenda ICS de moins de 2 Mo.');
  const rows=[];
  let event;
  for(const raw of unfold(text).split('\n')) {
    const at=raw.indexOf(':');
    if(at<0) continue;
    const property=raw.slice(0,at),content=raw.slice(at+1);
    const [key,...parameters]=property.split(';');
    if(key.toUpperCase()==='BEGIN'&&content.toUpperCase()==='VEVENT') {event=new Map();continue;}
    if(key.toUpperCase()==='END'&&content.toUpperCase()==='VEVENT'&&event) {rows.push(event);event=null;continue;}
    if(!event) continue;
    const zone=parameters.find(part=>part.toUpperCase().startsWith('TZID='))?.slice(5).replace(/^"|"$/g,'')||'';
    const type=key.toUpperCase();
    event.set(type,[...(event.get(type)||[]),{content,zone}]);
  }
  if(!rows.length||rows.length>1000) throw new Error('L’agenda doit contenir de 1 à 1 000 rendez-vous.');
  const keys=new Set(existing.flatMap(event=>[event.uid&&'uid:'+event.uid,JSON.stringify([event.title,event.day,event.time])].filter(Boolean)));
  const entries=[],overrides=new Map();let duplicates=0,skipped=0;
  for(const event of rows) {
    const first=key=>event.get(key)?.[0];
    const field=key=>first(key)?.content||'';
    const uid=field('UID'),start=first('DTSTART');
    const recurrence=first('RECURRENCE-ID');
    if(recurrence) {
      const on=icsTime(recurrence.content,recurrence.zone),next=start&&icsTime(start.content,start.zone);
      if(uid&&on) {
        if(!overrides.has(uid)) overrides.set(uid,[]);
        if(field('STATUS')==='CANCELLED') overrides.get(uid).push({on:on.day,cancelled:true});
        else if(next) overrides.get(uid).push({on:on.day,day:next.day,time:next.time});
      }
      continue;
    }
    const parsed=start&&icsTime(start.content,start.zone),end=first('DTEND');
    const stop=end&&icsTime(end.content,end.zone),title=clean(icsText(field('SUMMARY')));
    if(!parsed||!title||field('STATUS')==='CANCELLED') {skipped++;continue;}
    const signature=JSON.stringify([title,parsed.day,parsed.time]);
    if(uid&&keys.has('uid:'+uid)||keys.has(signature)) {duplicates++;continue;}
    const rrule=Object.fromEntries(field('RRULE').split(';').filter(part=>part.includes('=')).map(part=>part.split('=')));
    const frequency=rrule.FREQ?.toLowerCase();
    if(frequency&&!allowed.has(frequency)) {skipped++;continue;}
    const repeat=frequency?{frequency,interval:rrule.INTERVAL,count:rrule.COUNT,end:rrule.UNTIL&&icsTime(rrule.UNTIL)?.day,by:rrule.BYDAY?.split(',')}:null;
    const exceptions=(event.get('EXDATE')||[]).flatMap(row=>row.content.split(',').map(value=>icsTime(value,row.zone)?.day).filter(Boolean).map(on=>({on,cancelled:true})));
    let duration=0;
    if(parsed.time&&stop?.time) {
      const a=Date.parse(parsed.day+'T'+parsed.time+':00Z'),b=Date.parse(stop.day+'T'+stop.time+':00Z');
      duration=Math.max(0,Math.min(1440,(b-a)/60000));
    }
    try {
      entries.push(calendarEntry({id:makeId(),title,...parsed,duration,category:icsText(field('CATEGORIES')).split(',')[0],repeat,exceptions,uid}));
      if(uid) keys.add('uid:'+uid);
      keys.add(signature);
    } catch {skipped++;}
  }
  return {entries:entries.map(entry=>entry.uid&&overrides.has(entry.uid)?{...entry,exceptions:[...entry.exceptions||[],...overrides.get(entry.uid)]}:entry),duplicates,skipped};
}

const toBasic=value=>value.replaceAll('-','');
export const eventStart=(event,property='DTSTART')=>event.time?property+(event.zone&&event.zone!=='UTC'?';TZID='+event.zone:'')+':'+toBasic(event.day)+
  'T'+event.time.replace(':','')+'00'+(event.zone==='UTC'?'Z':''):property+';VALUE=DATE:'+toBasic(event.day);

export function repeatLines(event) {
  if(!event.repeat) return [];
  const rule=calendarRepeat(event.repeat,event.day);
  if(!rule) return [];
  const lines=['RRULE:FREQ='+rule.frequency.toUpperCase()+';INTERVAL='+rule.interval+
    (rule.count?';COUNT='+rule.count:rule.end?';UNTIL='+toBasic(rule.end)+(event.time?'T235959Z':''):'')+
    (rule.by.length?';BYDAY='+rule.by.join(','):'')];
  for(const row of event.exceptions||[]) if(row.cancelled) lines.push(eventStart({...event,day:row.on},'EXDATE'));
  return lines;
}

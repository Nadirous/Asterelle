import { dayKey, fromDay, shiftDay } from './model.mjs';
import { eventStart, knownZone, repeatLines } from './calendar-series.mjs';

const encoder=new TextEncoder();
const escapeText=value=>value.replaceAll('\\','\\\\').replace(/\r\n|\r|\n/g,'\\n').replace(/[;,]/g,'\\$&');
const validTime=/^(?:[01]\d|2[0-3]):[0-5]\d$/;
const number=(value,min,max)=>Number.isInteger(value)&&value>=min&&value<=max;

export function timeMinutes(value) {
  if(typeof value!=='string'||!validTime.test(value)) return null;
  return Number(value.slice(0,2))*60+Number(value.slice(3,5));
}

export function clockLabel(minutes) {
  return String(Math.floor(minutes/60)).padStart(2,'0')+':'+String(minutes%60).padStart(2,'0');
}

export function eventTimeLabel(event) {
  const from=timeMinutes(event.time);
  if(from===null) return 'Toute la journée';
  const zone=event.zone?[(event.originalTime||event.time)+' · '+event.zone]:[];
  if(!number(event.duration,1,1440)) return [event.time,...zone].join(' · ');
  const end=from+event.duration;
  const details=[event.time+'–'+clockLabel(end>1440?end%1440:end)+(end>1440?' le lendemain':'')];
  if(event.bufferBefore) details.push(event.bufferBefore+' min avant');
  if(event.bufferAfter) details.push(event.bufferAfter+' min après');
  return [...details,...zone].join(' · ');
}

export function slotOptions(form) {
  const duration=Number(form.get('duration'));
  const bufferBefore=Number(form.get('bufferBefore')||0);
  const bufferAfter=Number(form.get('bufferAfter')||0);
  if(!number(duration,1,1440)||!number(bufferBefore,0,180)||!number(bufferAfter,0,180)) {
    throw new Error('Choisis une durée et des marges de 0 à 180 minutes.');
  }
  return {duration,bufferBefore,bufferAfter};
}

function busyIntervals(events,day) {
  return events.filter(event=>event?.day===day).map(event=>{
    const time=timeMinutes(event.time);
    if(time===null) return [0,1440];
    const duration=number(event.duration,1,1440)?event.duration:30;
    const before=number(event.bufferBefore,0,180)?event.bufferBefore:0;
    const after=number(event.bufferAfter,0,180)?event.bufferAfter:0;
    return [Math.max(0,time-before),Math.min(1440,time+duration+after)];
  });
}

const overlaps=(busy,start,end)=>busy.some(([from,to])=>start<to&&end>from);

export function canReserve(events,day,time,{duration,bufferBefore=0,bufferAfter=0}) {
  const minutes=timeMinutes(time);
  if(minutes===null||!number(duration,1,1440)||!number(bufferBefore,0,180)||!number(bufferAfter,0,180)) return false;
  const start=minutes-bufferBefore,end=minutes+duration+bufferAfter;
  return start>=0&&end<=1440&&!overlaps(busyIntervals(events,day),start,end);
}

export function freeSlots(events,day,windowFrom,windowTo,{duration,bufferBefore=0,bufferAfter=0}) {
  const first=timeMinutes(windowFrom),last=timeMinutes(windowTo);
  if(first===null||last===null||first>=last) throw new Error('Choisis une plage dont la fin suit le début.');
  if(!number(duration,1,1440)||!number(bufferBefore,0,180)||!number(bufferAfter,0,180)) throw new Error('Vérifie la durée et les marges.');
  const busy=busyIntervals(events,day);
  const slots=[];
  for(let time=first+bufferBefore;time+duration+bufferAfter<=last;time+=15) {
    if(!overlaps(busy,time-bufferBefore,time+duration+bufferAfter)) slots.push(clockLabel(time));
  }
  return slots;
}

function foldCalendarLine(line) {
  let output='', size=0;
  for(const char of line) {
    const bytes=encoder.encode(char).length;
    if(size+bytes>75) {output+='\r\n ';size=1;}
    output+=char;
    size+=bytes;
  }
  return output;
}

export function calendarFile(events,now=new Date()) {
  const stamp=now.toISOString().replace(/[-:]|\.\d{3}/g,'');
  const lines=['BEGIN:VCALENDAR','VERSION:2.0','PRODID:-//Asterelle//Agenda local//FR','CALSCALE:GREGORIAN'];
  for(const [index,event] of events.entries()) {
    if(!event || typeof event.title!=='string' || !event.title.trim() ||
      !/^\d{4}-\d{2}-\d{2}$/.test(event.day) || dayKey(fromDay(event.day))!==event.day) continue;
    const day=event.day.replaceAll('-','');
    const timed=timeMinutes(event.time)!==null;
    const source={...event,zone:knownZone(event.zone)?event.zone:'',time:timed?event.time:''};
    const start=eventStart(source);
    const id=typeof event.id==='string' && /^[a-zA-Z0-9._-]{1,120}$/.test(event.id)?event.id:'local-'+day+'-'+index;
    const uid=typeof event.uid==='string'&&event.uid.length<=240?escapeText(event.uid):id+'@asterelle.local';
    lines.push('BEGIN:VEVENT','UID:'+uid,'DTSTAMP:'+stamp,start);
    if(timed&&number(event.duration,1,1440)) {
      const end=timeMinutes(event.time)+event.duration;
      const endDay=end<1440?event.day:shiftDay(event.day,1);
      lines.push(eventStart({...source,day:endDay,time:clockLabel(end%1440)},'DTEND'));
    }
    if(event.category) lines.push('CATEGORIES:'+escapeText(event.category));
    try {lines.push(...repeatLines(source));} catch { /* Les anciens rendez-vous restent exportables. */ }
    lines.push('SUMMARY:'+escapeText(event.title),'END:VEVENT');
    if(event.repeat) for(const entry of event.exceptions||[]) {
      if(entry.cancelled||!/^\d{4}-\d{2}-\d{2}$/.test(entry.day)||!/^\d{4}-\d{2}-\d{2}$/.test(entry.on)) continue;
      lines.push('BEGIN:VEVENT','UID:'+uid,'DTSTAMP:'+stamp,eventStart({...source,day:entry.on},'RECURRENCE-ID'),
        eventStart({...source,day:entry.day,time:entry.time}),'SUMMARY:'+escapeText(event.title),'END:VEVENT');
    }
  }
  return [...lines,'END:VCALENDAR',''].map(foldCalendarLine).join('\r\n');
}

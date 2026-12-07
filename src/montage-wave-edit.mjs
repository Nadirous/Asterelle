const db=value=>value>0?20*Math.log10(value):-Infinity;
const clamp=(value,min,max)=>Math.max(min,Math.min(max,value));
export const fadeShapes={linear:'Linéaire',power:'Puissance constante',smooth:'Progressif'};
export const loudnessTargets={'-14':'Diffusion web · −14 LUFS','-16':'Podcast · −16 LUFS','-23':'Diffusion audiovisuelle · −23 LUFS'};
export const audioRate=48000;

export function audioEdit(fields,duration) {
  function number(name,fallback,min,max) {
    const n=Number(fields[name]??fallback);
    if(fields[name]===''||!Number.isFinite(n)||n<min||n>max) throw new Error('Vérifie les temps et les niveaux de la piste.');
    return n;
  }
  const start=number('start',0,0,duration),end=number('end',Math.min(120,duration),0,duration);
  const length=end-start;
  if(length<.01||length>120) throw new Error('Garde une sélection de 0,01 seconde à deux minutes.');
  const noiseStart=number('noiseStart',0,0,duration),noiseEnd=number('noiseEnd',Math.min(.2,duration),0,duration);
  const noise=number('noise',0,0,24);
  if(noise&&(noiseEnd-noiseStart<.02||noiseEnd-noiseStart>8)) throw new Error('Indique un échantillon de bruit de 0,02 à 8 secondes.');
  return {start,end,length,offset:number('offset',0,0,15),fadeIn:number('fadeIn',0,0,length),fadeOut:number('fadeOut',0,0,length),
    shape:Object.hasOwn(fadeShapes,fields.shape)?fields.shape:'linear',panA:number('panA',0,-100,100),panB:number('panB',0,-100,100),
    gain:number('gain',0,-28,28),noiseStart,noiseEnd,noise};
}

export function waveEnvelope(buffer,width) {
  const values=Array.from({length:width},()=>[0,0]);
  const interval=buffer.length/width;
  for(let channel=0;channel<Math.min(2,buffer.numberOfChannels);channel++) {
    const data=buffer.getChannelData(channel);
    for(let i=0;i<width;i++) {
      const first=Math.floor(i*interval),last=Math.max(first+1,Math.floor((i+1)*interval));
      for(let j=first;j<last;j++) {
        values[i][0]=Math.min(values[i][0],data[j]||0);
        values[i][1]=Math.max(values[i][1],data[j]||0);
      }
    }
  }
  return values;
}

function envelope(shape,value) {
  value=clamp(value,0,1);
  if(shape==='power') return Math.sin(value*Math.PI/2);
  if(shape==='smooth') return value*value*(3-2*value);
  return value;
}

function noisePower(buffer,start,end) {
  const data=buffer.getChannelData(0),from=Math.floor(start*buffer.sampleRate),to=Math.floor(end*buffer.sampleRate);
  let squares=0;
  for(let i=from;i<to;i++) squares+=(data[i]||0)**2;
  return Math.sqrt(squares/Math.max(1,to-from));
}

export function editedAudio(buffer,edit) {
  const rate=buffer.sampleRate,left=buffer.getChannelData(0),right=buffer.getChannelData(Math.min(1,buffer.numberOfChannels-1));
  const lead=Math.round(edit.offset*rate),length=Math.round(edit.length*rate),first=Math.round(edit.start*rate);
  const output=[new Float32Array(lead+length),new Float32Array(lead+length)];
  const gain=10**(edit.gain/20),threshold=edit.noise?noisePower(buffer,edit.noiseStart,edit.noiseEnd)*3:0;
  const minGain=10**(-edit.noise/20),averaging=1-Math.exp(-1/(.016*rate));
  let rolling=0,gate=1;
  for(let i=0;i<length;i++) {
    const time=i/rate,x=(edit.panA+(edit.panB-edit.panA)*(i/Math.max(1,length-1)))/100;
    const l=left[first+i]||0,r=right[first+i]||0;
    let scale=gain*envelope(edit.shape,edit.fadeIn?time/edit.fadeIn:1)*
      envelope(edit.shape,edit.fadeOut?(edit.length-time)/edit.fadeOut:1);
    if(threshold>0) {
      rolling+=(.5*(l*l+r*r)-rolling)*averaging;
      const desired=minGain+(1-minGain)*clamp((Math.sqrt(rolling)-threshold*.6)/(threshold*.8),0,1);
      gate+=(desired-gate)*(desired>gate?.009:.002);
      scale*=gate;
    }
    output[0][lead+i]=l*scale*(x>0?Math.cos(x*Math.PI/2):1);
    output[1][lead+i]=r*scale*(x<0?Math.cos(x*Math.PI/2):1);
  }
  return output;
}

export function layoutLoop(channels,rate,bpm,{beats,loops,beatStart}) {
  const beat=60*rate/bpm,offset=Math.round(beat*beatStart),duration=Math.round(beat*beats*loops);
  return channels.map(channel=>{
    const result=new Float32Array(offset+duration);
    for(let i=0;i<loops;i++) {
      const start=Math.round(i*beat*beats),stop=Math.round((i+1)*beat*beats),count=Math.min(channel.length,stop-start);
      for(let j=0;j<count;j++) {
        const edge=Math.min(1,j/(rate*.002),(count-1-j)/(rate*.002));
        result[offset+start+j]=channel[j]*edge;
      }
    }
    return result;
  });
}

const shelf={b:[1.53512485958697,-2.69169618940638,1.19839281085285],a:[-1.69065929318241,.73248077421585]};
const highpass={b:[1,-2,1],a:[-1.99004745483398,.99007225036621]};
const weighted=energy=>-.691+10*Math.log10(energy);
function biquad({b,a}) {
  let x1=0,x2=0,y1=0,y2=0;
  return x=>{
    const y=b[0]*x+b[1]*x1+b[2]*x2-a[0]*y1-a[1]*y2;
    x2=x1;x1=x;y2=y1;y1=y;
    return y;
  };
}

export function audioLoudness(channels,rate) {
  if(rate!==audioRate) throw new Error('Mesure la sonie sur une piste convertie à 48 kHz.');
  const length=channels[0].length,hop=rate/10,sums=new Float64Array(Math.ceil(length/hop));
  let peak=0;
  for(const channel of channels) {
    const boost=biquad(shelf),removeDC=biquad(highpass);
    for(let i=0;i<length;i++){
      const value=channel[i],filtered=removeDC(boost(value));
      sums[Math.floor(i/hop)]+=filtered*filtered;
      peak=Math.max(peak,Math.abs(value));
    }
  }
  const blocks=[];
  for(let i=0;i+3<sums.length&&i*hop+4*hop<=length;i++) blocks.push((sums[i]+sums[i+1]+sums[i+2]+sums[i+3])/(4*hop));
  if(!blocks.length) return {lufs:null,peak:db(peak)};
  const average=rows=>rows.reduce((sum,value)=>sum+value,0)/rows.length;
  const audible=blocks.filter(value=>weighted(value)>-70);
  const base=weighted(average(audible)),relative=audible.filter(value=>weighted(value)>base-10);
  return {lufs:relative.length?weighted(average(relative)):null,peak:db(peak)};
}

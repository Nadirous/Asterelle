const db=value=>value>0?20*Math.log10(value):-Infinity;

export function audioLevelReport(audio,cuts) {
  const size=Math.ceil(audio.sampleRate*.4),planes=Array.from({length:Math.min(2,audio.numberOfChannels)},
    (_,index)=>audio.getChannelData(index));
  let globalPeak=0,renderAt=0,clipped=0,quiet=0;
  const passages=[];
  for(const cut of cuts) {
    const start=Math.round(cut.start*audio.sampleRate/1000);
    const end=Math.round(cut.end*audio.sampleRate/1000);
    for(let i=start;i<end;i+=size) {
      const stop=Math.min(end,i+size);
      let squared=0,peak=0,saturated=0;
      for(const row of planes) for(let j=i;j<stop;j++) {
        const sample=Math.abs(row[j]||0);
        peak=Math.max(peak,sample);squared+=sample*sample;
        if(sample>=.999) saturated++;
      }
      globalPeak=Math.max(globalPeak,peak);
      const rms=Math.sqrt(squared/Math.max(1,(stop-i)*planes.length));
      const flag=saturated>0?'clip':db(rms)<-35?'quiet':'';
      if(flag==='clip') clipped++;
      if(flag==='quiet') quiet++;
      if(flag&&passages.length<140) passages.push({kind:flag,origin:Math.round(i/audio.sampleRate*1000),
        time:Math.round(renderAt+(i-start)/audio.sampleRate*1000),peak:db(peak),rms:db(rms)});
    }
    renderAt+=cut.end-cut.start;
  }
  return {peak:db(globalPeak),clipped,quiet,passages};
}

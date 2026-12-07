import { Muxer, ArrayBufferTarget } from 'webm-muxer';
import { cutDuration, timeLabel } from './montage.mjs';

const palettes={dark:['#211a32e8','#fcf6ff'],light:['#f5efdeec','#29213d'],color:['#6c41b5ee','#fff5fd']};
const center={upper:.19,center:.5,lower:.76};
const abortError=()=>new DOMException('Rendu arrêté.','AbortError');

function mediaEvent(media,name,signal,timeout=10_000) {
  return new Promise((resolve,reject)=>{
    const cleanup=()=>{
      clearTimeout(timer);
      media.removeEventListener(name,ready);
      media.removeEventListener('error',failed);
      signal?.removeEventListener('abort',cancel);
    };
    const ready=()=>{cleanup();resolve();};
    const failed=()=>{cleanup();reject(new Error('La vidéo n’a pas pu être lue pendant le rendu.'));};
    const cancel=()=>{cleanup();reject(abortError());};
    const timer=setTimeout(failed,timeout);
    media.addEventListener(name,ready,{once:true});
    media.addEventListener('error',failed,{once:true});
    signal?.addEventListener('abort',cancel,{once:true});
    if(signal?.aborted) cancel();
  });
}

async function sourceVideo(url,signal) {
  const video=document.createElement('video');
  video.playsInline=true;
  video.preload='auto';
  const data=mediaEvent(video,'loadeddata',signal);
  video.src=url;
  await data;
  return video;
}

export async function seekVideo(video,time,signal) {
  if(signal?.aborted) throw abortError();
  if(Math.abs(video.currentTime-time)<.0005&&video.readyState>=2) return;
  const arrived=mediaEvent(video,'seeked',signal);
  video.currentTime=time;
  await arrived;
}

function sourceFrame(ctx,video,x,y,width,height) {
  const ratio=Math.min(width/video.videoWidth,height/video.videoHeight);
  const w=Math.round(video.videoWidth*ratio),h=Math.round(video.videoHeight*ratio);
  ctx.fillStyle='#14111d';
  ctx.fillRect(x,y,width,height);
  if(w>0&&h>0) ctx.drawImage(video,x+(width-w)/2,y+(height-h)/2,w,h);
}

function active(rows,time) {
  return (rows||[]).filter(row=>row.start/1000<=time&&time<row.end/1000);
}

export function paintMontage(ctx,video,book,burnSubtitles,images) {
  const {width,height}=ctx.canvas;
  sourceFrame(ctx,video,0,0,width,height);
  const t=video.currentTime;
  const factor=Math.min(width,height);
  ctx.textAlign='center';
  ctx.textBaseline='middle';
  for(const card of active(book.titles,t)) {
    const [background,foreground]=palettes[card.style];
    const sub=[card.secondary,card.date].filter(Boolean).join(' · ');
    const picture=images.get(card.id);
    const y=height*center[card.anchor],h=factor*(sub ? .23 : .16);
    ctx.fillStyle=background;
    ctx.beginPath();ctx.roundRect(width*.12,y-h*.5,width*.76,h,factor*.026);ctx.fill();
    ctx.fillStyle=foreground;
    ctx.font='700 '+Math.round(factor*.066)+'px system-ui';
    const captionX=picture?width*.57:width/2;
    if(picture) {
      const ratio=Math.min(width*.12/picture.naturalWidth,h*.76/picture.naturalHeight);
      const w=picture.naturalWidth*ratio,hh=picture.naturalHeight*ratio;
      ctx.drawImage(picture,width*.22-w/2,y-hh/2,w,hh);
    }
    ctx.fillText(card.title,captionX,y-(sub?factor*.034:0),width*(picture?.naturalWidth ? .53 : .68));
    if(sub) {
      ctx.font='500 '+Math.round(factor*.032)+'px system-ui';
      ctx.fillText(sub,captionX,y+factor*.05,width*(picture?.naturalWidth ? .53 : .68));
    }
  }
  if(burnSubtitles) {
    const caption=active(book.subtitles,t).map(row=>row.title.replace(/\s+/g,' ')).join(' ');
    if(caption) {
      ctx.font='650 '+Math.round(factor*.052)+'px system-ui';
      ctx.fillStyle='#14111dec';ctx.fillRect(width*.07,height*.86,width*.86,height*.095);
      ctx.fillStyle='#fff9f0';ctx.fillText(caption,width/2,height*.912,width*.8);
    }
  }
}

export async function sourceAudio(file,video) {
  const capture=video.captureStream?.();
  const hasAudio=!!(capture?.getAudioTracks().length||video.webkitAudioDecodedByteCount);
  capture?.getTracks().forEach(track=>track.stop());
  if(!file||!globalThis.OfflineAudioContext) {
    if(hasAudio) throw new Error('Cet appareil ne peut pas décoder le son de cette vidéo.');
    return null;
  }
  if(file.size>180_000_000) {
    if(hasAudio) throw new Error('Choisis un média de moins de 180 Mo pour inclure sa piste sonore.');
    return null;
  }
  try {return await new OfflineAudioContext(2,1,48000).decodeAudioData(await file.arrayBuffer());}
  catch {
    if(hasAudio) throw new Error('Le son de ce format ne peut pas être réencodé ici.');
    return null;
  }
}

async function encodeAudio(buffer,cuts,muxer,signal) {
  const rate=buffer.sampleRate,channels=Math.min(buffer.numberOfChannels,2),planes=[];
  for(let i=0;i<channels;i++) planes.push(buffer.getChannelData(i));
  const options={codec:'opus',sampleRate:rate,numberOfChannels:channels,bitrate:128_000};
  if(!globalThis.AudioEncoder||!(await AudioEncoder.isConfigSupported(options)).supported) {
    throw new Error('L’encodeur du son Opus est indisponible sur cet appareil.');
  }
  let failure;
  const encoder=new AudioEncoder({output:(chunk,meta)=>muxer.addAudioChunk(chunk,meta),error:error=>{failure=error;}});
  let played=0;
  try {
    encoder.configure(options);
    for(const cut of cuts) {
      const first=Math.round(cut.start*rate/1000),last=Math.round(cut.end*rate/1000);
      for(let offset=first;offset<last;offset+=960) {
        signal?.throwIfAborted();
        if(failure) throw failure;
        const count=Math.min(960,last-offset),out=new Float32Array(count*channels);
        for(let i=0;i<channels;i++) out.set(planes[i].subarray(offset,offset+count),i*count);
        const segment=new AudioData({format:'f32-planar',sampleRate:rate,numberOfFrames:count,numberOfChannels:channels,
          timestamp:Math.round(played*1e6/rate),data:out});
        try {encoder.encode(segment);} finally {segment.close();}
        played+=count;
        if(encoder.encodeQueueSize>25) await encoder.flush();
      }
    }
    await encoder.flush();
    if(failure) throw failure;
  } finally {if(encoder.state!=='closed') encoder.close();}
}

export async function renderCut(url,book,cuts,preset,{signal,burnSubtitles,file,proxy=false,progress=()=>{}}={}) {
  if(!globalThis.VideoEncoder||!globalThis.VideoFrame) throw new Error('L’encodage vidéo est indisponible sur cet appareil.');
  const total=cutDuration(cuts);
  if(total>(proxy?600_000:120_000)) throw new Error(proxy?
    'La copie légère est limitée à dix minutes.' : 'Cet export local est limité à deux minutes par montage.');
  const {width,height,fps,bps}=preset;
  const options={codec:'vp8',width,height,bitrate:bps,framerate:fps,latencyMode:'quality',hardwareAcceleration:'prefer-software'};
  if(!(await VideoEncoder.isConfigSupported(options)).supported) throw new Error('L’encodage VP8 est indisponible sur cet appareil.');
  const video=await sourceVideo(url,signal);
  let encoder;
  try {
    const audio=await sourceAudio(file,video);
    const images=new Map(await Promise.all((book.titles||[]).filter(row=>row.image).map(async row=>{
      const image=new Image();
      image.src=row.image;
      await image.decode().catch(()=>{throw new Error('Un visuel de la timeline ne peut pas être lu.');});
      return [row.id,image];
    })));
    const target=new ArrayBufferTarget();
    const muxer=new Muxer({target,video:{codec:'V_VP8',width,height,frameRate:fps},
      ...(audio?{audio:{codec:'A_OPUS',sampleRate:audio.sampleRate,numberOfChannels:Math.min(2,audio.numberOfChannels)}}:{})});
    const canvas=document.createElement('canvas');
    canvas.width=width;canvas.height=height;
    const ctx=canvas.getContext('2d',{alpha:false});
    let failure;
    encoder=new VideoEncoder({output:(chunk,meta)=>muxer.addVideoChunk(chunk,meta),error:error=>{failure=error;}});
    encoder.configure(options);
    const count=Math.ceil(total*fps/1000);
    let offset=0,index=0;
    for(let i=0;i<count;i++) {
      signal?.throwIfAborted();
      if(failure) throw failure;
      const at=i*1000/fps;
      while(index<cuts.length-1&&at>=offset+cuts[index].end-cuts[index].start) {
        offset+=cuts[index].end-cuts[index].start;
        index++;
      }
      const cut=cuts[index];
      const seconds=(cut.start+at-offset)/1000;
      await seekVideo(video,seconds,signal);
      paintMontage(ctx,video,book,burnSubtitles,images);
      const timestamp=Math.round(at*1000);
      const duration=Math.round(Math.min(total,(i+1)*1000/fps)*1000)-timestamp;
      const frame=new VideoFrame(canvas,{timestamp,duration});
      try {encoder.encode(frame,{keyFrame:i%Math.max(1,fps*2)===0});} finally {frame.close();}
      if(encoder.encodeQueueSize>12) await encoder.flush();
      progress((i+1)/count*(audio ? .9 : 1));
    }
    await encoder.flush();
    if(failure) throw failure;
    if(audio) await encodeAudio(audio,cuts,muxer,signal);
    muxer.finalize();
    progress(1);
    return new Uint8Array(target.buffer);
  } finally {
    if(encoder&&encoder.state!=='closed') encoder.close();
    video.removeAttribute('src');video.load();
  }
}

export async function frameSheet(url,cuts,interval,{signal,progress=()=>{}}={}) {
  const points=[];
  let offset=0;
  for(const cut of cuts) {
    const length=cut.end-cut.start;
    const first=Math.ceil(offset/interval)*interval;
    for(let time=first;time<offset+length;time+=interval) {
      if(points.length>=40) throw new Error('Augmente l’intervalle pour obtenir au maximum 40 photogrammes.');
      points.push({source:cut.start+time-offset,label:timeLabel(time)});
    }
    offset+=length;
  }
  const video=await sourceVideo(url,signal);
  try {
    const columns=Math.min(4,points.length),width=240,height=155,pad=12;
    const canvas=document.createElement('canvas');
    canvas.width=columns*width+(columns+1)*pad;
    canvas.height=Math.ceil(points.length/columns)*(height+pad)+pad;
    const ctx=canvas.getContext('2d');
    ctx.fillStyle='#272139';ctx.fillRect(0,0,canvas.width,canvas.height);
    for(const [index,point] of points.entries()) {
      await seekVideo(video,point.source/1000,signal);
      const x=pad+index%columns*(width+pad),y=pad+Math.floor(index/columns)*(height+pad);
      sourceFrame(ctx,video,x,y,width,132);
      ctx.fillStyle='#f5eefe';ctx.font='600 13px ui-monospace, monospace';ctx.fillText(point.label,x,y+149);
      progress((index+1)/points.length);
    }
    const blob=await new Promise(resolve=>canvas.toBlob(resolve,'image/png'));
    if(!blob) throw new Error('La planche PNG n’a pas pu être générée.');
    return new Uint8Array(await blob.arrayBuffer());
  } finally {video.removeAttribute('src');video.load();}
}

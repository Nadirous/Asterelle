import { Muxer, ArrayBufferTarget } from 'webm-muxer';
import { GalaxyAtlas } from './galaxy-atlas.mjs';
import { indexNotes } from './model.mjs';
export const formats = {'16:9':[1280,720],'1:1':[720,720],'9:16':[720,1280]};
const frameRate = 60;
const yieldFrame = () => new Promise(resolve=>setTimeout(resolve,0));

export async function renderVideo({notes,palette,format,scene,seconds,signal,progress,size,flat=false,extras}) {
  if (!globalThis.VideoEncoder || !globalThis.VideoFrame) throw new Error('L’encodeur vidéo WebCodecs est indisponible sur cet appareil.');
  const [width,height] = size || formats[format];
  const options = {codec:'vp8',width,height,bitrate:3_800_000,framerate:frameRate,latencyMode:'quality',hardwareAcceleration:'prefer-software'};
  if (!(await VideoEncoder.isConfigSupported(options)).supported) throw new Error('L’encodeur VP8 est indisponible sur cet appareil.');
  const target = new ArrayBufferTarget();
  const muxer = new Muxer({target,video:{codec:'V_VP8',width,height,frameRate}});
  let encoderError;
  const encoder = new VideoEncoder({output:(chunk,meta)=>muxer.addVideoChunk(chunk,meta),error:error=>{encoderError=error;}});
  let atlas;
  try {
    const viewport={size:[width,height]};
    const create=flat=>new GalaxyAtlas(document.createElement('canvas'),null,{},{...viewport,flat});
    if(!flat) {
      try { atlas=create(false); } catch { atlas=create(true); }
    } else atlas=create(true);
    const start=performance.now();
    if(scene==='space'||scene==='morph') atlas.setMode('space',start);
    if(scene==='brain') atlas.setMode('brain',start);
    atlas.configure(notes,indexNotes(notes),palette,extras);
    if(scene==='growth') atlas.play(start);
    encoder.configure(options);
    const count=Math.round(seconds*frameRate);
    const transition=Math.floor(count*.24);
    for(let i=0;i<count;i++) {
      signal?.throwIfAborted();
      if(encoderError) throw encoderError;
      const t=i/Math.max(1,count-1);
      const now=start+i*1000/frameRate;
      if(scene==='morph'&&i===transition) atlas.setMode('brain',now);
      atlas.rotation.y=-.3+t*(scene==='brain'?1.25:.74);
      atlas.rotation.x=.025+.17*Math.sin(Math.PI*t);
      if(atlas.renderer?.getContext().isContextLost()) throw new Error('Le rendu graphique a été interrompu. Réessaie depuis l’Atlas.');
      atlas.renderFrame(now,true);
      const timestamp=Math.round(i*1e6/frameRate);
      const frame=new VideoFrame(atlas.canvas,{timestamp,duration:Math.round((i+1)*1e6/frameRate)-timestamp});
      try { encoder.encode(frame,{keyFrame:i%120===0}); } finally { frame.close(); }
      if(i%8===0) {
        while(encoder.encodeQueueSize>12 && !encoderError) {
          signal?.throwIfAborted();
          await yieldFrame();
        }
        progress?.(i+1,count);
        await yieldFrame();
      }
    }
    await encoder.flush();
    if(encoderError) throw encoderError;
    muxer.finalize();
    progress?.(count,count);
    return new Uint8Array(target.buffer);
  } finally {
    if(encoder.state!=='closed') encoder.close();
    atlas?.dispose();
  }
}

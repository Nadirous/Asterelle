export function wavPCM(blocks,sampleRate,channels=1) {
  const count=blocks.reduce((length,block)=>length+block.length,0);
  const bytes=new Uint8Array(44+count*2);
  const view=new DataView(bytes.buffer);
  bytes.set(new TextEncoder().encode('RIFF'),0);
  bytes.set(new TextEncoder().encode('WAVEfmt '),8);
  bytes.set(new TextEncoder().encode('data'),36);
  view.setUint32(4,bytes.length-8,true);
  view.setUint32(16,16,true);
  view.setUint16(20,1,true);
  view.setUint16(22,channels,true);
  view.setUint32(24,sampleRate,true);
  view.setUint32(28,sampleRate*2*channels,true);
  view.setUint16(32,2*channels,true);
  view.setUint16(34,16,true);
  view.setUint32(40,count*2,true);
  let sample=0;
  for(const block of blocks) {
    for(const level of block) {
      const clamped=Math.max(-1,Math.min(1,level));
      view.setInt16(44+sample*2,clamped<0?clamped*32768:clamped*32767,true);
      sample++;
    }
  }
  return bytes;
}

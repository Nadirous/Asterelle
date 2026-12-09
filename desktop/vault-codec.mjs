import {readFile} from 'node:fs/promises';

export async function openVaultCodec(location) {
  try {
    const {instance}=await WebAssembly.instantiate(await readFile(location));
    const {memory,reserve_input,output_pointer,clear_output,decode_markdown,encode_markdown}=instance.exports;
    if(!decode_markdown||!encode_markdown) return null;
    const decoder=new TextDecoder('utf-8',{fatal:true,ignoreBOM:true});
    function convert(old,edit) {
      const pointer=reserve_input(old.length+(edit?.length??0));
      new Uint8Array(memory.buffer,pointer,old.length).set(old);
      if(edit) new Uint8Array(memory.buffer,pointer+old.length,edit.length).set(edit);
      const length=edit?encode_markdown(old.length):decode_markdown();
      try {
        if(length<0) return null;
        return Buffer.from(new Uint8Array(memory.buffer,output_pointer(),length));
      } finally {clear_output();}
    }
    return {
      read(raw) {const result=convert(raw);return result===null?null:decoder.decode(result);},
      write(raw,text) {return convert(raw,Buffer.from(text));},
    };
  } catch {return null;}
}

export function separatorOf(text) {
  const separators=new Set();
  let quoted=false;
  for(const char of text) {
    if(char==='"') quoted=!quoted;
    else if(!quoted) {
      if(char==='\r'||char==='\n') break;
      if(['\t',';',','].includes(char)) separators.add(char);
    }
  }
  return separators.has('\t')?'\t':separators.has(';')?';':',';
}

export function rowsOf(text,separator) {
  const rows=[];
  let row=[],value='',quoted=false,closed=false,rowLine=1,line=1;
  for(let offset=0;offset<text.length;offset++){
    const char=text[offset];
    const newline=char==='\n'||char==='\r';
    if(quoted && char==='"'){
      if(text[offset+1]==='"'){value+='"';offset++;}
      else {quoted=false;closed=true;}
    } else if(quoted) {
      if(newline) {
        if(char==='\r'&&text[offset+1]==='\n') offset++;
        line++;
      }
      value+=newline?'\n':char;
    } else if(char===separator || newline) {
      row.push(value);
      value='';
      closed=false;
      if(newline) {
        rows.push({line:rowLine,cells:row});
        if(char==='\r'&&text[offset+1]==='\n') offset++;
        rowLine=++line;
        row=[];
      }
    } else if(closed) {
      if(char!==' ' && char!=='\t') throw new Error('Données inattendues après un guillemet, ligne '+line+'.');
    } else if(char==='"'&&!value.trim()) {value='';quoted=true;}
    else value+=char;
  }
  if(quoted) throw new Error('Un champ entre guillemets est incomplet, ligne '+rowLine+'.');
  if(value||row.length||closed) rows.push({line:rowLine,cells:[...row,value]});
  return rows.filter(row=>row.cells.some(cell=>cell.trim()));
}


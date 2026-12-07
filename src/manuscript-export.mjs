const xml=value=>String(value??'').replace(/[\x00-\x08\x0b\x0c\x0e-\x1f]/g,'').replace(/[&<>"']/g,char=>
  ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&apos;'}[char]));
const encode=text=>new TextEncoder().encode(text);
const decl='<?xml version="1.0" encoding="UTF-8"?>';
const xhtml='http://www.w3.org/1999/xhtml';
const office='http://schemas.openxmlformats.org/officeDocument/2006/relationships';
const w='http://schemas.openxmlformats.org/wordprocessingml/2006/main';

export function manuscriptBlocks(markdown) {
  const elements=[],notes=new Map();
  let paragraphs=[],code=null;
  const flush=()=>{if(paragraphs.length){elements.push({kind:'p',text:paragraphs.join(' ')});paragraphs=[];}};
  for(const line of markdown.replace(/\r\n?/g,'\n').split('\n')) {
    if(code) {
      if(line.trimStart().startsWith(code.delimiter)&&line.trim()===code.delimiter) {
        elements.push({kind:'code',text:code.rows.join('\n')});code=null;
      } else code.rows.push(line);
      continue;
    }
    const fence=/^\s*(`{3,}|~{3,})/.exec(line);
    if(fence){flush();code={delimiter:fence[1],rows:[]};continue;}
    const foot=/^\[\^([^\]\s]+)\]:\s*(.+)$/.exec(line);
    if(foot){flush();notes.set(foot[1],foot[2]);continue;}
    const heading=/^ {0,3}(#{1,6}) +(.+)/.exec(line);
    if(heading){flush();elements.push({kind:'h',level:heading[1].length,text:heading[2].replace(/\s+#+$/,'')});continue;}
    const quote=/^\s*>\s?(.*)/.exec(line),list=/^\s*(?:[-*+]|\d+\.)\s+(.+)/.exec(line);
    if(quote||list){flush();elements.push({kind:quote?'quote':'list',text:(quote||list)[1]});continue;}
    if(!line.trim()){flush();continue;}
    paragraphs.push(line.trim());
  }
  if(code) elements.push({kind:'code',text:code.rows.join('\n')});
  flush();
  return {elements,notes};
}

export async function makeEpub(title,source) {
  const {zipSync}=await import('three/addons/libs/fflate.module.js');
  const {elements,notes}=manuscriptBlocks(source);
  const names=[...notes.keys()];
  const noteText=(text,chapter)=>text.split(/(\[\^[^\]\s]+\])/g).map(part=>{
    const ref=/^\[\^([^\]]+)\]$/.exec(part),index=ref?names.indexOf(ref[1]):-1;
    return index>=0?'<a epub:type="noteref" href="notes.xhtml#n'+(index+1)+'">'+(index+1)+'</a>':xml(part);
  }).join('');
  const chapters=[];
  let active=[];
  for(const element of elements) {
    if(element.kind==='h'&&element.level<=2&&active.some(row=>row.kind!=='h')) {chapters.push(active);active=[];}
    active.push(element);
  }
  if(active.length) chapters.push(active);
  if(!chapters.length) chapters.push([{kind:'p',text:title}]);
  const files={'mimetype':encode('application/epub+zip'),
    'META-INF/container.xml':encode(decl+'<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container" version="1.0"><rootfiles>'+
      '<rootfile full-path="EPUB/package.opf" media-type="application/oebps-package+xml"/></rootfiles></container>')};
  const page=(name,body)=>decl+'<html xmlns="'+xhtml+'" xmlns:epub="http://www.idpf.org/2007/ops" xml:lang="fr"><head><title>'+
    xml(name)+'</title></head><body>'+body+'</body></html>';
  const labels=chapters.map((rows,index)=>rows.find(row=>row.kind==='h')?.text||'Partie '+(index+1));
  for(const [index,rows] of chapters.entries()) {
    const body=rows.map(element=>{
      const content=noteText(element.text,index+1);
      if(element.kind==='h') return '<h'+element.level+'>'+content+'</h'+element.level+'>';
      if(element.kind==='quote') return '<blockquote><p>'+content+'</p></blockquote>';
      if(element.kind==='list') return '<ul><li>'+content+'</li></ul>';
      if(element.kind==='code') return '<pre><code>'+xml(element.text)+'</code></pre>';
      return '<p>'+content+'</p>';
    }).join('');
    files['EPUB/chapitre-'+(index+1)+'.xhtml']=encode(page(labels[index],body));
  }
  if(notes.size) files['EPUB/notes.xhtml']=encode(page('Notes','<h1>Notes</h1>'+names.map((key,index)=>
    '<aside epub:type="footnote" id="n'+(index+1)+'"><p>'+xml(notes.get(key))+'</p></aside>').join('')));
  files['EPUB/nav.xhtml']=encode(page('Sommaire','<nav epub:type="toc" id="toc"><h1>Sommaire</h1><ol>'+
    labels.map((label,index)=>'<li><a href="chapitre-'+(index+1)+'.xhtml">'+xml(label)+'</a></li>').join('')+
    (notes.size?'<li><a href="notes.xhtml">Notes</a></li>':'')+'</ol></nav>'));
  files['EPUB/package.opf']=encode(decl+'<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="book-id">'+
    '<metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="book-id">urn:uuid:'+crypto.randomUUID()+'</dc:identifier>'+
    '<dc:title>'+xml(title)+'</dc:title><dc:language>fr</dc:language><meta property="dcterms:modified">'+new Date().toISOString().replace(/\.\d+Z$/,'Z')+
    '</meta></metadata><manifest><item id="nav" href="nav.xhtml" properties="nav" media-type="application/xhtml+xml"/>'+
    labels.map((_,index)=>'<item id="c'+(index+1)+'" href="chapitre-'+(index+1)+'.xhtml" media-type="application/xhtml+xml"/>').join('')+
    (notes.size?'<item id="notes" href="notes.xhtml" media-type="application/xhtml+xml"/>':'')+'</manifest><spine>'+
    labels.map((_,index)=>'<itemref idref="c'+(index+1)+'"/>').join('')+(notes.size?'<itemref idref="notes"/>':'')+'</spine></package>');
  return zipSync(files,{level:0});
}

export async function makeDocx(title,source) {
  const {zipSync}=await import('three/addons/libs/fflate.module.js');
  const {elements,notes}=manuscriptBlocks(source),names=[...notes.keys()];
  const textRun=content=>'<w:r><w:t xml:space="preserve">'+xml(content)+'</w:t></w:r>';
  const inline=content=>content.split(/(\[\^[^\]\s]+\])/g).map(piece=>{
    const ref=/^\[\^([^\]]+)\]$/.exec(piece),index=ref?names.indexOf(ref[1]):-1;
    return index>=0?'<w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteReference w:id="'+(index+1)+'"/></w:r>':textRun(piece);
  }).join('');
  const style=element=>element.kind==='h'?'Heading'+element.level:({quote:'Quote',code:'Code',list:'ListText'}[element.kind]||'Normal');
  const paragraph=entry=>'<w:p><w:pPr><w:pStyle w:val="'+style(entry)+'"/></w:pPr>'+
    (entry.kind==='list'?textRun('• '):'')+inline(entry.text)+'</w:p>';
  const doc=decl+'<w:document xmlns:w="'+w+'"><w:body>'+ (elements.length?elements:[{kind:'h',level:1,text:title}]).map(paragraph).join('')+
    '<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440"/></w:sectPr></w:body></w:document>';
  const pkg='http://schemas.openxmlformats.org/package/2006/relationships';
  const base='application/vnd.openxmlformats-officedocument.wordprocessingml.';
  const files={
    '[Content_Types].xml':encode(decl+'<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'+
      '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>'+
      '<Override PartName="/word/document.xml" ContentType="'+base+'document.main+xml"/>'+
      '<Override PartName="/word/styles.xml" ContentType="'+base+'styles+xml"/>'+
      (notes.size?'<Override PartName="/word/footnotes.xml" ContentType="'+base+'footnotes+xml"/>':'')+'</Types>'),
    '_rels/.rels':encode(decl+'<Relationships xmlns="'+pkg+'"><Relationship Id="rel1" Type="'+office+'/officeDocument" Target="word/document.xml"/></Relationships>'),
    'word/document.xml':encode(doc),
    'word/_rels/document.xml.rels':encode(decl+'<Relationships xmlns="'+pkg+'"><Relationship Id="rStyle" Type="'+office+'/styles" Target="styles.xml"/>'+
      (notes.size?'<Relationship Id="rNotes" Type="'+office+'/footnotes" Target="footnotes.xml"/>':'')+'</Relationships>'),
  };
  const makeStyle=(id,name,stuff='')=>'<w:style w:type="paragraph" w:styleId="'+id+'"><w:name w:val="'+name+'"/>'+stuff+'</w:style>';
  files['word/styles.xml']=encode(decl+'<w:styles xmlns:w="'+w+'">'+makeStyle('Normal','Normal')+
    Array.from({length:6},(_,i)=>makeStyle('Heading'+(i+1),'heading '+(i+1),
      '<w:pPr><w:keepNext/><w:outlineLvl w:val="'+i+'"/></w:pPr><w:rPr><w:b/><w:sz w:val="'+(36-i*3)+'"/></w:rPr>')).join('')+
    makeStyle('Quote','Quote','<w:pPr><w:ind w:left="600"/></w:pPr><w:rPr><w:i/></w:rPr>')+
    makeStyle('ListText','List paragraph','<w:pPr><w:ind w:left="360"/></w:pPr>')+
    makeStyle('Code','Code','<w:rPr><w:rFonts w:ascii="Consolas" w:hAnsi="Consolas"/></w:rPr>')+
    '<w:style w:type="character" w:styleId="FootnoteReference"><w:name w:val="Footnote Reference"/><w:rPr><w:vertAlign w:val="superscript"/></w:rPr></w:style></w:styles>');
  if(notes.size) files['word/footnotes.xml']=encode(decl+'<w:footnotes xmlns:w="'+w+'">'+
    '<w:footnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:footnote>'+
    '<w:footnote w:type="continuationSeparator" w:id="0"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:footnote>'+
    names.map((key,index)=>'<w:footnote w:id="'+(index+1)+'"><w:p><w:r><w:footnoteRef/></w:r>'+textRun(' '+notes.get(key))+'</w:p></w:footnote>').join('')+
    '</w:footnotes>');
  return zipSync(files);
}

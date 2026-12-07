export function sceneDisplay(value,objects) {
  const rows=value.rows||[];
  if(!Array.isArray(rows)||rows.length>48) throw new Error('Choisis jusqu’à 48 niveaux de détail.');
  const available=new Set(objects.map(item=>item.id));
  const result=[];
  const mains=new Set();
  for(const row of rows) {
    if(!available.has(row.main)||!available.has(row.low)) continue;
    const distance=Number(row.distance);
    if(row.main===row.low||!Number.isFinite(distance)||distance<1||distance>300||mains.has(row.main)) {
      throw new Error('Choisis deux volumes différents et une distance de 1 à 300 m pour chaque niveau de détail.');
    }
    mains.add(row.main);
    result.push({main:row.main,low:row.low,distance,hideSource:row.hideSource===true});
  }
  return {cull:value.cull===true,rows:result};
}

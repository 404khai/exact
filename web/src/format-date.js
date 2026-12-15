function $date(value,offset,style){
  if(!Number.isFinite(offset)||Math.abs(offset)>1080)return '';
  const key=typeof value==='string';
  if(key&&!/^\d{4}-\d\d-\d\d$/.test(value))return '';
  const wall=key?Date.parse(value):Math.trunc(value)+offset*60000;
  if(!(wall>=-62135596800000&&wall<=253402300799999))return '';
  const d=new Date(Math.floor(wall/86400000)*86400000);
  const iso=d.toISOString().slice(0,10);
  if(key&&iso!==value)return '';
  if(style==='iso')return iso;
  const month=['January','February','March','April','May','June','July','August','September','October','November','December'][d.getUTCMonth()];
  const year=d.getUTCFullYear();
  if(style==='month-year')return month+' '+year;
  const day=month.slice(0,3)+' '+d.getUTCDate();
  return style==='medium'?day+', '+year:day;
}

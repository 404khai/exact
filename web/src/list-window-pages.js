const windowPageKeys=new WeakMap();
function windowPageRows(view,keyFn,emit,site,nodeKey,regionId){
  const {chain,length,version,previous}=view,parentKey=site[0]||'';
  let regions=windowPageKeys.get(chain);
  if(!regions)windowPageKeys.set(chain,regions=new Map());
  let table=regions.get(regionId);
  if(!table||table.keyFn!==keyFn||table.version!==version&&table.version!==previous){
    table={keyFn,entries:[],counts:new Map()};
  }
  const {entries,counts}=table,start=entries.length;
  const src=[],raw=[],delta=new Map(),chunk={start,src,raw};
  for(let i=start;i<length;i++){
    const item=/*control.page-item*/,id=JSON.stringify(keyFn(item,site));
    const ordinal=delta.get(id)??counts.get(id)??0;
    delta.set(id,ordinal+1);
    raw.push(id+':'+ordinal);
    src.push(item);
  }
  // Preparation can still fail. Only the DOM patcher publishes the new key ordinals.
  const rows=Object.create(Array.prototype);
  rows.length=length;
  rows._page=table;
  rows._parent=parentKey;
  rows._publish=before=>{
    if(table.version!==version&&entries.length===start){
      for(const [id,count]of delta)counts.set(id,count);
      for(let i=start;i<length;i++)entries.push(chunk);
      table.version=version;
      regions.set(regionId,table);
    }
    return before._page===table&&before._parent===parentKey?before.length:0;
  };
  // Old windows keep their length and captured site. Only accessed positions need stubs.
  /*control.lazy-prefix*/
  return new Proxy(rows,{get(out,k){
    if(k in out||typeof k!=='string')return out[k];
    const i=Number(k);
    if(!Number.isInteger(i)||i<0||i>=length)return;
    const page=i<start?entries[i]:chunk,j=i-page.start,rk=page.raw[j];
    return out[i]={key:/*control.lazy-key*/,_i:j,_w:{src:page.src,raw:page.raw,emit,site}};
  }});
}

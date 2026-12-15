function windowKeep(state,rows,keys){
  const signature=JSON.stringify(keys);
  if(state.next===rows&&state.authoredKeys===signature)return;
  state.authoredKeys=signature;
  const requested=new Set(keys.filter(k=>k!=null).map(k=>JSON.stringify(k)+':0'));
  const pins=[];
  if(requested.size)for(let i=0;i<rows.length;i++){
    const row=rows[i],key=row._w?.raw[row._i]??windowItemKey(row.key);
    if(requested.delete(key))pins.push(i);
    if(!requested.size)break;
  }
  state.requestPins=pins.some(i=>!state.slots.has(i)||state.rows?.[i]?.key!==rows[i].key);
  const changed=state.authoredPins?.join()!==pins.join();
  state.authoredPins=pins;
  if(changed&&state.next===rows)windowBand(state.node,state);
}

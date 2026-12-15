function $selectIds(root,selector){
  if(!/^\[data-[a-z][a-z0-9]*(?:-[a-z][a-z0-9]*)*~="[^"\\\n\r\f]+"\]$/.test(selector))return [];
  const ids=[];
  for(const node of root.querySelectorAll(selector)){
    if(node.id&&!node.closest('[popover]:not(:popover-open),dialog:not([open])'))
      ids.push(node.id);
  }
  return ids;
}

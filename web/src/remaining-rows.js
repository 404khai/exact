function remainingRows(parent,from){
  const children=parent.children,old=new Map();
  for(let i=from;i<children.length;i++){
    const node=children[i],key=node.dataset.k;
    old.set(old.has(key)?Symbol():key,node);
  }
  return old;
}

// Field selections live on the control. Reader selections live on the document.
function attachSelection(n,type,run){
  if(n.matches('textarea,input')){
    const deliver=e=>{
      if(type==='select'&&n.hasAttribute('data-exact-editor')){
        const s=editorFacts(n);
        if(s)run({target:n,selection:[s.formats,s.mixed,s.link,s.unavailable,s.atom],stopPropagation(){}});
      }else run(e);
    };
    n.addEventListener(type,deliver);
    if(type==='select'&&n.hasAttribute('data-exact-editor')){
      for(const k of ['selectionchange','focus'])n.addEventListener(k,deliver);
    }
    return;
  }
  n.setAttribute('data-exact-selection','');
  n._readSelection=run;
}
document.addEventListener('selectionchange',e=>{
  if(e.target!==document)return;
  const sel=document.getSelection();
  const range=sel?.rangeCount?sel.getRangeAt(0):null;
  for(const node of r.querySelectorAll('[data-exact-selection]')){
    let value=['',0,0,[]];
    if(range?.intersectsNode(node)){
      const local=range.cloneRange();
      if(!node.contains(local.startContainer))local.setStart(node,0);
      if(!node.contains(local.endContainer))local.setEnd(node,node.childNodes.length);
      const prefix=document.createRange();
      prefix.setStart(node,0);
      function offset(container,pos,end){
        prefix.setEnd(container,pos);
        let i=prefix.toString().length;
        if(node._ranges){
          let last=0;
          for(const [length,a,b] of node._ranges){
            if(i<length||(i===length&&end))return a==null?last:Math.min(a+i,b);
            i-=length;
            if(b!=null)last=b;
          }
          return last;
        }
        return i;
      }
      const start=offset(local.startContainer,local.startOffset,false);
      const end=local.collapsed?start:offset(local.endContainer,local.endOffset,true);
      const rects=local.collapsed?[]:Array.from(local.getClientRects(),b=>[b.x,b.y,b.width,b.height,false,false]);
      value=[local.toString(),start,end,rects];
    }else if(!node._selected)continue;
    node._selected=value[1]!==value[2];
    node._readSelection({target:node,selection:value,stopPropagation(){}});
  }
});

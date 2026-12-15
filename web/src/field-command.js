function fieldCommand([method,id,...args],key){
  focusById(id,key,node=>{
    if(node.selectionStart==null||node.readOnly||node.disabled)return;
    if(method==='format'){
      if(node.hasAttribute('data-exact-editor'))formatEditor(node,...args);
      return;
    }
    const [text,start=node.selectionStart,end=node.selectionEnd,mode='preserve']=args;
    if(end<start)return;
    if(node.hasAttribute('data-exact-editor')){
      const copy=document.createElement('textarea');
      copy.value=node.value;
      copy.setSelectionRange(node.selectionStart,node.selectionEnd);
      copy.setRangeText(text,start,end,mode);
      replaceEditor(node,copy.value,[copy.selectionStart,copy.selectionEnd],start,end);
    }else{
      node.setRangeText(text,start,end,mode);
      node.dispatchEvent(new InputEvent('input',{bubbles:true,inputType:'insertReplacementText',data:text}));
    }
  });
}

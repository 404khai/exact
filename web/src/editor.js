// Send UTF-8 text to the shared Markdown engine. Its ranges are UTF-16.
function editorFacts(node,command='',arg=''){
  if(!liveReader?.edit)return;
  const encode=new TextEncoder(),source=encode.encode(node.value),name=encode.encode(command),value=encode.encode(arg);
  const split=source.length+name.length,total=split+value.length;
  const at=liveReader.prepare(total);
  if(!at)return;
  const bytes=new Uint8Array(liveReader.memory.buffer,at,total);
  bytes.set(source);bytes.set(name,source.length);bytes.set(value,split);
  const result=liveReader.edit(node.selectionStart,node.selectionEnd,source.length,split);
  if(result)return JSON.parse(new TextDecoder().decode(new Uint8Array(liveReader.memory.buffer,result,liveReader.size())));
}
function formatEditor(node,name,arg){
  if(!node.hasAttribute('data-exact-editor')||node.readOnly||node.disabled)return;
  const edit=editorFacts(node,name,arg);
  if(!edit?.replacements?.length)return;
  let text=node.value;
  for(const [from,to,replacement] of edit.replacements.reverse())
    text=text.slice(0,from)+replacement+text.slice(to);
  replaceEditor(node,text,edit.selection);
  return true;
}
// A browser insertion keeps one undo step, even for a multi-line edit.
// Restore the requested selection before the action receives input.
function replaceEditor(node,text,[start,end]){
  if(node.maxLength>=0&&text.length>node.maxLength)return;
  node.focus({preventScroll:true});
  if(document.activeElement!==node)return;
  node.setSelectionRange(0,node.value.length);
  let inserted=false;
  function select(e){
    if(e.target===node){inserted=true;node.setSelectionRange(start,end)}
  }
  window.addEventListener('input',select,true);
  try{document.execCommand?.('insertText',false,text)}
  finally{window.removeEventListener('input',select,true)}
  if(!inserted){
    node.value=text;
    node.setSelectionRange(start,end);
    node.dispatchEvent(new InputEvent('input',{bubbles:true,inputType:'insertReplacementText',data:text}));
  }
}

// Run after the field's own key handler so an app can cancel any shortcut.
function editorKey(e){
  if(e.defaultPrevented||e.isComposing||e.altKey||e.target.composing)return;
  const mod=e.ctrlKey!==e.metaKey,key=e.key.toLowerCase();
  const command=mod?(e.shiftKey?(key==='x'&&'strike'):(key==='b'?'bold':key==='i'&&'italic')):
    !e.ctrlKey&&!e.shiftKey&&key==='enter'&&'newline';
  if(command&&formatEditor(e.target,command))e.preventDefault();
}
r.addEventListener('focusin',e=>{
  if(e.target.hasAttribute('data-exact-editor'))e.target.addEventListener('keydown',editorKey);
},true);

function previewText(text,value){
  const old=text.data;
  if(old===value)return;
  let end=old.length,next=value.length;
  if(Math.min(end,next)<4096){text.data=value;return;}
  while(end&&next&&old.charCodeAt(end-1)===value.charCodeAt(next-1)){
    end--;
    next--;
  }
  const common=Math.min(end,next);
  const tail=common-64;
  let start=tail>0&&value.startsWith(old.slice(0,tail))?tail:0;
  while(start<common&&old.charCodeAt(start)===value.charCodeAt(start))start++;
  text.replaceData(start,end-start,value.slice(start,next));
}

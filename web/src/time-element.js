queueMicrotask(()=>{
  const dates=new Map(),fallback=new WeakMap(),selector='time[data-exact-epoch]';
  const relative=new Intl.RelativeTimeFormat(undefined,{style:'short'});
  const current=new Intl.RelativeTimeFormat(undefined,{numeric:'auto'}).format(0,'second');
  let wake;
  function update(){
    clearTimeout(wake);
    const now=Date.now();
    let deadline=Infinity;
    for(const node of r.querySelectorAll(selector)){
      const epoch=Number(node.dataset.exactEpoch),format=node.dataset.exactTime||'date-medium';
      const prior=fallback.get(node);
      // A view patch can insert fresh fallback rows alongside our text.
      if(prior&&node.childNodes.length>1)prior.label.remove();
      if(!(epoch>=-62135596800000&&epoch<=253402300799999)){
        node.removeAttribute('datetime');
        if(prior&&node.firstChild===prior.label)node.replaceChildren(...prior.children);
        fallback.delete(node);
        continue;
      }
      const date=new Date(epoch),iso=date.toISOString(),delta=epoch-now;
      if(node.dateTime!==iso)node.dateTime=iso;
      let label;
      if(format==='relative'){
        const minutes=Math.ceil(delta/60000),n=Math.abs(minutes);
        const [unit,size]=n<60?['minute',1]:n<1440?['hour',60]:n<43200?['day',1440]:n<525600?['month',43200]:['year',525600];
        const count=Math.round(n/size);
        label=n?relative.format(Math.sign(minutes)*count,unit):current;
        // The next minute that changes the rounded value or crosses a unit boundary.
        const limit={minute:60,hour:1440,day:43200,month:525600,year:Infinity}[unit];
        const next=minutes>0?Math.max(size-1,Math.ceil((count-.5)*size)-1):-Math.min(limit,Math.ceil((count+.5)*size));
        deadline=Math.min(deadline,epoch-next*60000);
      }else if(format==='timer'||format==='countdown'){
        const down=format==='countdown',s=down?Math.max(0,Math.ceil(delta/1000)):Math.floor(Math.abs(delta)/1000);
        const pad=n=>String(n).padStart(2,'0');
        label=(s>=3600?Math.floor(s/3600)+':':'')+pad(Math.floor(s/60)%60)+':'+pad(s%60);
        if(!down||s>0){
          const next=down?epoch-(s-1)*1000:delta>0&&s?epoch-s*1000+1:epoch+(s+1)*1000;
          deadline=Math.min(deadline,next);
        }
      }else{
        const [kind,style]=format.split('-');
        if(!dates.has(format))dates.set(format,new Intl.DateTimeFormat(undefined,{[kind+'Style']:style}));
        label=dates.get(format).format(date);
      }
      if(!prior||node.firstChild!==prior.label){
        const text=document.createTextNode(label);
        fallback.set(node,{label:text,children:[...node.childNodes]});
        node.replaceChildren(text);
      }else if(prior.label.data!==label)prior.label.data=label;
    }
    if(!document.hidden&&Number.isFinite(deadline))wake=setTimeout(update,Math.min(2147483647,Math.max(1,deadline-Date.now())));
  }
  new MutationObserver(changes=>{
    if(changes.some(c=>c.target.matches(selector)||[...c.addedNodes,...c.removedNodes].some(n=>n.nodeType===1&&(n.matches(selector)||n.querySelector(selector)))))update();
  }).observe(r,{subtree:true,childList:true,attributeFilter:['data-exact-epoch','data-exact-time']});
  document.addEventListener('visibilitychange',()=>{dates.clear();update()});
  update();
});

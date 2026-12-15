function routeArrive(visit){
  /*native-pop{*/entry/*}else{*/const entry/*}native-pop*/=historyEntry();
  requestAnimationFrame(()=>{
    const active=/*embed{*/r.getRootNode()/*}else{*/document/*}embed*/.activeElement;
    if(routeTop()!==visit||historyEntry()!==/*native-pop{*/entry/*}else{*/entry/*}native-pop*/||active?.isConnected&&!active.matches('body,[inert],[inert] */*arrival.cover*/')/*arrival.overlay*/)return;
    const pane=/*arrival.pane*/;
    const heading=pane?.querySelector(':scope>header :is(h1,h2,h3,h4,h5,h6,[role=heading])');
    const node=routeVisible(heading)?heading:pane;
    if(routeVisible(node)){
      if(!node.hasAttribute('tabindex'))node.tabIndex=-1;
      node.focus({preventScroll:true});
    }
  });
}
/*stack-hash{*//* A deep link can arrive before its target. Check after accepted turns until
the target mounts. User input and Back take priority over a pending jump. */
let routeAnchor,anchorFrame,anchorNode;
for(const type of ['pointerdown','keydown','wheel'])
  r.addEventListener(type,()=>routeAnchor=anchorNode=null,{capture:true,passive:true});
function routeJump(changed,hash){
  if(changed){
    routeAnchor=anchorNode=null;
    if(hash)try{routeAnchor=decodeURIComponent(hash)}catch{routeAnchor=hash}
  }
  if(!routeAnchor||anchorFrame||anchorNode?.isConnected)return;
  anchorFrame=requestAnimationFrame(()=>{
    anchorFrame=0;
    if(!routeAnchor||!r.isConnected)return;
    const node=r.getRootNode().getElementById(routeAnchor);
    if(!r.contains(node)||!routeVisible(node)||node.closest('[aria-busy=true]'))return;
    /* Follow remounts only while no other control has claimed focus. */
    if(anchorNode&&document.activeElement!==document.body){routeAnchor=anchorNode=null;return}
    anchorNode=node;
    if(node.tabIndex<0&&!node.hasAttribute('tabindex'))node.tabIndex=-1;
    node.focus({preventScroll:true});
    node.scrollIntoView();
  });
}
/*}else{*//*}stack-hash*/

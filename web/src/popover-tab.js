r.addEventListener('keydown',e=>{
  if(e.key!=='Tab'||e.ctrlKey||e.altKey||e.metaKey||e.isComposing||e.defaultPrevented)return;
  const panel=e.target.closest?.('[popover]:popover-open');
  if(panel?.dataset.uiFocusCycle!=='true'||!r.contains(panel))return;
  const stops=[...panel.querySelectorAll('a[href],button,input,select,textarea,summary,[tabindex],[contenteditable]')]
    .filter(n=>n.tabIndex>=0&&!n.matches(':disabled')&&!n.closest('[inert]')&&n.closest('[popover]')===panel
      &&n.getClientRects().length&&getComputedStyle(n).visibility==='visible')
    .sort((a,b)=>(a.tabIndex||Infinity)-(b.tabIndex||Infinity));
  if(e.target!==(e.shiftKey?stops[0]:stops.at(-1)))return;
  e.preventDefault();
  if(!e.shiftKey)stops[0].focus();
});

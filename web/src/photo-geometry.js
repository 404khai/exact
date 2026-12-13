// Transform geometry is measured before applying the photo's own translate and scale.
export async function mountPhotoMotion(root) {
  const motion = await mountMotion(root);
  const selector = '[data-transformdragfor]';
  const bindings = new Map(), boxes = new Set();
  const edges = ['paddingTop','paddingRight','paddingBottom','paddingLeft',
    'borderTopWidth','borderRightWidth','borderBottomWidth','borderLeftWidth'];
  const near = (a,b) => Math.abs(a-b) <= 1/64;
  let owner;

  function targetFor(handle) {
    const name = handle.getAttribute('data-transformdragfor');
    if (!name || handle.closest('[inert],[disabled]')) return;
    let target;
    for (let node = handle.parentElement; node && root.contains(node); node = node.parentElement) {
      if (node.id !== name) continue;
      if (target) return;
      target = node;
    }
    return target;
  }

  function dimensions(target) {
    const clip = target.parentElement;
    if (!target.getClientRects().length || !clip?.getClientRects().length) return;
    const box = getComputedStyle(target), port = getComputedStyle(clip);
    if (box.boxSizing !== 'border-box' || port.overflowX !== 'hidden' || port.overflowY !== 'hidden') return;

    if (![box,port].every(style => edges.every(key => parseFloat(style[key]) === 0))) return;
    const size = [box.width, box.height, port.width, port.height].map(parseFloat);
    if (!size.every(n => Number.isFinite(n) && n >= 0)) return;
    if (!near(size[0],size[2]) || !near(size[1],size[3])) return;
    const [cx,cy] = box.transformOrigin.split(' ').map(parseFloat);
    if (!near(cx,size[0]/2) || !near(cy,size[1]/2)) return;
    const shift = box.translate === 'none' ? [] : box.translate.split(' ');
    if (shift.length > 2 || shift.some(v => !v.endsWith('px'))) return;
    const scale = box.scale === 'none' ? [1] : box.scale.split(' ').map(Number);
    if (scale.length > 2 || !scale.every(v => Number.isFinite(v) && v > 0 && v === scale[0])) return;
    if (![box,port].every(style => style.transform === 'none' && ['none','0deg'].includes(style.rotate))) return;
    const targetRect = target.getBoundingClientRect(), clipRect = clip.getBoundingClientRect();
    const [x=0,y=0] = shift.map(parseFloat);
    if (near(targetRect.x+targetRect.width/2-x,clipRect.x+clipRect.width/2) &&
        near(targetRect.y+targetRect.height/2-y,clipRect.y+clipRect.height/2)) return size;
  }

  function publish() {
    const sizes = new Map();
    for (const {target} of bindings.values()) {
      if (!sizes.has(target)) sizes.set(target, dimensions(target));
    }
    if (!sizes.get(owner)) owner = [...sizes].find(([,size]) => size)?.[0];
    for (const [handle,binding] of bindings) {
      if (binding.target !== owner) { binding.last = null; continue; }
      const size = sizes.get(owner);
      if (handle.$tgeometry && root.contains(handle) && targetFor(handle) === owner &&
          !binding.last?.every((n,i) => n === size[i])) {
        binding.last = size;
        handle.$tgeometry(...size);
      }
    }
  }

  const resized = new ResizeObserver(publish);
  function sync() {
    const mounted = new Set(), watched = new Set();
    for (const handle of root.querySelectorAll(selector)) {
      const target = targetFor(handle), clip = target?.parentElement;
      if (!clip) continue;
      mounted.add(handle);
      watched.add(target);
      watched.add(clip);
      const key = handle.getAttribute('data-k'), old = bindings.get(handle);
      if (old?.target !== target || old.clip !== clip || old.key !== key) bindings.set(handle,{target,clip,key});
    }
    for (const handle of bindings.keys()) if (!mounted.has(handle)) bindings.delete(handle);
    for (const node of boxes) if (!watched.has(node)) { resized.unobserve(node); boxes.delete(node); }
    for (const node of watched) if (!boxes.has(node)) { resized.observe(node,{box:'border-box'}); boxes.add(node); }
    publish();
  }

  const mounts = new MutationObserver(records => {
    let stylesChanged = false;
    for (const record of records) {
      if (record.type === 'attributes' && ['style','class','hidden'].includes(record.attributeName)) {
        stylesChanged ||= boxes.has(record.target) || !!record.target.querySelector(selector);
      } else if (record.type === 'attributes' || [...record.addedNodes,...record.removedNodes]
          .some(node => node.nodeType === 1 && (node.matches(selector) || node.querySelector(selector)))) {
        sync();
        return;
      }
    }
    if (stylesChanged) publish();
  });
  mounts.observe(root,{subtree:true, childList:true, attributes:true,
    attributeFilter:['data-transformdragfor','id','data-k','inert','disabled','style','class','hidden']});
  sync();
  return {...motion, close() {
    mounts.disconnect();
    resized.disconnect();
    bindings.clear();
    boxes.clear();
    owner = null;
    motion.close();
  }};
}

// Transform geometry is measured before applying the photo's own translate and scale.
export async function mountPhotoMotion(root) {
  const motion = await mountMotion(root);
  const selector = '[data-transformdragfor]';
  const bindings = new Map(), boxes = new Set();
  const edges = ['paddingTop','paddingRight','paddingBottom','paddingLeft',
    'borderTopWidth','borderRightWidth','borderBottomWidth','borderLeftWidth'];
  const near = (a,b) => Math.abs(a-b) <= 1/64;
  let owner, input;

  function targetFor(handle) {
    const name = handle.getAttribute('data-transformdragfor');
    if (!name || handle.closest('[inert],[disabled],[hidden]')) return;
    let target;
    for (let node = handle.parentElement; node && root.contains(node); node = node.parentElement) {
      if (node.id !== name) continue;
      if (target) return;
      target = node;
    }
    return target;
  }

  function supportsInput(handle,target) {
    for (let node = handle; node; node = node.parentElement) {
      const style = getComputedStyle(node);
      if (style.visibility !== 'visible' || style.transform !== 'none' || style.perspective !== 'none' ||
          !['none','0deg'].includes(style.rotate) || Number(style.zoom || 1) !== 1) return false;
      if (node !== target && ((style.scale !== 'none' && !style.scale.split(' ').every(v => Number(v) === 1)) ||
          (style.translate !== 'none' && !style.translate.split(' ').every(v => parseFloat(v) === 0)))) return false;
    }
    return true;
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
    if (!sizes.get(owner)) {
      const next = [...sizes].find(([,size]) => size)?.[0];
      if (owner !== next) {
        input?.close();
        owner = next;
        input = owner && photoInput(motion, owner, handle => {
          const binding = bindings.get(handle);
          if (binding?.target === owner && binding.clip === owner.parentElement &&
              binding.key === handle.getAttribute('data-k') && binding.targetKey === owner.getAttribute('data-k') &&
              binding.clipKey === binding.clip.getAttribute('data-k') && targetFor(handle) === owner) return binding;
        }, handle => dimensions(owner) && supportsInput(handle,owner));
      }
    }
    input?.validate(true);
    for (const [handle,binding] of bindings) {
      if (binding.target !== owner) { releaseTouch(handle,binding); binding.last = null; continue; }
      if (binding.touch === undefined) {
        binding.touch = handle.style.touchAction;
        handle.style.touchAction = 'none';
      }
      const size = sizes.get(owner);
      if (handle.$tgeometry && root.contains(handle) && targetFor(handle) === owner &&
          !binding.last?.every((n,i) => n === size[i])) {
        binding.last = size;
        handle.$tgeometry(...size);
      }
    }
  }

  function releaseTouch(handle,binding) {
    if (binding.touch === undefined) return;
    if (handle.style.touchAction === 'none') handle.style.touchAction = binding.touch;
    delete binding.touch;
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
      const targetKey = target.getAttribute('data-k'), clipKey = clip.getAttribute('data-k');
      if (old?.target !== target || old.clip !== clip || old.key !== key || old.targetKey !== targetKey || old.clipKey !== clipKey) {
        if (old) releaseTouch(handle,old);
        bindings.set(handle,{target,clip,key,targetKey,clipKey});
      }
    }
    for (const [handle,binding] of bindings) if (!mounted.has(handle)) {
      releaseTouch(handle,binding);
      bindings.delete(handle);
    }
    for (const node of boxes) if (!watched.has(node)) { resized.unobserve(node); boxes.delete(node); }
    for (const node of watched) if (!boxes.has(node)) { resized.observe(node,{box:'border-box'}); boxes.add(node); }
    publish();
  }

  const mounts = new MutationObserver(records => {
    let stylesChanged = false;
    for (const record of records) {
      if (record.attributeName === 'style' && input?.ownsStyle(record.target)) continue;
      if (record.type === 'attributes' && ['style','class'].includes(record.attributeName)) {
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
    input?.close();
    for (const [handle,binding] of bindings) releaseTouch(handle,binding);
    bindings.clear();
    boxes.clear();
    owner = null;
    motion.close();
  }};
}

function photoInput(motion, target, eligible, measure) {
  const engine = motion.engine, gestures = engine.gestureProgram;
  const node = motion.registerView(target);
  const program = gestures.registerPhotoDrag(node);
  if (!program) { motion.removeView(node); throw Error('photo gesture registration refused'); }
  const pointers = new Set(), saved = new Map(), painted = new Map();
  let handle, binding, origin, lastPaint;
  function restore() {
    for (const [property, value] of painted) {
      if (target.style.getPropertyValue(property) === value) {
        const [authored, priority] = saved.get(property);
        target.style.setProperty(property, authored, priority);
      }
    }
    painted.clear();
    lastPaint = null;
  }
  function clear() {
    for (const id of pointers) {
      if (target.hasPointerCapture(id)) target.releasePointerCapture(id);
    }
    pointers.clear();
    handle = binding = null;
    saved.clear();
  }
  function cancel() {
    if (!handle) return;
    for (const id of pointers) gestures.cancelPointer(id);
    restore();
    clear();
  }
  function validate(checkPath = false) {
    if (!handle) return;
    const box = target.parentElement?.getBoundingClientRect();
    if (eligible(handle) !== binding || (checkPath && !measure(handle)) || !box || ['x','y','width','height'].some(p => box[p] !== origin[p]) ||
        [...painted].some(([key, value]) => target.style.getPropertyValue(key) !== value)) cancel();
  }
  function sample(event, phase) {
    validate();
    if (phase === 0) {
      const hit = event.target.closest?.('[data-transformdragfor]');
      const candidate = hit && eligible(hit);
      if (!candidate || event.button !== 0 || pointers.size >= 2 ||
          event.target.closest('button,a,input,textarea,select,[contenteditable],[role="button"],[data-exact-gesture]') ||
          (handle && handle !== hit) || (!handle && !event.isPrimary)) return;
      if (!handle) {
        if (!measure(hit)) return;
        binding = candidate;
        handle = hit;
        origin = target.parentElement.getBoundingClientRect();
        const style = getComputedStyle(target);
        for (const p of ['translate','scale']) saved.set(p,[target.style.getPropertyValue(p),target.style.getPropertyPriority(p)]);
        engine.observe(node,[style.translate,style.scale,0,1,null,null]);
        engine.flush();
      }
      pointers.add(event.pointerId);
    } else if (!pointers.has(event.pointerId)) return;
    return {clientX:event.clientX-origin.x-origin.width/2, clientY:event.clientY-origin.y-origin.height/2};
  }
  const detach = gestures.attachProgram(target,program,{
    handleBinding: {
      node, sample,
      receiver() {
        const receiver = handle && eligible(handle) === binding ? handle : null;
        restore();
        return receiver;
      },
      afterSample(event, phase) {
        if (phase >= 2) pointers.delete(event.pointerId);
        if (phase >= 3) cancel();
        else if (!pointers.size) { restore(); clear(); }
      },
    },
    onPresent(event) {
      if (event.node === node && saved.has(event.property)) {
        painted.set(event.property,target.style.getPropertyValue(event.property));
        lastPaint = target.style.cssText;
      }
    },
    onEvent(event) {
      if (event.node === node && event.kind === 'cancelled') restore();
    },
  });
  return {validate, ownsStyle(element) {
    return element === target && lastPaint != null && target.style.cssText === lastPaint;
  }, close() { cancel(); detach(); motion.removeView(node); }};

}

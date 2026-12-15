// Scenarios share a browser driver. Controls and labels are the only application interface.
function check(ok, message) {
  if (!ok) throw Error(message);
}

export function verifyMoves({ids, cursor, unread, rows}, count, arrivals) {
  check(ids.length === count && ids.every((id, i) => id === i + 1), 'Skipped or repeated selection ' + ids);
  check(cursor === count, 'Wrong active conversation');
  check(unread === 100 + arrivals, 'Wrong unread count');
  check(rows === 200, 'Unexpected page length');
}

async function hold(page, count) {
  const {evaluate, call} = page;
  await evaluate(`{
    const target=node('current');
    window.moves=[];
    new MutationObserver(()=>moves.push(Number(text('current'))))
      .observe(target,{childList:true,characterData:true,subtree:true});
    node('start').focus();
  }`);
  const j = {key: 'j', code: 'KeyJ', windowsVirtualKeyCode: 74};
  const start = performance.now(),
    pending = [];
  let arrivals = 0;
  for (let i = 0; i < count; i++) {
    const delay = start + (i * 1000) / 60 - performance.now();
    if (delay > 0) await Bun.sleep(delay);
    if (i % 5 === 2) {
      pending.push(evaluate("node('deliver').click()"));
      arrivals++;
    }
    pending.push(call('Input.dispatchKeyEvent', {type: 'keyDown', ...j, autoRepeat: i > 0, text: 'j'}));
  }
  await Promise.all(pending);
  await call('Input.dispatchKeyEvent', {type: 'keyUp', ...j});
  await page.frame();
  const result = await evaluate(
    `({ids:moves,cursor:+text('current'),unread:+text('unread'),rows:+text('count')})`,
  );
  verifyMoves(result, count, arrivals);
  return {moves: count, arrivals, wallMs: performance.now() - start};
}

export const scenarios = {
  busy: (page, full) => hold(page, full ? 120 : 20),
  storm,
  mutate,
  resize,
  rich,
  session,
  pressure,
};

// The browser rounds event-to-paint durations. Keep dispatch age and frame
// intervals separate so an old input and a slow handler are distinguishable.
export function watch() {
  const samples = {},
    recent = [],
    incidents = [];
  let frame, last;
  const record = (kind, ms, event, detail) => {
    const group = (samples[kind] ??= {n: 0, over16: 0, over33: 0, over50: 0, max: 0});
    group.n++;
    group.max = Math.max(group.max, ms);
    if (ms < 16) return;
    group.over16++;
    if (ms >= 33) group.over33++;
    if (ms >= 50) group.over50++;
    incidents.push({kind, ms, event, at: performance.now(), recent: recent.slice(), ...detail});
  };
  const input = (e) => {
    if (!e.isTrusted) return;
    recent.push([e.type, e.target?.dataset?.testid, e.timeStamp]);
    if (recent.length > 4) recent.shift();
    record('dispatch', performance.now() - e.timeStamp, e.type);
  };
  for (const name of ['keydown', 'input', 'wheel', 'click']) addEventListener(name, input, true);
  const tick = (time) => {
    // A single regular refresh on a 60 Hz display is not a missed frame.
    if (last && time - last > 24) record('frameGap', time - last, 'animation');
    last = time;
    frame = requestAnimationFrame(tick);
  };
  frame = requestAnimationFrame(tick);
  const observers = [];
  for (const type of ['event', 'long-animation-frame']) {
    if (!PerformanceObserver.supportedEntryTypes.includes(type)) continue;
    const collect = (entries) => {
      for (const e of entries) {
        if (type === 'event') {
          if (!e.interactionId) continue;
          record('eventToPaint', e.duration, e.name, {
            id: e.interactionId,
            start: e.startTime,
            queued: e.processingStart - e.startTime,
            handler: e.processingEnd - e.processingStart,
          });
        } else {
          record('longFrame', e.duration, e.name, {
            start: e.startTime,
            scripts: e.scripts.map((s) => [s.invoker, s.duration, s.forcedStyleAndLayoutDuration]),
          });
        }
      }
    };
    const observer = new PerformanceObserver((entries) => collect(entries.getEntries()));
    observer.observe({type, durationThreshold: 16});
    observers.push(() => {
      collect(observer.takeRecords());
      observer.disconnect();
    });
  }
  window.takeIncidents = () => incidents.splice(0);
  window.stopWatching = () => {
    cancelAnimationFrame(frame);
    for (const stop of observers) stop();
    for (const name of ['keydown', 'input', 'wheel', 'click']) removeEventListener(name, input, true);
    return {samples, incidents};
  };
}

export function verify(scenario, data) {
  switch (scenario) {
    case 'search':
      check(data.term === data.query && data.query !== '', 'Obsolete reply');
      check(
        data.ids.join(',') ===
          Array.from({length: 200}, (_, i) => i)
            .filter((i) => String(i).includes(data.query))
            .join(','),
        'Incorrect search results',
      );
      break;
    case 'mutate':
      check(
        data.before === data.after && data.before === data.expected,
        'Lost scroll anchor ' + [data.n, data.before, data.after, data.expected],
      );
      check(
        data.ids.length === 200 && data.ids.every((id, i) => id === i - data.n),
        'Wrong insert or removal',
      );
      check(data.height === data.wanted, 'Row did not resize');
      break;
    case 'resize':
      check(data.widths[0] === (data.width >= 840 ? 160 : 68), 'Wrong folder width');
      check(
        data.widths.every((w) => w > 0) && Math.abs(data.widths.reduce((a, b) => a + b) - data.width) < 2,
        'Three panes do not fit',
      );
      check(data.draft === 'Pending' && data.focused && data.caret === 3, 'Draft or selection lost');
      break;
    case 'rich':
      check(
        data.count === 80 && data.images === 80 && data.end && data.bold && data.italic,
        'Conversation content is missing or clipped',
      );
      break;
    case 'session':
      check(Number.isFinite(data.started) && data.origin === data.started, 'Session document changed');
      check(data.focused && data.search === '' && data.remote === '', 'Search did not reset');
      check(
        data.cursor === 0 && data.rows === 200 && data.closed && data.draft === data.expected,
        'Session drifted ' + JSON.stringify(data),
      );
      break;
    case 'pressure':
      check(data.first > 0 && data.last > data.first, 'Background worker made no progress');
      break;
    default:
      throw Error('Unknown scenario ' + scenario);
  }
}

const ids =
  "Array.from(node('rows').querySelectorAll('[data-testid^=row-]'),el=>Number(el.dataset.testid.slice(4)))";
async function storm({call, evaluate, wait, frame}, full) {
  await evaluate(`{
    const original = fetch;
    window.replies = [];
    window.fetch = (url,opts) => {
      const q=new URL(url,location.href).searchParams.get("q");
      if(q===null) return original(url,opts);
      return new Promise(done=>replies.push({q, finish:()=>done(Response.json({term:q}))}));
    };
    node('search').focus();
  }`);
  const terms = ['1', '12', '123', '12', '1', '17', '179', '17'];
  let sent = 0;
  const rounds = full ? 8 : 1;
  for (let i = 0; i < rounds; i++) {
    if (i) {
      await evaluate("node('search').select()");
    }
    for (const [j, term] of terms.entries()) {
      if (j > 0 && term.length < terms[j - 1].length) {
        for (const type of ['keyDown', 'keyUp'])
          await call('Input.dispatchKeyEvent', {
            type,
            key: 'Backspace',
            code: 'Backspace',
            windowsVirtualKeyCode: 8,
          });
      } else await call('Input.insertText', {text: term.at(-1)});
      await wait('replies.length === ' + ++sent);
      check((await evaluate('replies.at(-1).q')) === term, 'Wrong outstanding search');
    }
    await evaluate('replies.at(-1).finish()');
    await wait("text('remote')==='17'");
    for (let j = sent - 2; j >= sent - terms.length; j--) {
      await evaluate('replies[' + j + '].finish()');
      await evaluate('new Promise(r=>setTimeout(r,0))');
      verify('search', await evaluate(`({term:text('remote'),query:node('search').value,ids:${ids}})`));
    }
    await frame();
  }
  return {requests: sent, stale: sent - rounds};
}

async function mutate({evaluate, frame, call, wait}, full) {
  await evaluate("node('rows').scrollTop=320");
  await frame();
  const point = await evaluate(`(() => {
    const rect=node('rows').getBoundingClientRect();
    window.hit=()=>document.elementFromPoint(rect.x+40,rect.y+12)?.closest('[data-testid^=row-]')?.dataset.testid;
    return {x:rect.x+40,y:rect.y+12};
  })()`);
  const steps = full ? 36 : 6;
  for (let n = 1; n <= steps; n++) {
    const deltaY = (Math.floor((n - 1) / 3) % 2 ? -1 : 1) * 32;
    const top = await evaluate("node('rows').scrollTop");
    await call('Input.dispatchMouseEvent', {type: 'mouseWheel', ...point, deltaX: 0, deltaY});
    await wait("node('rows').scrollTop === " + (top + deltaY));
    const before = await evaluate('hit()');
    await evaluate("node('deliver').click();node('expand-18').click()");
    await frame();
    const data = await evaluate(`({after:hit(),ids:${ids},height:node('row-18').offsetHeight})`);
    verify('mutate', {
      ...data,
      n,
      before,
      expected: 'row-' + ((top + deltaY) / 32 - (n - 1)),
      wanted: n % 2 ? 64 : 32,
    });
  }
  return {steps};
}

async function resize({call, size, evaluate, frame}, full) {
  await evaluate("node('draft').focus()");
  await call('Input.insertText', {text: 'Pending'});
  await evaluate("node('draft').setSelectionRange(3,3)");
  const steps = full ? 120 : 12;
  for (let i = 0; i < steps; i++) {
    const width = 600 + Math.abs((i % 20) - 10) * 48;
    await size(width, 620 + (i % 10) * 12);
    await frame();
    verify(
      'resize',
      await evaluate(`({width:innerWidth,widths:['folders','rows','reader']
      .map(id=>node(id).getBoundingClientRect().width),focused:document.activeElement===node('draft'),
      caret:node('draft').selectionStart,draft:text('preview')})`),
    );
  }
  return {steps};
}

export function timeline() {
  return new Response(
    '<svg xmlns="http://www.w3.org/2000/svg" width="136" height="32"><rect width="136" height="32" fill="#e8f1fa"/><path d="M4 16H132" stroke="#2959a0"/><circle cx="32" cy="16" r="6" fill="#183655"/><circle cx="92" cy="16" r="6" fill="#268470"/></svg>',
    {headers: {'Content-Type': 'image/svg+xml'}},
  );
}

async function rich({click, wait, evaluate, frame}, full) {
  const samples = [];
  for (let i = 0; i < (full ? 8 : 1); i++) {
    const start = performance.now();
    await click('open');
    await wait("!!node('message-79')");
    const count = await evaluate(`(async()=>{
      const root=node('conversation');
      const images=root.querySelectorAll('img');
      for(let top=0;top<root.scrollHeight;top+=root.clientHeight){
        root.scrollTop=top;
        await afterPaint();
      }
      root.scrollTop=root.scrollHeight;
      await afterPaint();
      await Promise.all([...images].map(img=>img.decode()));
      return [...images].filter(img=>img.naturalWidth===136).length;
    })()`);
    await frame();
    samples.push(performance.now() - start);
    const content = await evaluate(`(()=>{
      const root=node('conversation'), last=node('message-79');
      const styles=Array.from(last.querySelectorAll('*'),el=>getComputedStyle(el));
      return {count:root.querySelectorAll('[data-testid^=message-]').length,
        end:last.textContent.includes('Reply 79 to thread 0') && root.scrollTop>0 &&
          Math.abs(last.getBoundingClientRect().bottom-root.getBoundingClientRect().bottom)<2,
        bold:styles.some(s=>+s.fontWeight>=700), italic:styles.some(s=>s.fontStyle==='italic')};
    })()`);
    verify('rich', {...content, images: count});
    await click('open');
    await wait("!node('conversation')");
  }
  return {openToReadyMs: samples};
}

async function session({evaluate, call, frame, click, wait, recordTimings}, full) {
  const ms = Number(process.env.EXACT_INBOX_SOAK_MS ?? (full ? 60000 : 1000));
  check(Number.isInteger(ms) && ms > 0 && ms <= 3600000, 'Expected 1 to 3600000 ms');
  const started = await evaluate('performance.timeOrigin');
  const memory = [],
    recorded = [],
    start = performance.now();
  let cycles = 0,
    next = 0;
  const sample = async () => {
    // Keep the recorder out of the page's retained heap as the session grows.
    const {incidents, timings} = await evaluate('({incidents:takeIncidents(), timings:takeTimings()})');
    recordTimings(timings);
    for (const incident of incidents) recorded.push(incident);
    const heap = await call('Runtime.getHeapUsage'),
      dom = await call('Memory.getDOMCounters');
    memory.push({elapsed: performance.now() - start, cycles, heap: heap.usedSize, dom, started});
  };
  while (performance.now() - start < ms || cycles < 2) {
    if (performance.now() - start >= next) {
      await sample();
      next += Math.max(500, ms / 120);
    }
    await evaluate("node('pick-4').click()");
    await click('open');
    await wait("node('message-79')?.textContent.includes('thread 4')");
    await evaluate("node('draft').focus();node('draft').select()");
    const expected = 'Update ' + cycles;
    await call('Input.insertText', {text: expected});
    await click('open');
    await evaluate("node('start').click();node('search').focus()");
    // Both terms match twelve rows. The last answer cannot satisfy this wait.
    const term = cycles % 2 ? '18' : '19';
    await call('Input.insertText', {text: term});
    await wait("text('remote')===" + JSON.stringify(term));
    await evaluate("node('search').select()");
    for (const type of ['keyDown', 'keyUp'])
      await call('Input.dispatchKeyEvent', {
        type,
        key: 'Backspace',
        code: 'Backspace',
        windowsVirtualKeyCode: 8,
      });
    await frame();
    verify('session', {
      expected,
      started,
      ...(await evaluate(`({
        origin:performance.timeOrigin, cursor:+text('current'), rows:+text('count'),
        closed:!node('conversation'), draft:text('preview'), search:node('search').value,
        remote:text('remote'), focused:document.activeElement===node('search')
      })`)),
    });
    cycles++;
  }
  await sample();
  return {cycles, memory, recorded};
}

async function pressure(page, full) {
  const {evaluate, wait} = page;
  await evaluate(`{
    window.laps=0;
    const work=()=>{
      const bytes=new Uint8Array(48*1024*1024);
      bytes.fill(1);
      let total=0;
      function cycle(){
        for(let i=0;i<bytes.length;i+=64)total+=bytes[i]++;
        postMessage(total);
        setTimeout(cycle,0);
      }
      cycle();
    };
    const url=URL.createObjectURL(new Blob(['('+work+')()'],{type:'text/javascript'}));
    window.background=new Worker(url);
    background.onmessage=()=>laps++;
    URL.revokeObjectURL(url);
  }`);
  try {
    await wait('laps>=2');
    const first = await evaluate('laps');
    const result = await hold(page, full ? 120 : 20);
    const last = await evaluate('laps');
    verify('pressure', {first, last});
    return {...result, workerPasses: last - first};
  } finally {
    await evaluate('background.terminate()');
  }
}

export function respond(request) {
  const params = new URL(request.url).searchParams;
  if (params.has('timeline')) return timeline();
  return Response.json({term: params.get('q')});
}

export async function measure(page, scenario, full) {
  await page.evaluate('(' + watch.toString() + ')()');
  const before = await page.metrics();
  const {recorded, ...result} = await scenarios[scenario](page, full);
  await page.frame();
  const after = await page.metrics();
  const trace = await page.evaluate('stopWatching()');
  if (recorded) trace.incidents = recorded.concat(trace.incidents);
  return {
    scenario,
    ...result,
    trace,
    taskMs: 1000 * (after.TaskDuration - before.TaskDuration),
    scriptMs: 1000 * (after.ScriptDuration - before.ScriptDuration),
    layoutMs: 1000 * (after.LayoutDuration - before.LayoutDuration),
  };
}

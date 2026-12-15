import {expect, test} from 'bun:test';
import {full, suite} from './browser.mjs';

const codes = {Enter: 13, Escape: 27, Tab: 9, F13: 124, '/': 191, End: 35, Home: 36};
function key(page, name) {
  const printable = name.length === 1;
  const event = {key: name, code: name === '/' ? 'Slash' : printable ? 'Key' + name.toUpperCase() : name,
    windowsVirtualKeyCode: codes[name] ?? name.toUpperCase().charCodeAt(0)};
  return Promise.all([
    page.call('Input.dispatchKeyEvent', {...event, type: 'keyDown',
      text: printable ? name : name === 'Enter' ? '\r' : undefined}),
    page.call('Input.dispatchKeyEvent', {...event, type: 'keyUp'}),
  ]);
}

// Queue the whole burst before observing any response. Settling between keys hides a lost first move.
const burst = (page, ...names) => Promise.all(names.map(name => key(page, name)));
const snapshot = page => page.evaluate(`[text("cursor"), text("count"), document.activeElement.dataset.testid,
  node("query")?.value ?? null, text("mode")]`);

test('inbox routes queued input across a focus change', async () => {
  await suite.run('inbox', async page => {
    expect(await page.evaluate("document.activeElement === node('home')")).toBe(true);
    await burst(page, '/', 'j');
    expect(await snapshot(page)).toEqual(['0', '0', 'query', 'j', 'Search']);
    await burst(page, 'Escape', 'j', 'j', 'j', 'j');
    const afterFour = ['4', '200', 'home', null, 'Inbox'];
    expect(await snapshot(page)).toEqual(afterFour);
    await burst(page, 'Home', '/');
    await page.call('Input.imeSetComposition', {text: 'j', selectionStart: 1, selectionEnd: 1});
    expect(await snapshot(page)).toEqual(['0', '0', 'query', 'j', 'Search']);
    await burst(page, 'Escape', 'j', 'j', 'j', 'j');
    expect(await snapshot(page)).toEqual(afterFour);
    await burst(page, 'Home', '/');
    await page.click('dismiss');
    await burst(page, 'j', 'j', 'j', 'j');
    expect(await snapshot(page)).toEqual(afterFour);

    // Simulate a field that still owns the first key after dismissal.
    await burst(page, 'Home', '/');
    await page.evaluate(`addEventListener('keydown', function stale(event) {
      if (event.key !== 'j') return;
      removeEventListener('keydown', stale, true);
      event.stopImmediatePropagation();
    }, true)`);
    await burst(page, 'Escape', 'j', 'j', 'j', 'j');
    const stale = await snapshot(page);
    expect(stale).not.toEqual(afterFour);
    expect(stale[0]).toBe('3');
  });
}, 60000);

function summary(values) {
  const ordered = [...values].sort((a, b) => a - b);
  const at = p => ordered[Math.ceil(p * ordered.length) - 1] ?? null;
  return {n: values.length, p50: at(.5), p95: at(.95), max: at(1)};
}

test('inbox preserves row identity through replacement, selection, archive and undo', async () => {
  await suite.run('inbox', async page => {
    await page.click('switch');
    expect(await snapshot(page)).toEqual(['50000', '200', 'home', null, 'Updates']);
    await burst(page, 'End', 'j', 'x', 'j', 'x', 'e');
    expect(await snapshot(page)).toEqual(['99800', '198', 'home', null, 'Updates']);
    await page.frame();
    expect(await page.evaluate("[99800,99801,99802,99803].map(id => !!node('thread-' + id))"))
      .toEqual([true, false, false, true]);
    await burst(page, 'z', 'a');
    expect(await page.evaluate("text('checked')")).toBe('200');
    await key(page, 'e');
    expect(await page.evaluate("text('count')")).toBe('0');
    await burst(page, 'z', 'Home', '/');
    await page.call('Input.insertText', {text: 'invoice'});
    expect(await snapshot(page)).toEqual(['50000', '40', 'query', 'invoice', 'Search']);
    await page.wait("node('thread-50013')?.ariaLabel === 'Invoice #50013'");
    await page.click('thread-50013');
    expect(await snapshot(page)).toEqual(['50013', '200', 'home', null, 'Updates']);
    await page.click('next');
    expect(await page.evaluate("text('cursor')")).toBe('50200');
    await page.click('prev');
    expect(await page.evaluate("text('cursor')")).toBe('50000');
  });
}, 60000);

for (const commands of [127, 2000]) {
  test('inbox executes the visible winner once from ' + commands + ' commands', async () => {
    await suite.run('inbox', async page => {
      await page.click('home');
      const open = [], rank = [], execute = [];
      const label = 'Apply label ' + (commands - 1);
      for (let i = 1; i <= (full ? 20 : 3); i++) {
        const start = performance.now();
        await key(page, 'p');
        const opened = performance.now();
        expect(await page.evaluate("document.activeElement === node('query')")).toBe(true);
        const edit = performance.now();
        await page.call('Input.insertText', {text: label});
        expect(await page.evaluate("text('winner')")).toBe(label);
        const ranked = performance.now();
        await key(page, 'Enter');
        expect(await page.evaluate("[text('runs'),text('label'),document.activeElement.dataset.testid]"))
          .toEqual([String(i), label, 'home']);
        open.push(opened - start);
        rank.push(ranked - edit);
        execute.push(performance.now() - ranked);
      }
      await burst(page, 'p', 'j', 'Enter');
      expect(await page.evaluate("text('mode')")).toBe('Commands');
      await burst(page, 'Escape', 'j', 'j', 'j', 'j');
      expect(await snapshot(page)).toEqual(['4', '200', 'home', null, 'Inbox']);
      return {commands, firstOpenMs: open.shift(), repeatOpenMs: summary(open),
        rankAndReadMs: summary(rank), executeAndReadMs: summary(execute)};
    }, {transform: code => code.replace('range(127)', 'range(' + commands + ')')});
  }, 60000);
}

test('inbox key repeat catches up in both directions without dropping a move', async () => {
  await suite.run('inbox', async page => {
    await page.click('home');
    await page.evaluate(`{
      window.held = [];
      addEventListener('keydown', event => held.push([event.repeat, performance.now() - event.timeStamp]), true);
    }`);
    const repeats = [];
    for (const period of [75, 30]) {
      const count = full ? Math.floor(5000 / period) : 6;
      for (const direction of ['j', 'k']) {
        const event = {key: direction, code: 'Key' + direction.toUpperCase(),
          windowsVirtualKeyCode: direction.toUpperCase().charCodeAt(0)};
        const cpu = await page.metrics();
        const start = performance.now(), pending = [], late = [];
        for (let i = 0; i < count; i++) {
          const due = start + period * i;
          if (performance.now() < due) await Bun.sleep(due - performance.now());
          late.push(performance.now() - due);
          pending.push(page.call('Input.dispatchKeyEvent', {...event, type: 'keyDown',
            text: direction, autoRepeat: i > 0}));
        }
        const released = performance.now();
        pending.push(page.call('Input.dispatchKeyEvent', {...event, type: 'keyUp'}));
        await Promise.all(pending);
        expect(await page.evaluate("text('cursor')")).toBe(String(direction === 'j' ? count : 0));
        const drainMs = performance.now() - released;
        const presses = await page.evaluate('held.splice(0)');
        expect(presses.map(([repeat]) => repeat)).toEqual(Array.from({length: count}, (_, i) => i > 0));
        repeats.push({direction, period, count, drainMs, driverLateMs: summary(late),
          inputAgeMs: summary(presses.map(([, age]) => age)),
          rendererTaskMs: ((await page.metrics()).TaskDuration - cpu.TaskDuration) * 1000});
      }
    }
    return {repeats};
  });
}, 60000);

test('inbox first useful command and verified label and handler edits', async () => {
  await suite.run('inbox', async (page, restart, {build, buildMs}) => {
    const edits = [];
    for (const edit of ['initial', 'restart', 'label', 'handler']) {
      const changed = edit === 'label' || edit === 'handler';
      const compileMs = changed ? await build(code => {
        const renamed = code.replace('text "Actions"', 'text "Run"');
        return edit === 'handler' ? renamed.replace('cursor = cursor + 1', 'cursor = cursor + 2') : renamed;
      }) : edit === 'initial' ? buildMs : 0;
      if (edit !== 'initial') page = await restart();
      expect(await page.evaluate("[text('palette'),text('count'),node('thread-0').getBoundingClientRect().height]"))
        .toEqual([changed ? 'Run' : 'Actions', '200', 36]);
      const readyMs = await page.evaluate('performance.now()');
      expect(await page.evaluate("document.activeElement === node('home')")).toBe(true);
      const start = performance.now();
      await key(page, 'j');
      expect(await page.evaluate("text('cursor')")).toBe(edit === 'handler' ? '2' : '1');
      const acceptedMs = performance.now() - start;
      await page.frame();
      edits.push({edit, compileMs, readyMs, acceptedMs, usableMs: await page.evaluate('performance.now()')});
    }
    return {edits};
  });
}, 60000);

// Vary displayed rows without changing the page or its subjects. The extra cases are
// real branches in the app's key handler. U+E000 starts the private-use area.
function variant(rows, bindings) {
  return source => {
    const keys = Array.from({length: bindings}, (_, i) =>
      '      if k == "' + (i ? String.fromCharCode(0xe000 + i) : 'b') + '"\n        revision = revision + 1');
    // This experiment controls the number of mounted rows independently of the viewport.
    return source.replace('virtualized=true ', '').replace('estimated-item-height=36 ', '')
      .replace('for t in visible key=', 'for t in visible.slice(0, ' + rows + ') key=')
      .replace('text (active.toString())', 'text "•"')
      .replace('  action released', [...keys, '  action released'].join('\n'));
  };
}

test('inbox pairs unbound keys after highlight, text and eligibility changes', async () => {
  for (const rows of full ? [1, 5, 10, 20, 40, 60] : [5, 60]) {
    for (const bindings of full ? [0, 25, 100] : [25]) {
      await suite.run('inbox', async page => {
        await page.click('home');
        expect(await page.evaluate("document.querySelectorAll('[data-testid^=thread-]').length")).toBe(rows);
        await page.evaluate(`{
          window.samples = [];
          let start;
          addEventListener('keydown', () => { start = performance.now(); }, true);
          node('mail').addEventListener('keydown', e => {
            if (e.key === 'F13') samples.push(performance.now() - start);
          });
          window.writes = 0;
          new MutationObserver(batch => writes += batch.length)
            .observe(node('mail'), {subtree:true,childList:true,characterData:true,attributes:true});
        }`);
        const row = "node('thread-0').style.backgroundColor";
        const original = await page.evaluate(row);
        const inspect = () => page.evaluate(`[${row},text('revision'),node('archive').disabled,writes]`);
        const pairs = {};
        for (const change of ['highlight', 'text', 'disabled']) {
          for (let i = 0; i < (full ? 30 : 4); i++) {
            await key(page, change === 'highlight' ? (i % 2 ? 'k' : 'j') : change === 'text' ? 't' : 'd');
            const state = await inspect();
            if (change === 'highlight') expect(state[0] === original).toBe(i % 2 === 1);
            if (change === 'text') expect(state[1]).toBe('v' + (i + 1));
            if (change === 'disabled') expect(state[2]).toBe(i % 2 === 0);
            await burst(page, 'F13', 'F13');
            expect(await inspect()).toEqual(state);
          }
          const times = await page.evaluate('samples.splice(0)');
          expect(times.length).toBe(full ? 60 : 8);
          const first = times.filter((_, i) => !(i % 2)), next = times.filter((_, i) => i % 2);
          pairs[change] = {first: summary(first), next: summary(next), delta: summary(first.map((v, i) => v - next[i]))};
        }
        const rev = await page.evaluate("text('revision')");
        await key(page, 'b');
        expect((await page.evaluate("text('revision')")) !== rev).toBe(bindings > 0);
        await page.evaluate("node('search').focus()");
        await key(page, 'Tab');
        expect(await page.evaluate('document.activeElement.dataset.testid')).toBe('archive');
        await key(page, 'd');
        await key(page, 'Tab');
        expect(await page.evaluate('document.activeElement.dataset.testid')).toBe('undo');
        await page.evaluate("node('search').focus()");
        await burst(page, 'e', 'Tab');
        expect(await page.evaluate("[document.activeElement.dataset.testid,text('count')]")).toEqual(['undo', '200']);
        return {rows, bindings, dispatchMs: pairs};
      }, {transform: variant(rows, bindings)});
    }
  }
}, 180000);

function watchScroll() {
  const list = node('rows'), rect = list.getBoundingClientRect();
  list.scrollTop = 720;
  const intervals = [], ages = [];
  let frame, pixels = 0, last, created = 0;
  const observer = new MutationObserver(records => {
    for (const r of records) created += r.addedNodes.length;
  });
  observer.observe(list, {childList: true});
  list.addEventListener('wheel', e => {
    ages.push(performance.now() - e.timeStamp);
    pixels += e.deltaY;
  }, {passive: true});
  function tick(t) {
    if (last) intervals.push(t - last);
    last = t;
    frame = requestAnimationFrame(tick);
  }
  tick();
  window.finish = () => {
    cancelAnimationFrame(frame);
    observer.disconnect();
    return {pixels, intervals, ages, added: created, offset: list.scrollTop};
  };
  return {x: Math.round(rect.left + rect.width / 2), y: Math.round(rect.top + 90)};
}

test('inbox sustained wheel movement preserves the thread under the pointer', async () => {
  for (const detailed of full ? [true, false] : [true]) {
    for (const inside of full ? [false, true] : [true]) {
      for (const updates of [false, true]) {
        for (const speed of full ? [24, 90] : [24]) {
          await suite.run('inbox', async page => {
            const point = await page.evaluate('(' + watchScroll + ')()');
            await page.call('Input.dispatchMouseEvent', {type: 'mouseMoved', ...(inside ? point : {x: 4, y: 4})});
            await page.frame();
            const n = full ? 360 : 24;
            const batch = [], cpu = await page.metrics(), start = performance.now();
            let inserts = 0, distance = 0;
            for (let i = 0; i < n; i++) {
              const delay = start + i * 1000 / 120 - performance.now();
              if (delay > 0) await Bun.sleep(delay);
              if (updates && i % 40 === 12) {
                batch.push(page.evaluate("node('receive').click()"));
                inserts++;
              }
              // Reverse before the edge so clamping cannot mask a lost delta.
              const deltaY = (Math.floor(i / 40) % 2 ? -1 : 1) * speed;
              distance += deltaY;
              batch.push(page.call('Input.dispatchMouseEvent', {type: 'mouseWheel', ...point, deltaX: 0, deltaY}));
            }
            await Promise.all(batch);
            await page.frame();
            await page.frame();
            const wallMs = performance.now() - start;
            const result = await page.evaluate('finish()');
            const taskMs = ((await page.metrics()).TaskDuration - cpu.TaskDuration) * 1000;
            expect(result.pixels).toBe(distance);
            expect(result.offset).toBe(720 + distance + 36 * inserts);
            const id = Math.floor((720 + distance + 90) / 36);
            const target = await page.evaluate(`document.elementFromPoint(${point.x},${point.y}).closest('button').dataset.testid`);
            expect(target).toBe('thread-' + id);
            const {root} = await page.call('DOM.getDocument');
            const {nodeId} = await page.call('DOM.querySelector', {nodeId: root.nodeId, selector: '[data-testid="' + target + '"]'});
            const {nodes} = await page.call('Accessibility.getPartialAXTree', {nodeId, fetchRelatives: false});
            expect(nodes[0].name.value.endsWith(' #' + id)).toBe(true);
            for (const type of ['mousePressed', 'mouseReleased']) {
              await page.call('Input.dispatchMouseEvent', {type, ...point, button: 'left', clickCount: 1});
            }
            expect(await page.evaluate("text('cursor')")).toBe(String(id));
            return {speed, detailed, inside, inserts, n, wallMs, rendererBusy: taskMs / wallMs, distance,
              frameMs: summary(result.intervals), inputAgeMs: summary(result.ages), added: result.added};
          }, {transform: source => detailed ? source : source.replace(/ +text \(checked.includes\(t.id\).*\n +text t.sender.*\n/, '')});
        }
      }
    }
  }
}, 180000);

// Keep network declarations out of the offline mobile fixture.
function synced(source) {
  return source.replace('component App', `type Answer = { term: string }

source lookup(term: string) -> Answer:
  url "https://workload.example/note?q={term}"

component App`).replace('  derive visible =', `  resource answer = lookup(query) when mode == "Search" && query != "" as shape Answer else empty()
  derive filterTerm = pending(answer) || answer.term == "" ? query : answer.term
  derive visible =`).replace('includes(query.toLowerCase())', 'includes(filterTerm.toLowerCase())')
    .replace('      list virtualized', `      text answer.term testId="remote"
      text \`\${pending(answer)}\` testId="pending"
      list virtualized`);
}

test('inbox search accepts only the latest reply during an import', async () => {
  await suite.run('inbox', async page => {
    const {evaluate, wait, click, frame} = page;
    await click('search');
    await evaluate(`{
      window.requests = [];
      window.fetch = (url, {signal}) => new Promise(done => {
        const term = new URL(url, location.href).searchParams.get('q');
        requests.push({term, signal, finish: () => done(Response.json({term}))});
      });
      window.blanks = 0;
      new MutationObserver(() => { if (!Number(text('count'))) blanks++; })
        .observe(node('mail'), {childList:true, subtree:true, characterData:true});
    }`);
    const start = performance.now();
    await key(page, 'i');
    expect(await evaluate("node('query').value")).toBe('i');
    const echoMs = performance.now() - start;
    await evaluate("for(let i=0; i<4; i++) node('receive').click()");
    await page.call('Input.dispatchKeyEvent', {type:'keyDown', key:'Backspace', code:'Backspace', windowsVirtualKeyCode:8});
    await page.call('Input.dispatchKeyEvent', {type:'keyUp', key:'Backspace', code:'Backspace', windowsVirtualKeyCode:8});
    expect(await evaluate("[node('query').value,text('count')]")).toEqual(['', '200']);
    await page.call('Input.insertText', {text: 'agenda'});
    await evaluate("for(let i=0; i<4; i++) node('receive').click()");
    await wait('requests.length >= 2');
    expect(await evaluate('requests.map(r => [r.term,r.signal.aborted])')).toEqual([['i',true], ['agenda',false]]);
    await evaluate('requests[1].finish()');
    await wait("text('remote') === 'agenda' && text('pending') === 'false'");
    const latestMs = performance.now() - start;
    await evaluate('requests[0].finish()');
    await frame();
    expect(await evaluate("[text('remote'),text('pending'),blanks,requests.length]")).toEqual(['agenda','false',0,2]);
    const expected = [...Array.from({length: 8}, (_, i) => 100007 - i), ...Array.from({length: 192}, (_, i) => i)]
      .filter(i => Math.floor(i / 3) % 5 === 3).map(i => 'Agenda #' + i);
    expect(await evaluate("Number(text('count'))")).toBe(expected.length);
    // Read every result from its mounted slot, including rows below the initial viewport.
    const labels = await evaluate(`(async () => {
      const list = node('rows'), seen = [];
      const step = list.clientHeight;
      if (!step) throw Error('Search list has no viewport');
      for (let y = 0; y < list.scrollHeight; y += step) {
        list.scrollTop = y;
        await afterPaint();
        for (const row of list.querySelectorAll('[data-testid^=thread-]')) {
          const top = row.getBoundingClientRect().top - list.getBoundingClientRect().top + list.scrollTop;
          seen[Math.round(top / 36)] = row.ariaLabel;
        }
      }
      return seen;
    })()`);
    expect(labels).toEqual(expected);
    return {echoMs, latestMs};
  }, {transform: synced});
}, 30000);

test('inbox cancels an obsolete draft retry and lets a current retry finish', async () => {
  const attempts = [];
  const api = async request => {
    const {title} = await request.json();
    attempts.push(title);
    return title === 'latest' && attempts.filter(t => t === title).length === 2
      ? Response.json({title}) : new Response('', {status: 503});
  };
  await suite.run('inbox-retry', async ({evaluate, wait, click, frame}) => {
    for (const title of ['undo', 'superseded', 'latest']) {
      await evaluate(`{
        const field = node('draft');
        field.value = '${title}';
        field.dispatchEvent(new InputEvent('input', {bubbles:true}));
      }`);
      await click('send');
      await wait("text('retry') === 'true'");
      if (title === 'undo') {
        await click('cancel');
        await frame();
        await evaluate('wakes = 0');
        await Bun.sleep(650);
        expect(await evaluate("[node('draft').value,text('retry'),wakes]")).toEqual(['','false',0]);
        expect(attempts).toEqual(['undo']);
      }
    }
    await wait("text('confirmed') === 'latest'");
    await frame();
    await evaluate('wakes = 0');
    const quietMs = full ? 60000 : 650;
    await Bun.sleep(quietMs);
    expect(await evaluate("[text('confirmed'),wakes]")).toEqual(['latest',0]);
    expect(attempts).toEqual(['undo', 'superseded', 'latest', 'latest']);
    return {name: 'inbox-retry', quietMs, attempts};
  }, {api, idle: true});
}, 90000);

test('inbox bounds mounted buttons and preserves focus while scrolling', async () => {
  await suite.run('inbox', async page => {
    const {evaluate, frame} = page;
    const mounted = () => evaluate("document.querySelectorAll('[data-testid^=thread-]').length");
    expect(await evaluate("node('rows').scrollHeight")).toBe(200 * 36);
    const mountedBefore = await mounted();
    expect(mountedBefore).toBeLessThan(24);
    await evaluate("window.firstThread = node('thread-0'); firstThread.focus(); node('rows').scrollTop = 3600");
    await frame();
    expect(await evaluate("[document.activeElement === firstThread,firstThread.dataset.testid,!!node('thread-101')]"))
      .toEqual([true,'thread-0',true]);
    const mountedAfter = await mounted();
    expect(mountedAfter).toBeLessThan(24);
    await page.click('thread-101');
    expect(await evaluate("text('cursor')")).toBe('101');
    return {mountedBefore, mountedAfter};
  });
}, 30000);

test('inbox recycles button rows without republishing the same collection size', async () => {
  await suite.run('inbox', async page => {
    const {evaluate, frame} = page;
    await evaluate(`{
      window.oldSlots = new Set(node('rows').querySelectorAll('[aria-posinset]'));
      window.sizeWrites = 0;
      const watcher = new MutationObserver(entries => sizeWrites += entries.length);
      for (const slot of oldSlots) {
        watcher.observe(slot, {attributes:true, attributeFilter:['aria-setsize']});
        slot.firstElementChild.setAttribute('data-retired', '1');
      }
      node('rows').scrollTop = 3600;
    }`);
    await frame();
    expect(await evaluate(`[oldSlots.has(node('thread-101').parentElement),
      node('thread-101').hasAttribute('data-retired'), sizeWrites]`)).toEqual([true, false, 0]);
    await page.click('thread-101');
    await page.evaluate("node('archive').click()");
    await frame();
    await evaluate("node('rows').scrollTop=1800");
    await frame();
    expect(await evaluate(`[...node('rows').querySelectorAll('[aria-posinset]')]
      .map(slot => slot.getAttribute('aria-setsize')).filter(size => size !== '199')`)).toEqual([]);
    expect(await evaluate("node('thread-51').parentElement.getAttribute('aria-setsize')")).toBe('199');
  });
});

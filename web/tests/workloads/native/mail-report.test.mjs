import {expect, test} from 'bun:test';

// The optimized AppKit window can run on a different host from the browser driver.
const samples = {repeat_j_30ms: 40, repeat_j_60hz: 120, tab_rows: 50, escape: 96};

function check(report) {
  const {actions} = report;
  if (!report.worker || !report.covers_viewport || report.sweep_gaps !== 0 ||
      report.missed_moves !== 0 || report.key_loop_rebuilds !== 0 || report.tracking_areas !== 1) {
    throw Error('Incomplete viewport, missed move or rebuilt key loop');
  }
  for (const [name, count] of Object.entries(samples)) {
    const {n, work} = actions[name];
    if (n !== count || work.published !== count || work.created !== 0) throw Error('Wrong work for ' + name);
  }
  if (actions.f13.n !== 24 || actions.f13.work.published !== 0) throw Error('Unbound key published a scene');
  for (const [name, count] of Object.entries({scroll: 240, flick: 120, sweep: 400})) {
    if (actions[name].n !== count) throw Error('Incomplete ' + name);
  }
}

const path = process.env.EXACT_INBOX_APPKIT_REPORT;
if (path) {
  test('inbox native AppKit navigation, row recycling and sustained scroll', async () => {
    const report = await Bun.file(path).json();
    check(report);
    expect(() => check({...report, missed_moves: 1})).toThrow('missed move');
    expect(() => check({...report, sweep_gaps: 1})).toThrow('viewport');
    const actions = structuredClone(report.actions);
    actions.repeat_j_60hz.work.published--;
    expect(() => check({...report, actions})).toThrow('repeat_j_60hz');
    console.info('WORKLOAD ' + JSON.stringify({name: 'inbox-appkit', ...report}));
  });
}

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { scanOrder, scanTogether, StatusChecks } from './status-checks.ts';

test('a startup scan and a resumed dependent share the live result in either order', async () => {
  for (const verified of [false, true]) {
    const checks = new StatusChecks();
    let reads = 0;
    const read = async (current: () => boolean) => {
      reads++;
      assert.ok(current());
      return verified;
    };
    const first = checks.check('settings', read);
    const second = checks.check('settings', read);
    assert.deepEqual(await Promise.all([first, second]), [verified, verified]);
    assert.equal(reads, 1);
    await checks.check('settings', read);
    assert.equal(reads, 2);
  }
});

test('an operation or catalog change invalidates old reads without removing their replacement', async () => {
  for (const reset of ['app', 'catalog']) {
    const checks = new StatusChecks();
    const oldGate = Promise.withResolvers<void>();
    const newGate = Promise.withResolvers<void>();
    const old = checks.check('app', async current => { await oldGate.promise; return current(); });
    if (reset === 'app') checks.invalidate('app');
    else checks.clear();
    const fresh = checks.check('app', async current => { await newGate.promise; return current(); });
    oldGate.resolve();
    assert.equal(await old, false);
    assert.equal(checks.check('app', async () => assert.fail('duplicate read')), fresh);
    newGate.resolve();
    assert.equal(await fresh, true);
  }
});

test('opening a kit or app changes the next check without repeating work or extending a partial scan', () => {
  let focus: string[] = [];
  const scan = scanOrder(['a', 'b', 'c', 'd', 'e', 'f'], () => focus, key => key === 'e');
  assert.equal(scan.next().value, 'a');
  focus = ['outside', 'a', 'e', 'd', 'f', 'd'];
  assert.equal(scan.next().value, 'd');
  focus = ['c'];
  assert.equal(scan.next().value, 'c');
  assert.deepEqual([...scan], ['b', 'e', 'f']);
});

test('reviewing a link cannot authorize follow-up actions for a status check', async () => {
  for (const normalScanJoins of [false, true]) {
    const checks = new StatusChecks();
    const gate = Promise.withResolvers<void>();
    const result = checks.check('app', async (_, allowActions) => {
      await gate.promise;
      return allowActions();
    }, false);
    if (normalScanJoins) checks.check('app', () => assert.fail('duplicate status read'));
    gate.resolve();
    assert.equal(await result, normalScanJoins);
  }
});

test('a scan checks a few apps at a time, each once, taking the next as one finishes', async () => {
  const gates = new Map<string, PromiseWithResolvers<void>>();
  const started: string[] = [];
  let running = 0, most = 0;
  const scan = scanTogether(['a', 'b', 'c', 'd'][Symbol.iterator](), 2, async key => {
    started.push(key);
    most = Math.max(most, ++running);
    const gate = Promise.withResolvers<void>();
    gates.set(key, gate);
    await gate.promise;
    running--;
    return true;
  });
  await Promise.resolve();
  assert.deepEqual(started, ['a', 'b']);
  gates.get('b')!.resolve();
  await new Promise(r => setTimeout(r));
  assert.deepEqual(started, ['a', 'b', 'c']);
  for (const key of ['a', 'c']) gates.get(key)!.resolve();
  await new Promise(r => setTimeout(r));
  gates.get('d')!.resolve();
  await scan;
  assert.deepEqual(started, ['a', 'b', 'c', 'd']);
  assert.equal(most, 2);
});

test('a scan stops starting checks once one says the scan is over', async () => {
  const started: string[] = [];
  await scanTogether(['a', 'b', 'c', 'd'][Symbol.iterator](), 2, async key => {
    started.push(key);
    return key !== 'a';
  });
  assert.deepEqual(started, ['a', 'b']);
});

test('parallel workers check each app once, also when the opened app changes during the scan', async () => {
  let focus: string[] = [];
  const checked: string[] = [];
  await scanTogether(scanOrder(['a', 'b', 'c', 'd', 'e', 'f'], () => focus, () => false), 4, async key => {
    checked.push(key);
    focus = key === 'a' ? ['a', 'f', 'b'] : focus;
    await new Promise(r => setTimeout(r));
    return true;
  });
  assert.deepEqual(checked.toSorted(), ['a', 'b', 'c', 'd', 'e', 'f']);
});

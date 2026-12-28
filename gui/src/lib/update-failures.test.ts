// node --test --experimental-strip-types src/lib/update-failures.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { assess, CONFIRM_MS, isTold, LASTING_MS, signInFor } from './update-failures.ts';

const now = 1_800_000_000_000;
const lasting = { name: 'work', failingSince: now - LASTING_MS };
const recent = { name: 'recent', failingSince: now - LASTING_MS + 1 };
const fine = { name: 'fine', failingSince: null };

test('collections that update, or failed for less than a day, stay silent', () => {
  assert.deepEqual(assess([fine, recent], {}, null, now), { tell: [], suspectedAt: null, recheck: false });
  // An update succeeded before the second check.
  assert.deepEqual(assess([fine], {}, now - CONFIRM_MS, now), { tell: [], suspectedAt: null, recheck: false });
});

test('a lasting failure is told once a second check confirms it', () => {
  assert.deepEqual(assess([fine, recent, lasting], {}, null, now), { tell: [], suspectedAt: now, recheck: true });
  // Check now, chosen in between, isn't the confirmation.
  assert.deepEqual(assess([lasting], {}, now - 1000, now), { tell: [], suspectedAt: now - 1000, recheck: true });
  assert.deepEqual(assess([fine, recent, lasting], {}, now - CONFIRM_MS, now), { tell: [lasting], suspectedAt: null, recheck: false });
});

test('after sleep the first check is a first check again', () => {
  assert.deepEqual(assess([lasting], {}, now - 8 * 60 * 60_000, now), { tell: [], suspectedAt: now, recheck: true });
});

test('one notification per failure, and a new one after an update succeeded in between', () => {
  const told = { work: lasting.failingSince };
  assert.ok(isTold(lasting, told));
  assert.deepEqual(assess([lasting], told, now - CONFIRM_MS, now), { tell: [], suspectedAt: null, recheck: false });
  const again = { name: 'work', failingSince: lasting.failingSince + 60_000 };
  const later = now + LASTING_MS;
  assert.ok(!isTold(again, told) && !isTold(fine, told));
  assert.deepEqual(assess([again], told, later - CONFIRM_MS, later).tell, [again]);
});

test('signing in helps only collections of a signed-out address', () => {
  const at = (origin: string, signedIn: boolean | null) => ({ origin, signedIn });
  const work = { url: 'https://furnish.acme.tld/git/work.git' };
  const out = at('https://furnish.acme.tld', false);
  assert.equal(signInFor([work], [at('https://furnish.acme', false), out]), out);
  assert.equal(signInFor([work], [at('https://furnish.acme.tld', true)]), undefined);
  assert.equal(signInFor([work], [at('https://furnish.acme.tld', null)]), undefined, 'could not be checked');
  assert.equal(signInFor([{ url: 'https://git.example/work.git' }], [out]), undefined);
});

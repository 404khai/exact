// `hermes-android.mjs` builds an Android Hermes bundle per ABI: arm64 keeps the cache's root and every other Android
// triple gets a directory named for itself, so a 32-bit build (armv7 for Android TV and API 29 phones) never answers
// with the arm64 bundle. Nothing here builds Hermes; the cases read the cache layout and the target guard.
import { expect, test } from 'bun:test';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { resolve } from 'node:path';
import { ANDROID_HERMES_TARGETS, androidHermesTarget, hermesAndroidBundle, hermesAndroidCache } from './hermes-android.mjs';

test('an Android Hermes target is one of the three ABI triples', () => {
  expect(ANDROID_HERMES_TARGETS).toEqual(['aarch64-linux-android', 'armv7-linux-androideabi', 'x86_64-linux-android']);
  for (const target of ANDROID_HERMES_TARGETS) expect(androidHermesTarget(target)).toBe(target);
  expect(androidHermesTarget()).toBe('aarch64-linux-android');
  expect(() => androidHermesTarget('mips-linux-android')).toThrow('--target');
});

test('arm64 keeps the cache root and armv7, x86_64 get a directory named for the triple', () => {
  const root = '/cache/exact/hermes-android';
  expect(hermesAndroidCache('aarch64-linux-android', root)).toBe(root);
  expect(hermesAndroidCache('armv7-linux-androideabi', root)).toBe(resolve(root, 'armv7-linux-androideabi'));
  expect(hermesAndroidCache('x86_64-linux-android', root)).toBe(resolve(root, 'x86_64-linux-android'));
});

test('a bundle installed for one ABI is not the bundle another ABI names', () => {
  const dir = mkdtempSync(resolve(tmpdir(), 'exact-hermes-android-'));
  try {
    const install = (cache, name) => {
      const bundle = resolve(cache, name);
      mkdirSync(bundle, { recursive: true });
      writeFileSync(resolve(bundle, 'hermes-input-receipt.json'), '{}');
      symlinkSync(name, resolve(cache, 'current'));
      return bundle;
    };
    const arm64 = install(hermesAndroidCache('aarch64-linux-android', dir), 'sha-arm64');
    expect(hermesAndroidBundle('aarch64-linux-android', dir)).toBe(arm64);
    expect(hermesAndroidBundle('armv7-linux-androideabi', dir)).toBeNull();
    const armv7 = install(hermesAndroidCache('armv7-linux-androideabi', dir), 'sha-armv7');
    expect(hermesAndroidBundle('armv7-linux-androideabi', dir)).toBe(armv7);
    expect(hermesAndroidBundle('aarch64-linux-android', dir)).toBe(arm64);
    // Without a receipt the directory is not a bundle, whatever `current` names.
    rmSync(resolve(armv7, 'hermes-input-receipt.json'));
    expect(hermesAndroidBundle('armv7-linux-androideabi', dir)).toBeNull();
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('the helper names a bundle per target from the command line', () => {
  const dir = mkdtempSync(resolve(tmpdir(), 'exact-hermes-android-cli-'));
  try {
    const run = (...args) => spawnSync(process.execPath, [resolve(import.meta.dir, 'hermes-android.mjs'), ...args], {
      encoding: 'utf8', env: { ...process.env, EXACT_HERMES_ANDROID_CACHE: dir, HOME: dir },
    });
    expect(run('path', '--target', 'armv7-linux-androideabi').stdout.trim()).toBe('');
    const bundle = resolve(dir, 'armv7-linux-androideabi', 'sha-armv7');
    mkdirSync(bundle, { recursive: true });
    writeFileSync(resolve(bundle, 'hermes-input-receipt.json'), '{}');
    symlinkSync('sha-armv7', resolve(dir, 'armv7-linux-androideabi', 'current'));
    const path = run('path', '--target', 'armv7-linux-androideabi');
    expect(path.status).toBe(0);
    expect(path.stdout.trim()).toBe(bundle);
    expect(run('path').stdout.trim()).toBe('');
    const refused = run('path', '--target', 'mips');
    expect(refused.status).not.toBe(0);
    expect(refused.stderr).toContain('--target');
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

// An Android Hermes bundle built from an Ibex checkout, for work on Ibex itself
// (LLP 1107). An app's library otherwise links the pinned Ibex release's
// bundle for its ABI, which `exact setup` installs. This builds one
// with Ibex's own release script (the target in
// scripts/build-hermes-vanilla-release.sh): the pinned Hermes commit, the NDK,
// static ICU without JNI, and the receipt the
// `hermes-lean-sys` resolver verifies. The bundle unpacks into
// ~/.cache/exact/hermes-android/<archive sha256>/, `current` names the newest,
// and `agent-android.mjs build` hands it to Cargo as
// HERMES_LEAN_SYS_DIR_<target> in place of the pinned one, for the
// target only, so the host's own pinned bundle is untouched. arm64 keeps the
// cache's root, where earlier installs live; another ABI (`--target
// armv7-linux-androideabi` for 32-bit Android TV and API 29 phones) gets one
// directory of its own.
//
//   IBEX_DIR=/path/to/ibex bun scripts/hermes-android.mjs build --intl
//     requires Ibex's Android Intl builder (API 29, ICU base/English/full tiers)
//   bun scripts/hermes-android.mjs build --target armv7-linux-androideabi
//   bun scripts/hermes-android.mjs install <tar.gz>   cache a bundle built elsewhere
//   bun scripts/hermes-android.mjs path [--target <triple>]   the installed bundle, or nothing
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readlinkSync, renameSync, rmSync, symlinkSync } from 'node:fs';
import { homedir } from 'node:os';
import { resolve } from 'node:path';

export const HERMES_ANDROID_CACHE = resolve(process.env.EXACT_HERMES_ANDROID_CACHE ?? resolve(homedir(), '.cache/exact/hermes-android'));
export const ANDROID_MIN_API = 29;
/** The Rust triples Ibex's release builder can cross-compile for Android. */
export const ANDROID_HERMES_TARGETS = ['aarch64-linux-android', 'armv7-linux-androideabi', 'x86_64-linux-android'];

/** An Android target this cache holds a bundle for. */
export function androidHermesTarget(target = 'aarch64-linux-android') {
  if (!ANDROID_HERMES_TARGETS.includes(target)) throw new Error(`--target takes ${ANDROID_HERMES_TARGETS.join(', ')}`);
  return target;
}

/** arm64's installs keep the cache's root; another ABI's live in a directory named for its triple. */
export function hermesAndroidCache(target = 'aarch64-linux-android', root = HERMES_ANDROID_CACHE) {
  return target === 'aarch64-linux-android' ? root : resolve(root, target);
}

/** The installed bundle's directory for `target`, or null. */
export function hermesAndroidBundle(target = 'aarch64-linux-android', root = HERMES_ANDROID_CACHE) {
  const cache = hermesAndroidCache(target, root), current = resolve(cache, 'current');
  if (!existsSync(current)) return null;
  const bundle = resolve(cache, readlinkSync(current));
  return existsSync(resolve(bundle, 'hermes-input-receipt.json')) ? bundle : null;
}

const hasAndroidTarget = (dir, target) => {
  const script = resolve(dir, 'scripts/build-hermes-vanilla-release.sh');
  return existsSync(script) && readFileSync(script, 'utf8').includes(target);
};

function build(intl = false, target = 'aarch64-linux-android') {
  androidHermesTarget(target);
  const named = process.env.IBEX_DIR;
  if (named && !hasAndroidTarget(named, target)) throw new Error(`IBEX_DIR ${named} has no scripts/build-hermes-vanilla-release.sh with the ${target} target`);
  const candidates = named ? [named] : [resolve(homedir(), 'projects/ibex2-android-hermes'), resolve(homedir(), 'projects/ibex2')];
  const ibex = candidates.find((dir) => hasAndroidTarget(dir, target));
  if (!ibex) throw new Error(`no Ibex checkout whose scripts/build-hermes-vanilla-release.sh has the ${target} target (set IBEX_DIR; looked in ${candidates.join(', ')})`);
  const cache = hermesAndroidCache(target);
  mkdirSync(cache, { recursive: true });
  // Everything a run writes before publishing is its own: concurrent builds never share a path.
  const work = mkdtempSync(resolve(cache, '.build-'));
  try {
    const archive = resolve(work, `hermes-vanilla-${target}.tar.gz`);
    const built = spawnSync('bash', ['scripts/build-hermes-vanilla-release.sh', target, archive], {
      cwd: ibex, stdio: 'inherit', env: { ...process.env, IBEX_ANDROID_API: String(ANDROID_MIN_API), IBEX_ANDROID_INTL: String(intl) },
    });
    if (built.status !== 0) process.exit(built.status ?? 1);
    console.log(install(archive, work, intl, target));
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

/** Format a non-zero `spawnSync` result with its spawn error, terminating signal, or exit code. */
export function formatSpawnFailure(prefix, result) {
  const detail = result.error ? result.error.message : result.signal ? `signal ${result.signal}` : `exit ${result.status}`;
  return `${prefix} (${detail})`;
}

/** Build `hermes-lean-sys-installer` into `targetDir` and return env overrides so checks avoid contending on `<checkout>/target`. */
export function buildHermesInstaller(targetDir) {
  const manifest = resolve(import.meta.dir, '../vendor/ibex/crates/hermes-lean-sys-installer/Cargo.toml');
  const built = spawnSync('cargo', ['build', '--quiet', '--locked', '--manifest-path', manifest, '--target-dir', targetDir], { encoding: 'utf8' });
  if (built.status !== 0) throw new Error(formatSpawnFailure(`cannot build hermes-lean-sys-installer: ${built.stderr ?? ''}`.trim(), built));
  const bin = resolve(targetDir, 'debug', process.platform === 'win32' ? 'hermes-lean-sys-installer.exe' : 'hermes-lean-sys-installer');
  return { CARGO_TARGET_DIR: targetDir, EXACT_HERMES_INSTALLER_BIN: bin };
}

/** Publish a built bundle archive: unpack it as its digest's directory, then point `current` at it. */
function install(archive, work, intl = false, target = 'aarch64-linux-android') {
  const digest = createHash('sha256').update(readFileSync(archive)).digest('hex');
  const root = resolve(hermesAndroidCache(target), digest);
  const staging = resolve(work, 'bundle');
  mkdirSync(staging);
  const unpacked = spawnSync('tar', ['-xzf', archive, '-C', staging], { stdio: 'inherit' });
  if (unpacked.status !== 0) throw new Error(formatSpawnFailure('cannot unpack the Android Hermes bundle', unpacked));
  // Use the build resolver's schema, layout, digest and compiler-pairing checks
  // before publishing the candidate or changing the working installation.
  const installer = process.env.EXACT_HERMES_INSTALLER_BIN;
  const targetDir = process.env.CARGO_TARGET_DIR || resolve(import.meta.dir, '../target');
  const checked = installer
    ? spawnSync(installer, ['--check-dir', staging, target], { stdio: ['ignore', 'inherit', 'inherit'] })
    : spawnSync('cargo', ['run', '--quiet', '--locked', '--manifest-path',
      resolve(import.meta.dir, '../vendor/ibex/crates/hermes-lean-sys-installer/Cargo.toml'),
      '--target-dir', targetDir, '--', '--check-dir', staging, target],
    { stdio: ['ignore', 'inherit', 'inherit'] });
  if (checked.status !== 0) throw new Error(formatSpawnFailure('invalid Android Hermes bundle; the installed bundle is unchanged', checked));
  const receipt = JSON.parse(readFileSync(resolve(staging, 'hermes-input-receipt.json'), 'utf8'));
  if (intl && !receipt?.build?.flags?.includes('-DHERMES_ENABLE_INTL=true'))
    throw new Error('the Ibex builder did not produce Intl; apply the Android Intl changes in Ibex');
  // A published digest directory is never replaced: the same digest is the same bundle.
  if (!existsSync(root)) {
    try { renameSync(staging, root); } catch (error) { if (!existsSync(root)) throw error; }
  }
  // `current` moves by renaming a fresh link over it, so a reader always finds one.
  const link = resolve(work, 'current');
  symlinkSync(digest, link);
  renameSync(link, resolve(hermesAndroidCache(target), 'current'));
  return root;
}

function installArchive(archive, target = 'aarch64-linux-android') {
  androidHermesTarget(target);
  mkdirSync(hermesAndroidCache(target), { recursive: true });
  const work = mkdtempSync(resolve(hermesAndroidCache(target), '.install-'));
  try {
    // Hash and unpack one private copy, never the caller's path twice: a file
    // replaced between the two reads would publish its bytes under the other's digest.
    const snapshot = resolve(work, 'archive.tar.gz');
    copyFileSync(resolve(archive), snapshot);
    console.log(install(snapshot, work, false, target));
  } finally { rmSync(work, { recursive: true, force: true }); }
}

if (import.meta.main) {
  const verb = process.argv[2], at = process.argv.indexOf('--target');
  const target = at >= 0 ? androidHermesTarget(process.argv[at + 1]) : 'aarch64-linux-android';
  if (verb === 'build') build(process.argv.includes('--intl'), target);
  else if (verb === 'install' && process.argv[3]) installArchive(process.argv[3], target);
  else if (verb === 'path') console.log(hermesAndroidBundle(target) ?? '');
  else { console.error('usage: bun scripts/hermes-android.mjs build [--intl] [--target <triple>] | install <archive.tar.gz> [--target <triple>] | path [--target <triple>]'); process.exit(2); }
}

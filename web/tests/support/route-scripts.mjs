import {createHash} from 'node:crypto';
import {existsSync, readFileSync} from 'node:fs';
import {join} from 'node:path';

// A release can share one deferred script across its route documents. Keep an
// edited copy under its own digest so the preload and the script agree, and a
// seeded navigation cannot change the bytes served to another case.
export function routeScripts() {
  const edited = new Map();
  function edit(dir, html, mutate) {
    if (!mutate) return html;
    const script = html.match(/<script defer src="(\/regions\/[\w-]{43}\.js)" integrity="(sha256-[^"]+)">/);
    if (!script) return mutate(html);
    const [, path, integrity] = script;
    const source = readFileSync(join(dir, path), 'utf8');
    const original = createHash('sha256').update(source).digest();
    if ('sha256-' + original.toString('base64') !== integrity ||
        path !== '/regions/' + original.toString('base64url') + '.js') {
      throw Error('Unexpected integrity for ' + path);
    }
    const body = mutate(source);
    const hash = createHash('sha256').update(body).digest();
    const url = '/regions/' + hash.toString('base64url') + '.js';
    edited.set(url, body);
    return html.replaceAll(path, url).replaceAll(integrity, 'sha256-' + hash.toString('base64'));
  }

  function region(dir, path) {
    if (!/^\/regions\/[\w-]{43}\.js$/.test(path)) return new Response(null, {status: 404});
    const file = join(dir, path);
    if (!edited.has(path) && !existsSync(file)) return new Response(null, {status: 404});
    return new Response(edited.get(path) ?? Bun.file(file), {
      headers: {'content-type': 'text/javascript', 'cache-control': 'no-store'},
    });
  }
  return {edit, region};
}

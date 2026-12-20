import test from 'node:test';
import assert from 'node:assert/strict';
import { get } from 'node:http';
import { fileURLToPath } from 'node:url';
import { harbour } from '../tools/harbour.mjs';

async function dock(t) {
  const folder = fileURLToPath(new URL('../web/', import.meta.url));
  const app = await harbour({ folder });
  t.after(() => app.close());
  const port = new URL(app.origin).port;
  return {
    port,
    head(path, host, headers = {}) {
      return new Promise((resolve, reject) => {
        get(app.origin + path, { method: 'HEAD', headers: { Host: host, ...headers } }, res => {
          res.resume();
          resolve({ status: res.statusCode, headers: res.headers });
        }).on('error', reject);
      });
    },
  };
}

test('only the companion HTML can be framed by the matching loopback game', async t => {
  const { port, head } = await dock(t);
  for (const [host, other] of [['localhost','127.0.0.1'],['127.0.0.1','localhost']]) {
    const here = host + ':' + port, there = 'http://' + other + ':' + port;
    for (const path of ['/', '/companion.js', '/companion.html', '/companion.html?v=1']) {
      const { status, headers: h } = await head(path, here);
      assert.equal(status, 200);
      assert.equal(h['cross-origin-opener-policy'], 'same-origin');
      assert.equal(h['cross-origin-embedder-policy'], 'require-corp');
      const csp = h['content-security-policy'].split('; ');
      if (path === '/companion.html') {
        assert.equal(h['cross-origin-resource-policy'], 'cross-origin');
        assert.ok(csp.includes('frame-ancestors ' + there));
        assert.ok(csp.includes("frame-src 'none'"));
        assert.ok(csp.includes("connect-src 'self' ws://" + here));
      } else {
        assert.equal(h['cross-origin-resource-policy'], 'same-origin');
        assert.ok(csp.includes("frame-ancestors 'none'"));
        assert.ok(csp.includes('frame-src ' + there + '/companion.html'));
      }
    }
  }
});

test('local harbour rejects other hosts and returns precise media ranges', async t => {
  const { port, head } = await dock(t);
  for (const host of ['localhost', 'example.invalid:' + port, '127.0.0.1:' + (Number(port)+1)]) {
    assert.equal((await head('/', host)).status, 403);
  }
  const host='127.0.0.1:' + port;
  const part = await head('/index.html', host, { Range:'bytes=2-8' });
  assert.equal(part.status, 206);
  assert.equal(part.headers['content-length'], '7');
  assert.match(part.headers['content-range'], /^bytes 2-8\/\d+$/);
  assert.equal((await head('/index.html', host, { Range:'bytes=12-1' })).status, 416);
  assert.equal((await head('/index.html', host, { Range:'bytes=0-3,4-7' })).status, 416);
});

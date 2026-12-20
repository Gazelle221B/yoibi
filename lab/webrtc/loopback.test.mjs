import { test } from 'node:test';
import assert from 'node:assert/strict';
import { loopbackCandidate, loopbackSdp } from './loopback.mjs';

const host = 'candidate:42 1 udp 123456 192.0.2.5 33004 typ host generation 0 ufrag example';
const mapped = host.replace('192.0.2.5', '127.0.0.1');
const rejected = [
  host.replace('udp','tcp'), host.replace('host','relay'), host.replace('host','srflx'),
  host.replace('192.0.2.5','vessel.local'), host.replace('192.0.2.5','::1'),
  host.replace('192.0.2.5','333.2.1.0'), host.replace('33004','0'), host + ' raddr 192.0.2.9',
];
test('trickle and inline ICE accept only UDP IPv4 host candidates', () => {
  assert.equal(loopbackCandidate(host), mapped);
  assert.equal(loopbackCandidate(mapped), mapped);
  for (const c of rejected) assert.equal(loopbackCandidate(c), undefined);
  assert.equal(loopbackCandidate(host + '\r\na=' + host), undefined);
  const sdp = ['v=0', ...[host,...rejected].map(c => 'a=' + c),
    'a=remote-candidates:1 192.0.2.5 123', 'a=end-of-candidates'].join('\r\n');
  const counters = { inlineCandidates: 0 };
  assert.equal(loopbackSdp(sdp, counters), 'v=0\r\na=' + mapped + '\r\na=end-of-candidates');
  assert.equal(counters.inlineCandidates, 1);
});

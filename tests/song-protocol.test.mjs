import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { invitation } from '../web/course.js';
import { INVITE_VERSION, SONG_COUNT, shipRoom } from '../web/mist/crew-protocol.js';
import { seaRoom, encodeShip, decodeShip } from '../web/mist/fleet-protocol.js';
import { createShipNode } from '../web/mist/crew-node.js';

const sea = '0123456789abcdefghijklmnopqrstuv';
const legacyRoom = (kind, code) => 'yoibi-' + (kind === 'room' ? 'ship' : 'sea') + '-' +
  createHash('sha256').update(JSON.stringify(['yoibi/' + kind + '/v1',code])).digest('base64url');

test('new songs round-trip in fleet cues and unknown song IDs are rejected', () => {
  assert.equal(SONG_COUNT,15);
  const ship={x:0,z:0,speed:5,yaw:1,hp:100,cargo:1,dim:false,score:10,voyages:0};
  for(const song of [0,11,12,13,14]) {
    const packet=encodeShip({...ship,song,second:1.375},2026,100000);
    assert.equal(packet.length,35);
    assert.equal(decodeShip(packet,2026,100000).song,song);
    assert.equal(decodeShip(packet,2026,100000).second,1.375);
    for(const invalid of [15,16,255]) {
      packet[32]=invalid;
      assert.equal(decodeShip(packet,2026,100000),undefined);
    }
  }
});

test('crew, fleet and signaling rooms do not mix with fourteen-song clients', async () => {
  assert.notEqual(await shipRoom(sea),legacyRoom('room',sea));
  assert.notEqual(await seaRoom(sea),legacyRoom('sea',sea));
  const node=createShipNode('version-test',sea,'ws://127.0.0.1:7319/relay');
  assert.equal(node.config.signaling.nostr.inviteSalt,'yoibi-sea-v3');
});

test('a fourteen-song or unknown-version invite fails before a connection is attempted', () => {
  assert.equal(INVITE_VERSION,'3');
  for(const version of ['1','2','4','','03']) {
    assert.throws(()=>invitation('#yoibi='+version+'&sea='+sea+'&chart=2026'),/全員が最新版.*招待を作り直し/);
  }
  const parsed=invitation('https://example.test/yoibi/#yoibi=3&sea='+sea+'&chart=2026');
  assert.equal(parsed.role,'captain');
  assert.equal(parsed.seed,2026);
  assert.equal(parsed.sea,sea);
  assert.throws(()=>invitation('#other=2'),/招待リンク/);
});

import test from 'node:test';
import assert from 'node:assert/strict';
import { nightLabel, validNight } from '../web/mist/voyage-night.js';

test('night labels distinguish archived v1 records, five watches and dawn', () => {
  assert.equal(nightLabel({}), '');
  assert.equal(validNight({}), true);
  for (const [nightLamps, watch] of [[1, '初更'], [4, '二更'], [8, '三更'], [12, '四更'], [16, '五更'], [20, '暁']]) {
    assert.equal(nightLabel({ nightLamps, nightScore: 125 }), watch + '　一夜 ' + nightLamps + ' / 20 灯　追加 125 点');
  }
});

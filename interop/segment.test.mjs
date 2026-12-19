import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {parseSegment, segment} from './segment.mjs';
import {account, open} from './reference.mjs';

const vectors=JSON.parse(readFileSync(new URL('./vectors.json',import.meta.url)));
const block=Buffer.from(vectors.bobToAliceHex,'hex');
const fixture=Buffer.from(vectors.lotSegmentHex,'hex');

// Verify the published framing independently of the Rust writer.
test('LOT v1 frames the signed record unchanged', async () => {
  assert.deepEqual(segment([block]),fixture);
  const frames=parseSegment(fixture);
  assert.deepEqual(frames,[block]);
  assert.equal((await open(await account(0),frames[0])).nickname,'Борис');
  assert.deepEqual(parseSegment(segment([block,block])),[block,block]);
});

// Readers must distinguish a clean end from a truncated record or a new format.
test('LOT rejects malformed lengths, partial records and unknown versions', () => {
  for (const n of [0,1,3,5,7,8,fixture.length-1]) assert.throws(()=>parseSegment(fixture.subarray(0,n)));
  for (const hex of ['4c4f5402','00000001','4c4f540100000000','4c4f5401ffffffff'])
    assert.throws(()=>parseSegment(Buffer.from(hex,'hex')));
  assert.throws(()=>segment([Buffer.alloc(66000)]));
});

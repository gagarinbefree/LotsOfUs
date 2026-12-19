import assert from 'node:assert/strict';
import {parseSegment, segment} from './segment.mjs';
import test from 'node:test';
import {spawnSync} from 'node:child_process';
import {blake3} from '@noble/hashes/blake3.js';
import {account, open, send} from './reference.mjs';

const bytes = Buffer.from('Привет!');
const alice = await account(0);
const bob = await account(255);

// Check bidirectional exchange with the Rust adapter.
test('Rust consumes a JS record, JS reads Rust history newest first', async () => {
  const reply = await send(bob, alice, bytes);
  const proc = spawnSync('cargo', ['run', '--quiet', '--locked', '-p', 'lotsofus-core',
    '--example', 'interop'], {input: reply, cwd: new URL('../', import.meta.url)});
  assert.ifError(proc.error);
  assert.equal(proc.status, 0, proc.stderr.toString());
  const length = proc.stdout.readUInt32BE();
  const first = proc.stdout.subarray(4,4+length);
  const last = proc.stdout.subarray(4+length);
  for (const owner of [alice,bob]) {
    const message = await open(owner,last);
    assert.deepEqual(message.sender,alice.id);
    assert.deepEqual(message.text,bytes);
    assert.equal(message.number,2n);
    assert.deepEqual(message.previous,Buffer.from(blake3(first)));
    assert.equal((await open(owner,first)).number,1n);
  }
});

// Feed a JS-written segment into the Rust disk archive and read Rust's response.
test('JS and Rust exchange a complete LOT segment', async () => {
  const block = await send(bob,alice,bytes);
  const proc=spawnSync('cargo',['run','--quiet','--locked','-p','lotsofus-core','--example','lot_exchange'],
    {input:segment([block]),cwd:new URL('../',import.meta.url)});
  assert.ifError(proc.error);
  assert.equal(proc.status,0,proc.stderr.toString());
  const frames=parseSegment(proc.stdout);
  assert.equal(frames.length,2);
  assert.deepEqual(frames[0],block);
  assert.deepEqual((await open(bob,frames[1])).text,bytes);
  assert.deepEqual((await open(alice,frames[1])).text,bytes);
});

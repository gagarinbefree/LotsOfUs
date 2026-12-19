import assert from 'node:assert/strict';
import test from 'node:test';
import {spawnSync} from 'node:child_process';
import {readFileSync} from 'node:fs';
import {account, open, send} from './reference.mjs';

const vectors = JSON.parse(readFileSync(new URL('./vectors.json', import.meta.url)));
const bytes = Buffer.from('Привет!');
const alice = await account(0);
const bob = await account(255);

// Cross-check the stable account ID against the published vector.
test('BIP39 and published account ID agree', () => {
  assert.equal(alice.id.toString('hex'), vectors.aliceId);
});

// Exercise both roles and reject changed signed bytes.
test('both clients open the same signed record and reject modifications', async () => {
  const block = await send(bob, alice, bytes);
  for (const owner of [alice, bob]) {
    const message = await open(owner, block);
    assert.deepEqual(message.text, bytes);
  }
  for (const offset of [1, 45, 79, block.length - 1]) {
    const changed = Buffer.from(block);
    changed[offset] ^= 1;
    await assert.rejects(open(alice, changed));
  }
});

// Verify the static block independently of Rust.
test('published packet opens without the Rust workspace', async () => {
  const block = Buffer.from(vectors.bobToAliceHex,'hex');
  assert.equal((await open(alice,block)).nickname,'Борис');
  assert.deepEqual((await open(bob,block)).text,bytes);
  assert.equal(block.subarray(1,33).toString('hex') + block.subarray(122,251).toString('hex'),vectors.bobCardHex);
});
// Keep diagnostic output free of plaintext.
test('external block checker reads raw bytes, never prints content', () => {
  const block = Buffer.from(vectors.bobToAliceHex,'hex');
  for (const [packet,expected] of [[block,0],[block.subarray(1),1]]) {
    const proc=spawnSync(process.execPath,['check-block.mjs'],{
      input:packet,cwd:new URL('.',import.meta.url),encoding:'utf8'
    });
    assert.equal(proc.status,expected);
    assert.equal(proc.stdout,expected ? '' : 'LotsOfUs 0.2: ok\n');
    if (expected) assert.equal(proc.stderr,'LotsOfUs 0.2: rejected\n');
  }
});

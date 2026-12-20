// Exercise the public process API without importing any engine or Flutter implementation.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdtemp, readFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const binary = fileURLToPath(new URL(
  '../target/debug/lotsofus-api' + (process.platform === 'win32' ? '.exe' : ''),
  import.meta.url,
));

/** Start one isolated session for test context t and return sequential, line-based operations. */
async function connect(t) {
  const child = spawn(binary, [], { stdio: ['pipe', 'pipe', 'pipe'] });
  await once(child, 'spawn');
  const exit = once(child, 'exit');
  const replies = createInterface({ input: child.stdout })[Symbol.asyncIterator]();
  let diagnostics = false;
  child.stderr.on('data', () => { diagnostics = true; });
  t.after(async () => {
    child.stdin.end();
    assert.equal((await exit)[0], 0);
    assert.equal(diagnostics, false);
  });
  let id = 0;
  /** Send raw JSON line and resolve with its response, never including input in errors. */
  async function raw(line) {
    child.stdin.write(line + '\n');
    const reply = await replies.next();
    if (reply.done) throw new Error('RPC process closed');
    try { return JSON.parse(reply.value); }
    catch { throw new Error('Invalid RPC reply'); }
  }
  /** Invoke method with named params and return its result or fixed error code on rejection. */
  async function call(method, params = {}) {
    const reply = await raw(JSON.stringify({ jsonrpc: '2.0', id: ++id, method, params }));
    assert.equal(reply.jsonrpc, '2.0');
    assert.equal(reply.id, id);
    if (reply.error) return reply.error.message;
    return reply.result;
  }
  return { raw, call };
}

// Check framing, version negotiation and a signed binary fixture on a real process.
test('Client API v1 rejects malformed input and authenticates a published record', { timeout: 20000 }, async t => {
  const { raw, call } = await connect(t);
  assert.equal((await raw('{')).error.code, -32700);
  assert.equal((await raw('x'.repeat(140000))).error.code, -32600);
  assert.equal((await raw('{"jsonrpc":"1.0","id":0,"method":"account.logout"}')).error.code, -32600);
  assert.equal((await call('core.getVersion')).apiVersion, '1.2.0');
  assert.ok((await call('core.getCapabilities')).methods.includes('account.restore'));
  assert.equal(await call('invalid.method'), 'METHOD_NOT_FOUND');
  assert.equal(await call('account.register', { name: 'wrong field' }), 'INVALID_PARAMS');
  assert.deepEqual(await call('account.previewNickname', { nickname: '  雨  ' }), { name: '雨', tooLong: false });
  const vectors = JSON.parse(await readFile(new URL('./vectors.json', import.meta.url), 'utf8'));
  const block = vectors.bobToAliceHex;
  assert.equal((await call('messages.verifiedNickname', { block })).nickname, 'Борис');
  assert.equal(await call('messages.verifiedNickname', { block: '00' + block.slice(2) }), 'INVALID_BLOCK');
  assert.equal(await call('messages.verifiedNickname', { block: 'z' }), 'INVALID_PARAMS');
});

// Verify recovery across isolated processes without ever logging words.
test('Public sessions enforce backup lifetime, isolation, recovery and logout', { timeout: 20000 }, async t => {
  const { call } = await connect(t);
  const other = await connect(t);
  assert.equal(await call('account.register', { nickname: ' ' }), 'INVALID_NICKNAME');
  assert.equal(await call('account.restore', { words: 'abandon '.repeat(24) }), 'INVALID_RECOVERY_PHRASE');
  assert.equal(await call('account.getProfile'), 'NO_SESSION');
  const profile = await call('account.register', { nickname: '夏' });
  assert.equal(profile.accountId.length, 64);
  assert.equal(profile.journalId.length, 64);
  assert.equal(await call('account.register', { nickname: 'x' }), 'SESSION_ACTIVE');
  assert.deepEqual(await call('account.getProfile'), profile);
  assert.equal(await other.call('account.getRecoveryPhrase'), 'NO_SESSION');
  const { words } = await call('account.getRecoveryPhrase');
  assert.equal(words.split(' ').length, 24);
  assert.equal((await call('account.confirmRecoveryPhrase')).accountId, profile.accountId);
  assert.ok(await call('account.getRecoveryPhrase') === 'BACKUP_UNAVAILABLE');
  assert.equal(await call('account.confirmRecoveryPhrase'), 'BACKUP_UNAVAILABLE');
  assert.equal(await call('account.logout'), true);
  assert.equal(await call('account.getProfile'), 'NO_SESSION');
  const restored = await other.call('account.restore', { words });
  assert.equal(restored.accountId, profile.accountId);
  assert.notEqual(restored.journalId, profile.journalId);
  assert.ok(await other.call('account.getRecoveryPhrase') === 'BACKUP_UNAVAILABLE');
});

// Verify platform errors and cross-process persistence using an isolated synthetic slot.
test('A remembered device survives logout and can be forgotten only by its owner', { timeout: 20000 }, async t => {
  const { call } = await connect(t);
  const slot = 'test-' + process.pid + '-' + Date.now();
  const caps = await call('core.getCapabilities');
  assert.equal(caps.deviceStorage, process.platform === 'win32');
  assert.equal(await call('account.rememberDevice', { slot }), 'NO_SESSION');
  assert.equal(await call('account.resumeDevice', { slot: '../x' }), 'INVALID_SLOT');
  assert.equal(await call('account.resumeDevice', {}), 'INVALID_PARAMS');
  assert.equal(await call('account.resumeDevice', { slot }), caps.deviceStorage ? null : 'STORAGE_UNAVAILABLE');
  const profile = await call('account.register', { nickname: 'Robin' });
  assert.equal(await call('account.rememberDevice', { slot }), 'BACKUP_PENDING');
  assert.equal(await call('account.resumeDevice', { slot }), 'SESSION_ACTIVE');
  await call('account.confirmRecoveryPhrase');
  if (!caps.deviceStorage) {
    assert.equal(await call('account.rememberDevice', { slot }), 'STORAGE_UNAVAILABLE');
    return;
  }
  assert.equal(await call('account.rememberDevice', { slot }), true);
  assert.equal(await call('account.logout'), true);
  const other = await connect(t);
  assert.deepEqual(await other.call('account.resumeDevice', { slot }), profile);
  assert.equal(await other.call('account.getRecoveryPhrase'), 'BACKUP_UNAVAILABLE');
  await call('account.register', { nickname: 'Robin' });
  await call('account.confirmRecoveryPhrase');
  assert.equal(await call('account.forgetDevice', { slot }), 'DEVICE_CONFLICT');
  assert.equal(await other.call('account.forgetDevice', { slot }), true);
  assert.deepEqual(await other.call('account.getProfile'), profile);
  await other.call('account.logout');
  assert.equal(await other.call('account.resumeDevice', { slot }), null);
});

// Verify signed byte interoperability, isolation, duplicate handling and lock release between clients.
test('Two clients exchange a verified LOT record through their sessions', { timeout: 20000 }, async t => {
  const root = await mkdtemp(join(tmpdir(), 'lots-archive-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const first = await connect(t);
  const second = await connect(t);
  const vectors = JSON.parse(await readFile(new URL('./vectors.json', import.meta.url), 'utf8'));
  const block = vectors.bobToAliceHex;
  const journalId = block.slice(2, 66);
  const address = { journalId, number: '1' };
  assert.equal(await first.call('archive.status'), 'NO_SESSION');
  for (const { call } of [first, second]) {
    await call('account.register', { nickname: 'test' });
    assert.equal(await call('archive.open', { root }), 'BACKUP_PENDING');
    await call('account.confirmRecoveryPhrase');
    assert.equal(await call('archive.status'), 'ARCHIVE_CLOSED');
  }
  assert.equal((await first.call('archive.open', { root })).chain, 'empty');
  assert.equal(await first.call('archive.open', { root }), 'ARCHIVE_OPEN');
  assert.equal(await second.call('archive.open', { root }), 'ARCHIVE_BUSY');
  assert.equal(await first.call('archive.readBlock', address), null);
  assert.equal(await first.call('archive.importBlock', { block: '00' }), 'INVALID_BLOCK');
  assert.equal(await first.call('archive.importBlock', { block }), 'stored');
  assert.equal(await first.call('archive.importBlock', { block }), 'duplicate');
  const status = await first.call('archive.status');
  assert.equal(status.indexed, '1');
  assert.equal(status.tip, null);
  assert.equal(status.chain, 'empty');
  assert.equal(await first.call('archive.close'), true);
  assert.equal(await first.call('archive.close'), 'ARCHIVE_CLOSED');
  assert.deepEqual(await second.call('archive.open', { root }), status);
  assert.equal((await second.call('archive.readBlock', address)).block, block);
  assert.equal(await second.call('archive.readBlock', { ...address, number: '01' }), 'INVALID_PARAMS');
  assert.equal(await second.call('archive.readBlock', { ...address, number: '0' }), 'INVALID_PARAMS');
  assert.equal(await second.call('archive.readBlock', { ...address, journalId: 'aa' }), 'INVALID_PARAMS');
  await second.call('account.logout');
  assert.equal((await first.call('archive.open', { root })).indexed, '1');
  await first.call('archive.close');
});

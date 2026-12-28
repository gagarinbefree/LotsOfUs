// Exercise the public process API without importing any engine or Flutter implementation.
import {blake3} from '@noble/hashes/blake3.js';

import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { createServer, connect as tcp } from 'node:net';
import { once } from 'node:events';
import { mkdtemp, readFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

/** Return the absolute API executable for profile or throw for an unknown build directory. */
function apiBinary(profile) {
  if (profile !== 'debug' && profile !== 'release') throw new RangeError('Expected debug or release');
  return fileURLToPath(new URL(
    '../target/' + profile + '/lotsofus-api' + (process.platform === 'win32' ? '.exe' : ''),
    import.meta.url,
  ));
}

const binary = apiBinary(process.env.LOTSOFUS_API_PROFILE ?? 'debug');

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

// The load verifier must reject silent corruption even when the total count matches.
test('Load checks reject gaps, duplicates, reordered or altered messages', () => {
  const first = {journalId:'a', number:'1', text:'one', outgoing:true, cursor:'01'};
  const last = {journalId:'b', number:'1', text:'two', outgoing:false, cursor:'02'};
  const expected = [first, last];
  verifyHistory(expected, [last, first]);
  for (const invalid of [[last], [last, last], [first, last], [last, {...first, text:'bad'}],
    [last, {...first, outgoing:false}], [last, {...first, journalId:'c'}]]) {
    assert.throws(() => verifyHistory(expected, invalid), assert.AssertionError);
  }
});

/** Compare actual pages to expected sends in cursor order, throwing only generic discrepancies. */
function verifyHistory(expected, actual) {
  const sorted = [...expected].sort((a, b) => a.cursor === b.cursor ? 0 : a.cursor > b.cursor ? -1 : 1);
  assert.equal(actual.length, sorted.length);
  for (const [i, row] of actual.entries()) {
    const source = sorted[i];
    assert.ok(row.cursor === source.cursor && row.journalId === source.journalId &&
      row.number === source.number && row.text === source.text && row.outgoing === source.outgoing,
    'History differs from original sends');
  }
}

// Exercise real process sessions with concurrent writers, an opaque replica and two offline bursts.
test('Load preserves both journals across reconnect, pagination and reopen', {timeout: 900000}, async t => {
  const count = Number(process.env.LOTSOFUS_LOAD_MESSAGES ?? 32);
  assert.ok(Number.isInteger(count) && count >= 26 && count <= 128, 'Expected 26 to 128 sends per writer');
  const root = await mkdtemp(join(tmpdir(), 'lots-load-'));
  const peers = [];
  let bytes = 0;
  /** Append numbers start through end for writer and resolve after checking each persisted result. */
  async function burst(writer, start, end) {
    const sender = peers[writer];
    const {card} = peers[1 - writer];
    for (let i = start; i <= end; i++) {
      const text = (writer + '/' + i).padEnd(i % 2 ? 16 : 1024, 'x');
      const sent = await sender.call('messages.send', {card, text});
      assert.ok(sent.number === String(i) && sent.journalId === sender.journalId &&
        sent.text === text && sent.outgoing === true && sent.cursor?.length === 88, 'Local append failed');
      sender.rows.push(sent);
    }
  }
  /** Resolve when all archives contain both journals through end and networking is stopped. */
  async function replicate(end) {
    const hub = peers[2];
    const [address] = (await hub.call('network.start')).addresses;
    for (const peer of peers.slice(0, 2)) {
      await peer.call('network.start');
      assert.equal(await peer.call('network.connect', {address}), true);
    }
    for (const peer of peers) {
      await eventually(async () => (await peer.call('archive.status')).indexed === String(2 * end), 1800);
    }
    const stats = await hub.call('network.statistics');
    bytes += Number(stats.sentBytes) + Number(stats.receivedBytes);
    for (const peer of peers) assert.equal(await peer.call('network.stop'), true);
  }
  /** Read every page for writer and resolve only for a complete ordered conversation. */
  async function checkPages(writer) {
    const peer = peers[writer], other = peers[1 - writer];
    const rows = [];
    let before;
    do {
      const page = await peer.call('messages.list', {accountId:other.accountId, limit:'50', before});
      assert.ok(Array.isArray(page) && page.length <= 50);
      rows.push(...page);
      assert.ok(rows.length <= count * 2, 'Unbounded conversation');
      if (page.length < 50) break;
      before = page.at(-1).cursor;
    } while (true);
    verifyHistory([...peer.rows, ...other.rows.map(row => ({...row, outgoing:false}))], rows);
  }
  try {
    for (const nickname of ['North', 'South', 'Archive']) {
      const peer = await connect(t);
      peers.push(peer);
      const {accountId, journalId} = await peer.call('account.register', {nickname});
      await peer.call('account.confirmRecoveryPhrase');
      const {card} = await peer.call('account.getContactCard');
      Object.assign(peer, {accountId, journalId, card, root:join(root, nickname), rows:[]});
      assert.equal((await peer.call('archive.open', {root:peer.root})).indexed, '0');
    }
    const first = Math.max(17, Math.floor(count / 2));
    const started = Date.now();
    await Promise.all([burst(0, 1, first), burst(1, 1, first)]);
    await replicate(first);
    await Promise.all([burst(0, first + 1, count), burst(1, first + 1, count)]);
    assert.equal((await peers[2].call('archive.status')).indexed, String(2 * first));
    await replicate(count);
    const synced = Date.now();
    for (const peer of peers) {
      assert.equal(await peer.call('archive.close'), true);
      const scan = await peer.call('archive.open', {root:peer.root});
      assert.equal(scan.indexed, String(count * 2));
      for (const key of ['duplicates', 'conflicts', 'incomplete', 'rejected']) assert.equal(scan[key], '0');
    }
    await Promise.all([checkPages(0), checkPages(1)]);
    const hub = peers[2];
    for (const writer of peers.slice(0, 2)) {
      for (const {journalId, number} of writer.rows) {
        const key = {journalId, number};
        const original = await writer.call('archive.readBlock', key);
        const copy = await hub.call('archive.readBlock', key);
        assert.ok(original?.block && original.block === copy?.block, 'Replica mismatch');
        assert.ok((await hub.call('messages.read', key)) === null, 'Unexpected readable copy');
      }
    }
    assert.ok((await hub.call('conversations.list')).length === 0);
    assert.ok(bytes > 0);
    t.diagnostic('records=' + count * 2 + ' hubBytes=' + bytes + ' writeSyncMs=' + (synced - started) +
      ' reopenVerifyMs=' + (Date.now() - synced));
  } finally {
    for (const peer of peers) await peer.call('account.logout');
    await rm(root, {recursive:true, force:true});
  }
});

// Select only known build directories so release checks cannot silently run a debug binary.
test('Load profile selects a specific API artifact', () => {
  assert.ok(apiBinary('debug').endsWith(join('debug', 'lotsofus-api' + (process.platform === 'win32' ? '.exe' : ''))));
  assert.ok(apiBinary('release').endsWith(join('release', 'lotsofus-api' + (process.platform === 'win32' ? '.exe' : ''))));
  assert.throws(() => apiBinary('other'), RangeError);
});

// Use isolated processes in t to verify offline preview after recovery without logging credentials.
test('Invitation offline copies are independent across restored devices', async t => {
  const issuer = await connect(t);
  await issuer.call('account.register',{nickname:'Origin'});
  const {text} = await issuer.call('contacts.createInvitation',{peers:[]});
  const first = await connect(t);
  const original = await first.call('account.register',{nickname:'Reader'});
  const {words} = await first.call('account.getRecoveryPhrase');
  await first.call('account.confirmRecoveryPhrase');
  const journals = new Set([original.journalId]);
  for (const reader of [first,await connect(t),await connect(t)]) {
    if (reader !== first) {
      const restored = await reader.call('account.restore',{words});
      assert.ok(restored.accountId === original.accountId && !journals.has(restored.journalId));
      journals.add(restored.journalId);
    }
    const result = await reader.call('contacts.previewInvitation',{text});
    assert.ok(typeof result.card === 'string' && 'lots:1:' + result.card === text);
    assert.deepEqual(result.peers,[]);
  }
  assert.equal(journals.size,3);
});

// Model a proposed policy with synthetic times. Never alter the operating system clock.
test('Invitation offline deadline and replay checks cannot enforce global single use', () => {
  const deadline = 1000;
  const outcomes = [970,1030].map(now => now < deadline);
  assert.deepEqual(outcomes,[true,false]);
  const phone = new Set(), laptop = new Set();
  for (const device of [phone,laptop]) {
    assert.equal(device.has('sample'),false);
    device.add('sample');
    assert.equal(device.has('sample'),true);
  }
  assert.equal(new Set([...phone,...laptop]).size,1);
});

/** Create two isolated API clients in t and return the inbox reader and unsaved author.
 * Import only a synthetic message and release both archives at test completion. */
async function inboxPair(t) {
  const root=await mkdtemp(join(tmpdir(),'lots-inbox-'));
  const writer=await connect(t), reader=await connect(t);
  t.after(()=>rm(root,{recursive:true,force:true}));
  for(const [client,nickname] of [[writer,'Origin'],[reader,'Reader']]){
    client.profile=await client.call('account.register',{nickname});
    client.contact=await client.call('account.getContactCard');
    await client.call('account.confirmRecoveryPhrase');
    client.root=join(root,nickname);
    await client.call('archive.open',{root:client.root});
  }
  /** Append one test message and return its original encrypted record after import. */
  async function deliver(){
    const row=await writer.call('messages.send',{...reader.contact,text:'Synthetic'});
    const block=await writer.call('archive.readBlock',{journalId:writer.profile.journalId,number:row.number});
    assert.equal(await reader.call('archive.importBlock',block),'stored');
    return block;
  }
  await deliver();
  return {writer,reader,deliver};
}

// Use the independent client in t to verify offline classification without touching LOT.
test('Inbox separates an unknown sender from a contact without mutating history',async t=>{
  const {writer,reader}=await inboxPair(t);
  const call=reader.call;
  assert.ok((await call('core.getCapabilities')).methods.includes('inbox.read'));
  assert.equal(await call('inbox.read',{extra:true}),'INVALID_PARAMS');
  const before=await call('archive.status');
  const result=await call('inbox.read');
  assert.ok(result.chats.length===0 && result.requests.length===1);
  assert.ok(result.requests[0].accountId===writer.profile.accountId && result.requests[0].unread===1);
  assert.equal((await writer.call('inbox.read')).chats.length,1);
  assert.equal((await call('conversations.list')).length,1);
  assert.deepEqual(await call('archive.status'),before);
  await call('contacts.verifyCard',{...writer.contact,save:'true'});
  const saved=await call('inbox.read');
  assert.ok(saved.requests.length===0 && saved.chats.length===1 && saved.chats[0].unread===1);
  await call('archive.close');
  assert.equal(await call('inbox.read'),'ARCHIVE_CLOSED');
});

// Restore both sides in isolated processes owned by t. Only a public contact and test LOT persist.
test('Private invitation recovery retains the previous card and journal',async t=>{
  const root=await mkdtemp(join(tmpdir(),'lots-renew-'));
  t.after(()=>rm(root,{recursive:true,force:true}));
  const old=await connect(t), reader=await connect(t), issuer=await connect(t), fresh=await connect(t);
  const from=await old.call('account.register',{nickname:'Origin'});
  const to=await reader.call('account.register',{nickname:'Target'});
  const backup=await reader.call('account.getRecoveryPhrase');
  const previous=await old.call('account.getContactCard');
  const destination=await reader.call('account.getContactCard');
  await reader.call('account.confirmRecoveryPhrase');
  const path=join(root,'before');
  await reader.call('archive.open',{root:path});
  await reader.call('contacts.verifyCard',{card:previous.card,save:'true'});
  const row=await reader.call('messages.send',{card:previous.card,text:'Fixture'});
  const key={journalId:to.journalId,number:row.number};
  const before=await reader.call('archive.readBlock',key);
  assert.ok(before.block && row.number==='1');
  const replacement=await issuer.call('account.restore',await old.call('account.getRecoveryPhrase'));
  assert.ok(replacement.accountId===from.accountId && replacement.journalId!==from.journalId);
  const {text}=await issuer.call('contacts.createPrivateInvitation',destination);
  const action={text,expectedId:from.accountId};
  assert.ok((await reader.call('contacts.acceptPrivateInvitation',action)).accountId===from.accountId);
  await reader.call('archive.close');
  await reader.call('archive.open',{root:path});
  const contacts=await reader.call('conversations.list');
  assert.ok(contacts.length===1 && contacts[0].card===previous.card,'Existing verified card must be preserved');
  assert.ok((await reader.call('archive.readBlock',key)).block===before.block);
  const restored=await fresh.call('account.restore',backup);
  assert.ok(restored.accountId===to.accountId && restored.journalId!==to.journalId);
  await fresh.call('archive.open',{root:join(root,'new')});
  assert.ok((await fresh.call('contacts.previewPrivateInvitation',{text})).accountId===from.accountId);
  assert.deepEqual(await fresh.call('conversations.list'),[]);
  assert.ok((await fresh.call('contacts.acceptPrivateInvitation',action)).accountId===from.accountId);
  assert.equal(await fresh.call('archive.importBlock',before),'stored');
  assert.ok((await fresh.call('messages.read',key)).text==='Fixture');
  const ordinary=await issuer.call('contacts.createInvitation',{peers:[]});
  assert.ok((await fresh.call('contacts.previewInvitation',ordinary)).accountId===from.accountId);
  for(const client of [reader,fresh])await client.call('account.logout');
});

// Verify native v2 consent, canonical input and errors through isolated processes in t.
test('Private invitation API requires matching account and explicit acceptance',async t=>{
  const issuer=await connect(t), reader=await connect(t), other=await connect(t);
  const names=['contacts.createPrivateInvitation','contacts.previewPrivateInvitation','contacts.acceptPrivateInvitation'];
  const methods=(await reader.call('core.getCapabilities')).methods;
  assert.ok(names.every(name=>methods.includes(name)));
  const [create,preview,accept]=names;
  assert.equal(await reader.call(preview,{text:'invalid'}),'NO_SESSION');
  const sender=await issuer.call('account.register',{nickname:'Origin'});
  const recipient=await reader.call('account.register',{nickname:'Reader'});
  await other.call('account.register',{nickname:'Unrelated'});
  const {card}=await reader.call('account.getContactCard');
  const made=await issuer.call(create,{card});
  assert.ok(made.text?.length===553 && made.accountId===recipient.accountId);
  const {text}=made;
  assert.equal(await issuer.call(create,{card:'00'}),'INVALID_CARD');
  assert.equal(await issuer.call(create,{card,peers:[]}),'INVALID_PARAMS');
  assert.equal(await other.call(preview,{text}),'INVALID_CARD');
  assert.equal(await other.call(accept,{text,expectedId:sender.accountId}),'INVALID_CARD');
  assert.equal(await reader.call('contacts.previewInvitation',{text}),'INVALID_ADDRESS');
  assert.equal(await reader.call(accept,{text,expectedId:sender.accountId}),'ARCHIVE_CLOSED');
  await reader.call('account.confirmRecoveryPhrase');
  const root=await mkdtemp(join(tmpdir(),'lots-private-'));
  try {
    await reader.call('archive.open',{root});
    for(const bad of [text+' ',text.toUpperCase(),text.slice(0,-1),text+'|route','lots:1:'+card]){
      assert.equal(await reader.call(preview,{text:bad}),'INVALID_CARD');
    }
    const result=await reader.call(preview,{text});
    assert.ok(result.accountId===sender.accountId && Object.keys(result).length===1);
    assert.equal(await reader.call(accept,{text}),'INVALID_PARAMS');
    assert.equal(await reader.call(accept,{text,expectedId:recipient.accountId}),'INVALID_CARD');
    assert.deepEqual(await reader.call('conversations.list'),[]);
    for(let i=0;i<2;i++){
      const saved=await reader.call(accept,{text,expectedId:result.accountId});
      assert.ok(saved.accountId===sender.accountId);
    }
    assert.equal((await reader.call('conversations.list')).length,1);
    assert.deepEqual(await reader.call('network.savedPeers'),[]);
    assert.deepEqual(await reader.call('network.startupPeers'),[]);
    assert.equal((await reader.call('network.status')).running,false);
  } finally {
    await reader.call('account.logout');
    await rm(root,{recursive:true,force:true});
  }
});

// Show with disposable sessions t that an ordinary copy remains public and preview is read-only.
test('Invitation copies do not grant contact or network consent', async t => {
  const {call} = await connect(t);
  await call('account.register', {nickname:'Issuer'});
  const {text} = await call('contacts.createInvitation', {peers:[]});
  const {card} = await call('account.getContactCard');
  for (const nickname of ['Intended','Other']) {
    const reader = await connect(t);
    await reader.call('account.register', {nickname});
    await reader.call('account.confirmRecoveryPhrase');
    const root = await mkdtemp(join(tmpdir(),'lots-copy-'));
    try {
      await reader.call('archive.open',{root});
      const result = await reader.call('contacts.previewInvitation',{text});
      assert.ok(result.card === card);
      assert.deepEqual(await reader.call('conversations.list'),[]);
      assert.deepEqual(await reader.call('network.savedPeers'),[]);
      assert.equal((await reader.call('network.status')).running,false);
    } finally {
      await reader.call('account.logout');
      await rm(root,{recursive:true,force:true});
    }
  }
});

// Build an invitation from the independent codec and parse the Core representation in JavaScript.
test('Invitation v1 separates verified cards from route consent', async t => {
  const {call} = await connect(t);
  const vectors = JSON.parse(await readFile(new URL('./vectors.json', import.meta.url), 'utf8'));
  const {account,send} = await import('./reference.mjs');
  const packet = await send(await account(255),await account(0),Buffer.from('test'));
  const offset = 112 + packet[77];
  const card = Buffer.concat([packet.subarray(1,33), packet.subarray(offset,offset+129)]).toString('hex');
  const fixed = await call('account.register',{nickname:'Example'});
  assert.ok(fixed.accountId);
  const known = await call('contacts.previewInvitation',{text:'lots:1:' + vectors.bobCardHex});
  assert.ok(known.accountId === vectors.bobId && known.card === vectors.bobCardHex && known.peers.length === 0);
  const root = await mkdtemp(join(tmpdir(),'lots-invite-'));
  try {
    await call('account.confirmRecoveryPhrase');
    await call('archive.open',{root});
    const {addresses:[endpoint]} = await call('network.start');
    await call('network.stop');
    const text = ['lots:1:' + card,endpoint].join('|');
    const preview = await call('contacts.previewInvitation',{text});
    assert.ok(preview.accountId === vectors.bobId && preview.card === card && preview.peers[0] === endpoint);
    const exported = await call('contacts.createInvitation',{peers:[endpoint]});
    const [head, address, extra] = exported.text.split('|');
    assert.ok(head === 'lots:1:' + (await call('account.getContactCard')).card && address === endpoint && extra === undefined);
    assert.equal(await call('contacts.previewInvitation',{text:text + '|'}),'INVALID_ADDRESS');
    assert.equal(await call('contacts.createInvitation',{peers:[],save:true}),'INVALID_PARAMS');
    assert.deepEqual(await call('network.savedPeers'),[]);
    assert.deepEqual(await call('conversations.list'),[]);
    assert.equal((await call('network.status')).running,false);
  } finally {
    await call('account.logout');
    await rm(root,{recursive:true,force:true});
  }
});

// Check framing, version negotiation and a signed binary fixture on a real process.
test('Client API v1 rejects malformed input and authenticates a published record', { timeout: 20000 }, async t => {
  const { raw, call } = await connect(t);
  assert.equal((await raw('{')).error.code, -32700);
  assert.equal((await raw('x'.repeat(140000))).error.code, -32600);
  assert.equal((await raw('{"jsonrpc":"1.0","id":0,"method":"account.logout"}')).error.code, -32600);
  assert.equal((await call('core.getVersion')).apiVersion, '1.25.0');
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

/** Exercise independent group encoding, recipient isolation and recovery from replicated blocks. */
test('Groups bind the signed sender and the complete roster', {timeout: 90000}, async t => {
  const root = await mkdtemp(join(tmpdir(), 'lots-groups-'));
  t.after(() => rm(root, {recursive:true,force:true}));
  const vector=JSON.parse(await readFile(new URL('./groups-v1.json',import.meta.url),'utf8'));
  /** Encode ordered ids, a single-line name and a nonempty body into G1 text. */
  const encode=(ids,name,body)=>'lots:g1:'+ids.join(',')+'\n'+name+'\n'+body;
  assert.equal(encode(vector.members,vector.name,vector.body),vector.expected);
  const users = [];
  for (const nickname of ['Ann','李','Clara','Guest']) {
    const client = await connect(t);
    const {accountId,journalId} = await client.call('account.register',{nickname});
    await client.call('account.confirmRecoveryPhrase');
    const {card} = await client.call('account.getContactCard');
    await client.call('archive.open',{root:join(root,String(users.length))});
    users.push({client,accountId,journalId,card});
  }
  const [a,b,c,guest] = users;
  const members = users.slice(0,3).map(u=>u.accountId).sort();
  const group = {name:'旅',members};
  const send = {...group,text:'sample'};
  assert.equal(await a.client.call('groups.send',send),'INVALID_CARD');
  for(const user of [b,c]) await a.client.call('contacts.verifyCard',{card:user.card,save:'true'});
  assert.equal(await a.client.call('groups.send',{...send,members:[a.accountId,b.accountId,b.accountId]}),'INVALID_PARAMS');
  assert.equal((await a.client.call('archive.status')).indexed,'0');
  assert.equal(await a.client.call('groups.send',send),2);
  assert.equal((await a.client.call('groups.messages',group)).length,1);
  assert.equal((await a.client.call('messages.list',{accountId:b.accountId})).length,0);
  const header = encode(members,group.name,'');
  for(const number of ['1','2']){
    const address = {journalId:a.journalId,number};
    const plain = await a.client.call('messages.read',address);
    assert.equal(plain.text===header+send.text,true);
    const {block} = await a.client.call('archive.readBlock',address);
    for(const user of [b,c,guest]){
      assert.equal(await user.client.call('archive.importBlock',{block}),'stored');
    }
  }
  assert.deepEqual(await guest.client.call('groups.list'),[]);
  for(const user of [b,c]){
    const rows = await user.client.call('groups.messages',group);
    assert.equal(rows.length,1);
    assert.equal(rows[0].accountId,a.accountId);
    assert.equal(rows[0].text===send.text,true);
    assert.deepEqual(await user.client.call('groups.messages',{...group,before:rows[0].cursor}),[]);
    const [activity]=await user.client.call('groups.activity');
    assert.equal(activity.unread,1);
    assert.deepEqual(activity.members,members);
    const expected=Buffer.from(blake3(Buffer.from('lots:group-local:1\n'+members.join(',')+'\n'+group.name))).toString('hex');
    assert.equal(activity.localId,expected);
    const key={accountId:activity.localId};
    assert.equal(await user.client.call('drafts.set',{...key,text:'group draft'}),true);
    assert.equal((await user.client.call('drafts.get',key)).text,'group draft');
    assert.equal((await user.client.call('drafts.get',{accountId:a.accountId})).text,'');
    assert.equal(await user.client.call('messages.markRead',{accountId:a.accountId,cursors:[rows[0].cursor]}),true);
    assert.equal((await user.client.call('groups.activity'))[0].unread,0);

    assert.deepEqual((await user.client.call('groups.list'))[0].members,members);
  }
  for(const user of [guest,b]){
    const sent = await user.client.call('messages.send',{card:a.card,text:header+'response'});
    const {block}=await user.client.call('archive.readBlock',{journalId:user.journalId,number:sent.number});
    await a.client.call('archive.importBlock',{block});
  }
  const rows=await a.client.call('groups.messages',group);
  assert.equal(rows.length,2);
  assert.equal(rows.some(m=>m.text==='response' && m.accountId===b.accountId),true);
  assert.equal((await a.client.call('messages.list',{accountId:guest.accountId})).length,1);
});

/** Exchange signed bytes between isolated clients and recover history without exposing words. */
test('Private messages survive restart and move between independent archives', { timeout: 60000 }, async t => {
  const root = await mkdtemp(join(tmpdir(), 'lots-chat-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const a = await connect(t), b = await connect(t), c = await connect(t);
  const alice = await a.call('account.register', { nickname: 'Alice' });
  const bob = await b.call('account.register', { nickname: '雨' });
  const { words } = await a.call('account.getRecoveryPhrase');
  for (const [client, name] of [[a, 'a'], [b, 'b']]) {
    await client.call('account.confirmRecoveryPhrase');
    await client.call('archive.open', { root: join(root, name) });
  }
  const { card } = await b.call('account.getContactCard');
  assert.equal(typeof card, 'string');
  assert.equal(card.length, 322);
  assert.equal((await c.call('contacts.verifyCard', { card })).accountId, bob.accountId);
  assert.equal(await a.call('contacts.verifyCard', { card: '00'.repeat(161) }), 'INVALID_CARD');
  assert.equal((await a.call('contacts.verifyCard', { card, save: 'true' })).accountId, bob.accountId);
  assert.equal(await a.call('messages.send', { card, text: ' ' }), 'INVALID_TEXT');
  const sent = await a.call('messages.send', { card, text: 'sample 🌎' });
  const address = { journalId: alice.journalId, number: '1' };
  assert.equal(sent.number, '1');
  assert.equal(sent.outgoing, true);
  assert.equal((await a.call('messages.read', address)).text === 'sample 🌎', true);
  const signed = await a.call('archive.readBlock', address);
  assert.equal(await b.call('archive.importBlock', signed), 'stored');
  const received = await b.call('messages.read', address);
  assert.equal(received.text === sent.text && !received.outgoing, true);
  const reply = await b.call('messages.send', { card: (await a.call('account.getContactCard')).card, text: 'reply' });
  await a.call('archive.importBlock', await b.call('archive.readBlock', { journalId: reply.journalId, number: reply.number }));
  const args = { accountId: bob.accountId, limit: '1' };
  const who = {accountId: bob.accountId};
  assert.equal(await a.call('drafts.set', {...who,text:'Привет'}),true);
  assert.equal(await a.call('drafts.set', {...who,text:'a'.repeat(1025)}),'INVALID_TEXT');
  assert.equal((await a.call('messages.search', {...args,query:'SAMPLE'}))[0].number,'1');
  assert.equal(await a.call('messages.search', {...args,query:''}),'INVALID_PARAMS');

  const page = await a.call('messages.list', args);
  assert.equal(page.length, 1);
  const older = await a.call('messages.list', { ...args, before: page[0].cursor });
  assert.equal(older.length, 1);
  assert.notEqual(older[0].cursor, page[0].cursor);
  assert.equal(await a.call('messages.list', { ...args, limit: '0' }), 'INVALID_PARAMS');
  assert.equal(await a.call('messages.list', { ...args, before: 'bad' }), 'INVALID_PARAMS');
  assert.equal(await a.call('messages.read', { ...address, number: '01' }), 'INVALID_PARAMS');
  assert.equal(await b.call('messages.send', { card, text: 'x', extra: 'y' }), 'INVALID_PARAMS');
  const copy = await b.call('archive.readBlock', {journalId: reply.journalId, number: reply.number});
  const thread = { accountId: bob.accountId };
  const incoming = (await a.call('messages.list',thread)).filter(m => !m.outgoing);
  assert.equal(incoming.length, 1);
  assert.equal((await a.call('conversations.list'))[0].unread, 1);
  const mark = { ...thread, cursors: [incoming[0].cursor] };
  assert.equal(await a.call('messages.markRead',{...mark, extra:true}), 'INVALID_PARAMS');
  assert.equal(await a.call('messages.markRead',mark), true);
  assert.equal(await a.call('messages.markRead',mark), true);
  assert.equal(await a.call('archive.importBlock',copy),'duplicate');
  assert.equal((await a.call('conversations.list'))[0].unread, 0);
  await a.call('archive.close');
  await a.call('archive.open', {root: join(root,'a')});
  assert.equal((await a.call('conversations.list'))[0].unread, 0);

  assert.ok((await a.call('drafts.get',who)).text === 'Привет');
  assert.equal(await a.call('drafts.set',{...who,text:''}),true);
  assert.ok((await a.call('drafts.get',who)).text === '');

  await a.call('account.logout');
  await c.call('account.restore', { words });
  await c.call('archive.open', { root: join(root, 'a') });
  assert.equal((await c.call('conversations.list'))[0].unread, 1);

  const threads = await c.call('conversations.list');
  assert.equal(threads.length, 1);
  assert.equal(threads[0].card === card, true);
  assert.equal((await c.call('messages.list', { accountId: bob.accountId })).length, 2);
  assert.equal(await c.call('messages.send', { card, text: 'hi' }), 'INVALID_NICKNAME');
  assert.equal((await c.call('messages.send', { card, text: 'hi', nickname: 'Alice' })).number, '1');
  await c.call('archive.close');
  await b.call('archive.close');
});
/** Validate R1 in both directions with independent, disposable accounts in test context t. */
test('R1 requires the original recipient and the exact signed block', async t=>{
  const {account,open,send}=await import('./reference.mjs');
  const root=await mkdtemp(join(tmpdir(),'lots-receipts-'));
  t.after(()=>rm(root,{recursive:true,force:true}));
  const {call}=await connect(t);
  const a=await account(0),b=await account(255);
  const {generateKeyPairSync}=await import('node:crypto');
  const {privateKey,publicKey}=generateKeyPairSync('ed25519');
  const other={...b,root:privateKey,id:publicKey.export({type:'spki',format:'der'}).subarray(-32)};
  await call('account.restore',{words:'abandon '.repeat(23)+'art'});
  await call('archive.open',{root});
  const packet=await send(b,a,Buffer.from('incoming'));
  const offset=112+packet[77];
  const card=Buffer.concat([packet.subarray(1,33),packet.subarray(offset,offset+129)]).toString('hex');
  assert.equal(await call('archive.importBlock',{block:packet.toString('hex')}),'stored');
  const accountId=b.id.toString('hex');
  const [incoming]=await call('messages.list',{accountId});
  const ack={cursor:incoming.cursor,nickname:'A'};
  assert.equal(await call('messages.acknowledge',ack),'INVALID_CARD');
  await call('contacts.verifyCard',{card,save:'true'});
  assert.equal(await call('messages.acknowledge',ack),true);
  assert.equal(await call('messages.acknowledge',ack),false);
  assert.equal((await call('archive.status')).indexed,'2');
  const sent=await call('messages.send',{card,text:'payload'});
  assert.equal(await call('messages.acknowledge',{cursor:sent.cursor}),'INVALID_PARAMS');
  const received={accountId,cursors:[sent.cursor]};
  assert.deepEqual(await call('messages.receipts',received),[]);
  // Rebuild pending sends from the durable journal before a receipt arrives.
  const origin={journalId:sent.journalId,number:sent.number};
  const committed=await call('archive.readBlock',origin);
  await call('archive.close');
  assert.equal((await call('archive.open',{root})).indexed,'3');
  const pending=(await call('messages.list',{accountId})).filter(row=>row.outgoing);
  assert.ok(pending.length===1 && pending[0].cursor===sent.cursor);
  assert.deepEqual(await call('messages.receipts',received),[]);
  assert.ok((await call('archive.readBlock',origin)).block===committed.block);
  const digest=Buffer.from(blake3(Buffer.from((await call('archive.readBlock',origin)).block,'hex'))).toString('hex');
  const receipt=Buffer.from('lots:r1:'+digest);
  const reply=await call('archive.readBlock',{...origin,number:'1'});
  const plain=await open(b,Buffer.from(reply.block,'hex'));
  assert.ok(plain.text.equals(Buffer.from('lots:r1:'+Buffer.from(blake3(packet)).toString('hex'))));
  for(const [from,text] of [[other,receipt],[b,Buffer.from('lots:r1:'+'0'.repeat(64))],[b,receipt]]){
    assert.deepEqual(await call('messages.receipts',received),[]);
    const raw=await send(from,a,text);
    assert.equal(await call('archive.importBlock',{block:raw.toString('hex')}),'stored');
  }
  assert.deepEqual(await call('messages.receipts',received),[sent.cursor]);
  assert.equal((await call('messages.list',{accountId})).length,2);
  assert.equal(await call('messages.receipts',{accountId,cursors:[]}),'INVALID_PARAMS');
  await call('archive.close');
});

/** Verify both message directions against the independent JavaScript wire implementation. */
test('Public v1.3 text operations interoperate with a separate codec', async t => {
  const { account, open, send } = await import('./reference.mjs');
  const root = await mkdtemp(join(tmpdir(), 'lots-codec-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  const { call } = await connect(t);
  const a = await account(0), b = await account(255);
  const profile = await call('account.restore', { words: 'abandon '.repeat(23) + 'art' });
  assert.equal(profile.accountId, a.id.toString('hex'));
  await call('archive.open', { root });
  const packet = await send(b, a, Buffer.from('synthetic'));
  const offset = 112 + packet[77];
  const card = Buffer.concat([packet.subarray(1, 33), packet.subarray(offset, offset + 129)]).toString('hex');
  assert.equal(await call('archive.importBlock', { block: packet.toString('hex') }), 'stored');
  const [incoming] = await call('messages.list', { accountId: b.id.toString('hex') });
  assert.ok(incoming.text === 'synthetic' && !incoming.outgoing);
  const { number, journalId } = await call('messages.send', { card, nickname: 'A', text: 'receipt' });
  const { block } = await call('archive.readBlock', { number, journalId });
  const actual = await open(b, Buffer.from(block, 'hex'));
  assert.ok(actual.text.equals(Buffer.from('receipt')));
  await call('archive.close');
});
/** Exercise a stale process with a second folder while the current process saves a checkpoint. */
test('An obsolete process cannot fork a saved journal', {skip: process.platform !== 'win32'}, async t => {
  const root = await mkdtemp(join(tmpdir(), 'lots-race-'));
  t.after(() => rm(root, {recursive: true, force: true}));
  const writer = await connect(t), stale = await connect(t);
  const slot = 'journal-' + process.pid + '-' + Date.now();
  await writer.call('account.register', {nickname:'A'});
  await writer.call('account.confirmRecoveryPhrase');
  assert.equal(await writer.call('account.rememberDevice', {slot}), true);
  try {
    await stale.call('account.resumeDevice', {slot});
    await writer.call('archive.open', {root:join(root,'active')});
    await stale.call('archive.open', {root:join(root,'stale')});
    const {card} = await writer.call('account.getContactCard');
    assert.equal((await writer.call('messages.send',{card,text:'fixture'})).number, '1');
    assert.equal(await stale.call('messages.send',{card,text:'obsolete'}),'ARCHIVE_UNAVAILABLE');
    assert.equal(await stale.call('archive.status'),'ARCHIVE_CLOSED');
    await stale.call('account.logout');
    await writer.call('archive.close');
    await stale.call('account.resumeDevice',{slot});
    assert.equal((await stale.call('archive.open',{root:join(root,'active')})).tip.number,'1');
    assert.equal((await stale.call('messages.send',{card,text:'continued'})).number, '2');
    await stale.call('archive.close');
  } finally {
    await writer.call('account.forgetDevice',{slot});
  }
});
/** Use test context t to verify voluntary discovery with disposable loopback sessions. */
test('Optional DHT learns a third transport through one approved seed', {timeout: 75000}, async t=>{
  const root=await mkdtemp(join(tmpdir(),'lots-directory-'));
  const seed=await connect(t), a=await connect(t), b=await connect(t);
  try{
    for(const [client,name] of [[seed,'s'],[a,'a'],[b,'b']]){
      await client.call('account.register',{nickname:name});
      await client.call('account.confirmRecoveryPhrase');
      await client.call('archive.open',{root:join(root,name)});
      assert.equal(await client.call('network.discover',{peers:['bad']}),'INVALID_ADDRESS');
      assert.equal(await client.call('network.discover',{peers:[],extra:true}),'INVALID_PARAMS');
    }
    const start=await seed.call('network.discover',{peers:[]});
    const peers=[start.addresses[0]];
    const first=await a.call('network.discover',{peers});
    const id=first.addresses[0].split('/').at(-1);
    await eventually(async()=>(await seed.call('network.status')).peers===1);
    await b.call('network.discover',{peers});
    await eventually(async()=>(await b.call('network.peers')).some(p=>p.id===id&&p.connected&&!p.pinned),500);
    await seed.call('network.stop');
    const card=(await b.call('account.getContactCard')).card;
    await a.call('messages.send',{card,text:'independent'});
    await eventually(async()=>(await b.call('archive.status')).indexed==='1');
    assert.deepEqual(await b.call('network.savedPeers'),[]);
  }finally{
    for(const client of [seed,a,b])await client.call('account.logout');
    await rm(root,{force:true,recursive:true});
  }
});

/** Validate pinned circuits, traffic in both directions and direct upgrades using context t. */
test('Relay transports authenticated messages and upgrades the path', {timeout: 80000}, async t => {
  const root = await mkdtemp(join(tmpdir(), 'lots-circuit-'));
  const a = await connect(t), b = await connect(t);
  const relay = spawn(binary.replace('lotsofus-api','lotsofus-node'),
    ['--relay',join(root,'relay'),'--listen','/ip4/127.0.0.1/tcp/0'], {stdio:['pipe','pipe','pipe']});
  const exit = once(relay,'exit');
  const events = createInterface({input:relay.stdout})[Symbol.asyncIterator]();
  try {
    const first = await events.next();
    assert.ok(!first.done && first.value.startsWith('listening '), 'No circuit relay available');
    const address = first.value.slice('listening '.length);
    const cards = [];
    for (const [peer,name] of [[a,'a'],[b,'b']]) {
      await peer.call('account.register',{nickname:name});
      await peer.call('account.confirmRecoveryPhrase');
      await peer.call('archive.open',{root:join(root,name)});
      cards.push((await peer.call('account.getContactCard')).card);
      assert.equal(await peer.call('network.relay',{address:'bad'}),'INVALID_ADDRESS');
      assert.equal(await peer.call('network.traverse',{peers:[]}), 'INVALID_ADDRESS');
      assert.equal(await peer.call('network.traverse',{peers:[address],unknown:true}), 'INVALID_PARAMS');
      const offline = address.replace(/\/tcp\/\d+\//, '/tcp/1/');
      assert.equal(await peer.call('network.traverse',{peers:[address,address]}), 'INVALID_ADDRESS');
      const started = peer === a ? await peer.call('network.traverse',{peers:[offline,address]}) :
        await peer.call('network.relay',{address});
      assert.equal(started.running,true);
    }
    let route;
    await eventually(async () => {
      route = (await a.call('network.status')).addresses.find(x=>x.includes('/p2p-circuit/'));
      return route && (await b.call('network.status')).addresses.some(x=>x.includes('/p2p-circuit/'));
    });
    assert.ok(route.startsWith(address + '/p2p-circuit/p2p/'));
    assert.equal(await b.call('network.connect',{address:route+'/p2p-circuit'}),'INVALID_ADDRESS');
    await a.call('messages.send',{card:cards[1],text:'circuit'});
    const id = route.split('/').at(-1);
    const blocked = '/ip4/127.0.0.1/tcp/1/p2p/' + id;
    assert.equal(await b.call('network.connectRoutes',{peers:[address, route]}),'INVALID_ADDRESS');
    assert.equal(await b.call('network.connectRoutes',{peers:[blocked, route, route]}),'INVALID_ADDRESS');
    assert.equal(await b.call('network.connectRoutes',{peers:[blocked, route]}),true);
    await eventually(async () => (await b.call('archive.status')).indexed==='1');
    await b.call('messages.send',{card:cards[0],text:'return'});
    await eventually(async () => (await a.call('archive.status')).indexed==='2');
    // Verify the genuine circuit and the authenticated direct upgrade before cutting the relay.
    const notification = await events.next();
    assert.equal(notification.value,'circuit');
    await eventually(async () => (await b.call('network.peers')).some(p => p.id === id && p.pinned && p.routes.includes('tcp')));
    relay.kill();
    await exit;
    await a.call('messages.send',{card:cards[1],text:'direct'});
    await eventually(async () => (await b.call('archive.status')).indexed==='3');
    await eventually(async () => (await b.call('network.peers')).some(p => p.id === id && p.pinned && p.routes.includes('tcp')));
  } finally {
    await a.call('account.logout');
    await b.call('account.logout');
    if (relay.exitCode===null && relay.signalCode===null) relay.kill();
    await exit;
    await rm(root,{force:true,recursive:true});
  }
});

/** Recover direct receipts and group history in test context t without copying local state. */
test('Beta recovery separates replicated activity from device-only settings',{timeout:90000},async t=>{
  const root=await mkdtemp(join(tmpdir(),'lots-beta-'));
  const owner=await connect(t), other=await connect(t), third=await connect(t), fresh=await connect(t);
  try{
    const members=[],cards=[];
    let words,originalJournal;
    for(const [client,name] of [[owner,'A'],[other,'B'],[third,'C']]){
      const identity=await client.call('account.register',{nickname:name});
      members.push(identity.accountId);
      if(client===owner)originalJournal=identity.journalId;
      if(client===owner)({words}=await client.call('account.getRecoveryPhrase'));
      await client.call('account.confirmRecoveryPhrase');
      await client.call('archive.open',{root:join(root,name)});
      cards.push((await client.call('account.getContactCard')).card);
    }
    const [accountId,remoteId]=members;
    for(const card of cards.slice(1))await owner.call('contacts.verifyCard',{card,save:'true'});
    await other.call('contacts.verifyCard',{card:cards[0],save:'true'});
    const {addresses:[endpoint]}=await other.call('network.start');
    assert.ok((await owner.call('network.setSavedPeers',{peers:[endpoint]}))[0]===endpoint);
    await owner.call('network.bootstrap',{discover:false,peers:[endpoint]});
    const direct=await owner.call('messages.send',{card:cards[1],text:'sample'});
    await eventually(async()=>(await other.call('archive.status')).indexed==='1');
    assert.equal(await other.call('messages.acknowledge',{cursor:direct.cursor}),true);
    const group={name:'Trial',members:members.sort()};
    assert.equal(await owner.call('groups.send',{...group,text:'group'}),2);
    await eventually(async()=>(await other.call('archive.status')).indexed==='4');
    const [copy]=await other.call('groups.messages',group);
    assert.equal(await other.call('messages.acknowledge',{cursor:copy.cursor}),'INVALID_PARAMS');
    const [activity]=await owner.call('groups.activity');
    const slot={accountId:activity.localId};
    assert.equal(await owner.call('drafts.set',{...slot,text:'private'}),true);
    await owner.call('account.logout');
    const restored=await fresh.call('account.restore',{words});
    assert.ok(restored.accountId===accountId && restored.journalId!==originalJournal);
    assert.equal((await fresh.call('archive.open',{root:join(root,'new')})).indexed,'0');
    await fresh.call('network.bootstrap',{discover:false,peers:[endpoint]});
    await eventually(async()=>(await fresh.call('archive.status')).indexed==='4');
    assert.deepEqual(await fresh.call('messages.receipts',{accountId:remoteId,cursors:[direct.cursor]}),[direct.cursor]);
    assert.equal((await fresh.call('groups.messages',group)).length,1);
    assert.ok((await fresh.call('drafts.get',slot)).text==='');
    assert.deepEqual(await fresh.call('network.savedPeers'),[]);
  }finally{
    for(const client of [owner,other,third,fresh])await client.call('account.logout');
    await rm(root,{force:true,recursive:true});
  }
});

/** Restore a phrase in a clean process for test context t. No old files or keys cross the network. */
test('Fresh recovery reads both directions after original logout', {timeout:90000}, async t=>{
  const root=await mkdtemp(join(tmpdir(),'lots-restore-'));
  const original=await connect(t), source=await connect(t), fresh=await connect(t);
  try{
    const owner=await original.call('account.register',{nickname:'Origin'});
    const {words}=await original.call('account.getRecoveryPhrase');
    const remote=await source.call('account.register',{nickname:'Source'});
    for(const [client,name] of [[original,'old'],[source,'source']]){
      await client.call('account.confirmRecoveryPhrase');
      await client.call('archive.open',{root:join(root,name)});
    }
    const {addresses:[endpoint]}=await source.call('network.start');
    await original.call('network.bootstrap',{discover:false,peers:[endpoint]});
    await original.call('messages.send',{...await source.call('account.getContactCard'),text:'outgoing'});
    await eventually(async()=> (await source.call('archive.status')).indexed==='1');
    await source.call('messages.send',{...await original.call('account.getContactCard'),text:'incoming'});
    await eventually(async()=> (await original.call('archive.status')).indexed==='2');
    await original.call('account.logout');
    const account=await fresh.call('account.restore',{words});
    assert.equal(account.accountId,owner.accountId);
    assert.notEqual(account.journalId,owner.journalId);
    assert.equal((await fresh.call('archive.open',{root:join(root,'new')})).indexed,'0');
    await fresh.call('history.set',{days:'7'});
    await fresh.call('network.bootstrap',{discover:false,peers:[endpoint]});
    await eventually(async()=> (await fresh.call('archive.status')).indexed==='2');
    const rows=await fresh.call('messages.list',{accountId:remote.accountId});
    assert.ok(rows.some(row=>row.outgoing && row.text==='outgoing'));
    assert.ok(rows.some(row=>!row.outgoing && row.text==='incoming'));
    assert.equal((await fresh.call('archive.status')).chain,'empty');
  }finally{
    for(const client of [original,source,fresh])await client.call('account.logout');
    await rm(root,{recursive:true,force:true});
  }
});

/** Complete when probe succeeds or fail after attempts polls without logging peer data. */
async function eventually(probe, attempts = 300) {
  for (let attempt = 0; attempt < attempts; attempt++) {
    if (await probe()) return;
    await new Promise(resolve => setTimeout(resolve, 75));
  }
  assert.fail('Peer did not converge');
}

/** Use two genuine API processes with independent credentials, sockets and archives. */
test('Network exchanges offline and live records between API processes', {timeout: 75000}, async t => {
  const root = await mkdtemp(join(tmpdir(), 'lots-net-'));
  const a = await connect(t), b = await connect(t);
  try {
    const alice = await a.call('account.register', {nickname:'Alice'});
    const bob = await b.call('account.register', {nickname:'Bob'});
    assert.equal(await a.call('network.start'), 'ARCHIVE_CLOSED');
    for (const [peer, name] of [[a, 'a'], [b, 'b']]) {
      await peer.call('account.confirmRecoveryPhrase');
      await peer.call('archive.open', {root:join(root, name)});
      assert.deepEqual(await peer.call('network.status'), {running:false, addresses:[], peers:0});
    }
    const {card} = await b.call('account.getContactCard');
    await a.call('messages.send', {card, text:'offline'});
    const {addresses:[address]} = await a.call('network.start');
    assert.ok(address.startsWith('/ip4/127.0.0.1/tcp/') && address.includes('/p2p/'));
    assert.equal(await a.call('network.start'), 'NETWORK_RUNNING');
    assert.equal(await b.call('network.dial', {address}), 'NETWORK_STOPPED');
    assert.deepEqual(await b.call('network.savedPeers'), []);
    assert.deepEqual(await b.call('network.setSavedPeers', {peers:[address]}), [address]);
    assert.deepEqual(await b.call('network.startupPeers'), []);
    assert.deepEqual(await b.call('network.setStartupPeers', {peers:[address]}), [address]);
    assert.equal(await b.call('network.setSavedPeers', {peers:['bad']}), 'INVALID_ADDRESS');
    assert.equal(await b.call('network.setSavedPeers', {peers:[],extra:1}), 'INVALID_PARAMS');
    await b.call('archive.close');
    await b.call('archive.open', {root:join(root, 'b')});
    assert.deepEqual(await b.call('network.savedPeers'), [address]);
    assert.deepEqual(await b.call('network.startupPeers'), [address]);
    assert.deepEqual(await b.call('network.setStartupPeers', {peers:[]}), []);
    assert.equal((await b.call('network.status')).running, false);
    await b.call('network.start');
    assert.equal(await b.call('network.dial', {address:'invalid'}), 'INVALID_ADDRESS');
    assert.equal(await b.call('network.dial', {address}), true);
    await eventually(async () => (await b.call('messages.list', {accountId:alice.accountId}))[0]?.text === 'offline');
    assert.equal((await a.call('network.status')).peers, 1);
    const offer = await b.call('contacts.createInvitation',{peers:[address]});
    const note = await b.call('messages.send',{...await a.call('account.getContactCard'), text:offer.text});
    await eventually(async () => (await a.call('messages.list',{accountId:bob.accountId})).some(row => row.cursor === note.cursor));
    const received = await a.call('messages.read',{journalId:note.journalId,number:note.number});
    const inspected = await a.call('contacts.previewInvitation',{text:received.text});
    assert.ok(inspected.accountId === received.accountId && inspected.accountId === bob.accountId);
    assert.deepEqual(inspected.peers,[address]);
    assert.deepEqual(await a.call('network.savedPeers'),[]);
    const reply = await b.call('messages.send', {...await a.call('account.getContactCard'), text:'reply'});
    // Equal timestamps and sequence numbers are ordered by journal, not arrival.
    await eventually(async () => (await a.call('messages.list', {accountId:bob.accountId})).some(
      row => !row.outgoing && row.journalId === reply.journalId && row.number === reply.number && row.text === 'reply',
    ));
    assert.equal(await b.call('network.stop'), true);
    await eventually(async () => (await a.call('network.status')).peers === 0);
    await a.call('messages.send', {card, text:'catch up'});
    const request = {discover:false, peers:[address]};
    assert.equal(await b.call('network.bootstrap', {...request,discover:'false'}), 'INVALID_PARAMS');
    assert.equal(await b.call('network.bootstrap', {...request,extra:0}), 'INVALID_PARAMS');
    assert.equal(await b.call('network.bootstrap', {...request,peers:[address,'bad']}), 'INVALID_ADDRESS');
    assert.equal(await b.call('network.bootstrap', {...request,peers:Array(33).fill(address)}), 'INVALID_ADDRESS');
    assert.equal((await b.call('network.status')).running, false);
    assert.equal((await b.call('network.bootstrap', request)).running, true);
    // The reply and catch-up can share both the timestamp and sequence number.
    await eventually(async () => (await b.call('messages.list', {accountId:alice.accountId})).some(row => row.text === 'catch up'));
    assert.equal((await b.call('messages.list',{accountId:alice.accountId})).length,4);
    await b.call('archive.close');
    assert.equal(await b.call('network.status'), 'ARCHIVE_CLOSED');
    await a.call('account.logout');
    assert.equal((await b.call('archive.open', {root:join(root,'a')})).indexed, '4');
  } finally {
    await a.call('account.logout');
    await b.call('account.logout');
    await rm(root, {recursive:true, force:true});
  }
});

/** Keep the direct link blocked while two isolated writers use a third archive.
 * The test context t owns three API processes. Complete after verifying each
 * participant's history, opaque replication and a second independent outage.
 */
test('Blocked direct path permits catch-up through another pinned archive', {timeout: 110000}, async t => {
  const root = await mkdtemp(join(tmpdir(), 'lots-islands-'));
  const a = await connect(t), b = await connect(t), hub = await connect(t);
  let rejected = 0;
  const filter = createServer(socket => {
    rejected++;
    socket.destroy();
  });
  try {
    filter.listen(0, '127.0.0.1');
    await once(filter, 'listening');
    for (const [peer, name] of [[a, 'a'], [b, 'b'], [hub, 'third']]) {
      await peer.call('account.register', {nickname:name});
      await peer.call('account.confirmRecoveryPhrase');
      assert.equal((await peer.call('archive.open', {root:join(root, name)})).indexed, '0');
    }
    const cardA = await a.call('account.getContactCard');
    const cardB = await b.call('account.getContactCard');
    const origin = (await a.call('network.start')).addresses[0];
    const blocked = origin.replace(/\/tcp\/\d+\//, '/tcp/' + filter.address().port + '/');
    const spare = (await hub.call('network.start')).addresses[0];
    await b.call('network.bootstrap', {discover:false, peers:[blocked, spare]});
    await eventually(async () => rejected > 0 && (await b.call('network.status')).peers === 1);
    /** Send a distinct pair for round and check the isolated and merged inventories.
     * Resolve only when every archive holds each record exactly once.
     */
    async function exchange(round) {
      const left = await a.call('messages.send', {...cardB, text:'left-' + round});
      const right = await b.call('messages.send', {...cardA, text:'right-' + round});
      const partial = String(2 * round - 1);
      await eventually(async () => (await hub.call('archive.status')).indexed === partial);
      assert.equal((await a.call('archive.status')).indexed, partial);
      assert.equal((await b.call('archive.status')).indexed, partial);
      assert.equal((await a.call('network.status')).peers, 0);
      assert.equal(await a.call('network.dial', {address:spare}), true);
      for (const peer of [a, b, hub]) {
        await eventually(async () => (await peer.call('archive.status')).indexed === String(2 * round));
        for (const {journalId, number} of [left, right]) {
          const message = await peer.call('messages.read', {journalId, number});
          if (peer === hub) assert.ok(message === null);
          else assert.ok(message?.text === (journalId === left.journalId ? 'left-' : 'right-') + round);
        }
      }
      assert.equal((await hub.call('network.status')).peers, 2);
      assert.deepEqual(await hub.call('conversations.list'), []);
    }
    await exchange(1);
    await a.call('network.stop');
    await eventually(async () => (await hub.call('network.status')).peers === 1);
    await a.call('network.start');
    await exchange(2);
  } finally {
    filter.close();
    for (const peer of [a, b, hub]) await peer.call('account.logout');
    await rm(root, {recursive:true, force:true});
  }
});

/** Forward loopback traffic to port. With pace enabled, slow the first connection
 * so the caller can stall it mid-page. Return the listener, controls and cleanup.
 */
function linkTo(port, pace = false) {
  const sockets = new Set();
  const link = {available:false, attempts:0, connections:0, stalled:false};
  const proxy = createServer(front => {
    link.attempts++;
    if (!link.available) return front.destroy();
    const back = tcp(port, '127.0.0.1');
    const initial = ++link.connections === 1;
    for (const [socket, other] of [[front, back], [back, front]]) {
      sockets.add(socket);
      socket.on('error', () => socket.destroy());
      socket.on('close', () => { sockets.delete(socket); other.destroy(); });
    }
    front.pipe(back);
    if (!pace || !initial) return back.pipe(front);
    // Pace the first path so the test can stop between two verified records.
    back.on('data', chunk => {
      back.pause();
      setTimeout(() => {
        if (!link.stalled && !front.destroyed) front.write(chunk);
        back.resume();
      }, 25);
    });
  });
  /** Destroy both sides of each connection without stopping the listener. */
  function drop() {
    for (const socket of sockets) socket.destroy();
  }
  /** Stop accepting test connections and release all remaining sockets. */
  function close() {
    proxy.close();
    drop();
  }
  return {proxy, link, drop, close};
}

/** Use context t to reject an endpoint serving another transport identity.
 * Complete after the genuine alternate supplies a block and the impostor remains empty.
 */
test('An alternate cannot change the pinned identity', {timeout: 55000}, async t=>{
  const root=await mkdtemp(join(tmpdir(),'lots-identity-'));
  const a=await connect(t), b=await connect(t), other=await connect(t);
  try{
    for(const [client,name] of [[a,'a'],[b,'b'],[other,'c']]){
      await client.call('account.register',{nickname:name});
      await client.call('account.confirmRecoveryPhrase');
      await client.call('archive.open',{root:join(root,name)});
    }
    const {addresses:[real]}=await a.call('network.start');
    const {addresses:[unrelated]}=await other.call('network.start');
    const wrong=unrelated.split('/p2p/')[0]+'/p2p/'+real.split('/p2p/')[1];
    await b.call('messages.send',{...await a.call('account.getContactCard'),text:'test'});
    const began=performance.now();
    await b.call('network.bootstrap',{discover:false,peers:[wrong,real]});
    await eventually(async()=> (await a.call('archive.status')).indexed==='1');
    // A verified alternate must win before the next ten-second maintenance tick.
    assert.ok(performance.now()-began<9000,'Route search waited for periodic maintenance');
    assert.equal((await other.call('archive.status')).indexed,'0');
    assert.equal((await other.call('network.status')).peers,0);
    const pins=await b.call('network.peers');
    assert.ok(pins.length===1 && pins[0].connected && real.endsWith('/'+pins[0].id));
  }finally{
    for(const client of [a,b,other]) await client.call('account.logout');
    await rm(root,{recursive:true,force:true});
  }
});

/** Use two approved routes in context t. A healthy route should survive a transient disconnect. */
test('Prefer a synchronized path once and fall back after failure', {timeout: 95000}, async t=>{
  const root=await mkdtemp(join(tmpdir(),'lots-prefer-'));
  const a=await connect(t), b=await connect(t);
  const routes=[];
  try {
    for(const [client,name] of [[a,'a'],[b,'b']]){
      await client.call('account.register',{nickname:name});
      await client.call('account.confirmRecoveryPhrase');
      await client.call('archive.open',{root:join(root,name)});
    }
    const {addresses:[original]}=await a.call('network.start');
    const port=Number(original.split('/')[4]);
    const peers=[];
    for(let i=0;i<2;i++){
      const route=linkTo(port);
      routes.push(route);
      route.proxy.listen(0,'127.0.0.1');
      await once(route.proxy,'listening');
      route.link.available=true;
      peers.push(original.replace('/tcp/'+port+'/','/tcp/'+route.proxy.address().port+'/'));
    }
    await b.call('network.bootstrap',{discover:false,peers});
    await eventually(async()=> (await b.call('sync.status')).lastSuccess!=null);
    assert.equal(routes[0].link.connections,1);
    routes[0].drop();
    await eventually(async()=>routes[0].link.connections+routes[1].link.connections>=2);
    assert.equal(routes[1].link.attempts,0);
    await eventually(async()=> (await b.call('network.status')).peers===1);
    routes[0].link.available=false;
    routes[0].drop();
    await a.call('messages.send',{...await b.call('account.getContactCard'),text:'fallback'});
    await eventually(async()=> (await b.call('archive.status')).indexed==='1',600);
    assert.ok(routes[1].link.connections>0);
  } finally{
    for(const route of routes)route.close();
    for(const client of [a,b])await client.call('account.logout');
    await rm(root,{recursive:true,force:true});
  }
});

/** Use context t to validate two addresses for one identity across alternating outages.
 * Complete after both routes carry authenticated history and the first works again.
 */
test('Pinned routes alternate after each path fails', {timeout: 95000}, async t => {
  const root = await mkdtemp(join(tmpdir(), 'lots-routes-'));
  const a = await connect(t), b = await connect(t);
  const routes = [];
  try {
    for(const [client, name] of [[a,'a'], [b,'b']]) {
      await client.call('account.register', {nickname:name});
      await client.call('account.confirmRecoveryPhrase');
      await client.call('archive.open', {root:join(root, name)});
    }
    const {addresses:[original]} = await a.call('network.start');
    const port = Number(original.split('/')[4]);
    const peers = [];
    for(let i=0; i<2; i++) {
      const route = linkTo(port);
      routes.push(route);
      route.proxy.listen(0, '127.0.0.1');
      await once(route.proxy, 'listening');
      peers.push(original.replace('/tcp/' + port + '/', '/tcp/' + route.proxy.address().port + '/'));
    }
    const {card} = await b.call('account.getContactCard');
    routes[0].link.available = true;
    await b.call('network.bootstrap', {discover:false, peers});
    for(let i=0; i<3; i++){
      const path = routes[i%2];
      if(i){
        const previous = routes[(i-1)%2];
        previous.link.available = false;
        previous.drop();
        await eventually(async()=> (await b.call('network.status')).peers === 0);
        path.link.available = true;
      }
      await a.call('messages.send', {card, text:String(i)});
      await eventually(async()=> (await b.call('archive.status')).indexed === String(i+1));
      assert.equal(path.link.connections, i===2 ? 2 : 1);
      const identities = await b.call('network.peers');
      assert.equal(identities.length, 1);
      assert.ok(identities[0].pinned && identities[0].connected && original.endsWith('/'+identities[0].id));
    }
    await b.call('network.stop');
    assert.deepEqual(await b.call('network.setSavedPeers', {peers}), peers);
    assert.deepEqual(await b.call('network.savedPeers'), peers);
  } finally {
    for (const route of routes) route.close();
    for (const client of [a,b]) await client.call('account.logout');
    await rm(root,{recursive:true,force:true});
  }
});

/** Use test context t for two isolated callers. Complete after an unavailable
 * startup peer, a silent stall mid-page and a two-way recovery with no redial by the caller.
 */
test('Pinned bootstrap repairs a silent stall during paged history', {timeout: 95000}, async t => {
  const root = await mkdtemp(join(tmpdir(), 'lots-stall-'));
  const a = await connect(t), b = await connect(t);
  let route;
  try {
    const alice = await a.call('account.register', {nickname:'A'});
    const bob = await b.call('account.register', {nickname:'B'});
    for (const [peer, name] of [[a, 'a'], [b, 'b']]) {
      await peer.call('account.confirmRecoveryPhrase');
      await peer.call('archive.open', {root:join(root, name)});
    }
    const {card} = await b.call('account.getContactCard');
    for (let i = 1; i <= 20; i++) {
      assert.equal((await a.call('messages.send', {card, text:String(i)})).number, String(i));
    }
    const {addresses:[original]} = await a.call('network.start');
    const port = Number(original.split('/')[4]);
    route = linkTo(port, true);
    const {proxy, link} = route;
    proxy.listen(0, '127.0.0.1');
    await once(proxy, 'listening');
    const address = original.replace('/tcp/' + port + '/', '/tcp/' + proxy.address().port + '/');
    const status = await b.call('network.bootstrap', {discover:false, peers:[address]});
    assert.ok(status.running && !status.peers);
    await eventually(() => link.attempts > 0);
    const reply = await b.call('messages.send', {...await a.call('account.getContactCard'), text:'local'});
    assert.equal(reply.number, '1');
    link.available = true;
    await eventually(async () => Number((await b.call('archive.status')).indexed) > 1);
    link.stalled = true;
    const partial = await b.call('messages.list', {accountId:alice.accountId});
    assert.ok(partial.length > 1 && partial.length < 17);
    assert.ok(partial.some(row => row.number === '20' && !row.outgoing));
    assert.equal((await b.call('network.status')).peers, 1);
    assert.equal((await a.call('messages.send', {card, text:'21'})).number, '21');
    await eventually(() => link.connections >= 2, 500);
    for (const [peer, accountId] of [[a, bob.accountId], [b, alice.accountId]]) {
      await eventually(async () => (await peer.call('archive.status')).indexed === '22');
      const rows = await peer.call('messages.list', {accountId, limit:'50'});
      assert.equal(rows.length, 22);
      assert.equal(new Set(rows.map(row => row.journalId + '/' + row.number)).size, 22);
      assert.ok(rows.every(row => row.text === (row.journalId === reply.journalId ? 'local' : row.number)));
    }
    const stats = await b.call('network.statistics');
    assert.equal(stats.receivedBlocks, '21');
    assert.ok(Number(stats.receivedBytes) > 0 && Number(stats.retries) >= 1);
    assert.ok(Number((await a.call('network.statistics')).sentBlocks) >= 20);
    assert.equal(stats.lastError, 'timeout');
    assert.equal((await b.call('network.peers'))[0].pinned, true);
    await eventually(async () => (await b.call('sync.status')).lastSuccess !== null);
    await b.call('archive.close');
    assert.equal(await b.call('network.peers'), 'ARCHIVE_CLOSED');
    const reopened = await b.call('archive.open', {root:join(root, 'b')});
    assert.equal(reopened.indexed, '22');
    assert.equal((await b.call('network.status')).running, false);
  } finally {
    route?.close();
    await a.call('account.logout');
    await b.call('account.logout');
    await rm(root, {recursive:true, force:true});
  }
});

/** Use context t to verify catch-up after a TCP disconnect with the original identity. */
test('Pinned reconnect repairs a dropped stream without another dial', {timeout: 65000}, async t => {
  const root = await mkdtemp(join(tmpdir(), 'lots-retry-'));
  const a = await connect(t), b = await connect(t);
  let route;
  try {
    const {accountId} = await a.call('account.register', {nickname:'A'});
    await b.call('account.register', {nickname:'B'});
    for (const [peer, name] of [[a, 'a'], [b, 'b']]) {
      await peer.call('account.confirmRecoveryPhrase');
      await peer.call('archive.open', {root:join(root, name)});
      await peer.call('network.start');
    }
    const original = (await a.call('network.status')).addresses[0];
    const port = Number(original.split('/')[4]);
    route = linkTo(port);
    const {proxy, link} = route;
    link.available = true;
    proxy.listen(0, '127.0.0.1');
    await once(proxy, 'listening');
    const address = original.replace('/tcp/' + port + '/', '/tcp/' + proxy.address().port + '/');
    assert.equal(await b.call('network.connect', {address}), true);
    await eventually(async () => (await b.call('network.status')).peers === 1);
    link.available = false;
    route.drop();
    await eventually(async () => (await b.call('network.status')).peers === 0);
    const {card} = await b.call('account.getContactCard');
    await a.call('messages.send', {card, text:'during outage'});
    link.available = true;
    for (let i = 0; i < 3; i++) assert.equal(await b.call('network.refresh'), true);
    await eventually(async () => (await b.call('messages.list', {accountId}))[0]?.text === 'during outage');
    assert.equal((await b.call('messages.list', {accountId})).length, 1);
    assert.equal((await b.call('network.status')).peers, 1);
  } finally {
    route?.close();
    await a.call('account.logout');
    await b.call('account.logout');
    await rm(root, {recursive:true, force:true});
  }
});

/** Use a disposable archive to prove local expiry, persistence and peer isolation. */
test('History limits prune only the selected archive and expansion fetches again', {timeout: 55000}, async t => {
  const root = await mkdtemp(join(tmpdir(), 'lots-days-'));
  const a = await connect(t), b = await connect(t);
  const vectors = JSON.parse(await readFile(new URL('./vectors.json', import.meta.url), 'utf8'));
  const block = vectors.bobToAliceHex;
  try {
    for (const [peer, name] of [[a, 'a'], [b, 'b']]) {
      await peer.call('account.register', {nickname:name});
      await peer.call('account.confirmRecoveryPhrase');
      assert.equal(await peer.call('history.get'), 'ARCHIVE_CLOSED');
      await peer.call('archive.open', {root:join(root, name)});
      assert.deepEqual(await peer.call('history.get'), {days:'all'});
      assert.equal(await peer.call('archive.importBlock', {block}), 'stored');
    }
    for (const days of ['0', '01', '-1', '4294967296', ' 1', 1]) {
      assert.equal(await b.call('history.set', {days}), 'INVALID_PARAMS');
    }
    assert.equal((await b.call('archive.status')).indexed, '1');
    assert.deepEqual(await b.call('history.set', {days:'1'}), {days:'1',removed:'1',preserved:'0'});
    assert.equal((await b.call('archive.status')).indexed, '0');
    assert.equal((await a.call('archive.status')).indexed, '1');
    await b.call('archive.close');
    await b.call('archive.open', {root:join(root,'b')});
    assert.deepEqual(await b.call('history.get'), {days:'1'});
    assert.equal((await b.call('history.maintain')).removed, '0');
    assert.equal(await b.call('archive.importBlock',{block}),'BLOCK_EXPIRED');
    const {addresses:[address]} = await a.call('network.start');
    await b.call('network.start');
    await b.call('network.dial',{address});
    await eventually(async () => (await b.call('network.status')).peers === 1);
    assert.equal((await b.call('history.set',{days:'all'})).days,'all');
    await eventually(async () => (await b.call('archive.status')).indexed === '1');
    assert.equal((await b.call('history.set',{days:'1'})).removed,'1');
    assert.equal((await a.call('archive.status')).indexed,'1');
  } finally {
    await a.call('account.logout');
    await b.call('account.logout');
    await rm(root,{recursive:true,force:true});
  }
});

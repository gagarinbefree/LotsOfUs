// Real TCP, Noise and Yamux interoperability against a temporary Rust node.
import test from 'node:test';
import assert from 'node:assert/strict';
import {spawn,spawnSync} from 'node:child_process';
import {once} from 'node:events';
import {createInterface} from 'node:readline';
import {fileURLToPath} from 'node:url';
import {join} from 'node:path';
import {tmpdir} from 'node:os';
import {mkdirSync,mkdtempSync,readFileSync,rmSync,writeFileSync} from 'node:fs';
import {createLibp2p} from 'libp2p';
import {blake3} from '@noble/hashes/blake3.js';
import {gossipsub,StrictNoSign} from '@libp2p/gossipsub';
import {identify} from '@libp2p/identify';
import {tcp} from '@libp2p/tcp';
import {noise} from '@libp2p/noise';
import {yamux} from '@libp2p/yamux';
import {multiaddr} from '@multiformats/multiaddr';
import {account,open,send} from './reference.mjs';
import {parseSegment} from './segment.mjs';
import {id,protocol,read,serve,query} from './sync.mjs';
import v from './vectors.json' with {type:'json'};

// Require both peers to serve and retrieve independent signed messages over one connection.
test('JS and Rust exchange signed messages over libp2p', {timeout:180000}, async (t)=>{
  const root=fileURLToPath(new URL('../',import.meta.url));
  const build=spawnSync('cargo',['build','--locked','-p','lotsofus-node','--message-format=json'],{cwd:root,encoding:'utf8'});
  assert.equal(build.status,0,build.stderr);
  const exe=build.stdout.trim().split('\n').map(line=>JSON.parse(line)).find(x=>x.target?.name==='lotsofus-node' && x.executable).executable;
  const dir=mkdtempSync(join(tmpdir(),'lots-sync-'));
  const history=join(dir,'history');
  const file=join(history,'2023-11-14.0001.lot');
  mkdirSync(history);
  writeFileSync(file,Buffer.from(v.lotSegmentHex,'hex'));
  const peer=spawn(exe,['--serve',dir],{stdio:['pipe','pipe','inherit']});
  const lines=createInterface({input:peer.stdout});
  const events=lines[Symbol.asyncIterator]();
  const exit=once(peer,'exit');
  let client;
  t.after(async ()=>{
    if(peer.exitCode===null) peer.kill();
    await exit;
    await client?.stop();
    rmSync(dir,{recursive:true,force:true});
  });
  const first=(await events.next()).value;
  assert.match(first,/^listening /);
  const addr=multiaddr(first.slice(10));
  const alice=await account(0);
  const bob=await account(255);
  const reply=await send(alice,bob,Buffer.from('test reply'));
  const topic='/lotsofus/blocks/1.0.0';
  client=await createLibp2p({
    addresses:{listen:[]},transports:[tcp()],connectionEncrypters:[noise()],streamMuxers:[yamux()],
    services:{identify:identify(),pubsub:gossipsub({
      globalSignaturePolicy:StrictNoSign, msgIdFn:message=>blake3(message.data),floodPublish:true
    })}
  });
  const pubsub=client.services.pubsub;
  pubsub.subscribe(topic);
  await client.handle(protocol,async stream=>{
    const incoming=await read(stream,77);
    stream.send(serve(incoming,[reply]));
    await stream.close();
  });
  const conn=await client.dial(addr,{signal:AbortSignal.timeout(10000)});
  const seed=Buffer.from(v.bobToAliceHex,'hex');
  const got=await query(conn,Buffer.from(v.syncGetHex,'hex'));
  assert.equal(got[0],3);
  assert.deepEqual(got.subarray(1),seed);
  assert.equal((await open(alice,got.subarray(1))).nickname,'Борис');
  const page=await query(conn,Buffer.from([0]));
  assert.equal(page[0],2);
  assert.ok(page.subarray(1).includes(id(seed)));
  const timeout=AbortSignal.timeout(25000);
  timeout.addEventListener('abort',()=>peer.kill(),{once:true});
  // Wait for both the durable download and the peer's live subscription in either order.
  const seen=new Set();
  while(!seen.has('indexed=2') || !seen.has('subscribed')){
    const event=await events.next();
    assert.equal(event.done,false,'subscription or inventory timed out');
    seen.add(event.value);
  }
  const push=await send(bob,alice,Buffer.from('live from JS'));
  const published=await pubsub.publish(topic,push);
  assert.ok(published.recipients.length);
  for(;;){
    const event=await events.next();
    assert.equal(event.done,false,'no live event');
    if(event.value==='live') break;
  }
  const outbound=await send(alice,bob,Buffer.from('live from Rust'));
  const incoming=once(pubsub,'message',{signal:timeout});
  const input=join(dir,'live.bin');
  writeFileSync(input,outbound);
  peer.stdin.write('import '+input+'\n');
  const [event]=await incoming;
  assert.equal(event.detail.topic,topic);
  const bytes=Buffer.from(event.detail.data);
  assert.deepEqual(bytes,outbound);
  assert.deepEqual((await open(bob,bytes)).text,Buffer.from('live from Rust'));
  // A local history change must hide expired inventory and reject exact old requests.
  const before=parseSegment(readFileSync(file));
  assert.deepEqual(before,[seed,reply,push,outbound]);
  assert.deepEqual((await open(bob,before[1])).text,Buffer.from('test reply'));
  peer.stdin.write('history 1\n');
  for(;;){
    const event=await events.next();
    assert.equal(event.done,false,'missing history change');
    if(event.value.startsWith('history=1 removed=1')) break;
  }
  assert.deepEqual(await query(conn,Buffer.of(0)),Buffer.of(2));
  assert.deepEqual(await query(conn,Buffer.from(v.syncGetHex,'hex')),Buffer.of(4));
  // The JavaScript source still holds its own block for a later expansion.
  peer.stdin.write('history all\n');
  let expanded=false;
  for(;;){
    const event=await events.next();
    assert.equal(event.done,false,'missing history restoration');
    if(event.value.startsWith('history=all ')) expanded=true;
    if(expanded && event.value==='indexed=1') break;
  }
  peer.stdin.write('quit\n');
  assert.equal((await exit)[0],0);
  const frames=parseSegment(readFileSync(file));
  assert.deepEqual(frames,[reply]);
});

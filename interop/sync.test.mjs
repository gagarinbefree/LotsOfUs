// Test packets independently of Rust and any sockets.
import test from 'node:test';
import assert from 'node:assert/strict';
import {serve} from './sync.mjs';
import v from './vectors.json' with {type:'json'};

// Require exact bytes for each request and response opcode.
test('sync v1 matches all published one-block vectors',()=>{
  const seed=Buffer.from(v.bobToAliceHex,'hex');
  for(const [request,response] of [[v.syncFirstHex,v.syncPageHex],[v.syncNextHex,'02'],[v.syncGetHex,v.syncBlockHex]]){
    assert.equal(serve(Buffer.from(request,'hex'),[seed]).toString('hex'),response);
  }
  assert.equal(serve(Buffer.from(v.syncGetHex,'hex'),[]).toString('hex'),v.syncMissingHex);
  for (const invalid of ['','01','0001','ff']) assert.throws(()=>serve(Buffer.from(invalid,'hex'),[seed]));
});

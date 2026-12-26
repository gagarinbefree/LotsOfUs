// Test peer for public synthetic identities only. No Rust code or bindings.
import {createPrivateKey, createPublicKey, createCipheriv, createDecipheriv,
  generateKeyPairSync, hkdfSync, pbkdf2Sync, randomBytes, sign, verify} from 'node:crypto';
import {CipherSuite, HkdfSha256} from '@hpke/core';
import {DhkemX25519HkdfSha256} from '@hpke/dhkem-x25519';
import {Chacha20Poly1305} from '@hpke/chacha20poly1305';

const kem = new DhkemX25519HkdfSha256();
const suite = new CipherSuite({kem, kdf: new HkdfSha256(), aead: new Chacha20Poly1305()});
/** Return a buffer joining all input `fields` in argument order. */
const concat = (...fields) => Buffer.concat(fields.map(x => Buffer.from(x)));
/** Return a buffer decoded from trusted hexadecimal `data`. */
const hex = data => Buffer.from(data, 'hex');
/** Return the public bytes derived from the supplied private `key`. */
const raw = key => createPublicKey(key).export({format:'der',type:'spki'}).subarray(-32);
/** Return the encoded protocol label for the requested `role`. */
const info = role => Buffer.from('LotsOfUs/' + role + '/v1');
const blockDomain = Buffer.from('LotsOfUs/block/v2');

/** Return normally when `condition` is true, otherwise throw without exposing the input. */
function check(condition) {
  if (!condition) throw Error('Invalid protocol record');
}

/** Verify `signature` against `bytes` with public key `pub`. Return normally on success or throw on failure. */
function checkSignature(pub, bytes, signature) {
  const key = createPublicKey({type:'spki',format:'der',
    key:concat(hex('302a300506032b6570032100'),pub)});
  check(verify(null,bytes,key,signature));
}

/** Resolve to a synthetic identity for fixture `value` 0 or 255. Reject other values. */
export async function account(value) {
  check(value === 0 || value === 255);
  const words = value === 0 ? 'abandon '.repeat(23)+'art' : 'zoo '.repeat(23)+'vote';
  const seed = pbkdf2Sync(words, 'mnemonic', 2048, 64, 'sha512');
  /** Return the fixture key bytes for the supplied purpose `label`. */
  const derive = label => hkdfSync('sha256',seed,'LotsOfUs/v1',label,32);
  const root = createPrivateKey({type:'pkcs8', format:'der',
    key:concat(hex('302e020100300506032b657004220420'),derive('account'))});
  const archive = await kem.deriveKeyPair(derive('archive'));
  return {id:raw(root),root,archive,publicKey:Buffer.from(await kem.serializePublicKey(archive.publicKey))};
}

/** Resolve to the content `key` sealed for `owner` under `role` and authenticated data `aad`. */
async function wrap(owner,role,key,aad) {
  const sender = await suite.createSenderContext({
    recipientPublicKey:owner.archive.publicKey, info:info(role)
  });
  return concat(sender.enc,await sender.seal(key,aad));
}

const inviteInfo = Buffer.from('LotsOfUs/invitation/v2');
const inviteProof = Buffer.from('LotsOfUs/invitation-sign/v2');

/** Return a fresh private invitation from synthetic account from to account to. */
export async function sealInvitation(from,to) {
  const device = generateKeyPairSync('ed25519').privateKey;
  const journal = raw(device);
  const keys = concat([1],from.id,from.publicKey);
  const card = concat(journal,keys,sign(null,concat(info('device'),keys,journal),from.root));
  const signature = sign(null,concat(inviteProof,to.id,card),device);
  const ctx = await suite.createSenderContext({recipientPublicKey:to.archive.publicKey,info:inviteInfo});
  return 'lots:2:' + concat(ctx.enc,await ctx.seal(concat(card,signature),to.id)).toString('hex');
}

/** Return the authenticated issuer card in text for owner or reject without revealing data. */
export async function openInvitation(owner,text) {
  check(text.length===553 && /^lots:2:[a-f0-9]{546}$/.test(text));
  const packet = hex(text.slice(7));
  const ctx = await suite.createRecipientContext({
    recipientKey:owner.archive.privateKey,info:inviteInfo,enc:packet.subarray(0,32)
  });
  const body = Buffer.from(await ctx.open(packet.subarray(32),owner.id));
  check(body.length===225 && body[32]===1);
  const card=body.subarray(0,161), journal=card.subarray(0,32);
  checkSignature(card.subarray(33,65),concat(info('device'),card.subarray(32,97),journal),card.subarray(97));
  checkSignature(journal,concat(inviteProof,owner.id,card),body.subarray(161));
  return card;
}

/** Resolve to a signed record containing `text` bytes sent by `from` to `to`. */
export async function send(from,to,text) {
  check(text.length <= 65535-317);
  const device = generateKeyPairSync('ed25519').privateKey;
  const journal = raw(device);
  const name = Buffer.from('Борис');
  const position = Buffer.alloc(12);
  position.writeBigUInt64BE(1n);
  position.writeUInt32BE(1700000000,8);
  const size = Buffer.alloc(2);
  size.writeUInt16BE(317+text.length);
  const header = concat([2],journal,position,Buffer.alloc(32),[name.length],name,to.id,size);
  const keys = concat([1],from.id,await kem.serializePublicKey(from.archive.publicKey));
  const binding = concat(keys,sign(null,concat(info('device'),keys,journal),from.root));
  const key = randomBytes(32);
  const nonce = randomBytes(12);
  const aad = concat(header,binding);
  const prefix = concat(aad,await wrap(from,'out',key,aad),await wrap(to,'in',key,aad),nonce);
  const cipher = createCipheriv('chacha20-poly1305',key,nonce,{authTagLength:16});
  cipher.setAAD(prefix);
  const record = concat(prefix,cipher.update(text),cipher.final(),cipher.getAuthTag());
  return concat(record,sign(null,concat(blockDomain,record),device));
}

/** Verify `packet` for test account `owner` and resolve to its decoded fields and text, or reject invalid input. */
export async function open(owner,packet) {
  check(packet.length >= 176+1+317 && packet[0] === 2);
  const journal = packet.subarray(1,33);
  const number = packet.readBigUInt64BE(33);
  const previous = packet.subarray(45,77);
  check(number > 0n && ((number===1n) === previous.equals(Buffer.alloc(32))));
  const n = packet[77];
  const nickname = new TextDecoder('utf-8',{fatal:true,ignoreBOM:true}).decode(packet.subarray(78,78+n));
  check(n && !/^\p{White_Space}|\p{White_Space}$/u.test(nickname));
  const recipient = packet.subarray(78+n,110+n);
  const length = packet.readUInt16BE(110+n);
  check(length >= 317 && packet.length === 176+n+length);
  checkSignature(journal,concat(blockDomain,packet.subarray(0,-64)),packet.subarray(-64));
  const body = packet.subarray(112+n,-64);
  check(body[0] === 1);
  const sender = body.subarray(1,33);
  checkSignature(sender,concat(info('device'),body.subarray(0,65),journal),body.subarray(65,129));
  const own = sender.equals(owner.id);
  check(own || recipient.equals(owner.id));
  const pos = own ? 129 : 209;
  const ctx = await suite.createRecipientContext({
    recipientKey:owner.archive.privateKey, info:info(own?'out':'in'),
    enc:body.subarray(pos,pos+32)
  });
  const key = await ctx.open(body.subarray(pos+32,pos+80),packet.subarray(0,112+n+129));
  const cipher = createDecipheriv('chacha20-poly1305',key,body.subarray(289,301),{authTagLength:16});
  cipher.setAAD(packet.subarray(0,112+n+301));
  cipher.setAuthTag(body.subarray(-16));
  const text = concat(cipher.update(body.subarray(301,-16)),cipher.final());
  return {sender,recipient,encryption:body.subarray(33,65),number,previous,nickname,text};
}

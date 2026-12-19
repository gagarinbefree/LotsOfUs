// Use only the Bob -> Alice public fixture identities from vectors.json.
import {createReadStream} from 'node:fs';
import {account, open} from './reference.mjs';

try {
  const input = process.argv[2] ? createReadStream(process.argv[2]) : process.stdin;
  const chunks = [];
  let size = 0;
  for await (const chunk of input) {
    size += chunk.length;
    if (size > 176+255+65535) throw Error();
    chunks.push(chunk);
  }
  const packet = Buffer.concat(chunks);
  const a = await account(0);
  const b = await account(255);
  const incoming = await open(a,packet);
  const outgoing = await open(b,packet);
  if (!incoming.sender.equals(b.id) || !incoming.recipient.equals(a.id) ||
      !incoming.encryption.equals(b.publicKey) || !outgoing.text.equals(incoming.text) ||
      !incoming.text.equals(Buffer.from('Привет!'))) throw Error();
  console.log('LotsOfUs 0.2: ok');
} catch {
  console.error('LotsOfUs 0.2: rejected');
  process.exitCode = 1;
}

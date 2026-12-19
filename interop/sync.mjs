// Independent sync v1 example for public, previously authenticated fixture blocks.
import {blake3} from '@noble/hashes/blake3.js';

/** Negotiate this exact version on each libp2p stream. */
export const protocol='/lotsofus/sync/1.0.0';

/** Return a sortable inventory key for an authenticated `block`. */
export function id(block){
  return Buffer.concat([block.subarray(41,45),block.subarray(33,41),block.subarray(1,33),blake3(block)]);
}

/** Answer `request` from the verified `blocks` and return response bytes or throw on invalid framing. */
export function serve(request,blocks){
  const entries=blocks.map(block=>({key:id(block),block})).sort((a,b)=>Buffer.compare(b.key,a.key));
  const cursor=request.subarray(1);
  if(request[0]===0 && [1,77].includes(request.length)){
    const page=entries.filter(x=>!cursor.length || Buffer.compare(x.key,cursor)<0).slice(0,16);
    return Buffer.concat([Buffer.of(2),...page.map(x=>x.key)]);
  }
  if(request[0]===1 && request.length===77){
    const row=entries.find(x=>x.key.equals(cursor));
    return row ? Buffer.concat([Buffer.of(3),row.block]) : Buffer.of(4);
  }
  throw Error('Invalid request');
}

/** Read `stream` up to the byte `limit` and resolve to a nonempty packet or reject malformed input. */
export async function read(stream,limit){
  const chunks=[];
  let size=0;
  for await(const chunk of stream){
    size+=chunk.byteLength;
    if(size>limit) throw Error('Oversize packet');
    chunks.push(Buffer.from(chunk.subarray()));
  }
  if(!size) throw Error('Empty packet');
  return Buffer.concat(chunks);
}

/** Send `request` over `connection` and resolve to the bounded peer response or reject on transport failure. */
export async function query(connection,request){
  const stream=await connection.newStream(protocol,{signal:AbortSignal.timeout(10000)});
  stream.send(request);
  await stream.close();
  return read(stream,65967);
}

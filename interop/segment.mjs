// LOT v1 frames signed v2 blocks. Callers verify signatures separately.
const magic = Buffer.from([0x4c, 0x4f, 0x54, 1]);
const capacity = 8 * 1024 * 1024;

/** Return normally for a permitted record `length`, otherwise throw before reading the block. */
function validateLength(length) {
  if (length < 494 || length > 65966) throw Error('Invalid LOT record size');
}

/** Return block slices from complete LOT `bytes` or throw on malformed or incomplete input. */
export function parseSegment(bytes) {
  if (bytes.length > capacity || !bytes.subarray(0, 4).equals(magic)) {
    throw Error('Invalid LOT header or file size');
  }
  const blocks = [];
  let pos = 4;
  while (pos < bytes.length) {
    if (pos + 4 > bytes.length) throw Error('Incomplete LOT length');
    const size = bytes.readUInt32BE(pos);
    validateLength(size);
    pos += 4;
    if (pos + size > bytes.length) throw Error('Incomplete LOT block');
    blocks.push(bytes.subarray(pos, pos + size));
    pos += size;
  }
  return blocks;
}

/** Return one LOT buffer containing `blocks` in order or throw when a size limit is exceeded. */
export function segment(blocks) {
  const fields = [magic];
  let total = 4;
  for (const block of blocks) {
    validateLength(block.length);
    total += 4 + block.length;
    if (total > capacity) throw Error('Segment exceeds 8 MiB');
    const size = Buffer.alloc(4);
    size.writeUInt32BE(block.length);
    fields.push(size, block);
  }
  return Buffer.concat(fields);
}

// BLAKE3 derive_key for inputs of at most one block (64 bytes) and a 32 byte
// result. The iroh relay handshake signs exactly such a value, and WebCrypto
// has no BLAKE3. Checked against the reference implementation in the tests.
const IV = [
  0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
  0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];
const PERMUTATION = [2, 6, 3, 10, 7, 0, 4, 13, 1, 11, 12, 5, 9, 14, 15, 8];
const MIXES = [
  [0, 4, 8, 12], [1, 5, 9, 13], [2, 6, 10, 14], [3, 7, 11, 15],
  [0, 5, 10, 15], [1, 6, 11, 12], [2, 7, 8, 13], [3, 4, 9, 14],
];
const BLOCK_LEN = 64;
const ROUNDS = 7;
const SINGLE_BLOCK = 1 | 2 | 8; // CHUNK_START | CHUNK_END | ROOT
const DERIVE_KEY_CONTEXT = 32;
const DERIVE_KEY_MATERIAL = 64;

const rotr = (x, n) => (x >>> n) | (x << (32 - n));

function hashBlock(key, input, flags) {
  if (input.length > BLOCK_LEN) throw new RangeError("input exceeds one block");
  const block = new Uint8Array(BLOCK_LEN);
  block.set(input);
  const view = new DataView(block.buffer);
  let m = Array.from({ length: 16 }, (_, i) => view.getUint32(i * 4, true));
  const v = Uint32Array.from([
    ...key, ...IV.slice(0, 4), 0, 0, input.length, flags | SINGLE_BLOCK,
  ]);
  for (let round = 0; round < ROUNDS; round++) {
    MIXES.forEach(([a, b, c, d], i) => {
      v[a] += v[b] + m[2 * i];
      v[d] = rotr(v[d] ^ v[a], 16);
      v[c] += v[d];
      v[b] = rotr(v[b] ^ v[c], 12);
      v[a] += v[b] + m[2 * i + 1];
      v[d] = rotr(v[d] ^ v[a], 8);
      v[c] += v[d];
      v[b] = rotr(v[b] ^ v[c], 7);
    });
    m = PERMUTATION.map((from) => m[from]);
  }
  return Array.from({ length: 8 }, (_, i) => (v[i] ^ v[i + 8]) >>> 0);
}

export function deriveKey(context, material) {
  const key = hashBlock(IV, new TextEncoder().encode(context), DERIVE_KEY_CONTEXT);
  const out = new Uint8Array(32);
  const view = new DataView(out.buffer);
  hashBlock(key, material, DERIVE_KEY_MATERIAL).forEach((w, i) => view.setUint32(i * 4, w, true));
  return out;
}

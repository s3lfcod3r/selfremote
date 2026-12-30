// G.711 mu-law: speech in one byte per sample.
const BIAS = 0x84;
const MAX = 32_635;

export function encode(samples) {
  return Uint8Array.from(samples, (sample) => {
    const value = Math.max(-1, Math.min(1, sample)) * 32_767;
    const size = Math.min(MAX, Math.abs(Math.round(value))) + BIAS;
    const exponent = 24 - Math.clz32(size); // the highest bit is one of 7 to 14
    return ~((value < 0 ? 0x80 : 0) | (exponent << 4) | ((size >> (exponent + 3)) & 0x0f)) & 0xff;
  });
}

export function decode(bytes) {
  return Float32Array.from(bytes, (byte) => {
    const bits = ~byte & 0xff;
    const size = ((((bits & 0x0f) << 3) + BIAS) << ((bits >> 4) & 7)) - BIAS;
    return (bits & 0x80 ? -size : size) / 32_768;
  });
}

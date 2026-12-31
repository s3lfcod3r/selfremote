// The place for the server in the zip of a Mac program: a file of its own in
// the app that the signature leaves out. It is stored as it is, so that it can
// be replaced in place, but a zip also keeps a checksum of it in two places.
const PLACE = /^SelfRemote-(Hilfe|Admin)\.app\/Contents\/Resources\/en\.lproj\/locversion\.plist$/;
const COMMENT_LEN = 576; // the version and room, see program-version.js
const END_LEN = 22;
const MAX_LIST = 8 * 1024 * 1024;

/** Where the block and its checksums are, null when this is no such zip. `read(length, position)` returns bytes. */
export function findZipPlace(read, size, blockLength) {
  const endAt = size - COMMENT_LEN - END_LEN;
  if (endAt < 0) return null;
  const end = read(END_LEN, endAt);
  if (end.readUInt32LE(0) !== 0x06054b50 || end.readUInt16LE(20) !== COMMENT_LEN || end.readUInt32LE(12) > MAX_LIST) return null;
  const listAt = end.readUInt32LE(16);
  const list = read(end.readUInt32LE(12), listAt);
  for (let at = 0; at + 46 <= list.length && list.readUInt32LE(at) === 0x02014b50;) {
    const nameLength = list.readUInt16LE(at + 28);
    if (PLACE.test(list.toString("utf8", at + 46, at + 46 + nameLength))) {
      // Plain, not encrypted, and without sizes that only follow later.
      const isPlain = list.readUInt16LE(at + 10) === 0 && (list.readUInt16LE(at + 8) & 0b1001) === 0;
      if (!isPlain || list.readUInt32LE(at + 20) !== blockLength || list.readUInt32LE(at + 24) !== blockLength) return null;
      const start = list.readUInt32LE(at + 42);
      const local = read(30, start);
      if (local.readUInt32LE(0) !== 0x04034b50) return null;
      return { at: start + 30 + local.readUInt16LE(26) + local.readUInt16LE(28), sums: [start + 14, listAt + at + 16] };
    }
    at += 46 + nameLength + list.readUInt16LE(at + 30) + list.readUInt16LE(at + 32);
  }
  return null;
}

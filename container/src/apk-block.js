// Room for the server inside a signed app. Between the files and the directory
// of an APK lies the signing block, a list of numbered entries. The signature
// covers everything but this list, and Android skips numbers it does not know.
// So the app stays signed when the server fills in its address.
const MAGIC = "APK Sig Block 42";
const END_LEN = 22;
const END_MARK = 0x06054b50;
const ROOM_ID = 0x314d5253; // "SRM1"
const PADDING_ID = 0x42726577;
const PAGE = 4096;
const HEAD = 12; // length and number in front of an entry

/** `read(length, position)` returns bytes of the file. Null when it is no signed APK. */
function openBlock(read, size) {
  if (size < END_LEN) return null;
  const end = read(END_LEN, size - END_LEN);
  if (end.readUInt32LE(0) !== END_MARK) return null;
  const directory = end.readUInt32LE(16);
  if (directory < 32 || directory > size) return null;
  const foot = read(24, directory - 24);
  if (foot.toString("latin1", 8) !== MAGIC) return null;
  const length = Number(foot.readBigUInt64LE(0));
  const start = directory - length - 8;
  if (length < 24 || start < 0) return null;
  const list = read(length - 24, start + 8);
  const entries = [];
  for (let at = 0; at + HEAD <= list.length;) {
    const long = Number(list.readBigUInt64LE(at));
    if (long < 4 || at + 8 + long > list.length) return null;
    entries.push({ id: list.readUInt32LE(at + 8), data: list.subarray(at + HEAD, at + 8 + long), at: start + 8 + at + HEAD });
    at += 8 + long;
  }
  return { start, directory, entries };
}

/** Position and length of the room, or null. */
export function findRoom(read, size) {
  const room = openBlock(read, size)?.entries.find((entry) => entry.id === ROOM_ID);
  return room ? { at: room.at, length: room.data.length } : null;
}

function entry(id, data) {
  const head = Buffer.alloc(HEAD);
  head.writeBigUInt64LE(BigInt(data.length + 4));
  head.writeUInt32LE(id, 8);
  return Buffer.concat([head, data]);
}

/** The same signed APK with `data` in its room. */
export function addRoom(apk, data) {
  const block = openBlock((length, at) => apk.subarray(at, at + length), apk.length);
  if (!block) throw new Error("this is not a signed APK");
  const kept = block.entries.filter(({ id }) => id !== ROOM_ID && id !== PADDING_ID).map(({ id, data: old }) => entry(id, old));
  const entries = [...kept, entry(ROOM_ID, data)];
  const used = 8 + 24 + entries.reduce((sum, { length }) => sum + length, 0);
  const missing = (PAGE - (used % PAGE)) % PAGE;
  if (missing) entries.push(entry(PADDING_ID, Buffer.alloc((missing < HEAD ? missing + PAGE : missing) - HEAD)));
  const list = Buffer.concat(entries);
  const length = Buffer.alloc(8);
  length.writeBigUInt64LE(BigInt(list.length + 24));
  const signing = Buffer.concat([length, list, length, Buffer.from(MAGIC, "latin1")]);
  const rest = Buffer.from(apk.subarray(block.directory));
  rest.writeUInt32LE(block.start + signing.length, rest.length - END_LEN + 16);
  return Buffer.concat([apk.subarray(0, block.start), signing, rest]);
}

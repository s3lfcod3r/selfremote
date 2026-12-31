// The version written in a program itself, so that what is shown always belongs
// to the file that is there. Null when the file does not say.
import { inflateRawSync } from "node:zlib";

const MAX_PART = 8 * 1024 * 1024;
const VERSION_KIND = 16;
const VERSION_MARK = Buffer.from([0xbd, 0x04, 0xef, 0xfe]);
const TRAILER_LEN = 64;
const TRAILER = "SELFREMOTE-VERSION-1\n";
const SERVER_LEN = 512; // see server-block.js
const VERSION = /^\d+(\.\d+){1,3}$/;

/** Windows: the version resource. A zero in the fourth place is left out, 1.3.2.0 is 1.3.2. */
function windowsVersion(read) {
  const start = read(64, 0).readUInt32LE(60);
  const head = read(24, start);
  if (head.toString("latin1", 0, 4) !== "PE\0\0") return null;
  const table = read(head.readUInt16LE(6) * 40, start + 24 + head.readUInt16LE(20));
  let at = 0;
  while (at < table.length && !table.toString("latin1", at, at + 8).startsWith(".rsrc")) at += 40;
  if (at >= table.length || table.readUInt32LE(at + 16) > MAX_PART) return null;
  const part = read(table.readUInt32LE(at + 16), table.readUInt32LE(at + 20));

  // Folders for kind, number and language. Other parts of the program may carry versions of their own.
  let place = 0;
  for (const kind of [VERSION_KIND, null, null]) {
    const count = part.readUInt16LE(place + 12) + part.readUInt16LE(place + 14);
    let entry = place + 16;
    const end = entry + count * 8;
    while (kind !== null && entry < end && part.readUInt32LE(entry) !== kind) entry += 8;
    if (entry >= end) return null;
    place = part.readUInt32LE(entry + 4) & 0x7fffffff;
  }
  const from = part.readUInt32LE(place) - table.readUInt32LE(at + 12);
  const mark = part.indexOf(VERSION_MARK, from);
  if (from < 0 || mark < 0 || mark > from + part.readUInt32LE(place + 4)) return null;
  const [major, minor, patch, build] = [10, 8, 14, 12].map((offset) => part.readUInt16LE(mark + offset));
  return `${major}.${minor}.${patch}${build ? `.${build}` : ""}`;
}

/** The packed file `name` of a zip. */
function unpack(read, size, name) {
  const end = read(22, size - 22);
  if (end.readUInt32LE(0) !== 0x06054b50 || end.readUInt32LE(12) > MAX_PART) return null;
  const list = read(end.readUInt32LE(12), end.readUInt32LE(16));
  for (let at = 0; at + 46 <= list.length;) {
    const [nameLength, extra, comment] = [28, 30, 32].map((offset) => list.readUInt16LE(at + offset));
    if (list.toString("utf8", at + 46, at + 46 + nameLength) === name) {
      const [packed, full, start] = [20, 24, 42].map((offset) => list.readUInt32LE(at + offset));
      if (packed > MAX_PART || full > MAX_PART) return null;
      const local = read(30, start);
      const data = read(packed, start + 30 + local.readUInt16LE(26) + local.readUInt16LE(28));
      return list.readUInt16LE(at + 10) === 0 ? data : inflateRawSync(data, { maxOutputLength: MAX_PART });
    }
    at += 46 + nameLength + extra + comment;
  }
  return null;
}

/** Android: `versionName` in the packed manifest, a list of texts followed by the elements. */
function androidVersion(read, size) {
  const xml = unpack(read, size, "AndroidManifest.xml");
  if (!xml || xml.readUInt32LE(0) !== 0x00080003) return null;
  const count = xml.readUInt32LE(16);
  const isUtf8 = (xml.readUInt32LE(24) & 0x100) !== 0;
  const texts = 8 + xml.readUInt32LE(28);
  const textAt = (index) => {
    if (index >= count) return "";
    let at = texts + xml.readUInt32LE(36 + index * 4);
    if (!isUtf8) return xml.toString("utf16le", at + 2, at + 2 + xml.readUInt16LE(at) * 2);
    at += xml[at] & 0x80 ? 2 : 1;
    return xml.toString("utf8", at + 1, at + 1 + xml[at]);
  };
  for (let at = 8; at + 36 <= xml.length;) {
    if (xml.readUInt16LE(at) === 0x0102 && textAt(xml.readUInt32LE(at + 20)) === "manifest") {
      const first = at + 16 + xml.readUInt16LE(at + 24);
      for (let i = 0; i < xml.readUInt16LE(at + 28); i += 1) {
        const entry = first + i * 20;
        if (textAt(xml.readUInt32LE(entry + 4)) === "versionName") return textAt(xml.readUInt32LE(entry + 8));
      }
      return null;
    }
    const length = xml.readUInt32LE(at + 4);
    if (length < 8) return null;
    at += length;
  }
  return null;
}

/** Linux and Mac: a line of text right in front of the place for the server. */
function writtenVersion(read, size) {
  if (size < TRAILER_LEN + SERVER_LEN) return null;
  const text = read(TRAILER_LEN, size - SERVER_LEN - TRAILER_LEN).toString("latin1");
  return text.startsWith(TRAILER) ? text.slice(TRAILER.length).trim() : null;
}

/** `read(length, position)` returns bytes of the file. */
export function programVersion(read, size) {
  try {
    const start = read(4, 0).toString("latin1");
    const version = start.startsWith("MZ") ? windowsVersion(read) : writtenVersion(read, size) ?? (start === "PK\x03\x04" ? androidVersion(read, size) : null);
    return VERSION.test(version ?? "") ? version : null;
  } catch {
    return null; // not a program, or a broken one
  }
}

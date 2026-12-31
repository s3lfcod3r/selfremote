#!/usr/bin/env node
// Finishes and checks SelfRemote-Hilfe-Mac.zip and SelfRemote-Admin-Mac.zip.
//   node package.mjs finish <zip> <version>          writes the version into the comment, then checks
//   node package.mjs fill <zip> <address> <root>     what a server does while somebody downloads
//   node package.mjs empty <file>                    an empty block
//   node package.mjs block <file> <address> <root>   writes the same block into an unpacked program
//
// The zip ends with a comment of 576 bytes: 64 with the version, 512 spaces. The block for the server is
// a file of its own, stored without packing, so that a server only has to replace 512 bytes and two checksums.
import { readFileSync, writeFileSync } from "node:fs";
import { crc32 } from "node:zlib";
import { BLOCK_LEN, serverBlock } from "../../../container/src/server-block.js";

const PLACE = /^SelfRemote-(Hilfe|Admin)\.app\/Contents\/Resources\/en\.lproj\/locversion\.plist$/;
const VERSION_LEN = 64;
const COMMENT_LEN = VERSION_LEN + BLOCK_LEN;
const END_LEN = 22;
const [LOCAL, CENTRAL, END] = [0x04034b50, 0x02014b50, 0x06054b50];

function check(isGood, problem) {
  if (!isGood) throw new Error(problem);
}

function entries(zip, end) {
  const list = [];
  let at = zip.readUInt32LE(end + 16);
  for (let i = 0; i < zip.readUInt16LE(end + 10); i += 1) {
    check(zip.readUInt32LE(at) === CENTRAL, "the list of files is damaged");
    const [name, extra, comment] = [28, 30, 32].map((offset) => zip.readUInt16LE(at + offset));
    list.push({
      name: zip.toString("utf8", at + 46, at + 46 + name), at, flags: zip.readUInt16LE(at + 8), method: zip.readUInt16LE(at + 10),
      crc: zip.readUInt32LE(at + 16), packed: zip.readUInt32LE(at + 20), size: zip.readUInt32LE(at + 24), local: zip.readUInt32LE(at + 42),
    });
    at += 46 + name + extra + comment;
  }
  check(at === end, "there is something between the list of files and the end");
  return list;
}

/** Where a server has to write: `data`, and the checksum of it at `crcLocal` and `crcCentral`. */
function findBlock(zip, commentLength = COMMENT_LEN) {
  const end = zip.length - END_LEN - commentLength;
  check(end > 0 && zip.readUInt32LE(end) === END && zip.readUInt16LE(end + 20) === commentLength, "the end of the zip is wrong");
  const found = entries(zip, end).filter((entry) => PLACE.test(entry.name));
  check(found.length === 1, "the place for the server is missing");
  const [{ at, local, flags, method, packed, size, crc }] = found;
  check(method === 0 && packed === BLOCK_LEN && size === BLOCK_LEN, "the place for the server is packed or has another size");
  check((flags & 9) === 0, "the place for the server is encrypted or its checksum follows later");
  check(zip.readUInt32LE(local) === LOCAL && zip.readUInt16LE(local + 8) === 0, "the header of the place is wrong");
  const data = local + 30 + zip.readUInt16LE(local + 26) + zip.readUInt16LE(local + 28);
  check(zip.readUInt32LE(local + 14) === crc && crc32(zip.subarray(data, data + BLOCK_LEN)) === crc, "the checksum of the place is wrong");
  return { data, crcLocal: local + 14, crcCentral: at + 16 };
}

function fill(zip, address, root) {
  const { data, crcLocal, crcCentral } = findBlock(zip);
  const out = Buffer.from(zip);
  const block = serverBlock(address, root);
  block.copy(out, data);
  for (const at of [crcLocal, crcCentral]) out.writeUInt32LE(crc32(block), at);
  return out;
}

function finish(zip, version) {
  check(/^\d+\.\d+\.\d+$/.test(version), "the version has to look like 1.2.3");
  const before = findBlock(zip, 0);
  check(zip.subarray(before.data, before.data + BLOCK_LEN).equals(serverBlock()), "the place for the server is not empty");
  const comment = Buffer.from(`SELFREMOTE-VERSION-1\n${version}\n`.padEnd(VERSION_LEN).padEnd(COMMENT_LEN), "latin1");
  check(comment.length === COMMENT_LEN, "the comment has the wrong length");
  const out = Buffer.concat([zip, comment]);
  out.writeUInt16LE(COMMENT_LEN, zip.length - 2);
  findBlock(out);
  return out;
}

const [action, file, ...rest] = process.argv.slice(2);
if (action === "finish") {
  const out = finish(readFileSync(file), rest[0]);
  writeFileSync(file, out);
  console.log("place for the server:", findBlock(out), "size:", out.length);
} else if (action === "fill") {
  writeFileSync(file, fill(readFileSync(file), rest[0], rest[1]));
} else if (action === "block") {
  check(readFileSync(file).length === BLOCK_LEN, "this file is not the place for the server");
  writeFileSync(file, serverBlock(rest[0], rest[1]));
} else if (action === "empty") {
  writeFileSync(file, serverBlock());
} else {
  console.error("finish | fill | block | empty, see the top of this file");
  process.exit(2);
}

// The place in a program where this server puts its address and public key on
// the way out: the end of a Windows program, or the room in an app, see
// apk-block.js. Programs without the place belong to a fixed server and stay as they are.
import { closeSync, fstatSync, openSync, readSync } from "node:fs";
import { isIPv4 } from "node:net";
import { findRoom } from "./apk-block.js";
import { parseNetworks, PRIVATE_NETWORKS } from "./client-address.js";
import { programVersion } from "./program-version.js";

export const BLOCK_LEN = 512;
const MARK = "SELFREMOTE-SERVER-1\n";
const atHome = parseNetworks(PRIVATE_NETWORKS);

export function serverBlock(address = "", root = "") {
  const text = `${MARK}${address}\n${root}\n`;
  if (Buffer.byteLength(text) > BLOCK_LEN) throw new Error("the address is too long");
  return Buffer.from(text.padEnd(BLOCK_LEN), "latin1");
}

const versions = new Map();
/** Only read again when the file was replaced. */
function versionOf(path, info, read) {
  const known = versions.get(path);
  if (known?.size === info.size && known.time === info.mtimeMs) return known.version;
  const version = programVersion(read, info.size);
  versions.set(path, { size: info.size, time: info.mtimeMs, version });
  return version;
}

/** Size and version of the file and where the server goes, `at` is null for a fixed one. Null without a file. */
export function programInfo(path) {
  let file;
  try {
    file = openSync(path, "r");
    const info = fstatSync(file);
    if (!info.isFile()) return null;
    const read = (length, position) => {
      const bytes = Buffer.alloc(length);
      if (readSync(file, bytes, 0, length, position) !== length) throw new Error("the file is too short");
      return bytes;
    };
    const room = findRoom(read, info.size);
    const at = room ? room.at : info.size - BLOCK_LEN;
    const hasPlace = at >= 0 && (!room || room.length === BLOCK_LEN) && read(MARK.length, at).toString("latin1") === MARK;
    return { size: info.size, version: versionOf(path, info, read), at: hasPlace ? at : null };
  } catch {
    return null;
  } finally {
    if (file !== undefined) closeSync(file);
  }
}

/**
 * Address for the program: the public one, or without one the address in the
 * home network that was just used for the download.
 */
export function programAddress(address, host = "") {
  if (address) return `https://${address}`;
  const [, ip, port = ""] = /^([\d.]+)(:\d{1,5})?$/.exec(host) ?? [];
  return ip && isIPv4(ip) && atHome.check(ip, "ipv4") ? `http://${ip}${port}` : null;
}

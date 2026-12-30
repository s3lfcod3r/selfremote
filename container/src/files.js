// The files of the pages, read once at the start. Only what is listed here can
// ever be fetched, so a path from outside never reaches the disk.
import { readdirSync, readFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { extname, join } from "node:path";
import { gzipSync } from "node:zlib";

const TYPES = {
  ".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8",
  ".mjs": "text/javascript; charset=utf-8", ".css": "text/css; charset=utf-8",
  ".png": "image/png", ".ttf": "font/ttf", ".wasm": "application/wasm",
  ".webmanifest": "application/manifest+json; charset=utf-8",
};
const STORED = new Set([".png"]); // already compressed

export function loadFile(path) {
  const body = readFileSync(path);
  const extension = extname(path);
  return {
    body, type: TYPES[extension], tag: `"${createHash("sha256").update(body).digest("hex").slice(0, 24)}"`,
    zipped: STORED.has(extension) ? null : gzipSync(body),
  };
}

/** Every known file below `folder` as address -> file. */
export function loadFolder(folder, prefix = "/") {
  const files = new Map();
  for (const entry of readdirSync(folder, { withFileTypes: true, recursive: true })) {
    if (!entry.isFile() || !TYPES[extname(entry.name)]) continue;
    const path = join(entry.parentPath, entry.name);
    files.set(prefix + path.slice(folder.length + 1).replaceAll("\\", "/"), loadFile(path));
  }
  return files;
}

export function sendFile(message, reply, file, headers) {
  const known = message.headers["if-none-match"] === file.tag;
  const zip = file.zipped && /\bgzip\b/.test(message.headers["accept-encoding"] ?? "");
  const body = zip ? file.zipped : file.body;
  reply.writeHead(known ? 304 : 200, {
    ...headers, "content-type": file.type, etag: file.tag, "cache-control": "no-cache",
    vary: "accept-encoding", ...(zip && { "content-encoding": "gzip" }),
    ...(!known && { "content-length": body.length }),
  });
  reply.end(known || message.method === "HEAD" ? undefined : body);
}

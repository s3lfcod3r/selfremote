// The web interface on its own port, for the home network only. Nothing here is
// reachable through the public port.
import { createServer } from "node:https";
import { isIP } from "node:net";
import { join } from "node:path";
import { Refused } from "./access.js";
import { closeUnread, readBody } from "./body.js";
import { loadFile, loadFolder, sendFile } from "./files.js";
import { LOGIN_MS } from "./login.js";

const COOKIE = "__Host-selfremote";
const MAX_BODY_LEN = 64 * 1024;
const PROXY_HEADERS = ["x-forwarded-for", "x-real-ip", "cf-connecting-ip"];
const TIMEOUT_MS = 15_000;
const HEADERS = {
  "content-security-policy": [
    "default-src 'none'", "script-src 'self' 'wasm-unsafe-eval'",
    // The terminal sets its colours and sizes in style elements.
    "style-src 'self' 'unsafe-inline'", "img-src 'self' data: blob:", "font-src 'self'",
    "connect-src 'self'", "manifest-src 'self'", "form-action 'self'", "base-uri 'none'", "frame-ancestors 'none'",
  ].join("; "),
  "x-content-type-options": "nosniff",
  "x-frame-options": "DENY",
  "referrer-policy": "no-referrer",
  "cross-origin-opener-policy": "same-origin",
  "cross-origin-resource-policy": "same-origin",
  "permissions-policy": "camera=(), microphone=(self), geolocation=(), fullscreen=(self)",
};
const SERVICE = /^\/(ping|v1\/resolve\/\d{9})$/;

const plain = (address) => String(address ?? "").trim().replace(/^::ffff:(?=\d+\.)/i, "");

/** True when neither the caller nor any proxy in between comes from outside. */
export function isAtHome(message, networks) {
  const hops = PROXY_HEADERS.flatMap((name) => String(message.headers[name] ?? "").split(",")).map(plain).filter(Boolean);
  return [plain(message.socket.remoteAddress), ...hops].every((address) => {
    const version = isIP(address);
    return version !== 0 && networks.check(address, version === 6 ? "ipv6" : "ipv4");
  });
}

function loginToken(message) {
  const pairs = String(message.headers.cookie ?? "").split(";").map((pair) => pair.trim().split("="));
  return pairs.find(([name]) => name === COOKIE)?.[1];
}
const cookie = (token) =>
  `${COOKIE}=${token}; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=${token ? LOGIN_MS / 1000 : 0}`;

async function readJson(message) {
  const body = await readBody(message, MAX_BODY_LEN);
  if (!body) throw new Refused("too large");
  try {
    const value = JSON.parse(body.toString("utf8") || "{}");
    if (value && typeof value === "object") return value;
  } catch {
    // Answered the same way as any other body that is not an object.
  }
  throw new Refused("bad request");
}

/**
 * `service` is the running service of server.js, `api` see web-api.js,
 * `networks` are the networks the owner may come from.
 */
export function createWebServer({ root, certificate, networks, service, login, access, site, api, log = console.error }) {
  const files = new Map([
    ...loadFolder(join(root, "web")),
    ["/vendor/xterm.mjs", loadFile(join(root, "node_modules/@xterm/xterm/lib/xterm.mjs"))],
    ["/vendor/xterm.css", loadFile(join(root, "node_modules/@xterm/xterm/css/xterm.css"))],
    ["/vendor/fit.mjs", loadFile(join(root, "node_modules/@xterm/addon-fit/lib/addon-fit.mjs"))],
  ]);
  files.set("/", files.get("/index.html"));

  const send = (reply, status, value, headers = {}) => {
    reply.writeHead(status, { ...HEADERS, ...headers, ...closeUnread(reply.req), "content-type": "application/json", "cache-control": "no-store" });
    reply.end(JSON.stringify(value));
  };
  // A foreign page cannot act in the name of the owner, even with an old browser.
  const isOwnPage = (message) => message.headers.origin === `https://${message.headers.host}`;

  async function answer(message, reply) {
    const { pathname } = new URL(message.url, "https://selfremote");
    const token = loginToken(message);
    const isOpen = login.isOpen(token);
    if (pathname.startsWith("/api/")) {
      const isChange = message.method === "POST";
      if (!isChange && message.method !== "GET") return send(reply, 405, { error: "method" });
      if (isChange && !isOwnPage(message)) return send(reply, 403, { error: "origin" });
      const name = `${message.method} ${pathname.slice(5)}`;
      const call = { caller: plain(message.socket.remoteAddress), token, body: isChange ? await readJson(message) : {} };
      const found = api.open[name] ?? (isOpen ? api.owner[name] : undefined);
      if (!found) return send(reply, isOpen ? 404 : 401, { error: isOpen ? "not found" : "login" });
      const { login: next, ...result } = (await found(call)) ?? {};
      return send(reply, 200, result, next === undefined ? {} : { "set-cookie": cookie(next) });
    }
    if (!["GET", "HEAD"].includes(message.method)) return send(reply, 405, { error: "method" });
    if (SERVICE.test(pathname)) {
      if (!isOpen || !access.browserControl()) return send(reply, 401, { error: "login" });
      return service.handle(message, reply);
    }
    if (pathname.startsWith("/download/")) {
      const isSent = isOpen && site.download(pathname.slice(10), message, reply, { isOwner: true });
      return isSent || send(reply, isOpen ? 404 : 401, { error: isOpen ? "not found" : "login" });
    }
    const file = files.get(pathname);
    return file ? sendFile(message, reply, file, HEADERS) : send(reply, 404, { error: "not found" });
  }

  const server = createServer({ cert: certificate.cert, key: certificate.key, minVersion: "TLSv1.2" }, (message, reply) => {
    if (!isAtHome(message, networks)) {
      reply.writeHead(403, HEADERS).end("SelfRemote: only from the home network");
      return;
    }
    answer(message, reply).catch((error) => {
      if (error instanceof Refused) {
        return send(reply, error.message === "too many" ? 429 : 400, { error: error.message });
      }
      if (!message.destroyed) log(`web request failed: ${error.message}`);
      if (reply.headersSent) return reply.destroy();
      return send(reply, 500, { error: "internal" });
    });
  });
  server.requestTimeout = TIMEOUT_MS;
  server.headersTimeout = TIMEOUT_MS;
  server.maxConnections = 200;

  server.on("upgrade", (message, tcp, head) => {
    const mayPass = isAtHome(message, networks) && isOwnPage(message)
      && login.isOpen(loginToken(message)) && access.browserControl();
    if (mayPass) return service.upgrade(message, tcp, head);
    tcp.on("error", () => tcp.destroy());
    return tcp.end("HTTP/1.1 403 Forbidden\r\nconnection: close\r\ncontent-length: 0\r\n\r\n");
  });
  return server;
}

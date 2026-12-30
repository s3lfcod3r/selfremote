// The service of worker/src on a normal machine: the same code answers, this
// file only translates between Node and the interfaces of Cloudflare.
import { createServer, STATUS_CODES } from "node:http";
import { createWorker } from "../../worker/src/index.js";
import { createSchema } from "../../worker/src/register.js";
import { createRelayRoom, handleRelay } from "../../worker/src/relay.js";
import { closeUnread, readBody } from "./body.js";
import { clientAddress } from "./client-address.js";
import { createLimiter } from "./limiter.js";
import { createRelaySockets } from "./relay-sockets.js";

const MINUTE_MS = 60_000;
const DAY_MS = 24 * 60 * MINUTE_MS;
const MAX_BODY_LEN = 32 * 1024;
const REQUEST_TIMEOUT_MS = 15_000;
const MAX_CONNECTIONS = 2000;

const plainAnswer = (status, body) => new Response(body, { status });

/** Throws on addresses and headers that are not valid. */
function toRequest(message, trusted, body) {
  if (!message.url.startsWith("/")) throw new TypeError("path expected");
  const headers = new Headers();
  for (const [name, values] of Object.entries(message.headersDistinct)) {
    for (const value of values) headers.append(name, value);
  }
  const caller = clientAddress(
    message.socket.remoteAddress, headers.get("X-Forwarded-For"), trusted);
  headers.set("CF-Connecting-IP", caller); // the name worker/src reads; never the caller's own
  const hasBody = body?.length && !["GET", "HEAD"].includes(message.method);
  return new Request(`http://selfremote${message.url}`, {
    method: message.method, headers, body: hasBody ? body : undefined,
  });
}

const certKey = (cert) => /^v1\.([0-9a-f]{64})\./.exec(cert ?? "")?.[1];

/** A blocked device is treated as if it had no certificate. */
function withoutBlocked(request, isBlocked) {
  const url = new URL(request.url);
  const { headers } = request;
  const bearer = headers.get("Authorization")?.replace(/^Bearer /, "");
  if (isBlocked(certKey(bearer))) headers.delete("Authorization");
  if (isBlocked(certKey(headers.get("X-SelfRemote-Cert")))) headers.delete("X-SelfRemote-Cert");
  if (!isBlocked(certKey(url.searchParams.get("token")))) return request;
  url.searchParams.delete("token");
  return new Request(url, { method: request.method, headers });
}

async function send(response, message, reply) {
  const body = Buffer.from(await response.arrayBuffer());
  reply.writeHead(response.status, {
    ...Object.fromEntries(response.headers), ...closeUnread(message), "content-length": body.length,
  });
  reply.end(body);
}

/** Answer to an upgrade request that is turned down. */
async function refuse(response, tcp) {
  const body = await response.text();
  tcp.end(
    `HTTP/1.1 ${response.status} ${STATUS_CODES[response.status]}\r\n`
    + `connection: close\r\ncontent-length: ${Buffer.byteLength(body)}\r\n\r\n${body}`);
}

/**
 * `root` is the public admin key, see also `useRoot`, `readRevoked` returns the signed revocation
 * list, `trusted` are the networks of the reverse proxy. `watch` see
 * relay-sockets.js, `site` answers what is meant for people (download-page.js),
 * `check` recognises a test of the own address (address-check.js).
 */
export async function createService({
  root, db, readRevoked, trusted, watch, site, check, log = console.error,
}) {
  const isBlocked = (key) => Boolean(key && watch?.isBlocked(key));
  await createSchema(db);
  const env = {
    DB: db,
    REGISTER_LIMIT: createLimiter({ limit: 20, periodMs: MINUTE_MS }),
    RELAY_LIMIT: createLimiter({ limit: 60, periodMs: MINUTE_MS }),
    get REVOKED() {
      return readRevoked();
    },
  };
  let worker, relay;
  function useRoot(key) {
    relay?.close();
    worker = createWorker(key);
    relay = createRelaySockets(createRelayRoom(key), env, watch);
  }
  useRoot(root);
  env.RELAY = { idFromName: () => "main", get: () => ({ fetch: (request) => relay.check(request) }) };

  const answer = async (message) => {
    const body = await readBody(message, MAX_BODY_LEN);
    if (!body) return plainAnswer(413, "too large");
    let request;
    try {
      request = withoutBlocked(toRequest(message, trusted, body), isBlocked);
    } catch {
      return plainAnswer(400, "bad request");
    }
    // Without a real upgrade there is no socket to hand over.
    if (new URL(request.url).pathname === "/relay") return plainAnswer(426, "websocket required");
    const response = await worker.fetch(request, env);
    // Only a proven admin device gets a good answer to a lookup.
    const cert = request.headers.get("X-SelfRemote-Cert");
    if (cert && response.ok) watch?.onAdmin(certKey(cert), Number(cert.split(".")[2]));
    return response;
  };

  const handle = (message, reply) => {
    answer(message)
      .catch((error) => {
        if (!message.destroyed) log(`request failed: ${error.message}`);
        return plainAnswer(500, "internal error");
      })
      .then((response) => send(response, message, reply))
      .catch(() => reply.destroy());
  };
  const server = createServer((message, reply) => {
    if (site?.answer(message, reply)) return;
    handle(message, reply);
  });
  server.requestTimeout = REQUEST_TIMEOUT_MS;
  server.headersTimeout = REQUEST_TIMEOUT_MS;
  server.maxConnections = MAX_CONNECTIONS;

  const upgrade = async (message, tcp, head) => {
    tcp.on("error", () => tcp.destroy());
    try {
      check?.arrived(message.headers);
      const request = withoutBlocked(toRequest(message, trusted), isBlocked);
      const isRelay = message.method === "GET" && new URL(request.url).pathname === "/relay";
      const result = isRelay ? await handleRelay(request, env) : plainAnswer(404, "not found");
      const refusal = result instanceof Response ? result : result.refusal;
      if (refusal) return await refuse(refusal, tcp);
      relay.upgrade(message, tcp, head, result);
    } catch {
      tcp.destroy();
    }
  };
  server.on("upgrade", upgrade);

  const forget = () => worker.scheduled({}, env).catch((e) => log(`clean-up failed: ${e.message}`));
  await forget();
  const daily = setInterval(forget, DAY_MS);

  return {
    server,
    // For the web interface, which offers the same service on its own port.
    handle,
    upgrade,
    closeKey: (key) => relay.closeKey(key),
    pairs: (since) => relay.pairs(since),
    /** The key was made during the setup. Every open connection has to come back. */
    useRoot,
    close() {
      clearInterval(daily);
      relay.close();
      return new Promise((done) => {
        server.close(done);
        server.closeIdleConnections();
      });
    },
  };
}

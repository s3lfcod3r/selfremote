// SelfRemote: relay for connections that cannot be made directly. Speaks the
// iroh relay protocol (v1/v2) and only ever sees end-to-end encrypted packets.
//
// Who may use it: every device may attach, because a help program has to be
// reachable. Packets move only between an admin device and a device this admin
// has contacted first. Two strangers cannot reach each other through it, and a
// stranger cannot send anything to an admin on their own initiative.
import { certifiedDevice, fromHex, toHex, verify } from "./admin-lookup.js";
import { limitKey } from "./limit-key.js";
import { deriveKey } from "./blake3-derive.js";

const FRAME = {
  challenge: 0, clientAuth: 1, confirm: 2, deny: 3,
  sendOne: 4, sendBatch: 5, // client -> relay; relay -> client is this + 2
  gone: 8, ping: 9, pong: 10, status: 13,
};
const TO_CLIENT = 2;
const STATUS_REPLACED = 1; // another connection with the same key took over
const KEY_LEN = 32;
const CLIENT_AUTH_LEN = 1 + KEY_LEN + 1 + 64; // tag, key, length byte, signature
const SIGNATURE_LEN_BYTE = 64;
const MAX_FRAME_LEN = 64 * 1024;
const CHALLENGE_LEN = 16;
const CHALLENGE_CONTEXT = "iroh-relay handshake v1 challenge signature";
const PROTOCOLS = ["iroh-relay-v2", "iroh-relay-v1"];

const MAX_SOCKETS = 300;
const MAX_PENDING = 50;
const AUTH_TIMEOUT_MS = 10_000;
const CONTACT_TTL_MS = 60_000;
// Frames that carry nothing for an admin (pings, refused packets) cost quota.
const IDLE_BURST = 60;
const IDLE_PER_SECOND = 1;
const POLICY_VIOLATION = 1008;

const text = (status, body) =>
  new Response(body, { status, headers: { "cache-control": "no-store" } });

export function chooseProtocol(header) {
  const offered = String(header ?? "").split(",").map((p) => p.trim());
  return PROTOCOLS.find((p) => offered.includes(p)) ?? null;
}

function readToken(request) {
  const bearer = /^Bearer (.+)$/.exec(request.headers.get("Authorization") ?? "");
  // Browsers cannot set headers on a WebSocket. The certificate is not secret.
  return bearer?.[1] ?? new URL(request.url).searchParams.get("token") ?? "";
}

const frame = (tag, ...parts) => {
  const out = new Uint8Array(1 + parts.reduce((n, p) => n + p.length, 0));
  out[0] = tag;
  let at = 1;
  for (const p of parts) {
    out.set(p, at);
    at += p.length;
  }
  return out;
};

function trySend(ws, data) {
  try {
    ws.send(data);
  } catch {
    // The socket is closing. Its close handler cleans up.
  }
}

/** One room for all devices, so that any two of them can meet. */
export function createRelayRoom(root) {
  return class RelayRoom {
    constructor(ctx, env) {
      this.ctx = ctx;
      this.env = env;
      this.active = new Map(); // key -> newest socket of this device
      this.peers = new Map(); // socket -> its attachment, avoids re-reading it per packet
      this.contacts = new Map(); // "admin>device" -> last packet of the admin
      this.budgets = new Map(); // socket -> idle frame budget
      // After hibernation the sockets are still open but this object is new.
      const known = ctx.getWebSockets().filter((ws) => ws.deserializeAttachment()?.key);
      known
        .sort((a, b) => a.deserializeAttachment().since - b.deserializeAttachment().since)
        .forEach((ws) => this.#activate(ws, ws.deserializeAttachment()));
    }

    /** Decides about a new connection: `{ refusal }` or `{ protocol, cert }`. */
    async check(request) {
      const protocol = chooseProtocol(request.headers.get("Sec-WebSocket-Protocol"));
      if (!protocol) return { refusal: text(400, "unsupported relay protocol") };
      const cert = await certifiedDevice(root, this.env.REVOKED, readToken(request), Date.now());
      if (!cert && this.#isFull()) return { refusal: text(503, "relay is full") };
      return { protocol, cert };
    }

    /** Cloudflare only. The container opens the socket itself (container/src/server.js). */
    async fetch(request) {
      const { refusal, protocol, cert } = await this.check(request);
      if (refusal) return refusal;
      const [client, server] = Object.values(new WebSocketPair());
      this.ctx.acceptWebSocket(server);
      this.admit(server, cert, protocol);
      return new Response(null, {
        status: 101,
        webSocket: client,
        headers: { "Sec-WebSocket-Protocol": protocol },
      });
    }

    /** Starts the handshake: the device has to sign a fresh random value. */
    admit(ws, cert, protocol) {
      const challenge = crypto.getRandomValues(new Uint8Array(CHALLENGE_LEN));
      ws.serializeAttachment({ challenge: toHex(challenge), cert, protocol, since: Date.now() });
      ws.send(frame(FRAME.challenge, challenge));
    }

    async webSocketMessage(ws, message) {
      const peer = this.peers.get(ws) ?? ws.deserializeAttachment();
      if (typeof message === "string" || message.byteLength > MAX_FRAME_LEN || !message.byteLength) {
        return this.#reject(ws);
      }
      const data = new Uint8Array(message);
      if (!peer?.key) return this.#authenticate(ws, peer, data);
      if (data[0] === FRAME.sendOne || data[0] === FRAME.sendBatch) {
        if (this.#forward(peer, data)) return;
      } else if (data[0] === FRAME.ping && data.length === 9) {
        data[0] = FRAME.pong;
        trySend(ws, data);
      } else if (data[0] !== FRAME.pong) {
        return this.#reject(ws);
      }
      const isAdmin = peer.adminUntil > Date.now();
      if (!isAdmin && !this.#withinBudget(ws)) this.#reject(ws);
    }

    webSocketClose(ws) {
      this.#drop(ws);
      try {
        ws.close();
      } catch {
        // Already closed by the runtime.
      }
    }

    webSocketError(ws) {
      this.#drop(ws);
    }

    async #authenticate(ws, peer, data) {
      const wellFormed = data.length === CLIENT_AUTH_LEN && data[0] === FRAME.clientAuth
        && data[1 + KEY_LEN] === SIGNATURE_LEN_BYTE;
      if (!wellFormed || !peer?.challenge) return this.#reject(ws);
      const key = toHex(data.subarray(1, 1 + KEY_LEN));
      const signature = toHex(data.subarray(2 + KEY_LEN));
      const signed = deriveKey(CHALLENGE_CONTEXT, fromHex(peer.challenge));
      const proven = await verify(key, signature, signed);
      // A certificate only counts for the device it was issued to.
      if (!proven || (peer.cert && peer.cert.key !== key)) {
        const reason = new TextEncoder().encode("not authorized");
        trySend(ws, frame(FRAME.deny, [reason.length], reason));
        return this.#reject(ws);
      }
      const attached = {
        key, protocol: peer.protocol, since: Date.now(), adminUntil: peer.cert?.expires ?? 0,
      };
      ws.serializeAttachment(attached);
      this.#activate(ws, attached);
      trySend(ws, frame(FRAME.confirm));
    }

    #activate(ws, peer) {
      const previous = this.active.get(peer.key);
      if (previous && previous !== ws && this.peers.get(previous)?.protocol === PROTOCOLS[0]) {
        trySend(previous, frame(FRAME.status, [STATUS_REPLACED]));
      }
      this.peers.set(ws, peer);
      this.active.set(peer.key, ws);
    }

    /** Returns true when the packet was allowed and handed over. */
    #forward(from, data) {
      if (data.length < 1 + KEY_LEN + 1) return false;
      const now = Date.now();
      const to = toHex(data.subarray(1, 1 + KEY_LEN));
      const target = this.active.get(to);
      if (!target) return false;
      if (from.adminUntil > now) {
        this.contacts.set(`${from.key}>${to}`, now);
      } else {
        const admin = this.peers.get(target);
        const contact = this.contacts.get(`${to}>${from.key}`) ?? 0;
        if (!(admin?.adminUntil > now) || now - contact > CONTACT_TTL_MS) return false;
      }
      data[0] += TO_CLIENT;
      data.set(fromHex(from.key), 1);
      trySend(target, data);
      return true;
    }

    #withinBudget(ws) {
      const now = Date.now();
      const { left, at } = this.budgets.get(ws) ?? { left: IDLE_BURST, at: now };
      const refilled = Math.min(IDLE_BURST, left + ((now - at) / 1000) * IDLE_PER_SECOND);
      this.budgets.set(ws, { left: refilled - 1, at: now });
      return refilled >= 1;
    }

    #isFull() {
      const now = Date.now();
      const sockets = this.ctx.getWebSockets();
      const pending = sockets.filter((ws) => !ws.deserializeAttachment()?.key);
      pending
        .filter((ws) => now - (ws.deserializeAttachment()?.since ?? 0) > AUTH_TIMEOUT_MS)
        .forEach((ws) => this.#reject(ws));
      return sockets.length >= MAX_SOCKETS || pending.length >= MAX_PENDING;
    }

    #reject(ws) {
      this.#drop(ws);
      try {
        ws.close(POLICY_VIOLATION, "policy");
      } catch {
        // Already closed.
      }
    }

    #drop(ws) {
      const peer = this.peers.get(ws);
      this.peers.delete(ws);
      this.budgets.delete(ws);
      if (!peer || this.active.get(peer.key) !== ws) return;
      this.active.delete(peer.key);
      const older = [...this.peers].filter(([, p]) => p.key === peer.key).pop();
      if (older) {
        this.active.set(peer.key, older[0]);
        return;
      }
      this.#announceGone(peer.key);
    }

    /** Tells the other side at once instead of letting it run into a timeout. */
    #announceGone(key) {
      for (const pair of [...this.contacts.keys()]) {
        const [admin, device] = pair.split(">");
        if (admin !== key && device !== key) continue;
        this.contacts.delete(pair);
        const other = this.active.get(admin === key ? device : admin);
        if (other) trySend(other, frame(FRAME.gone, fromHex(key)));
      }
    }
  };
}

/** Entry for GET /relay. Everything else about a connection happens in the room. */
export async function handleRelay(request, env) {
  if (request.headers.get("Upgrade")?.toLowerCase() !== "websocket") {
    return text(426, "websocket required");
  }
  const address = limitKey(request.headers.get("CF-Connecting-IP"));
  const allowed = await env.RELAY_LIMIT?.limit({ key: address });
  if (allowed && !allowed.success) return text(429, "too many connections");
  return env.RELAY.get(env.RELAY.idFromName("main"), { locationHint: "weur" }).fetch(request);
}

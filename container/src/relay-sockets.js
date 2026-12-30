// Gives the relay room of worker/src/relay.js the sockets it knows from
// Cloudflare, on top of the "ws" package.
import { WebSocketServer } from "ws";

const MAX_FRAME_LEN = 64 * 1024;
const ALIVE_CHECK_MS = 30_000;
// A slow receiver loses packets instead of filling the memory. The connection
// inside the relay notices the loss and slows down.
const MAX_QUEUED_BYTES = 1024 * 1024;
const GOING_AWAY = 1001;
const PASSED_ON = new Set([6, 7]); // packets of another device, see worker/src/relay.js
const NOBODY = { onAdmin() {}, onPassed() {}, isBlocked: () => false };

class RelaySocket {
  #ws;
  #watch;
  #attachment = null;
  alive = true;

  constructor(ws, watch) {
    this.#ws = ws;
    this.#watch = watch;
  }
  serializeAttachment(value) {
    this.#attachment = value;
    if (value.key && value.adminUntil) this.#watch.onAdmin(value.key, value.adminUntil);
  }
  deserializeAttachment() {
    return this.#attachment;
  }
  send(data) {
    if (this.#ws.bufferedAmount > MAX_QUEUED_BYTES) return;
    if (PASSED_ON.has(data[0])) this.#watch.onPassed(data.length);
    this.#ws.send(data);
  }
  close(code, reason) {
    this.#ws.close(code, reason);
  }
}

/** `watch` hears of proven admin devices and passed bytes, and may block a key. */
export function createRelaySockets(RelayRoom, env, watch = NOBODY) {
  const sockets = new Map(); // RelaySocket -> ws
  const room = new RelayRoom({ getWebSockets: () => [...sockets.keys()] }, env);
  const upgrader = new WebSocketServer({
    noServer: true,
    clientTracking: false,
    maxPayload: MAX_FRAME_LEN,
    handleProtocols: (_offered, request) => request.relayProtocol,
  });

  /** Also keeps reverse proxies from closing a quiet connection. */
  const aliveCheck = setInterval(() => {
    for (const [socket, ws] of sockets) {
      if (!socket.alive) {
        ws.terminate();
        continue;
      }
      socket.alive = false;
      ws.ping();
    }
  }, ALIVE_CHECK_MS);

  function open(ws, { cert, protocol }) {
    if (cert && watch.isBlocked(cert.key)) return ws.terminate(); // blocked a moment ago
    const socket = new RelaySocket(ws, watch);
    sockets.set(socket, ws);
    ws.binaryType = "arraybuffer";
    ws.on("pong", () => (socket.alive = true));
    ws.on("message", (data, isBinary) => {
      socket.alive = true;
      room.webSocketMessage(socket, isBinary ? data : "").catch(() => ws.terminate());
    });
    ws.on("error", () => room.webSocketError(socket));
    ws.on("close", () => {
      sockets.delete(socket);
      room.webSocketClose(socket);
    });
    room.admit(socket, cert, protocol);
  }

  return {
    check: (request) => room.check(request),
    upgrade(request, tcp, head, admission) {
      request.relayProtocol = admission.protocol;
      upgrader.handleUpgrade(request, tcp, head, (ws) => open(ws, admission));
    },
    /** Ends every connection of an admin device at once. */
    closeKey(key) {
      for (const [socket, ws] of sockets) {
        const { key: proven, cert } = socket.deserializeAttachment() ?? {};
        if (proven === key || cert?.key === key) ws.terminate();
      }
    },
    /** Admin and device pairs whose packets passed through here since `since`. */
    pairs(since) {
      return [...room.contacts].filter(([, at]) => at >= since).map(([pair]) => {
        const [admin, device] = pair.split(">");
        return { admin, device };
      });
    },
    close() {
      clearInterval(aliveCheck);
      for (const ws of sockets.values()) ws.close(GOING_AWAY);
    },
  };
}

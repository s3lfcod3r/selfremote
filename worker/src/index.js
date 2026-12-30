// SelfRemote entry point: registration for everybody, lookup for admin devices
// only, and the relay for connections that cannot be made directly.
import { handleLookup } from "./admin-lookup.js";
import { ADMIN_ROOT_HEX } from "./admin-root.js";
import { ensureSchema, handleRegister } from "./register.js";
import { createRelayRoom, handleRelay } from "./relay.js";

const LOOKUP = [
  ["POST", /^\/v1\/resolve-batch$/],
  ["GET", /^\/v1\/resolve(-endpoint)?\/[^/]+$/],
];
const FORGET_AFTER_MS = 2 * 24 * 3600 * 1000;

const isLookup = (method, path) => LOOKUP.some(([m, re]) => m === method && re.test(path));

async function handleHealth(env) {
  await ensureSchema(env.DB);
  return Response.json({ status: "ok", service: "selfremote" });
}

/** Entries hold computer names and addresses. Nobody needs them for long. */
async function forgetOldEntries(db) {
  await db
    .prepare("DELETE FROM devices WHERE updated_at_ms < ?")
    .bind(Date.now() - FORGET_AFTER_MS)
    .run();
}

export function createWorker(root) {
  return {
    async fetch(request, env) {
      const { pathname } = new URL(request.url);
      const route = `${request.method} ${pathname}`;
      if (route === "GET /relay") return handleRelay(request, env);
      if (route === "GET /ping") {
        return new Response("pong", { headers: { "cache-control": "no-store" } });
      }
      if (route === "GET /health") return handleHealth(env);
      if (route === "POST /v1/register") return handleRegister(request, env);
      if (isLookup(request.method, pathname)) return handleLookup(root, request, env);
      return Response.json({ error: "not found" }, { status: 404 });
    },

    async scheduled(_event, env) {
      await forgetOldEntries(env.DB);
    },
  };
}

export const RelayRoom = createRelayRoom(ADMIN_ROOT_HEX);
export default createWorker(ADMIN_ROOT_HEX);

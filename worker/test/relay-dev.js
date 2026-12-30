// Local relay for tools/relay-bench with a throwaway root key ([7; 32]):
//   npx wrangler dev --config test/wrangler.relay-dev.toml
import { createRelayRoom } from "../src/relay.js";
import { createWorker } from "../src/index.js";

const TEST_ROOT = "ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c";
let received = 0; // Incoming messages are what Cloudflare counts.

export class RelayRoom extends createRelayRoom(TEST_ROOT) {
  webSocketMessage(ws, message) {
    received += 1;
    return super.webSocketMessage(ws, message);
  }
  fetch(request) {
    return new URL(request.url).pathname === "/stats"
      ? Response.json({ received })
      : super.fetch(request);
  }
}

const worker = createWorker(TEST_ROOT);
export default {
  fetch: (request, env, ctx) =>
    new URL(request.url).pathname === "/stats"
      ? env.RELAY.get(env.RELAY.idFromName("main")).fetch(request)
      : worker.fetch(request, env, ctx),
};

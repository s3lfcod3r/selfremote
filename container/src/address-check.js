// Tests the public address the way a device uses it: name, certificate, a
// connection that stays open, and whether it really ends at this server.
import { randomBytes } from "node:crypto";
import { lookup } from "node:dns/promises";
import { connect } from "node:tls";
import { WebSocket } from "ws";

const HEADER = "x-selfremote-check";
const STEP_MS = 8000;
const HOLD_MS = 4000;
const DAY_MS = 24 * 60 * 60_000;
const NAME = /^(?=.{4,253}$)([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z][a-z0-9-]{0,61}[a-z0-9]$/;

/** `remote.example.com` out of whatever was typed, or null. */
export function cleanAddress(text) {
  const name = String(text).trim().toLowerCase().replace(/^https:\/\//, "").replace(/\/+$/, "");
  return NAME.test(name) ? name : null;
}

function certificateDays(name) {
  return new Promise((done, fail) => {
    const socket = connect({ host: name, port: 443, servername: name, timeout: STEP_MS }, () => {
      const until = Date.parse(socket.getPeerCertificate().valid_to);
      socket.destroy();
      done(Math.floor((until - Date.now()) / DAY_MS));
    });
    socket.on("timeout", () => socket.destroy(new Error("timeout")));
    socket.on("error", fail);
  });
}

function staysOpen(name, value) {
  return new Promise((done) => {
    const socket = new WebSocket(`wss://${name}/relay`, ["iroh-relay-v2"], {
      headers: { [HEADER]: value }, handshakeTimeout: STEP_MS, followRedirects: false,
    });
    const end = (result) => {
      clearTimeout(timer);
      socket.terminate();
      done(result);
    };
    let timer;
    socket.on("message", () => (timer ??= setTimeout(end, HOLD_MS, true)));
    socket.on("error", () => end(false));
    socket.on("close", () => end(false));
  });
}

export function createAddressCheck() {
  const expected = new Map(); // random value -> arrived here

  return {
    arrived(headers) {
      if (expected.has(headers[HEADER])) expected.set(headers[HEADER], true);
    },
    /** `steps` in the order name, certificate, connection, this server. */
    async run(name) {
      const value = randomBytes(16).toString("hex");
      const result = { address: name, at: Date.now(), days: null, steps: [false, false, false, false] };
      expected.set(value, false);
      try {
        await lookup(name);
        result.steps[0] = true;
        result.days = await certificateDays(name);
        result.steps[1] = true;
        result.steps[2] = await staysOpen(name, value);
        result.steps[3] = expected.get(value);
      } catch {
        // The steps that are still false say what did not work.
      } finally {
        expected.delete(value);
      }
      return result;
    },
  };
}

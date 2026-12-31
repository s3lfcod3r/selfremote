// The direct way between the browser and the other computer: gaps, the way over the server, and back.
import assert from "node:assert/strict";
import { afterEach, beforeEach, mock, test } from "node:test";
import { BrowserClient, retryDelay } from "../web/js/transport.js";

let peers;
class Channel {
  readyState = "connecting";
  close() { this.readyState = "closed"; }
}
class Peer {
  iceConnectionState = "new";
  iceGatheringState = "complete";
  channels = [];
  isClosed = false;
  constructor() { peers.push(this); }
  createDataChannel() {
    const channel = new Channel();
    this.channels.push(channel);
    return channel;
  }
  async createOffer() { return { type: "offer", sdp: "a=ice-options:trickle\r\n" }; }
  async setLocalDescription(offer) { this.localDescription = offer; }
  async getStats() { return new Map(); }
  close() { this.isClosed = true; }
  open() {
    for (const channel of this.channels) channel.readyState = "open";
    this.channels[1].onopen();
  }
  ice(state) {
    this.iceConnectionState = state;
    this.oniceconnectionstatechange();
  }
}
const settle = async () => { for (let i = 0; i < 20; i++) await Promise.resolve(); };
const pass = async (ms) => {
  mock.timers.tick(ms);
  await settle();
};

async function direct() {
  const signals = [];
  const client = new BrowserClient({});
  client.irohSession = { send_control_json: (text) => signals.push(JSON.parse(text)), close() {} };
  client.wasm = {};
  client.tryDirect();
  await settle();
  peers[0].open();
  assert.equal(client.p2pActive, true);
  return { client, signals };
}

beforeEach(() => {
  peers = [];
  globalThis.RTCPeerConnection = Peer;
  mock.method(console, "info", () => {});
  mock.timers.enable({ apis: ["setTimeout", "Date"] });
});
afterEach(() => {
  mock.timers.reset();
  mock.restoreAll();
  delete globalThis.RTCPeerConnection;
});

test("a short gap does not end the direct way", async () => {
  const { client } = await direct();
  peers[0].ice("disconnected");
  await pass(2000);
  peers[0].ice("connected");
  await pass(60_000);
  assert.equal(client.p2pActive, true);
  assert.equal(peers.length, 1);
  client.close();
});

test("after a long gap the picture goes over the server and then direct again", async () => {
  const { client } = await direct();
  await pass(40_000);
  peers[0].ice("disconnected");
  await pass(2500);
  assert.equal(client.linkMode, "relay");
  assert.equal(peers[0].isClosed, true);
  await pass(1000);
  assert.equal(peers.length, 2);
  assert.equal(client.linkMode, "relay");
  peers[1].open();
  assert.equal(client.p2pActive, true);
  client.close();
});

test("what an old attempt still reports does not touch the new one", async () => {
  const { client } = await direct();
  peers[0].ice("failed");
  await pass(1000);
  peers[1].open();
  peers[0].ice("closed");
  peers[0].channels[0].onclose();
  assert.equal(client.p2pActive, true);
  client.close();
});

test("a direct way that keeps breaking is tried less and less often", async () => {
  const { client } = await direct();
  peers[0].ice("failed");
  await pass(1000);
  peers[1].open();
  peers[1].ice("failed");
  await pass(4999);
  assert.equal(peers.length, 2);
  await pass(1);
  assert.equal(peers.length, 3);
  client.close();
});

test("nothing is tried after the end, or when it cannot work", async () => {
  const { client } = await direct();
  peers[0].ice("failed");
  client.close();
  await pass(120_000);
  assert.equal(peers.length, 1);
  assert.equal(retryDelay("relay_only", 0), null);
  assert.equal(retryDelay("host_no_answer", 0), null);
  assert.equal(retryDelay("ice_failed", 99), 60_000);
});

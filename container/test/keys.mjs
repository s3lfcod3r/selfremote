// Throwaway keys and the signatures an admin device sends.
import { createHash, createPrivateKey, createPublicKey, randomBytes, sign } from "node:crypto";

const PKCS8_ED25519 = Buffer.from("302e020100300506032b657004220420", "hex");

function keyFrom(seed) {
  const privateKey = createPrivateKey({
    key: Buffer.concat([PKCS8_ED25519, seed]), format: "der", type: "pkcs8",
  });
  const raw = createPublicKey(privateKey).export({ type: "spki", format: "der" }).subarray(-32);
  return { raw, seed: seed.toString("hex"), hex: raw.toString("hex"), sign: (data) => sign(null, Buffer.from(data), privateKey) };
}
export const newKey = () => keyFrom(randomBytes(32));
// The throwaway root of worker/test/relay-dev.js. A service that can be reached
// from outside needs one that nobody can guess: TEST_ROOT, 64 hex characters.
export const root = keyFrom(
  process.env.TEST_ROOT ? Buffer.from(process.env.TEST_ROOT, "hex") : Buffer.alloc(32, 7));
export const issue = (device, by = root, expires = Date.now() + 3_600_000) =>
  `v1.${device.hex}.${expires}.${by.sign(`selfremote-admin-v1:${device.hex}:${expires}`).toString("hex")}`;
export const revoke = (...keys) => {
  const list = keys.map((k) => k.hex).join(",");
  return `v1.5.${list}.${root.sign(`selfremote-revoked-v1:5:${list}`).toString("hex")}`;
};

export function lookupHeaders(path, key, cert, body = "") {
  const time = Date.now();
  const hash = createHash("sha256").update(body).digest("hex");
  return {
    "X-SelfRemote-Cert": cert,
    "X-SelfRemote-Time": String(time),
    "X-SelfRemote-Sign": key.sign(`selfremote-lookup-v1:${path}:${time}:${hash}`).toString("hex"),
  };
}

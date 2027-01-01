// Turns the password into two values that say nothing about each other: the proof
// for the login and the key that encrypts the root key. Neither the password nor
// the root key is ever sent.
import { t } from "./i18n.js";
import { fromHex, KeyFileError, rootKeyFrom, toHex } from "./keys.js";

const ROUNDS = 1_000_000;
export const MIN_PASSWORD = 12;
const bytes = (text) => new TextEncoder().encode(text);
const random = (length) => crypto.getRandomValues(new Uint8Array(length));

async function derive(password, salt) {
  const typed = await crypto.subtle.importKey("raw", bytes(password.normalize("NFC")), "PBKDF2", false, ["deriveBits"]);
  const slow = await crypto.subtle.deriveBits(
    { name: "PBKDF2", hash: "SHA-256", salt: fromHex(salt), iterations: ROUNDS }, typed, 256);
  const base = await crypto.subtle.importKey("raw", slow, "HKDF", false, ["deriveBits", "deriveKey"]);
  const part = (name) => ({ name: "HKDF", hash: "SHA-256", salt: new Uint8Array(), info: bytes(`selfremote-${name}-v1`) });
  return {
    proof: toHex(await crypto.subtle.deriveBits(part("login"), base, 256)),
    lock: await crypto.subtle.deriveKey(part("vault"), base, { name: "AES-GCM", length: 256 }, false, ["encrypt", "decrypt"]),
  };
}

export const proofOf = async (password, salt) => (await derive(password, salt)).proof;

/** What the server gets for a new password. */
export async function seal(password, rootKey) {
  const [salt, iv] = [toHex(random(16)), toHex(random(12))];
  const { proof, lock } = await derive(password, salt);
  const data = await crypto.subtle.encrypt({ name: "AES-GCM", iv: fromHex(iv) }, lock, fromHex(rootKey.seed));
  return { proof, vault: { salt, iv, data: toHex(data) } };
}

/** The root key. `getVault` asks the server with the proof, which refuses a wrong password. */
export async function unseal(password, salt, getVault) {
  const { proof, lock } = await derive(password, salt);
  const { iv, data } = await getVault(proof);
  let seed;
  try {
    seed = await crypto.subtle.decrypt({ name: "AES-GCM", iv: fromHex(iv) }, lock, fromHex(data));
  } catch {
    throw new KeyFileError(t("Der gespeicherte Schlüssel ist beschädigt. Nimm deine Sicherungsdatei."));
  }
  return { proof, rootKey: await rootKeyFrom(toHex(seed)) };
}

// The root key of this server, public half only. It comes from SELFREMOTE_KEY or
// is made in the browser when the password is set for the first time.
import { generateKeyPairSync } from "node:crypto";
import { Refused } from "./access.js";

/** A key whose private half is thrown away: until the setup nobody is an admin. */
function nobodysKey() {
  const { publicKey } = generateKeyPairSync("ed25519");
  return publicKey.export({ type: "spki", format: "der" }).subarray(-32).toString("hex");
}

export function createRoot({ store, given = "" }) {
  const saved = store.setting("root", "");
  if (given && saved && given !== saved) {
    throw new Error("SELFREMOTE_KEY is not the key this server was set up with. Remove it or use an empty data folder");
  }
  let own = given || saved;
  const nobody = nobodysKey();
  const listeners = [];
  return {
    isSet: () => own !== "",
    key: () => own || nobody,
    onSet: (listener) => listeners.push(listener),
    save(key) {
      if (own && own !== key) throw new Refused("key");
      const isNew = !own;
      store.saveSetting("root", key);
      own = key;
      if (isNew) listeners.forEach((listener) => listener(key));
    },
  };
}

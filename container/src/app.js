// Puts the service, the download page and the web interface together.
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { createAccess, listFile, readList } from "./access.js";
import { createAddressCheck } from "./address-check.js";
import { webCertificate } from "./certificate.js";
import { createDownloadPage } from "./download-page.js";
import { createGate } from "./gate.js";
import { createLinks } from "./links.js";
import { createLogin } from "./login.js";
import { createRoot } from "./root.js";
import { createService } from "./server.js";
import { createStore } from "./store.js";
import { createApi } from "./web-api.js";
import { createWebServer } from "./web-server.js";

const HERE = join(dirname(fileURLToPath(import.meta.url)), "..");
const FLUSH_MS = 60_000;

/** `given` is a public root key from outside, `networks` may open the web interface. */
export async function createApp({ given, db, folder, trusted, networks, readRevoked, log = console.error }) {
  const { version } = JSON.parse(readFileSync(join(HERE, "package.json"), "utf8"));
  const list = listFile(join(folder, "revoked.txt"), readRevoked);
  const store = createStore(db);
  const root = createRoot({ store, given });
  const access = createAccess({ db, root, store, list });
  const login = createLogin({ db, root, store });
  const check = createAddressCheck();
  const links = createLinks({ db });
  const site = createDownloadPage({ store, root, links, folder: join(folder, "programs"), web: join(HERE, "web") });
  const gate = createGate({ links, isPageOn: () => site.page().on, trusted });
  const front = { answer: (message, reply) => gate.answer(message, reply) || site.answer(message, reply) };
  const service = await createService({ root: root.key(), db, readRevoked, trusted, watch: access, site: front, check, log });
  access.onBlocked(service.closeKey);
  root.onSet(service.useRoot);
  access.blockListed((await readList(root.key(), list.read()))?.keys ?? []);
  const api = createApi({ root, version, store, access, login, list, check, site, links, pairs: service.pairs });
  const certificate = await webCertificate(folder);
  const web = createWebServer({ root: HERE, certificate, networks, service, login, access, site, api, log });
  const flush = setInterval(() => store.flushTraffic(), FLUSH_MS);

  return {
    server: service.server, web, version, isSetUp: login.hasPassword(), fingerprint: certificate.fingerprint,
    async close() {
      clearInterval(flush);
      const closed = new Promise((done) => web.close(done));
      web.closeIdleConnections();
      await Promise.all([service.close(), closed]);
      store.flushTraffic();
    },
  };
}

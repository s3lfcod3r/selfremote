// What the web interface can ask and change. `open` works without a login.
import { Refused } from "./access.js";
import { cleanAddress } from "./address-check.js";

const ONLINE_MS = 30 * 60_000; // same as worker/src/admin-lookup.js
const LIVE_MS = 75_000; // a browser session reports every 30 seconds
const CHECK_AGAIN_MS = 6 * 60 * 60_000;
const HEX_64 = /^[0-9a-f]{64}$/;

const need = (ok, what = "bad request") => {
  if (!ok) throw new Refused(what);
};
/** One line of text without control characters. */
const line = (value, max) => {
  need(typeof value === "string");
  const text = value.replace(/\p{C}+/gu, " ").trim();
  need(text.length <= max);
  return text;
};

export function createApi({ root, version, store, access, login, list, check, site, links, pairs }) {
  let checking = null;
  const lastCheck = () => {
    const last = store.setting("lastCheck", null);
    return last?.address === store.setting("address", "") ? last : null;
  };
  function runCheck() {
    const address = store.setting("address", "");
    need(address, "address");
    checking ??= check.run(address)
      .then((result) => store.saveSetting("lastCheck", result))
      .finally(() => (checking = null));
    return checking;
  }

  const isOnline = (device) => Boolean(device && Date.now() - device.updated_at_ms <= ONLINE_MS);
  function computers() {
    return store.computers().map(({ code, name, endpoint }) => {
      const device = store.device("code", code);
      const online = isOnline(device);
      if (online && !endpoint) store.pinComputer(code, device.endpoint_id);
      return { code, name, online, changed: Boolean(online && endpoint && endpoint !== device.endpoint_id) };
    });
  }

  function live(devices) {
    const since = Date.now() - LIVE_MS;
    const known = (key) => devices.find((d) => d.key === key);
    const describe = (admin, { name, code }, direct) =>
      ({ admin: known(admin)?.name ?? "", browser: Boolean(known(admin)?.browser), name, code, direct });
    const running = store.helps().filter((h) => !h.over && h.seen >= since);
    const seen = new Set(running.map((h) => `${h.admin}:${h.code}`));
    const passing = pairs(since).map(({ admin, device }) => {
      const found = store.device("endpoint", device);
      return { admin, name: found?.device_name ?? "", code: found?.device_code ?? "" };
    }).filter((p) => !seen.has(`${p.admin}:${p.code}`));
    return [...running.map((h) => describe(h.admin, h, Boolean(h.direct))),
      ...passing.map((p) => describe(p.admin, p, false))];
  }

  const open = {
    "GET hello": () => ({
      hasPassword: login.hasPassword(), root: root.isSet() ? root.key() : null, salt: login.salt(), value: login.beginSetup(),
    }),
    "POST setup": async ({ caller, body }) => ({ login: await login.setup(caller, body) }),
    "POST login": async ({ caller, body }) => ({ login: await login.login(caller, body.proof) }),
  };

  const owner = {
    "POST logout": ({ token }) => {
      login.logout(token);
      return { login: "" };
    },
    "POST password": async ({ caller, body }) => ({ login: await login.change(caller, body) }),

    // The vault can be tried out offline, so a login alone is not enough to get it.
    "POST vault": async ({ caller, body }) => ({ vault: await login.vault(caller, body.proof) }),
    "POST backup-saved": () => store.saveSetting("backup", true),

    "GET state": async () => {
      const devices = await access.devices();
      const last = lastCheck();
      const address = store.setting("address", "");
      if (address && (!last || Date.now() - last.at > CHECK_AGAIN_MS)) {
        runCheck().catch(() => {}); // the result is part of a later answer
      }
      return {
        now: Date.now(), version, root: root.key(), backup: store.setting("backup", false), address, check: last, checking: Boolean(checking),
        browserControl: access.browserControl(), list: list.read(), devices,
        computers: computers(), live: live(devices), traffic: store.traffic(),
        helps: store.helps().slice(0, 10).map(({ name, code, started, seen }) => ({ name, code, started, seen })),
        page: site.page(), links: links.list(), programs: site.programs(),
      };
    },
    "POST address": ({ body }) => {
      const address = body.address === "" ? "" : cleanAddress(body.address);
      need(address !== null, "address");
      store.saveSetting("address", address);
    },
    "POST check": () => runCheck(),
    "POST browser-control": ({ body }) => {
      need(typeof body.on === "boolean");
      access.setBrowserControl(body.on);
    },
    "POST page": ({ body }) => {
      need(typeof body.on === "boolean");
      const imprint = line(body.imprint ?? "", 200);
      need(!imprint || (URL.canParse(imprint) && new URL(imprint).protocol === "https:"), "imprint");
      store.saveSetting("page", { on: body.on, title: line(body.title, 40), text: line(body.text, 140), imprint });
    },

    "POST link": () => {
      need(store.setting("address", ""), "no address");
      return { token: links.create() };
    },
    "POST link-remove": ({ body }) => {
      need(HEX_64.test(body.id));
      links.remove(body.id);
    },

    "POST browser": async ({ body }) => {
      need(typeof body.cert === "string");
      const { key, expires } = await access.addBrowser(body.cert, line(body.name, 60));
      if (HEX_64.test(body.before) && body.before !== key) access.replaced(body.before);
      return { key, expires };
    },
    "POST block": ({ body }) => {
      need(HEX_64.test(body.key));
      access.block(body.key);
    },
    "POST list": ({ body }) => access.applyList(body.list),

    "POST computer": ({ body }) => {
      const code = String(body.code).replace(/\D/g, "");
      const name = line(body.name, 30);
      need(/^\d{9}$/.test(code) && name);
      store.saveComputer(code, name);
    },
    "POST computer-remove": ({ body }) => {
      store.removeComputer(String(body.code));
    },
    "POST help": ({ body }) => {
      need(/^[0-9a-f]{32}$/.test(body.id) && HEX_64.test(body.admin) && /^\d{9}$/.test(body.code));
      store.saveHelp({
        id: body.id, admin: body.admin, code: body.code, name: line(body.name, 128),
        direct: body.direct === true, over: body.over === true,
      });
      return { allowed: !access.isBlocked(body.admin) };
    },
  };
  return { open, owner };
}

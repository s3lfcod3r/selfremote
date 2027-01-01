// The web interface: who gets in, what stays private and what a block does.
import assert from "node:assert/strict";
import { randomBytes } from "node:crypto";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { request } from "node:https";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { setTimeout as wait } from "node:timers/promises";
import { crc32 } from "node:zlib";
import { WebSocket } from "ws";
import { readList } from "../src/access.js";
import { cleanAddress } from "../src/address-check.js";
import { addRoom, findRoom } from "../src/apk-block.js";
import { createLinks } from "../src/links.js";
import { pickLanguage, TEXTS } from "../src/page-texts.js";
import { programVersion } from "../src/program-version.js";
import { programAddress, serverBlock } from "../src/server-block.js";
import { createApp } from "../src/app.js";
import { parseNetworks, PRIVATE_NETWORKS } from "../src/client-address.js";
import { openDatabase } from "../src/database.js";
import { isAtHome } from "../src/web-server.js";
import { findZipPlace } from "../src/zip-block.js";
import { deriveDeviceCode } from "../../worker/src/register.js";
import { proofOf, seal, unseal } from "../web/js/vault.js";
import { issue, lookupHeaders, newKey, revoke, root } from "./keys.mjs";

const PASSWORD = "ein langes Passwort";
const DAY_MS = 24 * 60 * 60_000;
const networks = parseNetworks(PRIVATE_NETWORKS);
let app, folder, home, open, cookie;

before(async () => {
  folder = mkdtempSync(join(tmpdir(), "selfremote-web-"));
  mkdirSync(join(folder, "programs"));
  writeFileSync(join(folder, "programs", "SelfRemote-Hilfe.exe"), "help");
  writeFileSync(join(folder, "programs", "SelfRemote-Admin.exe"), "admin");
  let list = "";
  app = await createApp({
    db: openDatabase(":memory:"), folder, trusted: networks, networks, readRevoked: () => list,
  });
  // The test reads the list the way main.js does, without its waiting time.
  const { readFileSync, existsSync } = await import("node:fs");
  app.reread = () => (list = existsSync(join(folder, "revoked.txt")) ? readFileSync(join(folder, "revoked.txt"), "utf8") : "");
  for (const server of [app.server, app.web]) await new Promise((done) => server.listen(0, "127.0.0.1", done));
  open = `http://127.0.0.1:${app.server.address().port}`;
  home = app.web.address().port;
});
after(async () => {
  await app.close();
  rmSync(folder, { recursive: true, force: true });
});

/** A request to the web interface, by default the way its own page sends it. */
function web(path, { body, headers = {}, method = body ? "POST" : "GET" } = {}) {
  const host = `127.0.0.1:${home}`;
  return new Promise((done, fail) => {
    const ask = request(`https://${host}${path}`, {
      method, rejectUnauthorized: false, headers: { origin: `https://${host}`, ...(cookie && { cookie }), ...headers },
    }, async (answer) => {
      const chunks = [];
      for await (const chunk of answer) chunks.push(chunk);
      const text = Buffer.concat(chunks).toString();
      done({ status: answer.statusCode, headers: answer.headers, text, json: () => JSON.parse(text) });
    });
    ask.on("error", fail);
    ask.end(body && JSON.stringify(body));
  });
}
const post = (name, body = {}, more) => web(`/api/${name}`, { body, ...more });
const state = async () => (await web("/api/state")).json();
const takeCookie = (answer) => (cookie = answer.headers["set-cookie"][0].split(";")[0]);
const hello = async () => (await web("/api/hello")).json();
async function setupBody(key, password = PASSWORD) {
  const { value } = await hello();
  const sign = key.sign(`selfremote-web-setup-v1:${value}`).toString("hex");
  return { value, sign, key: key.hex, ...(await seal(password, key)) };
}
const proofNow = async (password) => proofOf(password, (await hello()).salt);
/** The way the page gets its key: with the password only. */
const openVault = async (password) => unseal(password, (await hello()).salt, async (proof) => {
  const answer = await post("vault", { proof });
  assert.equal(answer.status, 200, answer.text);
  return answer.json().vault;
});
async function registered(key, name) {
  const code = String(await deriveDeviceCode(key.raw));
  const time = Date.now();
  await fetch(`${open}/v1/register`, {
    method: "POST",
    body: JSON.stringify({
      device_code: code, device_id: "id", device_name: name, endpoint_id: key.hex, pubkey_hex: key.hex, ticket: "t",
      timestamp_ms: time, signature_hex: key.sign(`openuu-coord-v1:${code}:${key.hex}:t:${time}`).toString("hex"),
    }),
  });
  return code;
}
const lookup = (code, key, cert) =>
  fetch(`${open}/v1/resolve/${code}`, { headers: lookupHeaders(`/v1/resolve/${code}`, key, cert) });

test("without a login only the login page answers", async () => {
  assert.equal((await web("/")).status, 200);
  for (const path of ["/api/state", "/download/admin", "/download/admin-mac", "/download/admin-linux", "/ping", "/v1/resolve/123456789"]) {
    assert.equal((await web(path)).status, 401, path);
  }
  for (const name of ["browser", "block", "list", "address", "page", "browser-control", "computer", "help", "vault", "backup-saved"]) {
    assert.equal((await post(name)).status, 401, name);
  }
  const { hasPassword, root: key, salt } = await hello();
  assert.deepEqual([hasPassword, key, salt], [false, null, null]);
});

test("until the setup nobody is an admin", async () => {
  const code = await registered(newKey(), "PC");
  const phone = newKey();
  assert.equal((await lookup(code, phone, issue(phone))).status, 401);
});

test("the first password brings the key, afterwards only its owner sets a new one", async () => {
  const body = await setupBody(root);
  assert.equal((await post("setup", { ...body, key: newKey().hex })).status, 400, "the key has to sign");
  const damaged = await setupBody(root);
  assert.equal((await post("setup", { ...damaged, vault: { ...damaged.vault, data: "00" } })).status, 400);
  assert.equal((await hello()).root, null, "a failed setup leaves nothing behind");
  const good = await setupBody(root);
  const answer = await post("setup", good);
  assert.equal(answer.status, 200);
  assert.match(answer.headers["set-cookie"][0], /^__Host-selfremote=[\w-]{43}; Path=\/; Secure; HttpOnly; SameSite=Strict/);
  takeCookie(answer);
  assert.equal((await post("setup", await setupBody(newKey()))).status, 400, "nobody else can take over");
  assert.equal((await post("setup", good)).status, 400, "a proof works once");
  const now = await state();
  assert.deepEqual([now.root, now.backup, (await hello()).hasPassword], [root.hex, false, true]);
  await post("backup-saved");
  assert.equal((await state()).backup, true);
});

test("foreign pages, foreign networks and strange paths are refused", async () => {
  assert.equal((await post("logout", {}, { headers: { origin: "https://evil.example" } })).status, 403);
  assert.equal((await post("logout", {}, { headers: { origin: "" } })).status, 403);
  assert.equal((await web("/", { headers: { "x-forwarded-for": "203.0.113.5" } })).status, 403);
  assert.equal((await web("/", { headers: { "x-forwarded-for": "192.168.1.7" } })).status, 200);
  assert.equal((await web("/", { headers: { "x-real-ip": "203.0.113.5" } })).status, 403);
  const from = (remoteAddress) => isAtHome({ socket: { remoteAddress }, headers: {} }, networks);
  assert.deepEqual(["192.168.1.5", "::ffff:10.0.0.2", "fd00::2", "203.0.113.5", "2001:db8::1", undefined].map(from),
    [true, true, true, false, false, false]);
  for (const path of ["/..%2f..%2fpackage.json", "/js/../../package.json", "/src/main.js", "/web.key", "/api/constructor"]) {
    assert.equal((await web(path)).status, 404, path);
  }
  assert.equal((await post("page", { on: true, title: "x".repeat(70_000), text: "" })).status, 400);
  const page = await web("/");
  assert.match(page.headers["content-security-policy"], /default-src 'none'; script-src 'self' 'wasm-unsafe-eval';/);
  assert.equal(page.headers["x-frame-options"], "DENY");
});

test("control from a browser is off until the owner allows it", async () => {
  const [browser, pc] = [newKey(), newKey()];
  const code = await registered(pc, "Büro-PC");
  const month = issue(browser, root, Date.now() + 30 * DAY_MS);
  assert.equal((await post("browser", { cert: issue(browser, newKey()), name: "x" })).status, 400);
  assert.equal((await post("browser", { cert: issue(browser, root, Date.now() + 90 * DAY_MS), name: "x" })).status, 400);
  assert.equal((await post("browser", { cert: month, name: "Edge (Windows)" })).status, 200);
  assert.equal((await lookup(code, browser, month)).status, 401, "also over the public port");
  assert.equal((await web(`/v1/resolve/${code}`, { headers: lookupHeaders(`/v1/resolve/${code}`, browser, month) })).status, 401);

  await post("browser-control", { on: true });
  assert.equal((await lookup(code, browser, month)).status, 200);
  assert.equal((await web(`/v1/resolve/${code}`, { headers: lookupHeaders(`/v1/resolve/${code}`, browser, month) })).status, 200);
  assert.equal((await web("/v1/register", { body: {} })).status, 405, "the rest of the service is not offered here");
});

test("a block works at once and only the key lifts it", async () => {
  const [phone, other, pc] = [newKey(), newKey(), newKey()];
  const [cert, code] = [issue(phone), await registered(pc, "Laptop")];
  assert.equal((await lookup(code, phone, cert)).status, 200);
  assert.ok((await state()).devices.some((d) => d.key === phone.hex && !d.blocked), "a used device is listed");

  const relay = new WebSocket(`${open.replace("http", "ws")}/relay?token=${encodeURIComponent(cert)}`, ["iroh-relay-v2"]);
  await new Promise((done) => relay.once("message", done));
  const closed = new Promise((done) => relay.once("close", done));
  assert.equal((await post("block", { key: phone.hex })).status, 200);
  await closed;
  assert.equal((await lookup(code, phone, cert)).status, 401);

  assert.equal((await post("list", { list: revoke(other).replace(/.$/, "0").replace("v1.5", "v1.6") })).status, 400);
  assert.equal((await post("list", { list: revoke(other) })).status, 200);
  app.reread();
  assert.deepEqual((await readList(root.hex, revoke(other))).keys, [other.hex]);
  assert.equal((await post("list", { list: revoke(phone) })).status, 400, "an old list cannot come back");
  assert.equal((await lookup(code, phone, cert)).status, 200);
  assert.equal((await lookup(code, other, issue(other))).status, 401);
  assert.ok((await state()).devices.some((d) => d.key === other.hex && d.everywhere));
});

test("switching browser control off ends the connections of browsers", async () => {
  const browser = newKey();
  const cert = issue(browser, root, Date.now() + DAY_MS);
  await post("browser", { cert, name: "Edge" });
  const address = `wss://127.0.0.1:${home}/relay?token=${encodeURIComponent(cert)}`;
  const options = { rejectUnauthorized: false, headers: { cookie } };
  const refused = (more) => new Promise((done) => new WebSocket(address, ["iroh-relay-v2"], { ...options, ...more })
    .on("unexpected-response", (_, answer) => done(answer.statusCode)).on("error", () => {}));
  assert.equal(await refused({ origin: "https://evil.example" }), 403);
  assert.equal(await refused({ origin: `https://127.0.0.1:${home}`, headers: {} }), 403);
  const relay = new WebSocket(address, ["iroh-relay-v2"], { ...options, origin: `https://127.0.0.1:${home}` });
  await new Promise((done) => relay.once("message", done));
  const closed = new Promise((done) => relay.once("close", done));
  const id = randomBytes(16).toString("hex");
  const help = { id, admin: browser.hex, code: "123456789", name: "PC", direct: true, over: false };
  assert.deepEqual((await post("help", help)).json(), { allowed: true });
  assert.equal((await state()).live.find((l) => l.name === "PC").direct, true);
  await post("browser-control", { on: false });
  await closed;
  assert.deepEqual((await post("help", { ...help, over: true })).json(), { allowed: false });
  assert.equal((await state()).live.length, 0);
});

test("a saved computer is not replaced silently", async () => {
  const pc = newKey();
  const code = await registered(pc, "Werkstatt");
  assert.equal((await post("computer", { code: "12", name: "x" })).status, 400);
  await post("computer", { code: `${code.slice(0, 3)} ${code.slice(3)}`, name: "Werkstatt" });
  const [saved] = (await state()).computers;
  assert.deepEqual(saved, { code, name: "Werkstatt", online: true, changed: false });
  await post("computer-remove", { code });
  assert.equal((await state()).computers.length, 0);
});

test("the public port shows the download page only when it is on, and nothing private", async () => {
  const status = async (path) => (await fetch(open + path)).status;
  assert.deepEqual([await status("/"), await status("/download/windows")], [404, 404]);
  await post("page", { on: true, title: "<img src=x>", text: "Hallo \"du\"" });
  const page = await fetch(open, { headers: { "accept-language": "de" } });
  const text = await page.text();
  assert.ok(text.includes("&#60;img src=x&#62;") && !text.includes("<img src=x>"));
  assert.match(page.headers.get("content-security-policy"), /default-src 'none'/);
  assert.match(await (await fetch(`${open}/?lang=en`)).text(), /Download the help program/);
  assert.equal(await (await fetch(`${open}/download/windows`)).text(), "help");
  for (const path of ["/download/admin", "/download/android", "/download/../revoked.txt", "/api/state", "/api/hello",
    "/index.html", "/js/app.js", "/page/../src/main.js", "/page/index.html", "/download/constructor"]) {
    assert.equal(await status(path), 404, path);
  }
  assert.equal((await web("/download/admin")).text, "admin");
});

test("a program for any server gets this one on its way out", async () => {
  const path = join(folder, "programs", "SelfRemote-Hilfe.exe");
  const start = randomBytes(70_000);
  writeFileSync(path, Buffer.concat([start, serverBlock()]));
  const get = async () => fetch(`${open}/download/windows`);
  try {
    const { root } = await state();
    const local = Buffer.from(await (await get()).arrayBuffer());
    assert.deepEqual(local, Buffer.concat([start, serverBlock(open, root)]));
    // Without a public address the web interface cannot know which one to enter.
    assert.equal((await state()).programs.windows.needsAddress, true);
    assert.equal((await web("/download/windows")).status, 404);
    await post("address", { address: "remote.example.invalid" });
    const answer = await get();
    const file = Buffer.from(await answer.arrayBuffer());
    assert.equal(Number(answer.headers.get("content-length")), file.length);
    assert.deepEqual(file, Buffer.concat([start, serverBlock("https://remote.example.invalid", root)]));
    assert.equal((await state()).programs.windows.address, "https://remote.example.invalid");
    assert.equal((await web("/download/windows")).status, 200);
    assert.ok(readFileSync(path).equals(Buffer.concat([start, serverBlock()])), "the file itself stays empty");
  } finally {
    await post("address", { address: "" });
    writeFileSync(path, "help");
  }
});

test("a link is good for one download and works while the page is off", async () => {
  await post("page", { on: false, title: "", text: "" });
  assert.equal((await post("link")).status, 400, "needs an address first");
  await post("address", { address: "remote.example.invalid" });
  const { token } = (await post("link")).json();
  const link = `${open}/h/${token}`;
  const german = { headers: { "accept-language": "de" } };
  try {
    for (let i = 0; i < 3; i += 1) assert.match(await (await fetch(link, german)).text(), /Hilfe-Programm herunterladen/);
    assert.equal((await fetch(`${link}/page/page.css`)).status, 200);
    assert.equal((await fetch(`${link}/windows`, { method: "HEAD" })).status, 200);
    for (const path of [`/h/${"A".repeat(22)}`, `/h/${token}/admin`, `/h/${token}/android`, `/h/${token}/page/../app.js`, "/page/page.css", "/", "/download/windows"]) {
      assert.equal((await fetch(open + path)).status, 404, path);
    }
    // An interrupted download leaves the link as it was.
    const path = join(folder, "programs", "SelfRemote-Hilfe.exe");
    writeFileSync(path, randomBytes(30_000_000));
    const stop = new AbortController();
    const first = (await fetch(`${link}/windows`)).body.getReader();
    await first.read();
    const second = (await fetch(`${link}/windows`, { signal: stop.signal })).body.getReader();
    await second.read();
    await assert.rejects(async () => { while (!(await first.read()).done); }, "a second download ends the first");
    stop.abort();
    await wait(200);
    writeFileSync(path, "help");
    assert.equal((await state()).links[0].state, "open");

    assert.equal(await (await fetch(`${link}/windows`)).text(), "help");
    await wait(50);
    assert.equal((await state()).links[0].state, "used");
    assert.match(await (await fetch(link, german)).text(), /schon benutzt/);
    assert.match(await (await fetch(`${link}/windows`, german)).text(), /schon benutzt/);
    assert.ok(!JSON.stringify(await state()).includes(token), "the link is only shown once");
    await post("link-remove", { id: (await state()).links[0].id });
    assert.equal((await fetch(link)).status, 404);
  } finally {
    await post("address", { address: "" });
  }
});

/** A tiny Windows program with a strange version in front of its own. */
function fakeExe([major, minor, patch, build]) {
  const version = (values) => {
    const bytes = Buffer.alloc(24);
    bytes.writeUInt32LE(0xfeef04bd, 0);
    bytes.writeUInt32LE(0x00010000, 4);
    [10, 8, 14, 12].forEach((offset, i) => bytes.writeUInt16LE(values[i], offset));
    return bytes;
  };
  const part = Buffer.alloc(512);
  for (const [place, kind, next] of [[0, 16, 0x80000018], [24, 1, 0x80000030], [48, 1031, 72]]) {
    part.writeUInt16LE(1, place + 14);
    part.writeUInt32LE(kind, place + 16);
    part.writeUInt32LE(next, place + 20);
  }
  part.writeUInt32LE(0x1000 + 200, 72);
  part.writeUInt32LE(64, 76);
  version([10, 0, 7, 7]).copy(part, 100);
  version([major, minor, patch, build]).copy(part, 210);
  const head = Buffer.alloc(512);
  head.write("MZ");
  head.writeUInt32LE(64, 60);
  head.write("PE\0\0", 64, "latin1");
  head.writeUInt16LE(1, 70);
  head.write(".rsrc", 88);
  [0x1000, part.length, head.length].forEach((value, i) => head.writeUInt32LE(value, 100 + i * 4));
  return Buffer.concat([head, part, serverBlock()]);
}

test("the version of a program is shown and part of the file name", async () => {
  const path = join(folder, "programs", "SelfRemote-Hilfe.exe");
  const versionOf = (file) => programVersion((n, at) => {
    if (at < 0 || at + n > file.length) throw new Error("too short");
    return file.subarray(at, at + n);
  }, file.length);
  assert.equal(versionOf(fakeExe([1, 3, 3, 4])), "1.3.3.4");
  for (const broken of [Buffer.from("help"), Buffer.from("MZ"), randomBytes(5000), fakeExe([1, 3, 3, 0]).subarray(0, 600)]) {
    assert.equal(versionOf(broken), null);
  }
  await post("page", { on: true, title: "", text: "" });
  try {
    writeFileSync(path, fakeExe([1, 3, 3, 0]));
    assert.equal((await state()).programs.windows.version, "1.3.3");
    assert.match(await (await fetch(open)).text(), />SelfRemote-Hilfe-1\.3\.3\.exe</);
    assert.match((await fetch(`${open}/download/windows`)).headers.get("content-disposition"), /"SelfRemote-Hilfe-1\.3\.3\.exe"/);
    writeFileSync(path, fakeExe([1, 4, 0, 0])); // the same size
    assert.equal((await state()).programs.windows.version, "1.4.0", "a new file is read again");
  } finally {
    writeFileSync(path, "help");
  }
  assert.match((await fetch(`${open}/download/windows`)).headers.get("content-disposition"), /"SelfRemote-Hilfe\.exe"/);
});

/** A tiny file with the parts of a signed APK that matter here. */
function fakeApk() {
  const [files, directory] = [randomBytes(5000), randomBytes(300)];
  const pair = Buffer.concat([Buffer.alloc(12), randomBytes(700)]);
  pair.writeBigUInt64LE(704n);
  pair.writeUInt32LE(0x7109871a, 8);
  const length = Buffer.alloc(8);
  length.writeBigUInt64LE(BigInt(pair.length + 24));
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50);
  end.writeUInt32LE(files.length + pair.length + 32, 16);
  return { files, pair, directory, apk: Buffer.concat([files, length, pair, length, Buffer.from("APK Sig Block 42"), directory, end]) };
}

test("an app gets the server too and stays signed", async () => {
  const { files, pair, directory, apk } = fakeApk();
  const ready = addRoom(apk, serverBlock());
  const start = ready.readUInt32LE(ready.length - 6);
  assert.ok(ready.subarray(0, files.length).equals(files) && ready.subarray(start, start + 300).equals(directory));
  assert.ok(ready.includes(pair), "the signature is untouched");
  assert.equal((start - files.length) % 4096, 0);
  assert.deepEqual(addRoom(ready, serverBlock()), ready, "only one room");
  assert.throws(() => addRoom(randomBytes(9000), serverBlock()));

  const path = join(folder, "programs", "SelfRemote-Hilfe.apk");
  writeFileSync(path, ready);
  await post("address", { address: "remote.example.invalid" });
  const { token } = (await post("link")).json();
  try {
    const phone = await (await fetch(`${open}/h/${token}`, { headers: { "accept-language": "da", "user-agent": "Android" } })).text();
    assert.ok(phone.includes("Hent hjælpeappen") && phone.indexOf("/android") < phone.indexOf("/windows") && phone.includes(">Windows</a>"));
    const answer = await fetch(`${open}/h/${token}/android`);
    const file = Buffer.from(await answer.arrayBuffer());
    const { at, length } = findRoom((n, p) => file.subarray(p, p + n), file.length);
    assert.equal(answer.headers.get("content-type"), "application/vnd.android.package-archive");
    assert.ok(file.subarray(at, at + length).equals(serverBlock("https://remote.example.invalid", (await state()).root)));
    assert.ok(file.subarray(0, at).equals(ready.subarray(0, at)) && file.subarray(at + length).equals(ready.subarray(at + length)));
  } finally {
    rmSync(path);
    await post("address", { address: "" });
  }
});

/** A zip with an app of the Mac, as small as possible. */
function fakeMac(block, app = "SelfRemote-Hilfe") {
  const files = [[`${app}.app/Contents/Info.plist`, Buffer.from("info")], [`${app}.app/Contents/Resources/en.lproj/locversion.plist`, block]];
  const [bodies, list] = [[], []];
  let at = 0;
  for (const [name, data] of files) {
    const numbers = Buffer.alloc(26);
    numbers.writeUInt16LE(20, 0);
    numbers.writeUInt32LE(crc32(data), 10);
    numbers.writeUInt32LE(data.length, 14);
    numbers.writeUInt32LE(data.length, 18);
    numbers.writeUInt16LE(name.length, 22);
    const local = Buffer.concat([Buffer.from("PK\x03\x04", "latin1"), numbers, Buffer.from(name), data]);
    const place = Buffer.alloc(14);
    place.writeUInt32LE(at, 10);
    list.push(Buffer.from("PK\x01\x02\x14\x00", "latin1"), numbers, place, Buffer.from(name));
    bodies.push(local);
    at += local.length;
  }
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50);
  end.writeUInt32LE(Buffer.concat(list).length, 12);
  end.writeUInt32LE(at, 16);
  end.writeUInt16LE(576, 20);
  return Buffer.concat([...bodies, ...list, end, Buffer.from("SELFREMOTE-VERSION-1\n1.4.0\n".padEnd(576), "latin1")]);
}

test("the zip for the Mac gets the server and right checksums", async () => {
  const path = join(folder, "programs", "SelfRemote-Hilfe-Mac.zip");
  writeFileSync(path, fakeMac(serverBlock()));
  await post("page", { on: true, title: "", text: "" });
  try {
    const answer = await fetch(`${open}/download/mac`);
    assert.match(answer.headers.get("content-disposition"), /"SelfRemote-Hilfe-Mac-1\.4\.0\.zip"/);
    assert.deepEqual(Buffer.from(await answer.arrayBuffer()), fakeMac(serverBlock(open, (await state()).root)));
  } finally {
    rmSync(path);
    await post("page", { on: false, title: "", text: "" });
  }
});

test("the admin program for the Mac is filled and only for the owner", async () => {
  const path = join(folder, "programs", "SelfRemote-Admin-Mac.zip");
  writeFileSync(path, fakeMac(serverBlock(), "SelfRemote-Admin"));
  await post("page", { on: true, title: "", text: "" });
  try {
    assert.equal((await state()).programs["admin-mac"].needsAddress, true);
    await post("address", { address: "remote.example.invalid" });
    const { root, programs } = await state();
    assert.equal(programs["admin-mac"].version, "1.4.0");
    const answer = await web("/download/admin-mac");
    assert.equal(answer.status, 200);
    assert.match(answer.headers["content-disposition"], /"SelfRemote-Admin-Mac-1\.4\.0\.zip"/);
    assert.equal(Number(answer.headers["content-length"]), fakeMac(serverBlock("https://remote.example.invalid", root), "SelfRemote-Admin").length);
    const { token } = (await post("link")).json();
    for (const path of ["/download/admin-mac", `/h/${token}/admin-mac`]) assert.equal((await fetch(open + path)).status, 404, path);
    for (const path of ["/", `/h/${token}`]) assert.ok(!(await (await fetch(open + path)).text()).includes("admin"), path);
    assert.equal(findZipPlace((n, p) => fakeMac(serverBlock(), "Other").subarray(p, p + n), fakeMac(serverBlock(), "Other").length, 512), null);
  } finally {
    rmSync(path);
    await post("address", { address: "" });
    await post("page", { on: false, title: "", text: "" });
  }
});

test("the admin program for Linux is filled and only for the owner", async () => {
  const path = join(folder, "programs", "SelfRemote-Admin-Linux.AppImage");
  const start = Buffer.from("SELFREMOTE-VERSION-1\n1.4.1\n".padEnd(64));
  writeFileSync(path, Buffer.concat([start, serverBlock()]));
  await post("page", { on: true, title: "", text: "" });
  try {
    assert.equal((await state()).programs["admin-linux"].needsAddress, true);
    await post("address", { address: "remote.example.invalid" });
    const { root, programs } = await state();
    assert.equal(programs["admin-linux"].version, "1.4.1");
    const answer = await web("/download/admin-linux");
    assert.equal(answer.status, 200);
    assert.match(answer.headers["content-disposition"], /"SelfRemote-Admin-Linux-1\.4\.1\.AppImage"/);
    assert.equal(Number(answer.headers["content-length"]), Buffer.concat([start, serverBlock("https://remote.example.invalid", root)]).length);
    const { token } = (await post("link")).json();
    for (const path of ["/download/admin-linux", `/h/${token}/admin-linux`]) assert.equal((await fetch(open + path)).status, 404, path);
    for (const path of ["/", `/h/${token}`]) assert.ok(!(await (await fetch(open + path)).text()).includes("Admin"), path);
  } finally {
    rmSync(path);
    await post("address", { address: "" });
    await post("page", { on: false, title: "", text: "" });
  }
});

test("Linux and Mac get their own program, other devices are told that there is none", async () => {
  const ask = async (agent) => (await fetch(`${open}/?lang=en`, { headers: { "user-agent": agent } })).text();
  const version = Buffer.from("SELFREMOTE-VERSION-1\n1.4.0\n".padEnd(64), "latin1");
  const [linux, mac] = ["SelfRemote-Hilfe-Linux.AppImage", "SelfRemote-Hilfe-Mac.zip"].map((name) => join(folder, "programs", name));
  const start = Buffer.concat([Buffer.from("\x7fELF", "latin1"), randomBytes(9000), version]);
  writeFileSync(linux, Buffer.concat([start, serverBlock()]));
  await post("page", { on: true, title: "", text: "" });
  try {
    const page = await ask("Mozilla/5.0 (X11; Linux x86_64)");
    assert.match(page, /<a class="btn pri" href="\/download\/linux">/);
    assert.match(page, />SelfRemote-Hilfe-Linux-1\.4\.0\.AppImage</);
    assert.match(page, /The file does not open\?/);
    const file = Buffer.from(await (await fetch(`${open}/download/linux`)).arrayBuffer());
    assert.deepEqual(file, Buffer.concat([start, serverBlock(open, (await state()).root)]));
    assert.match(await ask("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)"), /no program for this device/, "no Mac file yet");
    writeFileSync(mac, Buffer.concat([Buffer.from("PK\x03\x04", "latin1"), randomBytes(900), version, randomBytes(512)]));
    assert.match(await ask("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)"), />SelfRemote-Hilfe-Mac-1\.4\.0\.zip</);
    assert.match(await ask("Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)"), /no program for this device/);
    assert.match(await ask("Mozilla/5.0 (Windows NT 10.0; Win64; x64)"), /btn pri" href="\/download\/windows"/);
  } finally {
    rmSync(linux);
    rmSync(mac, { force: true });
    await post("page", { on: false, title: "", text: "" });
  }
});

test("the page speaks twelve languages", async () => {
  await post("page", { on: true, title: "", text: "", imprint: "https://example.net/a?b=\"x\"" });
  assert.equal((await post("page", { on: true, title: "", text: "", imprint: "javascript:alert(1)" })).status, 400);
  assert.equal(Object.keys(TEXTS).length, 12);
  const shape = (value) => (Array.isArray(value) ? value.map(shape) : typeof value);
  for (const [code, words] of Object.entries(TEXTS)) {
    for (const [name, value] of Object.entries(TEXTS.de)) assert.deepEqual(shape(words[name]), shape(value), `${code} ${name}`);
    const page = await (await fetch(`${open}/?lang=${code}`)).text();
    assert.ok(page.includes(`<html lang="${code}">`) && page.includes(words.imprint) && !page.includes("undefined"), code);
    assert.ok(!page.includes('b="x"'));
  }
  assert.deepEqual([pickLanguage(null, "ja, fi;q=0.3, pl-PL;q=0.9"), pickLanguage("xx", "ja"), pickLanguage("constructor")], ["pl", "en", "en"]);
  await post("page", { on: false, title: "", text: "", imprint: "" });
});

test("links run out", () => {
  let now = 1_000_000;
  const links = createLinks({ db: openDatabase(":memory:"), clock: () => now });
  const token = links.create();
  assert.equal(links.state(token), "open");
  now += 24 * 60 * 60_000;
  assert.equal(links.state(token), "expired");
  assert.equal(links.begin(token), null);
});

test("the gate lets programs and links through and nothing else", async () => {
  await post("page", { on: false, title: "", text: "" });
  await post("address", { address: "remote.example.invalid" });
  const { token } = (await post("link")).json();
  await post("address", { address: "" });
  const gate = async (method, uri, headers = {}) =>
    (await fetch(`${open}/_gate`, { headers: { "x-forwarded-method": method, "x-forwarded-uri": uri, ...headers } })).status;
  const cert = { "x-selfremote-cert": "v1.something" };
  const relay = { "sec-websocket-protocol": "iroh-relay-v2, iroh-relay-v1" };
  for (const [method, uri, headers] of [
    ["GET", "/ping"], ["POST", "/v1/register"], ["GET", "/v1/resolve/123456789", cert], ["POST", "/v1/resolve-batch", cert],
    ["GET", "/relay", relay], ["GET", "/relay?token=v1.x", relay], ["GET", `/h/${token}`], ["GET", `/h/${token}?lang=en`],
    ["GET", `/h/${token}/windows`], ["GET", `/h/${token}/page/logo.png`],
  ]) assert.equal(await gate(method, uri, headers), 204, `${method} ${uri}`);
  for (const [method, uri, headers] of [
    ["GET", "/"], ["GET", "/page/logo.png"], ["GET", "/download/windows"], ["GET", "/health"], ["GET", "/_gate"], ["GET", "/admin"],
    ["GET", "/relay"], ["GET", "/v1/register"], ["GET", "/v1/resolve/123456789"], ["POST", "/v1/resolve-batch"],
    ["POST", `/h/${token}`], ["GET", `/h/${"A".repeat(22)}`], ["GET", `/h/${token}/../../x`], ["POST", "/"], ["GET", "//ping"],
  ]) assert.equal(await gate(method, uri, headers), 403, `${method} ${uri}`);
  await post("page", { on: true, title: "", text: "" });
  assert.deepEqual([await gate("GET", "/"), await gate("GET", "/page/logo.png"), await gate("GET", "/health")], [204, 204, 403]);
  assert.equal((await fetch(`${open}/_gate`)).status, 404, "only for a proxy");
});

test("address inside a program", () => {
  assert.equal(programAddress("remote.example.net", "10.0.0.1"), "https://remote.example.net");
  assert.equal(programAddress("", "192.168.7.2:8097"), "http://192.168.7.2:8097");
  for (const host of ["remote.example.net", "203.0.113.5:80", "192.168.7.2:80/x", "192.168.7.999", "[::1]:80", "", undefined]) {
    assert.equal(programAddress("", host), null, host);
  }
  assert.equal(serverBlock(`https://${"a".repeat(253)}`, "0".repeat(64)).length, 512);
});

test("addresses", () => {
  assert.equal(cleanAddress(" https://Remote.Example.com/ "), "remote.example.com");
  for (const bad of ["localhost", "192.168.1.1", "a.b/c", "http://a.example", "a.example:8080", "-a.example", ""]) {
    assert.equal(cleanAddress(bad), null, bad);
  }
});

/** A server of its own, so that the limits of the other tests do not count. */
async function during(options, work) {
  const place = mkdtempSync(join(tmpdir(), "selfremote-own-"));
  const before = [app, home, cookie, open];
  const db = openDatabase(join(place, "test.db"));
  cookie = undefined;
  app = await createApp({ db, folder: place, trusted: networks, networks, readRevoked: () => "", ...options });
  await new Promise((done) => app.web.listen(0, "127.0.0.1", done));
  home = app.web.address().port;
  try {
    await work({ db, place });
  } finally {
    await app.close().catch(() => {}); // its public port was never opened
    db.close();
    [app, home, cookie, open] = before;
    rmSync(place, { recursive: true, force: true });
  }
}

test("the password alone opens the key, and the server never sees either", () => during({}, async ({ db, place }) => {
  const own = newKey();
  const sent = await setupBody(own);
  takeCookie(await post("setup", sent));
  const { proof, rootKey } = await openVault(PASSWORD);
  assert.deepEqual([rootKey.seed, rootKey.publicHex], [own.seed, own.hex]);
  assert.equal((await post("vault", { proof: "0".repeat(64) })).status, 400, "a login alone is not enough");

  const next = await seal("ein ganz anderes Passwort", rootKey);
  const change = await post("password", { old: proof, ...next });
  assert.equal(change.status, 200);
  assert.equal((await web("/api/state")).status, 401, "a new password ends all logins");
  takeCookie(change);
  assert.equal((await openVault("ein ganz anderes Passwort")).rootKey.seed, own.seed);
  const right = await proofNow("ein ganz anderes Passwort");
  for (let i = 0; i < 7; i++) assert.equal((await post("login", { proof: right })).status, 200, "right ones are not counted");
  assert.equal((await post("login", { proof })).status, 400, "the old password is gone");

  db.exec("PRAGMA wal_checkpoint(TRUNCATE)");
  const stored = [readFileSync(join(place, "test.db"), "latin1"), JSON.stringify(sent)];
  for (const secret of [own.seed, Buffer.from(own.seed, "hex").toString("latin1"), PASSWORD, proof]) {
    assert.ok(!stored[0].includes(secret), "nothing secret is stored");
  }
  assert.ok(!stored[1].includes(own.seed) && !stored[1].includes(PASSWORD), "nothing secret is sent");
}));

test("a key from outside asks for its file, a forgotten password too", () => during({ given: root.hex }, async ({ db }) => {
  assert.equal((await hello()).root, root.hex);
  assert.equal((await post("setup", await setupBody(newKey()))).status, 400);
  takeCookie(await post("setup", await setupBody(root)));
  assert.equal((await state()).backup, true, "the owner has the file already");
  takeCookie(await post("setup", await setupBody(root, "nach dem Vergessen neu")));
  assert.equal((await openVault("nach dem Vergessen neu")).rootKey.seed, root.seed);
  await assert.rejects(
    createApp({ given: newKey().hex, db, folder, trusted: networks, networks, readRevoked: () => "" }), /not the key/);
}));

test("guessing the password is slowed down", () => during({}, async () => {
  const body = await setupBody(newKey());
  takeCookie(await post("setup", body));
  const answers = [];
  for (let i = 0; i < 6; i++) answers.push((await post("login", { proof: "1".repeat(64) })).status);
  assert.deepEqual(answers, [400, 400, 400, 400, 400, 429]);
  assert.equal((await post("login", { proof: body.proof })).status, 429);
  await post("logout");
  assert.equal((await web("/api/state")).status, 401);
}));

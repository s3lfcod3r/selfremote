// The page for people who are being helped: for everybody at "/", which can be
// switched off, and behind links for one download. It is the only page on the
// public port and works without scripts. Programs come from the
// folder "programs" of the data folder.
import { createReadStream } from "node:fs";
import { join } from "node:path";
import { Readable } from "node:stream";
import { pipeline } from "node:stream/promises";
import { loadFile, sendFile } from "./files.js";
import { TOKEN } from "./links.js";
import { LANGUAGES, pickLanguage, TEXTS } from "./page-texts.js";
import { changes, programAddress, programInfo, serverBlock } from "./server-block.js";

const PROGRAMS = {
  windows: { file: "SelfRemote-Hilfe.exe", type: "application/octet-stream", name: "Windows" },
  mac: { file: "SelfRemote-Hilfe-Mac.zip", type: "application/zip", name: "Mac" },
  linux: { file: "SelfRemote-Hilfe-Linux.AppImage", type: "application/octet-stream", name: "Linux" },
  android: { file: "SelfRemote-Hilfe.apk", type: "application/vnd.android.package-archive", name: "Android" },
  // Only offered in the web interface.
  admin: { file: "SelfRemote-Admin.exe", type: "application/octet-stream", isPrivate: true },
  "admin-mac": { file: "SelfRemote-Admin-Mac.zip", type: "application/zip", isPrivate: true },
  "admin-linux": { file: "SelfRemote-Admin-Linux.AppImage", type: "application/octet-stream", isPrivate: true },
};
const LINK = new RegExp(`^(/h/(${TOKEN}))(/.+)?$`);
const MAX_DOWNLOADS = 20;
const MAX_DOWNLOAD_MS = 30 * 60_000;
const HEADERS = {
  "content-security-policy":
    "default-src 'none'; style-src 'self'; img-src 'self'; font-src 'self'; form-action 'none'; base-uri 'none'; frame-ancestors 'none'",
  "x-content-type-options": "nosniff",
  "x-frame-options": "DENY",
  "referrer-policy": "no-referrer",
  "cross-origin-opener-policy": "same-origin",
};
const ASSETS = ["page.css", "base.css", "logo.png", "favicon.png",
  "fonts/Orbitron.ttf", "fonts/Exo2.ttf", "fonts/IBMPlexMono-Medium.ttf"];

/** The file with this server in it. Never more than announced, even if the file is replaced meanwhile. */
async function* contents(path, size, written) {
  const parts = [];
  let from = 0;
  for (const [at, bytes] of written) {
    parts.push([from, at], bytes);
    from = at + bytes.length;
  }
  parts.push([from, size]);
  for (const part of parts) {
    if (Buffer.isBuffer(part)) {
      yield part;
      continue;
    }
    const [start, end] = part;
    if (start >= end) continue;
    let read = 0;
    for await (const chunk of createReadStream(path, { start, end: end - 1 })) {
      read += chunk.length;
      yield chunk;
    }
    if (read !== end - start) throw new Error("the file changed");
  }
}

/** SelfRemote-Hilfe-1.3.2.exe, so that everybody sees which version was downloaded. */
const fileName = (name, version) => PROGRAMS[name].file.replace(/(?=\.\w+$)/, version ? `-${version}` : "");

/** What the visitor sits at, null when there can be no program for it. An iPad says that it is a Mac. */
export function systemOf(agent = "") {
  if (/Android/i.test(agent)) return "android";
  if (/iPhone|iPad|iPod|CrOS/.test(agent)) return null;
  if (/Macintosh/.test(agent)) return "mac";
  return /Linux|X11/.test(agent) ? "linux" : "windows";
}

const escape = (text) =>
  String(text).replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);

/** `base` is "" for the open page or the path of a link, `state` see links.js. */
function render({ page, programs, language, system, base = "", state = "open" }) {
  const t = TEXTS[language];
  const isOver = state !== "open";
  const own = isOver ? { title: t[state][0], text: t[state][1] } : language === "de" ? page : {};
  const files = `${base}/page`;
  const target = (name) => `${base}/${base ? "" : "download/"}${name}`;
  const offered = Object.keys(PROGRAMS).filter((name) => !PROGRAMS[name].isPrivate && programs[name] && !programs[name].needsAddress);
  const first = offered.find((name) => name === system);
  const others = offered.filter((name) => name !== first);
  const download = first
    ? `<a class="btn pri" href="${target(first)}">${t[first]}</a><p class="small">${t[`${first}Note`]}${base ? ` ${t.once}` : ""}</p><p class="small file">${fileName(first, programs[first].version)}</p>`
    : `<p class="none">${offered.length ? t.notHere : t.none}</p>`;
  const steps = first === "android" ? [t.androidStep, ...t.steps.slice(1)] : t.steps;
  const [question, answer] = t[`${first}Warning`] ?? [];
  const link = ([code, name]) =>
    `<a href="?lang=${code}" lang="${code}" hreflang="${code}"${code === language ? ' aria-current="true"' : ""}>${name}</a>`;
  return `<!doctype html>
<html lang="${language}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>${escape(own.title || t.title)} | SelfRemote</title><meta name="robots" content="noindex">
<link rel="icon" href="${files}/favicon.png"><link rel="stylesheet" href="${files}/base.css"><link rel="stylesheet" href="${files}/page.css"></head>
<body><header><img src="${files}/logo.png" alt="" width="28" height="28"><span class="wm">Self<b>Remote</b></span>
<details class="lang"><summary aria-label="${t.language}: ${LANGUAGES[language]}">${LANGUAGES[language]}</summary><nav aria-label="${t.language}">${Object.entries(LANGUAGES).map(link).join("")}</nav></details></header>
<main><div><h1>${escape(own.title || t.title)}</h1><p class="lead">${escape(own.text || t.text)}</p>${isOver ? "" : `${download}
${others.length ? `<p class="small others"><span>${t.other}</span><br>${others.map((name) => `<a href="${target(name)}">${PROGRAMS[name].name}</a>`).join("")}</p>` : ""}
${question ? `<details><summary>${question}</summary>${answer}</details>` : ""}`}</div>
${isOver ? "" : `<ol>${steps.map(([head, text]) => `<li><div><b>${head}</b><p>${text}</p></div></li>`).join("")}</ol>`}</main>
<footer>${t.care}${page.imprint && !base ? ` <a href="${escape(page.imprint)}" rel="noopener">${t.imprint}</a>` : ""}</footer></body></html>`;
}

export function createDownloadPage({ store, root, links, folder, web }) {
  const files = new Map(ASSETS.map((name) => [`/${name}`, loadFile(join(web, name))]));
  let running = 0;

  /** `needsAddress`: the program is there, but this server cannot enter itself yet. */
  function programFor(name, host) {
    const info = programInfo(join(folder, PROGRAMS[name].file));
    if (!info || info.at === null) return info && { size: info.size, version: info.version };
    const address = root.isSet() ? programAddress(store.setting("address", ""), host) : null;
    return { ...info, address, needsAddress: !address };
  }
  /** `host` is the address the public port was called with. */
  const programs = (host) => ({
    ...Object.fromEntries(Object.keys(PROGRAMS).map((name) => [name, programFor(name, host)])),
    names: Object.fromEntries(Object.entries(PROGRAMS).map(([name, { file }]) => [name, file])),
  });
  const page = () => ({ on: false, title: "", text: "", imprint: "", ...store.setting("page", {}) });

  /** `onEnd` hears whether the whole file was sent, `signal` stops it early. */
  function download(name, message, reply, { isOwner = false, onEnd = () => {}, signal } = {}) {
    const isOffered = Object.hasOwn(PROGRAMS, name) && (isOwner || !PROGRAMS[name].isPrivate);
    // The web interface has a port of its own that programs cannot use.
    const info = isOffered ? programFor(name, isOwner ? "" : message.headers.host) : null;
    if (!info || info.needsAddress) return false;
    if (running >= MAX_DOWNLOADS) {
      reply.writeHead(503, { ...HEADERS, "retry-after": "60" }).end();
      return true;
    }
    const { file, type } = PROGRAMS[name];
    reply.writeHead(200, {
      ...HEADERS, "content-type": type, "content-length": info.size, "cache-control": "no-store",
      "content-disposition": `attachment; filename="${fileName(name, info.version)}"`,
    });
    if (message.method === "HEAD") return reply.end(), true;
    running += 1;
    const tooLong = setTimeout(() => reply.destroy(), MAX_DOWNLOAD_MS);
    reply.on("close", () => {
      onEnd(reply.writableFinished);
      running -= 1;
      clearTimeout(tooLong);
    });
    const block = info.address ? serverBlock(info.address, root.key()) : null;
    const source = Readable.from(contents(join(folder, file), info.size, block ? changes(info, block) : []), { objectMode: false });
    pipeline(source, reply, { signal }).catch(() => {}); // the caller went away, `close` tells the rest
    return true;
  }

  function sendPage(message, reply, query, more) {
    const body = Buffer.from(render({
      page: page(), programs: programs(message.headers.host), language: pickLanguage(new URLSearchParams(query).get("lang"), message.headers["accept-language"]),
      system: systemOf(message.headers["user-agent"]), ...more,
    }));
    reply.writeHead(200, {
      ...HEADERS, "content-type": "text/html; charset=utf-8", "content-length": body.length, "cache-control": "no-store",
    });
    reply.end(message.method === "HEAD" ? undefined : body);
    return true;
  }
  function sendAsset(message, reply, name) {
    const file = files.get(name);
    if (file) sendFile(message, reply, file, HEADERS);
    return Boolean(file);
  }

  /** Looking at the page changes nothing: messengers open every link for a preview. */
  function answerLink([, base, token, rest = ""], message, reply, query) {
    const state = links.state(token);
    if (!state) return false;
    if (rest === "") return sendPage(message, reply, query, { base, state });
    if (rest.startsWith("/page/")) return sendAsset(message, reply, rest.slice(5));
    const name = rest.slice(1);
    const isOffered = Object.hasOwn(PROGRAMS, name) && !PROGRAMS[name].isPrivate;
    if (!isOffered) return false;
    if (message.method === "HEAD") return state === "open" && download(name, message, reply);
    const stop = new AbortController();
    const onEnd = links.begin(token, () => stop.abort());
    if (!onEnd) return sendPage(message, reply, query, { base, state: state === "open" ? "used" : state });
    if (download(name, message, reply, { onEnd, signal: stop.signal }) && !reply.writableEnded) return true;
    onEnd(false); // no file, or too many downloads right now
    return reply.writableEnded;
  }

  return {
    page, programs, download,
    /** True when the request was for this page and is being answered. */
    answer(message, reply) {
      if (!["GET", "HEAD"].includes(message.method)) return false;
      const [path, query = ""] = message.url.split("?");
      const link = LINK.exec(path);
      if (link) return answerLink(link, message, reply, query);
      if (path !== "/" && !path.startsWith("/page/") && !path.startsWith("/download/")) return false;
      if (!page().on) return false;
      if (path.startsWith("/download/")) return download(path.slice(10), message, reply);
      return path === "/" ? sendPage(message, reply, query) : sendAsset(message, reply, path.slice(5));
    },
  };
}

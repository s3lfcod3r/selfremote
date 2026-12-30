// Tells a reverse proxy whether a request is meant for this server (forward
// auth, GET /_gate). The proxy can send everything else away, for example to a
// honeypot, so that the address looks as if there was no SelfRemote behind it.
//
// This only sorts. Whoever is let through still has to pass every check of the
// service, so the server is just as safe without it.
import { TOKEN } from "./links.js";
import { isIPv6 } from "node:net";

const LINK = new RegExp(`^/h/(${TOKEN})(/[\\w./-]*)?$`);
/** What the programs fetch while they look for the best way. */
const PROBES = /^\/(ping|probe|generate_204)$/;
const LOOKUP = /^\/v1\/resolve(-endpoint)?\/[^/]+$/;

const plain = (address) => String(address ?? "").replace(/^::ffff:(?=\d+\.)/i, "");

export function createGate({ links, isPageOn, trusted }) {
  function isMeant(method, path, headers) {
    const isRead = method === "GET" || method === "HEAD";
    const hasCertificate = String(headers["x-selfremote-cert"] ?? "").startsWith("v1.");
    if (path === "/relay") return method === "GET" && /\biroh-relay-v\d/.test(headers["sec-websocket-protocol"] ?? "");
    if (path === "/v1/register") return method === "POST";
    if (path === "/v1/resolve-batch") return method === "POST" && hasCertificate;
    if (LOOKUP.test(path)) return method === "GET" && hasCertificate;
    if (!isRead) return false;
    if (PROBES.test(path)) return true;
    const token = LINK.exec(path)?.[1];
    if (token) return links.state(token) !== null;
    return isPageOn() && (path === "/" || /^\/(page|download)\/[\w./-]+$/.test(path));
  }

  return {
    answer(message, reply) {
      if (message.method !== "GET" || message.url !== "/_gate") return false;
      const peer = plain(message.socket.remoteAddress);
      const uri = message.headers["x-forwarded-uri"];
      if (!uri || !trusted.check(peer, isIPv6(peer) ? "ipv6" : "ipv4")) return false;
      const ok = !uri.includes("..") && isMeant(message.headers["x-forwarded-method"] ?? "GET", uri.split("?")[0], message.headers);
      reply.writeHead(ok ? 204 : 403, { "cache-control": "no-store" }).end();
      return true;
    },
  };
}

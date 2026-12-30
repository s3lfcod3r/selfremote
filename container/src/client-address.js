// Address of the caller behind a reverse proxy. Only used for the limits, never
// stored or logged.
import { BlockList, isIP, isIPv6 } from "node:net";

/** Networks a reverse proxy usually sits in: this machine, home and Docker. */
export const PRIVATE_NETWORKS =
  "127.0.0.0/8,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16,::1/128,fc00::/7,fe80::/10";

const family = (address) => (isIPv6(address) ? "ipv6" : "ipv4");
const plain = (address) => String(address ?? "").trim().replace(/^::ffff:(?=\d+\.)/i, "");

export function parseNetworks(list) {
  const networks = new BlockList();
  for (const entry of list.split(",").map((e) => e.trim()).filter(Boolean)) {
    const [address, prefix] = entry.split("/");
    const longest = isIPv6(address) ? 128 : 32;
    const length = prefix === undefined ? longest : Number(prefix);
    if (!isIP(address) || !Number.isInteger(length) || length < 0 || length > longest) {
      throw new Error(`"${entry}" is not a network`);
    }
    networks.addSubnet(address, length, family(address));
  }
  return networks;
}

/**
 * Walks from the direct peer towards the caller and stops at the first address
 * that is not a trusted proxy. Whatever a caller writes in front is ignored.
 */
export function clientAddress(peer, forwardedFor, trusted) {
  let address = plain(peer);
  const hops = String(forwardedFor ?? "").split(",").map(plain).reverse();
  for (const hop of hops) {
    if (!isIP(address) || !trusted.check(address, family(address)) || !isIP(hop)) break;
    address = hop;
  }
  return address;
}

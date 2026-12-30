/** Limits count per connection. An IPv6 connection owns a whole /64 network. */
export function limitKey(address) {
  if (!address?.includes(":")) return address || "unknown";
  const [head, tail] = address.split("::");
  const left = head.split(":").filter(Boolean);
  const right = tail?.split(":").filter(Boolean) ?? [];
  const zeros = Array(Math.max(0, 8 - left.length - right.length)).fill("0");
  const full = tail === undefined ? left : [...left, ...zeros, ...right];
  return full.slice(0, 4).map((part) => parseInt(part, 16).toString(16)).join(":");
}

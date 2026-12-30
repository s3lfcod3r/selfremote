/** Same interface as the rate limits of Cloudflare: `limit` calls per period and key. */
export function createLimiter({ limit, periodMs }, clock = Date.now) {
  let counts = new Map();
  let startedAt = clock();
  return {
    async limit({ key }) {
      const now = clock();
      if (now - startedAt >= periodMs) {
        counts = new Map();
        startedAt = now;
      }
      const count = (counts.get(key) ?? 0) + 1;
      counts.set(key, count);
      return { success: count <= limit };
    },
    /** Takes one call back that should not have counted. */
    giveBack(key) {
      if (counts.get(key) > 0) counts.set(key, counts.get(key) - 1);
    },
  };
}

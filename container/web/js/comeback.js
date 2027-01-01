// After a restart the other computer comes back with a number of its own. This
// calls that number again and again until somebody answers.
const LONGEST_MS = 15 * 60_000;
const PAUSE_MS = 5000;
const PAUSE_MORE_MS = 3000;
export const AGAIN = "again";
export const GONE = "gone";

const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

/** `dial` tries once and returns AGAIN when nobody was there. Ends with its other result, with GONE, or with "" when it is not wanted any more. */
export async function callAgain({ dial, isWanted, pause = sleep, now = Date.now }) {
  const until = now() + LONGEST_MS;
  while (now() < until) {
    await pause(PAUSE_MS + Math.random() * PAUSE_MORE_MS);
    if (!isWanted()) return "";
    const result = await dial();
    if (!isWanted()) return "";
    if (result !== AGAIN) return result;
  }
  return GONE;
}

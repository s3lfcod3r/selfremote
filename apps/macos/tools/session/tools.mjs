// Small helpers and the list of results of the session test.
import { appendFileSync } from "node:fs";

export const pause = (ms) => new Promise((done) => setTimeout(done, ms));

/** Waits until `look` gives something true and returns it. */
export async function until(name, look, ms = 15_000) {
  for (const end = Date.now() + ms; ;) {
    const found = await look();
    if (found) return found;
    if (Date.now() > end) throw new Error(`waited in vain for: ${name}`);
    await pause(150);
  }
}
/** The same, but the caller decides what a missing answer means. */
export const maybe = (look, ms) => until("", look, ms).catch(() => null);

const lines = [];
let failures = 0;
function note(kind, name, detail) {
  const text = `${kind.padEnd(10)} ${name}${detail ? ` (${detail})` : ""}`;
  lines.push(text);
  console.log(text);
}
export function check(name, isGood, detail = "") {
  if (!isGood) failures += 1;
  note(isGood ? "ok" : "FAILED", name, detail);
  return Boolean(isGood);
}
export const info = (name, detail) => note("measured", name, detail);
export function notTested(name, why) {
  note("NOT TESTED", name, why);
  console.log(`::warning::NOT TESTED: ${name} (${why})`);
}
export function finish() {
  const summary = process.env.GITHUB_STEP_SUMMARY;
  if (summary) appendFileSync(summary, `### Session on this Mac\n\n\`\`\`\n${lines.join("\n")}\n\`\`\`\n`);
  console.log(failures ? `\n${failures} FAILED` : "\nnothing failed");
  return failures ? 1 : 0;
}

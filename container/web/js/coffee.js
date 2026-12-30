// Asks for a coffee after one hour of use, only after a session and at most once
// a month. The time is counted in this browser and sent nowhere.
const HOUR_S = 60 * 60;
const AGAIN_MS = 30 * 24 * 60 * 60_000;
const read = () => {
  try {
    return { seconds: 0, next: 0, never: false, ...JSON.parse(localStorage.getItem("coffee")) };
  } catch {
    return { seconds: 0, next: 0, never: false };
  }
};
const write = (value) => localStorage.setItem("coffee", JSON.stringify(value));

/** Adds the length of a session, true when it is time to ask. */
export function isCoffeeTime(seconds) {
  const now = read();
  write({ ...now, seconds: now.seconds + seconds });
  return !now.never && now.seconds + seconds >= HOUR_S && Date.now() >= now.next;
}
export const answerCoffee = (answer) =>
  write({ ...read(), never: answer === "never", next: Date.now() + AGAIN_MS });

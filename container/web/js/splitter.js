// The bar between picture and terminal. Its place is remembered.
const STEP = 4;
const [MIN, MAX] = [20, 75];

export function splitter(bar, frame) {
  let share = Number(localStorage.getItem("terminal")) || 40;
  const set = (percent) => {
    share = Math.min(MAX, Math.max(MIN, percent));
    frame.style.setProperty("--term", `${share}%`);
    bar.setAttribute("aria-valuenow", String(Math.round(share)));
  };
  const save = () => localStorage.setItem("terminal", String(Math.round(share)));
  bar.addEventListener("pointerdown", (e) => {
    bar.setPointerCapture(e.pointerId);
    e.preventDefault();
  });
  bar.addEventListener("pointermove", (e) => {
    if (!bar.hasPointerCapture(e.pointerId)) return;
    const { right, width } = frame.getBoundingClientRect();
    set(((right - e.clientX) / width) * 100);
  });
  bar.addEventListener("pointerup", save);
  bar.addEventListener("keydown", (e) => {
    const step = { ArrowLeft: STEP, ArrowRight: -STEP }[e.key];
    if (!step) return;
    e.preventDefault();
    set(share + step);
    save();
  });
  set(share);
}

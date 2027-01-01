// What this browser remembers about the comfort of a session, and the lock
// that keeps its screen on.
import { t } from "./i18n.js";
const PRESETS = {
  auto: { name: t("Automatisch"), mode: 0, edge: 0, fps: 0, kbps: 0 },
  sharp: { name: t("Scharf"), mode: 1, edge: 2560, fps: 60, kbps: 8500 },
  balanced: { name: t("Ausgewogen"), mode: 2, edge: 1920, fps: 45, kbps: 3400 },
  saving: { name: t("Sparsam"), mode: 3, edge: 1280, fps: 30, kbps: 1500 },
};
export const QUALITIES = Object.entries(PRESETS).map(([id, { name }]) => ({ id, name }));

export function readQuality() {
  const id = localStorage.getItem("quality");
  return Object.hasOwn(PRESETS, id ?? "") ? id : "auto";
}
export const saveQuality = (id) => localStorage.setItem("quality", id);
export const opensKeyboard = () => localStorage.getItem("keyboard") !== "manual";
export const saveOpensKeyboard = (isOn) => localStorage.setItem("keyboard", isOn ? "auto" : "manual");
export const isTouchpad = () => localStorage.getItem("touchpad") === "on";
export const saveTouchpad = (isOn) => localStorage.setItem("touchpad", isOn ? "on" : "off");

/** The message that asks the other computer for a quality. */
export function qualityMessage(id, hasHevc) {
  const { mode, edge, fps, kbps } = PRESETS[id];
  return {
    type: "stream_quality", quality_mode: mode, max_long_edge: edge, max_fps: fps, max_bitrate_kbps: kbps,
    prefer_hevc: hasHevc, hevc_unsupported: !hasHevc,
  };
}

/** Keeps the screen on until `signal` ends it. The browser drops the lock whenever the page is hidden. */
export function keepScreenOn(signal) {
  let lock = null;
  const ask = async () => {
    if (document.visibilityState !== "visible") return;
    try {
      lock = await navigator.wakeLock.request("screen");
      if (signal.aborted) await lock.release();
    } catch {
      // Old browser or battery saver: the screen follows the device as before.
    }
  };
  document.addEventListener("visibilitychange", ask, { signal });
  signal.addEventListener("abort", () => lock?.release().catch(() => {}), { once: true });
  return ask();
}

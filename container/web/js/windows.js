// Single windows of the other computer: the list to choose from, and the menus
// that open next to the chosen window. Those arrive as pictures of their own.
import { t } from "./i18n.js";
import { html, icon } from "./markup.js";
import { WindowVideoDecoder } from "./media.js";

export const FULL_DESKTOP = "__openuu_full_desktop__";
export const DESKTOP_WINDOW = 0x7fffff00;
export const DESKTOP = { app: FULL_DESKTOP, id: DESKTOP_WINDOW, name: t("Ganzer Bildschirm") };
const MENU_KIND = 2;
const MAX_MENUS = 8;
const PNG = /^[A-Za-z0-9+/=]+$/;

/** Every window that can be shown, the last used program first. */
export function windowChoices(apps) {
  return [...apps]
    .filter((app) => app.bundle_id !== FULL_DESKTOP && !app.is_installed_only)
    .sort((a, b) => a.mru_rank - b.mru_rank)
    .flatMap((app) => app.windows.map((w) => ({
      app: app.bundle_id, id: w.window_id, name: w.title || app.name, program: app.name, png: app.icon_png_b64,
    })));
}

/** Where the picture is inside its element, which keeps the shape of the picture. */
export function pictureBox(box, width, height) {
  const scale = Math.min(box.width / width, box.height / height);
  return {
    left: box.left + (box.width - width * scale) / 2, top: box.top + (box.height - height * scale) / 2,
    width: width * scale, height: height * scale,
  };
}

/** The menus of a window and of its menus, with their place inside the window. */
export function menusOf(windows, id) {
  const places = new Map([[id, { x: 0, y: 0 }]]);
  const found = [];
  const open = windows.filter((w) => w.kind === MENU_KIND);
  for (let isNew = true; isNew && found.length < MAX_MENUS;) {
    isNew = false;
    for (const w of open) {
      const from = places.get(w.parent_window_id);
      if (!from || places.has(w.window_id) || found.length >= MAX_MENUS || !(w.width > 0 && w.height > 0)) continue;
      const place = { id: w.window_id, x: from.x + w.rel_x, y: from.y + w.rel_y, width: w.width, height: w.height };
      places.set(place.id, place);
      found.push(place);
      isNew = true;
    }
  }
  return found;
}

export class RemoteWindows {
  target = DESKTOP;
  #o;
  #apps = [];
  #menus = new Map(); // window id -> { place, canvas, decoder }

  /** `size` tells how large the shown window is over there. */
  constructor(options) {
    this.#o = options;
    options.menu.addEventListener("click", (e) => this.#onChoice(e), { signal: options.signal });
    window.addEventListener("resize", () => this.place(), { signal: options.signal });
    this.#draw();
  }
  open() {
    this.#o.send({ type: "list_apps_req", include_installed: false });
  }
  receive(event) {
    if (event.type === "list_apps_resp") {
      this.#apps = event.apps;
      this.#draw();
    }
    if (event.type === "window_topology") this.#onWindows(event.windows);
  }
  start() {
    const { app, id } = this.target;
    this.#o.start(app, id);
  }

  #draw() {
    const choices = windowChoices(this.#apps);
    const row = ({ app, id, name, program, png }) => html`<button role="radio" aria-checked="${String(id === this.target.id)}" data-w="${id}" data-app="${app}"><span class="row">${
      PNG.test(png ?? "") ? html`<img src="data:image/png;base64,${png}" alt="" width="20" height="20">` : icon(id === DESKTOP_WINDOW ? "pc" : "win")}<span class="lang">${name}${
      program && program !== name && html`<small class="dim"><br>${program}</small>`}</span></span><b aria-hidden="true"></b></button>`;
    this.#o.menu.innerHTML = String(html`<div role="radiogroup" aria-label="Was wird gezeigt">${[DESKTOP, ...choices].map(row)}</div>${
      !choices.length && html`<p class="dim hinweis">Einzelne Fenster siehst du nur, wenn die andere Person das Steuern erlaubt hat.</p>`}`);
  }
  #onChoice({ target }) {
    const button = target.closest("[data-w]");
    if (!button) return;
    const id = Number(button.dataset.w);
    this.#o.menu.hidden = true;
    this.show(id === DESKTOP_WINDOW ? DESKTOP : windowChoices(this.#apps).find((w) => w.id === id && w.app === button.dataset.app));
  }
  show(next) {
    if (!next || next.id === this.target.id) return;
    this.#o.send({ type: "stop_session", window_id: this.target.id });
    this.closeMenus();
    this.target = next;
    this.#draw();
    this.start();
  }

  #onWindows(windows) {
    if (this.target.id === DESKTOP_WINDOW) return;
    if (this.isShown && !windows.some((w) => w.window_id === this.target.id)) {
      this.#o.toast("Das Fenster wurde geschlossen");
      return this.show(DESKTOP);
    }
    const places = menusOf(windows, this.target.id);
    for (const id of this.#menus.keys()) if (!places.some((place) => place.id === id)) this.#closeMenu(id);
    for (const place of places) {
      const menu = this.#menus.get(place.id);
      if (menu) menu.place = place;
      else this.#menus.set(place.id, this.#newMenu(place));
    }
    this.place();
  }
  #newMenu(place) {
    const canvas = this.#o.view.ownerDocument.createElement("canvas");
    canvas.className = "aufklapp";
    this.#o.view.append(canvas);
    const paint = canvas.getContext("2d");
    const show = (_, frame) => {
      if (canvas.width !== frame.displayWidth || canvas.height !== frame.displayHeight) {
        [canvas.width, canvas.height] = [frame.displayWidth, frame.displayHeight];
      }
      paint.drawImage(frame, 0, 0);
      frame.close();
    };
    const again = () => this.#o.send({ type: "request_keyframe", window_id: place.id });
    return { place, canvas, decoder: new WindowVideoDecoder(place.id, show, again, () => {}) };
  }
  /** True when the picture belonged to a menu or to a window that is not shown. */
  decode(codec, flags, id, ...rest) {
    if (id === this.target.id) return void (this.isShown = true);
    this.#menus.get(id)?.decoder.decodePacket(codec, flags, ...rest);
    return true;
  }

  #scale() {
    const { canvas, size } = this.#o;
    const [width] = size();
    if (!canvas.width || !width) return null;
    const box = pictureBox(canvas.getBoundingClientRect(), canvas.width, canvas.height);
    return { ...box, scale: box.width / width };
  }
  place() {
    if (!this.#menus.size) return;
    const picture = this.#scale();
    if (!picture) return;
    const view = this.#o.view.getBoundingClientRect();
    for (const { place, canvas } of this.#menus.values()) {
      canvas.style.left = `${picture.left - view.left + place.x * picture.scale}px`;
      canvas.style.top = `${picture.top - view.top + place.y * picture.scale}px`;
      canvas.style.width = `${place.width * picture.scale}px`;
      canvas.style.height = `${place.height * picture.scale}px`;
    }
  }
  /** The menu under a point of this screen, and the point inside it. */
  menuAt({ clientX, clientY }) {
    const picture = this.#menus.size ? this.#scale() : null;
    if (!picture) return null;
    const x = (clientX - picture.left) / picture.scale;
    const y = (clientY - picture.top) / picture.scale;
    for (const { place } of [...this.#menus.values()].reverse()) {
      if (x >= place.x && y >= place.y && x < place.x + place.width && y < place.y + place.height) {
        return { window_id: place.id, x: x - place.x, y: y - place.y };
      }
    }
    return null;
  }
  #closeMenu(id) {
    const { canvas, decoder } = this.#menus.get(id);
    decoder.close();
    canvas.remove();
    this.#menus.delete(id);
  }
  closeMenus() {
    this.isShown = false;
    [...this.#menus.keys()].forEach((id) => this.#closeMenu(id));
  }
}

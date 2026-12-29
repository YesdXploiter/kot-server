/* Page: find, create and change an element, only if it really changed. */

const drawn = {};
export const $ = id => document.getElementById(id);
export const put = (item, text) => { if (item.textContent !== text) item.textContent = text; };
export const opened = () => [...document.querySelectorAll("dialog[open]")].at(-1);
export function make(tag, kind = "", text = "") {
  const item = document.createElement(tag);
  item.className = kind;
  item.textContent = text;
  return item;
}
export function changed(name, value) {                             /* redraw only when there is something new */
  const now = JSON.stringify(value);
  if (drawn[name] === now) return false;
  drawn[name] = now;
  return true;
}
export const press = (item, on) => { if (item.getAttribute("aria-pressed") !== String(on)) item.setAttribute("aria-pressed", on); };
export const isPressed = item => item.getAttribute("aria-pressed") === "true";

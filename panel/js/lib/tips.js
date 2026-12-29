/* Icon names and full numbers: on hover, on keyboard focus, on a phone - by tap or long press. */
import {$, make, put} from "./dom.js";
import {icon} from "./icons.js";
import {putSum, putText} from "./sums.js";

const NAMED = "[data-tip], [title], [data-full]", TOUCH = {hold: 450, seen: 2500};
let named = null, keys = false, timer = 0;                         /* named - whose name is shown; its title sits in data-tip meanwhile, or the browser would show a second one */
export const caption = (item, text) => { if (item === named) item.dataset.tip = text; else if (item.title !== text) item.title = text; };
export const label = (item, text) => { if (text && item.getAttribute("aria-label") !== text) item.setAttribute("aria-label", text); };
function wordsOf(item) {
  const full = item.dataset.full || item.matches("[data-icon]") && item.querySelector("[data-full]")?.dataset.full;
  return [full, item.dataset.tip || item.title || item.closest("[data-icon]")?.dataset.name].filter(Boolean).join("\n");
}
export function explain(item, soon) {                              /* soon - disappears by itself: on a phone the mouse won't leave */
  clearTimeout(timer);
  if (soon && item) timer = setTimeout(explain, TOUCH.seen, null);
  if (item === named) return;
  if (named) {
    named.title = named.dataset.tip;
    delete named.dataset.tip;
  }
  const words = item && wordsOf(item);
  named = words ? item : null;
  $("tip").togglePopover(false);
  if (!named) return;
  item.dataset.tip = item.title;
  item.title = "";
  $("tip").textContent = words;
  $("tip").showPopover();
  const box = item.getBoundingClientRect(), {offsetWidth: width, offsetHeight: height} = $("tip"), under = box.bottom + 6, above = box.top - height - 6;
  $("tip").style.left = Math.max(6, Math.min(innerWidth - width - 6, box.left + (box.width - width) / 2)) + "px";
  $("tip").style.top = (soon ? above > 6 : under + height > innerHeight) ? above + "px" : under + "px";
}
export function retell() {                                         /* while the tooltip is read, the number could change and the thing itself disappear */
  if (!named) return;
  if (!named.isConnected || !named.getClientRects().length) explain(null);
  else put($("tip"), wordsOf(named));
}
export function call(item, name, kind = item.dataset.icon) {       /* gives an icon a name, and another picture if needed */
  if (item.dataset.name === name && item.dataset.icon === kind) return;
  item.querySelector(":scope > .icon")?.remove();
  item.prepend(icon(kind));
  item.dataset.icon = kind;
  item.dataset.name = name;
  caption(item, name);
  label(item.querySelector("input") || item, name);
}
export function tell(item, value) {                                /* a word or number next to an icon */
  const face = item.lastElementChild;
  if (typeof value === "number") putSum(face, value); else putText(face, value);
  label(item, `${item.dataset.name}: ${face.dataset.full || value}`);
}
export function fact(kind, name, value) {
  const item = make("span", "fact");
  item.append(make("span"));
  item.tabIndex = 0;
  item.setAttribute("role", "img");
  call(item, name, kind);
  tell(item, String(value));
  return item;
}
export function act(kind, name, run) {
  const item = make("button");
  item.type = "button";
  call(item, name, kind);
  item.onclick = run;
  return item;
}
for (const item of document.querySelectorAll("[data-icon]")) call(item, item.title);

const find = event => {                                            /* a number inside a named thing is the same thing: it has one tooltip */
  const item = event.target.closest?.(NAMED);
  return item?.matches(":not([title], [data-tip])") && item.closest("[data-icon]:is([title], [data-tip])") || item;
};
const byTouch = event => event.pointerType === "touch";
let holding = 0, held = false;                                     /* held - a long press showed the name, it must not count as a button press */
const letGo = () => clearTimeout(holding);
document.addEventListener("pointerover", event => byTouch(event) || explain(find(event)));
document.documentElement.addEventListener("pointerleave", event => byTouch(event) || explain(null));
document.addEventListener("focusin", event => keys && explain(find(event)));
document.addEventListener("focusout", () => explain(null));
document.addEventListener("scroll", event => { letGo(); if (named && event.target.contains(named)) explain(null); }, true);
document.addEventListener("input", () => explain(null), true);
document.addEventListener("pointerdown", event => {
  [keys, held] = [false, false];
  explain(null);
  const item = byTouch(event) && !event.target.closest("[data-id], .step") && find(event);
  if (item) holding = setTimeout(() => { held = true; explain(item, true); }, TOUCH.hold);
}, true);
for (const name of ["pointerup", "pointercancel"]) document.addEventListener(name, letGo, true);
document.addEventListener("contextmenu", event => held && event.preventDefault());
document.addEventListener("click", event => {
  if (held) { held = false; event.preventDefault(); event.stopImmediatePropagation(); return; }
  if (byTouch(event) && !event.target.closest("button, input, textarea, label, [data-id], .option")) explain(find(event), true);
}, true);
document.addEventListener("keydown", () => keys = true, true);

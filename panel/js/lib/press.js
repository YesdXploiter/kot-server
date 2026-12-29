/* Presses: a locked button says why instead of being silent; a double click and a second submit break nothing. */
import {caption, explain} from "./tips.js";
import {shake} from "./motion.js";

const boxOf = item => item.closest("[data-icon]") || item;
export const isLocked = item => item?.getAttribute("aria-disabled") === "true";
export function lock(item, reason) {                               /* a locked button stays reachable by keys and finger, to show the reason */
  const box = boxOf(item);
  if (reason) item.setAttribute("aria-disabled", true); else item.removeAttribute("aria-disabled");
  if (item.matches("input")) item.readOnly = !!reason;
  caption(box, [box.dataset.name, reason].filter(Boolean).join(". "));
}
function refuse(item) {
  shake(boxOf(item));
  explain(null);
  explain(boxOf(item), true);
}
let last = null, at = 0;                                           /* which button was just pressed */
function guard(event, item) {
  if (!item) return;
  const twice = event.detail > 1 && !item.closest("[data-quick]"), busy = item.getAttribute("aria-busy") === "true";
  if (!isLocked(item) && !twice && !busy) return [last, at] = [item, performance.now()];
  event.preventDefault();
  event.stopImmediatePropagation();
  if (isLocked(item)) refuse(item);
}
document.addEventListener("click", event => guard(event, event.target.closest?.("button")), true);
document.addEventListener("submit", event => guard(event, event.submitter), true);
export async function during(work) {                               /* while the server replies, the pressed button is busy */
  const item = performance.now() - at < 100 ? last : null;
  item?.setAttribute("aria-busy", true);
  try { return await work; } finally { item?.removeAttribute("aria-busy"); }
}

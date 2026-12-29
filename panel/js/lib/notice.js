/* Short message at the top of the page. An error is shown by the dialog itself if one is open. */
import {$, opened} from "./dom.js";
import {shake} from "./motion.js";
import {prose} from "./sums.js";
import {capital} from "./text.js";

let quietTimer;
export function say(text, wrong) {
  const box = $("said");
  box.replaceChildren(...prose(text.includes(": ") ? text : capital(text)));          /* before the colon is a name, and it is left as is */
  box.className = wrong ? "wrong" : "";
  box.togglePopover(false);                                        /* again, to get above the dialog too */
  box.showPopover();
  if (wrong) shake(box);
  clearTimeout(quietTimer);
  quietTimer = setTimeout(() => box.togglePopover(false), 2500 + text.length * 50);
}
$("said").onclick = () => $("said").togglePopover(false);
export function fail(text) {                                       /* the notice would stay under the dialog */
  const box = opened(), wrong = box?.querySelector("[data-wrong]");
  if (!wrong) return say(text, true);
  wrong.replaceChildren(...prose(text));
  wrong.hidden = false;
  shake(box);
}

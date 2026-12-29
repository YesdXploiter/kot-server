/* Dialogs over the page and the "sure?" question. */
import {$, put} from "./dom.js";
import {shake} from "./motion.js";

export function openBox(box) {
  forgive(box);
  box.was = written(box);
  if ($("said").matches(":popover-open")) $("said").hidePopover();                                      /* the old notice only gets in the way */
  if (!box.open) box.showModal();
  const {activeElement} = document;
  if (activeElement.matches(".step, [data-close]:not([autofocus])")) box.querySelector("input:not([type=search]), textarea, .main")?.focus();
}
const forgive = box => { const wrong = box.querySelector("[data-wrong]"); if (wrong) wrong.hidden = true; };           /* the error stays until fixing starts */
const written = box => [...box.querySelectorAll("input:not([type=radio], [type=checkbox], [type=file]), textarea")].map(item => item.value).join("\n");
for (const box of document.querySelectorAll("dialog")) {
  for (const item of box.querySelectorAll("[data-close]")) item.onclick = () => box.close();
  let outside = false;
  for (const name of ["input", "submit"]) box.addEventListener(name, () => forgive(box), true);
  box.addEventListener("pointerdown", event => outside = event.target === box && beyond(box, event));
  box.addEventListener("click", event => {                         /* a click outside the dialog closes it but keeps what was typed */
    if (outside && event.target === box && beyond(box, event)) if (written(box) === box.was) box.close(); else shake(box);
  });
}
function beyond(box, {clientX: x, clientY: y}) {
  const {left, right, top, bottom} = box.getBoundingClientRect();
  return x < left || x > right || y < top || y > bottom;
}
export const closing = async (box, answer) => { if (!(await answer).error) $(box).close(); };
const NAMES = 12;
export const crowd = names => names.slice(0, NAMES).join(", ") + (names.length > NAMES ? ` and more: ${names.length - NAMES}` : "");
let sworn = null;                                                  /* what to do after consent */
export function sure(title, text, yes, run, names = []) {
  put($("sureTitle"), title);
  put($("sureText"), text);
  put($("sureNames"), crowd(names));
  put($("sureYes"), yes);
  $("sureText").hidden = !text;
  $("sureNames").hidden = !names.length;
  sworn = run;
  openBox($("sureBox"));
}
$("sure").onsubmit = () => closing("sureBox", Promise.resolve(sworn()).then(answer => answer || {}));

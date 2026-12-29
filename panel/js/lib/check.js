/* Field checks: we say it ourselves, not the browser bubble; an out-of-range number becomes the nearest allowed one. */
import {number} from "./text.js";
import {fail} from "./notice.js";
import {shake} from "./motion.js";

const boxOf = item => item.closest(".field, .amount") || item;
function wrong({validity, min, max, minLength}) {
  if (validity.valueMissing) return "required";
  if (validity.rangeOverflow) return `at most ${number(+max)}`;
  if (validity.rangeUnderflow) return `at least ${number(+min)}`;
  if (validity.stepMismatch) return "whole number needed";
  if (validity.tooShort) return `at least ${minLength} characters`;
  return validity.typeMismatch ? "link needed, like https://…" : "number needed";
}
let told = false;                                                  /* there can be many bad fields, we name the first */
document.addEventListener("invalid", event => {
  event.preventDefault();
  if (told) return;
  told = true;
  setTimeout(() => told = false);
  const item = event.target;
  item.focus();
  fail(`${item.getAttribute("aria-label") || "Field"}: ${wrong(item)}`);
  shake(boxOf(item));
}, true);
document.addEventListener("change", ({target: item}) => {
  if (item.type !== "number" || item.value === "") return;
  const least = item.min === "" ? -Infinity : +item.min, most = item.max === "" ? Infinity : +item.max, typed = Math.min(most, Math.max(least, Math.round(+item.value)));
  const right = item.stops?.reduce((best, one) => Math.abs(one - typed) < Math.abs(best - typed) ? one : best) ?? typed;
  if (+item.value === right) return;
  item.value = right;
  item.dispatchEvent(new Event("input", {bubbles: true}));
  shake(boxOf(item));
});

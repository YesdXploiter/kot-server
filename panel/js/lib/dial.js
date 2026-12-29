/* Numbers: buttons at the sides, and while they are untouched the number is short. */
import {make} from "./dom.js";
import {play} from "./motion.js";
import {icon} from "./icons.js";
import {putSum, putText} from "./sums.js";
import {label} from "./tips.js";

const WIDE = 10, FULL = 2500, HOLD = {wait: 400, every: 60};                 /* the field grows no wider than ten characters; how long the full number shows after a button and how fast it runs while held */
const {get: valueIn, set: fillIn} = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value");
let dials = 0;
export function dial(input) {
  const all = make("span", "dial"), digits = make("span", "digits"), short = make("span", "short"), rest = [];
  for (let next = input.nextSibling; next; next = next.nextSibling) rest.push(next);
  const [less, more] = [["minus", "Less", -1], ["plus", "More", 1]].map(([kind, name, way]) => {
    const item = make("button", "step");
    Object.assign(item, {type: "button", tabIndex: -1});           /* from the keyboard arrows already change the number */
    item.dataset.quick = "";
    item.append(icon(kind));
    label(item, name);
    item.onpointerdown = event => { if (event.button === 0) { event.preventDefault(); run(way); } };
    item.onmousedown = event => event.preventDefault();            /* the cursor in the field stays where it was */
    item.onclick = event => { event.preventDefault(); if (!event.detail) step(way, 1); };
    return item;
  });
  let timer = 0, held = 0;
  const show = open => { clearTimeout(timer); digits.classList.toggle("open", open); input.face(); };
  input.face = () => {
    const value = valueIn.call(input), brim = input.max !== "" && +value >= +input.max, still = input.disabled || input.readOnly;
    if (value === "") putText(short, input.placeholder); else putSum(short, +value);
    digits.classList.toggle("none", value === "");
    digits.style.setProperty("--n", Math.min(WIDE, Math.max(1, (digits.classList.contains("open") && value || short.textContent).length)));
    less.disabled = still || value === "" || input.required && +value <= +input.min;
    more.disabled = still || value !== "" && brim;
  };
  function step(way, size) {                                       /* a big step goes to round numbers; below the minimum an optional number is empty */
    const value = valueIn.call(input), now = +value, least = +input.min, most = input.max === "" ? Infinity : +input.max;
    const near = input.stops ? input.stops[way > 0 ? "find" : "findLast"](one => way > 0 ? one > now : one < now) ?? now : way > 0 ? Math.floor(now / size) * size + size : Math.ceil(now / size) * size - size;
    const first = input.placeholder === "0" ? Math.max(1, least) : least;         /* empty here means zero */
    const next = value === "" ? way > 0 ? first : "" : way < 0 && now <= first ? input.required ? now : "" : Math.min(most, Math.max(least, near));
    if (String(next) === value) return false;
    input.value = next;
    input.dispatchEvent(new Event("input", {bubbles: true}));
    show(true);
    if (document.activeElement !== input) timer = setTimeout(show, FULL, false);
    play(input, [{transform: `translateY(${way * 5}px)`, opacity: .3}, {}], 110);
    return true;
  }
  function run(way) {
    let times = 0;
    const next = () => { if (step(way, 10 ** Math.min(5, Math.floor(times++ / 9)))) held = setTimeout(next, times > 1 ? HOLD.every : HOLD.wait); };
    clearTimeout(held);
    next();
    for (const name of ["pointerup", "pointercancel", "blur"]) addEventListener(name, () => clearTimeout(held), {once: true});
  }
  Object.defineProperty(input, "value", {get: valueIn, set(value) { fillIn.call(input, value); input.face(); }});
  input.addEventListener("input", input.face);
  input.addEventListener("focus", () => show(true));
  input.addEventListener("blur", () => show(false));
  new MutationObserver(input.face).observe(input, {attributeFilter: ["min", "max", "disabled", "readonly"]});
  input.closest("label").htmlFor = input.id ||= `dial${++dials}`;  /* otherwise the label would press the first button */
  input.before(all);
  digits.append(input, short);
  all.append(less, digits, ...rest, more);
  input.face();
}
for (const input of document.querySelectorAll("input[type=number]")) dial(input);
document.addEventListener("reset", ({target}) => setTimeout(() => { for (const item of target.elements) item.face?.(); }));

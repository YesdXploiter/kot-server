/* Buttons at a heading: for all rows of a section at once. */
import {make} from "../lib/dom.js";
import {act} from "../lib/tips.js";
import {batch} from "./draft.js";

const KINDS = {least: "Remove all", first: "All to level one", minus: "Each one less", plus: "Each one more", most: "All at once", top: "All to max"};
const ICONS = {first: "least", top: "most"};
export function tools(box, runs) {                                 /* runs: {button kind: what to do}, order as in KINDS */
  box.append(...Object.keys(KINDS).filter(kind => runs[kind]).map(kind => {
    const item = act(ICONS[kind] || kind, KINDS[kind], () => batch(runs[kind]));
    item.dataset.quick = "";
    return item;
  }));
  return box;
}
const MUCH = 1000;                                                 /* nobody needs a "maximum" of a hundred thousand potions */
export function groupTools(inputs) {                               /* a section of same-type numbers or choices */
  const chosen = inputs[0].matches("button"), set = to => () => {
    for (const input of inputs) {
      if (input.readOnly || input.disabled || input.closest(".sifted")) continue;
      const least = +input.min || 0, most = chosen ? 1 : +input.max, value = String(Math.min(most, Math.max(least, to(+input.value, most, least))));
      if (input.value === value) continue;
      input.value = value;
      input.dispatchEvent(new Event("input", {bubbles: true}));
    }
  };
  const all = chosen || inputs.every(input => +input.max <= MUCH);
  return tools(make("span", "tools"), {[+inputs[0].min ? "first" : "least"]: set((now, most, least) => least), ...!chosen && {minus: set(now => now - 1), plus: set(now => now + 1)}, ...all && {[chosen ? "most" : "top"]: set((now, most) => chosen && now > 1 ? now : most)}});
}

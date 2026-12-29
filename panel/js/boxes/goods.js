/* "How much of what to give" fields: the same for a promo code and a gift. */
import {$, make} from "../lib/dom.js";
import {call} from "../lib/tips.js";
import {dial} from "../lib/dial.js";
import {rules} from "../state.js";
import {PARTS, POTIONS} from "../names.js";

export const GOODS = {gold: PARTS.gold, orbs: PARTS.orbs, picks: PARTS.picks, tears: PARTS.tears, emeralds: PARTS.emeralds, gem: ["gem", "Gem rating"]};
function fill(box, goods, title) {
  if (box.children.length) return;
  if (title) box.append(make("h3", "", title));
  box.append(...Object.entries(goods).map(([name, [sign, title]]) => {
    const line = make("label", "field"), input = make("input");
    Object.assign(input, {type: "number", name, min: 0, placeholder: "0"});
    line.append(input);
    call(line, title, sign);
    dial(input);
    return line;
  }));
}
export function learnGoods() {
  const {most, potions} = rules, limits = {gold: most.gold, orbs: most.orbs, picks: most.things, tears: most.tears, emeralds: most.emeralds, glory: most.glory, gem: most.gem};
  fill($("codeGoods"), GOODS);
  fill($("giftGoods"), {...GOODS, gem: ["gem", "Gem rating, random color"], glory: PARTS.glory});
  fill($("giftPotions"), Object.fromEntries(potions.map(({id, title}) => [id, [POTIONS[id] || "other", title]])), "Potions");
  for (const input of document.querySelectorAll(".goods input")) input.max = limits[input.name] ?? most.things;
}
export const goodsIn = box => Object.fromEntries([...box.querySelectorAll("input")].filter(input => +input.value).map(input => [input.name, +input.value]));

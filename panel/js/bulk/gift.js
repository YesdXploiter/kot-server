/* Gift to the selected: added to what they have and capped at the limit. */
import {$, put} from "../lib/dom.js";
import {accounts} from "../lib/text.js";
import {lock} from "../lib/press.js";
import {openBox} from "../lib/boxes.js";
import {rules} from "../state.js";
import {plain, valueOf} from "../card/draft.js";
import {goodsIn} from "../boxes/goods.js";
import {alter, changedOnly} from "./alter.js";
import {runAll} from "./run.js";

let whom = [];
function added(one, {gem, ...goods}) {
  const {most, potions} = rules, set = {}, limits = {gold: one.stuff.purse, orbs: most.orbs, picks: most.things, tears: most.tears, emeralds: most.emeralds, glory: most.glory};
  const more = (have, count, limit) => Math.max(have, Math.min(have + count, limit));
  for (const [name, count] of Object.entries(goods)) {
    if (potions.some(({id}) => id === name)) (set.potions ||= {})[name] = more(one.stuff.potions[name], count, most.things);
    else set[name] = more(valueOf(one, name), count, limits[name]);
  }
  if (gem) {
    const {cells, list} = one.gems, slot = Array.from({length: cells}, (_, n) => n).find(n => !list.some(gem => gem.slot === n));
    if (slot === undefined) return {error: "Storage is full"};
    set.gems = plain([...list, {slot, value: gem, colour: 1 + Math.floor(Math.random() * rules.colours.length)}]);
  }
  const fresh = changedOnly(one, set);
  return Object.keys(fresh).length ? fresh : {error: "No more fits"};
}
const check = () => lock($("giftSend"), !Object.keys(goodsIn($("gift"))).length && "Choose what to give");
export function openGift(ids) {
  whom = ids;
  put($("giftTitle"), `Gift: ${accounts(ids.length)}`);
  check();
  openBox($("giftBox"));
}
$("gift").oninput = check;
$("gift").onsubmit = () => {
  const goods = goodsIn($("gift")), give = (ids, interrupt) => runAll("Gift", ids, id => alter(id, one => added(one, goods), interrupt), ids => give(ids, true));
  $("giftBox").close();
  $("gift").reset();
  give(whom);
};

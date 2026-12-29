/* A list whose rows live until their content changes: new ones appear, the rest move. */
import {rise, slide} from "./motion.js";

const ROWS = Symbol();                                             /* on the list: row key -> {seal: content, item: row} */
export function roster(box, list, build, {key = one => one.id, seal = one => one} = {}) {
  const old = box[ROWS] || new Map(), next = new Map();
  for (const one of list) {
    const name = String(key(one)), now = JSON.stringify(seal(one)), had = old.get(name);
    next.set(name, had?.seal === now ? had : {seal: now, one, had});
  }
  box[ROWS] = next;
  const same = [...next.values()], still = same.length === old.size && [...old.values()].every((row, n) => row === same[n]);
  if (still) return;
  const seen = box.checkVisibility(), was = new Map(seen ? [...old].map(([name, {item}]) => [name, item.getBoundingClientRect()]) : []), held = box.contains(document.activeElement) && document.activeElement;
  for (const row of same) row.item ||= build(row.one);
  const place = held && [...old.values()].find(({item}) => item.contains(held)), spot = place && [...place.item.querySelectorAll("button")].indexOf(held);
  box.replaceChildren(...same.map(row => row.item));
  if (held) (held.isConnected ? held : same.find(row => row.had === place)?.item.querySelectorAll("button")[spot])?.focus();
  for (const [name, row] of next) {
    delete row.had;
    if (!seen) continue;
    const from = was.get(name);
    if (!from) { if (old.size) rise(row.item); continue; }
    const to = row.item.getBoundingClientRect();
    slide(row.item, from.left - to.left, from.top - to.top);
  }
}

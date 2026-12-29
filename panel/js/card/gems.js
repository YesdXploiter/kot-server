/* Gems: storage, totem and ritual. */
import {$, changed, make, press} from "../lib/dom.js";
import {brief, capital, number} from "../lib/text.js";
import {pop} from "../lib/motion.js";
import {icon} from "../lib/icons.js";
import {call, caption, label, tell} from "../lib/tips.js";
import {lock} from "../lib/press.js";
import {menu} from "../lib/menu.js";
import {card, rules} from "../state.js";
import {PLANS, ritualText} from "../names.js";
import {batch, edit, edited, frame, gemsNow, gemsWas, resize, sameGems, seenOf, vaultNow} from "./draft.js";
import {openStone, openStones, putGems} from "./stone.js";

export const CELLS = 12, KINDS = [300, 1000, 3000, 10000, 30000, 1e5, 3e5, 1e6];      /* total cells in the game; the gem value where the next kind starts */
export const kindOf = value => 1 + KINDS.filter(least => value >= least).length;
export function gemOf(colour, value) {
  const item = make("span", "gem");
  item.style.setProperty("--c", colour);
  if (value) item.style.setProperty("--k", kindOf(value));
  return item;
}
const burns = account => account.ritual.now === "runs" || account.ritual.now === "done";
/* whether the totem gems are burning, counting the draft */
const heat = () => { const {ritual: plan} = edited(); return burns(card) && plan !== "drop" || plan === "finish"; };
let drawn = {};                                                    /* whose gems are drawn and which: only a new one appears with motion */
export function showTotem() {
  const {ritual} = card, {cells, sockets} = frame(), list = gemsNow(), was = gemsWas(), set = edited(), plan = set.ritual, going = ritual.now === "runs" || ritual.now === "paused", moves = "totem" in set;
  const totem = list.filter(gem => gem.slot >= cells), moved = !sameGems(totem, was.filter(gem => gem.slot >= cells)), hot = heat(), fire = hot || plan === "start";
  tell($("ritual"), PLANS[plan] || ritualText(ritual));
  $("ritual").classList.toggle("edited", !!plan);
  call($("start"), ritual.now === "paused" ? "Resume ritual" : "Start ritual");
  $("start").hidden = burns(card);
  $("finish").hidden = $("drop").hidden = !going;
  for (const name of Object.keys(PLANS)) press($(name), plan === name);
  lock($("start"), plan !== "start" && moves ? "Save the new totem first" : plan !== "start" && (totem.length < sockets ? "Not all sockets are filled" : +(set.teeth ?? card.totem.broken) >= card.totem.teeth && "All teeth are broken"));
  lock($("finish"), plan !== "finish" && (!totem.length ? "No gems in the totem" : moved && "Totem gems are changed"));
  lock($("drop"), burns(card) && plan === "drop" && moved && "Totem gems are changed");       /* otherwise burning gems would be swapped out */
  tell($("room"), `${list.length - totem.length} / ${cells}`);
  $("room").classList.toggle("edited", "cells" in set);
  showHall();
  lock($("heap"), moves && "Save the new totem first");
  const own = seenOf("gems").gems, base = own.cells - own.bought;
  if (!changed("gems", [card.id, list, was, cells, sockets, fire, hot, moves, base, own.cells])) return;
  const held = document.activeElement.dataset.slot, before = drawn.id === card.id ? drawn.gems : null, now = drawn = {id: card.id, gems: {}}, fresh = [];
  const slot = n => {
    const gem = list.find(one => one.slot === n), old = was.find(one => one.slot === n), inTotem = n >= cells, item = make("button", gem && inTotem && fire ? "fire" : ""), place = inTotem ? `s${n - cells}` : n;
    item.type = "button";
    item.dataset.slot = n;
    item.classList.toggle("edited", gem?.value !== old?.value || gem?.colour !== old?.colour);
    if (gem) {
      item.title = capital(`${rules.colours[gem.colour - 1]} ${number(gem.value)}${inTotem && fire ? ", burning in a ritual" : ""}`);
      item.append(gemOf(gem.colour, gem.value), make("span", "tag", brief(gem.value)));
      now.gems[place] = `${gem.colour} ${gem.value}`;
      if (before && before[place] !== now.gems[place]) fresh.push(item.firstChild);
    } else item.title = "Put a gem";
    label(item, `${inTotem ? "Socket" : "Cell"}: ${item.title}`);
    if (moves || !gem && inTotem && hot) lock(item, `${gem ? `${item.title}. ` : ""}${moves ? "Save the new totem first" : "Ritual is on"}`);
    item.onclick = () => openStone(n, hot);
    return item;
  };
  const eyes = [["middle"], ["left", "right"], ["left", "middle", "right"]][sockets - 1].map((place, n) => {        /* left to right, as in the game */
    const eye = slot(cells + n);
    eye.classList.add(place);
    return eye;
  });
  $("sockets").replaceChildren(...eyes);
  $("cells").replaceChildren(...Array.from({length: Math.max(CELLS, cells)}, (_, n) => {
    if (n < cells) return slot(n);
    const item = make("button", "locked");
    item.type = "button";
    item.append(icon("plus"));
    caption(item, n > cells ? `Open cells up to ${n + 1}` : "Open cell");
    label(item, item.title);
    item.disabled = n - base >= rules.most.cells;
    item.onclick = () => resize(n - base + 1);
    return item;
  }));
  fresh.forEach(pop);
  if (held) focusSlot(held);
}
function showHall() {
  if (vaultNow()) tell($("hall"), vaultNow()); else tell($("hall"), "–");
  $("hall").classList.toggle("edited", ["vault", "emeralds", "spheres", "uniques"].some(name => name in edited()));
}
export const focusSlot = n => document.querySelector(`[data-slot="${n}"]`)?.focus();
for (const name of Object.keys(PLANS)) $(name).onclick = () => edit("ritual", edited().ritual === name ? undefined : name);
menu($("room"), () => {                                            /* only empty last cells can be closed */
  const {gems} = seenOf("gems"), base = gems.cells - gems.bought, {cells} = frame(), last = Math.max(-1, ...gemsNow().filter(gem => gem.slot < cells).map(gem => gem.slot));
  return Array.from({length: rules.most.cells + 1}, (_, n) => ({value: String(n), text: `${base + n} cells`, why: base + n <= last && "has gems"}));
}, bought => resize(+bought));

/* all gems at once: the list has only what is possible now */
const HEAP = {
  fill: {text: "Fill all empty cells", kind: "plus", on: ({free}) => free.length, run: ({free}) => openStones(free)},
  light: {text: "Most valuable – to totem", kind: "ritual", on: ({eyes, stock, hot}) => !hot && eyes.length && stock.length, run: ({eyes, stock, list}) => {
    const best = [...stock].sort((a, b) => b.value - a.value).slice(0, eyes.length);
    putGems(list.map(gem => best.includes(gem) ? {...gem, slot: eyes[best.indexOf(gem)]} : gem));
  }},
  cool: {text: "Take all out of totem", kind: "chest", on: ({totem, free, hot}) => !hot && totem.length && free.length >= totem.length, run: ({totem, free, list}) => putGems(list.map(gem => totem.includes(gem) ? {...gem, slot: free[totem.indexOf(gem)]} : gem))},
  bank: {text: "All storage – to Treasure Hall", kind: "vault", on: ({stock}) => stock.length, run: ({stock, totem}) => { putGems(totem); edit("vault", vaultNow() + stock.reduce((sum, gem) => sum + gem.value, 0)); }},
  clear: {text: "Remove all from storage", kind: "trash", on: ({stock}) => stock.length, run: ({totem}) => putGems(totem)},
};
function heapNow() {
  const {cells, sockets} = frame(), list = gemsNow(), places = (from, count) => Array.from({length: count}, (_, n) => from + n).filter(n => !list.some(gem => gem.slot === n));
  return {list, hot: heat(), stock: list.filter(gem => gem.slot < cells), totem: list.filter(gem => gem.slot >= cells), free: places(0, cells), eyes: places(cells, sockets)};
}
menu($("heap"), () => Object.entries(HEAP).filter(([, {on}]) => on(heapNow())).map(([value, {text, kind}]) => ({value, text, kind})), name => batch(() => HEAP[name].run(heapNow())));
